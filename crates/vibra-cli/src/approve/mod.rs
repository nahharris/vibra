//! `vibra approve TARGET [--write]`.
//!
//! `docs/spec/03-effects.md`, "Target admission", and
//! `docs/spec/05-tooling.md`, "Command surface", "Command payloads", and
//! "Snapshot, claim and witness identity", are the authority; the work is
//! the workspace engine's [`present`] and [`approval_document`].
//!
//! 1. `TARGET` is an atom naming a binary target of the project; anything
//!    else, a library included, is invalid input with no snapshot and no
//!    diagnostics, as for `run`.
//! 2. The whole workspace is checked, every local target and `@tests`, by
//!    [`approval_check`], the one check the write runs too, and its
//!    diagnostics and result are stated: those the write would refuse with.
//!    The presentation is asked for beside them and is empty only where its
//!    inputs, the entry's claim and the binding plan, are not decided.
//! 3. Otherwise the payload presents the target's authority from the project
//!    file alone, in startup order, with the two limits of the design and the
//!    units an approval does not pin; `approval` states the target's
//!    approval with the identity of the candidate document. A preview writes
//!    nothing: `written` is `false` and `path` is `null`.
//! 4. Both arms are [`mod@write`]: the write reads nothing outside its
//!    exclusive hold, and the preview runs the same gate under a shared
//!    hold, the expected revision and the pin first, and answers each
//!    refusal before the move as the write does; it presents over the
//!    capture the gate read.
//! 5. The human format prints the same facts as text, the policies as rules
//!    in plain terms; its wording is not a contract.

pub mod write;

use std::io::Write;

use vibra_schema::{
    ApprovePayload, CandidateApproval, CandidateState, CommandOutcome,
    DesignLimitDocument, EntityReference, Payload, PresentedBindingDocument,
    PreviousApproval, PreviousState, QueryIdentity, RecipeLimits,
};
use vibra_workspace::approval::{Approval, ApprovalStatus};
use vibra_workspace::approve_write::approval_check;
use vibra_workspace::present::{
    Presentation, PresentedBinding, approval_document, plain_terms, present,
};
use vibra_workspace::{TargetKind, WorkspaceCapture};

use crate::args::Invocation;
use crate::check::outcome as check_outcome;
use crate::refusal;
use crate::render::{Response, approval_records, reach, status_for};

/// Whether this tool supports the command: the inventory reads it.
pub const SUPPORTED: bool = true;

/// The response to a well-formed `approve` line: both arms run the one
/// check, plan, and gate of [`mod@write`].
#[must_use]
pub fn run(invocation: &Invocation) -> Response {
    write::run(invocation)
}

/// The preview's presentation of `target` over `capture`, the capture the
/// gate passed or the one on which the target did not check.
fn presented(
    invocation: &Invocation,
    target: &str,
    capture: &WorkspaceCapture,
) -> Response {
    let format = invocation.globals.format;
    let name = invocation.line.name();
    let mut response = Response::captured(format, name.clone(), capture);
    let Some(snapshot) = capture.snapshot() else {
        // No project was captured: its diagnostics, and no presentation.
        let diagnostics = capture.diagnostics().to_vec();
        let (result, status) = check_outcome(&diagnostics, &[], false);
        response.result = result;
        response.status = status;
        response.diagnostics = diagnostics;
        response.payload = Payload::Empty {};
        reach(&mut response, capture.limits_reached());
        return response;
    };
    let binary = snapshot
        .project()
        .project()
        .targets()
        .iter()
        .any(|declared| {
            declared.name() == target && declared.kind() == TargetKind::Bin
        });
    if !binary {
        return refusal(
            format,
            name,
            &format!(
                "`{target}` is no binary target: approve presents a binary target"
            ),
        );
    }
    // The one check the write runs too, so both state the same diagnostics.
    let check = approval_check(snapshot, &invocation.expectations());
    response.approvals = approval_records(check.approvals());
    response.diagnostics = check.diagnostics().to_vec();
    let (result, status) =
        check_outcome(check.diagnostics(), &[], !check.limits_reached().is_empty());
    response.result = result;
    response.status = status;
    reach(&mut response, check.limits_reached().to_vec());
    // The presentation is asked for beside any error: it is empty only where
    // its inputs, the entry's claim and the binding plan, are not decided.
    let presentation = match present(snapshot, &check, target) {
        // Beside a refusing check, a refused presentation is no defect.
        Err(_) if result != CommandOutcome::Ok => return response,
        presentation => presentation,
    };
    let presented = presentation
        .map_err(|refusal| refusal.to_string())
        .and_then(|presentation| {
            let candidate = approval_document(&presentation, snapshot)
                .map_err(|error| error.to_string())?;
            payload(&presentation, &candidate)
        });
    match presented {
        Ok(payload) => response.payload = Payload::Approve(Box::new(payload)),
        Err(defect) => {
            response.result = CommandOutcome::Trap;
            response.status = status_for(CommandOutcome::Trap);
            response.notice = Some(format!("internal error: {defect}"));
        }
    }
    response
}

/// The `approve` payload of a preview of `presentation`, whose candidate
/// document is `candidate`. `previous` is the approval the snapshot holds,
/// its own state and identity; `approval` is the candidate, `@current`
/// exactly when the approval found is that document and `@none` otherwise.
///
/// # Errors
///
/// A defect of the toolchain: an approval whose state is `@unchecked`
/// after the check decided its claim, or a stale approval that is the
/// candidate computed from the same snapshot.
pub(crate) fn payload(
    presentation: &Presentation,
    candidate: &Approval,
) -> Result<ApprovePayload, String> {
    let previous = match presentation.approval.as_ref() {
        None => None,
        Some(found) => {
            let state = match found.state {
                ApprovalStatus::Current => PreviousState::Current,
                ApprovalStatus::Stale => PreviousState::Stale,
                ApprovalStatus::Unchecked => {
                    return Err(
                        "the approval is unchecked after its claim was decided"
                            .to_owned(),
                    );
                }
            };
            Some(PreviousApproval {
                state,
                identity: found.identity.clone(),
            })
        }
    };
    let installed = previous
        .as_ref()
        .is_some_and(|found| found.identity == candidate.identity());
    if installed
        && previous
            .as_ref()
            .is_some_and(|found| found.state == PreviousState::Stale)
    {
        return Err("the approval computed from the snapshot is stale".to_owned());
    }
    let state = if installed {
        CandidateState::Current
    } else {
        CandidateState::None
    };
    Ok(ApprovePayload {
        target: presentation.target.clone(),
        entry: QueryIdentity {
            kind: presentation.entry.kind.clone(),
            canonical: presentation.entry.canonical.clone(),
        },
        claim: presentation.claim.clone(),
        bindings: presentation.bindings.iter().map(binding).collect(),
        design_limits: presentation
            .design_limits
            .iter()
            .map(|limit| DesignLimitDocument {
                atom: limit.atom.to_owned(),
                sentence: limit.sentence.to_owned(),
            })
            .collect(),
        code_under_repair: presentation.code_under_repair.clone(),
        previous,
        approval: CandidateApproval {
            state,
            identity: candidate.identity().to_owned(),
        },
        written: false,
        durable: false,
        path: None,
    })
}

/// The `PresentedBinding` record of `binding`.
fn binding(binding: &PresentedBinding) -> PresentedBindingDocument {
    let limits = binding.limits;
    PresentedBindingDocument {
        leaf: binding.leaf.clone(),
        operation_interface: EntityReference {
            path: format!("@{}", binding.operation_interface.path()),
            seed: binding.operation_interface.seed().to_owned(),
        },
        provider: binding.provider.to_owned(),
        resource: binding.resource.clone(),
        source: binding.source.clone(),
        policy: binding.policy.clone(),
        terms: binding.terms.clone(),
        limits: (!limits.is_unbounded()).then_some(RecipeLimits {
            invocations: limits.invocations,
            input_bytes: limits.input_bytes,
            output_bytes: limits.output_bytes,
        }),
        after: binding.after.clone(),
    }
}

/// The human presentation of `approve` on standard output: the entry, the
/// approval with what changed, each binding in startup order with its
/// policy as rules in plain terms, the two limits of the design, and the
/// code under repair with the limit's sentence.
pub(crate) fn write_human<W: Write>(
    response: &Response,
    approve: &ApprovePayload,
    stdout: &mut W,
) {
    if approve.written {
        write::write_human(approve, stdout);
        return;
    }
    let _ = writeln!(
        stdout,
        "approve {}: entry {} {}, claim {}",
        approve.target, approve.entry.kind, approve.entry.canonical, approve.claim
    );
    match &approve.previous {
        None => {
            let _ = writeln!(stdout, "no approval is installed");
        }
        Some(found) => {
            let state = match found.state {
                PreviousState::Current => "current",
                PreviousState::Stale => "stale",
            };
            let _ = writeln!(
                stdout,
                "the approval installed is {}, {state}",
                found.identity
            );
        }
    }
    let _ = match approve.approval.state {
        CandidateState::Current => writeln!(
            stdout,
            "the approval computed is {}, the one installed: nothing needs writing",
            approve.approval.identity
        ),
        CandidateState::None => writeln!(
            stdout,
            "the approval computed is {}; a write installs it",
            approve.approval.identity
        ),
    };
    for found in response
        .approvals
        .iter()
        .filter(|found| found.target == approve.target)
    {
        for cause in &found.causes {
            let _ = writeln!(
                stdout,
                "  changed since {}: {} {}",
                found.identity,
                serde_json::to_value(cause.kind)
                    .ok()
                    .and_then(|kind| kind.as_str().map(str::to_owned))
                    .unwrap_or_default(),
                cause.subject
            );
        }
    }
    let _ = writeln!(stdout, "bindings, in startup order:");
    for binding in &approve.bindings {
        let _ = writeln!(
            stdout,
            "  {}: {} from {}, resource {}",
            binding.leaf,
            binding.operation_interface.path,
            binding.provider,
            binding.resource
        );
        if let Some(source) = &binding.source {
            let _ = writeln!(
                stdout,
                "    the resource is read at startup through {source}"
            );
        }
        if !binding.after.is_empty() {
            let _ = writeln!(stdout, "    acquired after {}", binding.after.join(", "));
        }
        match &binding.terms {
            Some(terms) => {
                let _ = writeln!(stdout, "    policy {}:", binding.policy);
                for rule in plain_terms(terms) {
                    let _ = writeln!(stdout, "      {rule}");
                }
            }
            None => {
                let _ = writeln!(stdout, "    no policy");
            }
        }
        match &binding.limits {
            Some(limits) => {
                let bound = |value: Option<u64>| {
                    value.map_or_else(
                        || "unbounded".to_owned(),
                        |value| value.to_string(),
                    )
                };
                let _ = writeln!(
                    stdout,
                    "    limits: invocations {}, input bytes {}, output bytes {}",
                    bound(limits.invocations),
                    bound(limits.input_bytes),
                    bound(limits.output_bytes)
                );
            }
            None => {
                let _ = writeln!(stdout, "    no limits");
            }
        }
    }
    let _ = writeln!(stdout, "limits of the design:");
    for limit in &approve.design_limits {
        let _ = writeln!(stdout, "  {}: {}", limit.atom, limit.sentence);
    }
    let _ = writeln!(
        stdout,
        "code under repair: {}",
        approve.code_under_repair.join(", ")
    );
    let _ = writeln!(
        stdout,
        "  An approval does not pin the modules of these units: a helper in one of \
         them is code under repair and is not protected even when a test imports it."
    );
}
