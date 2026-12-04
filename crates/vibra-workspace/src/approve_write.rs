//! The writer of an approval document: `approve TARGET --write`.
//!
//! `docs/spec/05-tooling.md`, "Command surface" (the `--expect-approval`
//! bullet), "Snapshot, claim and witness identity" (the approval), and
//! "Transactional edit plans" (creating or replacing an approval is `approve
//! --write` and is never implied by a plan's `--write`), and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q7, Q7b, Q8, Q40, Q47, Q51,
//! Q52, Q56, Q58, Q61, are the authority.
//!
//! [`write_approval`] is the renewal of one target's approval as a plan of
//! one document, `approvals/<name>.vibon`, derived from the target's name
//! alone, committed by [`apply::publish_approval`], the one caller of that
//! destination. Everything happens inside the one exclusive hold `apply`
//! takes before its first read and releases after its last move:
//!
//! 1. the capture under the hold, and on it the check of the whole
//!    workspace, every local target and `@tests` ([`approval_check`], the
//!    check the preview runs too): every error refuses, as
//!    `@command.diagnostics`;
//!    a stale approval is a fact and no error (Q61), so nothing is set aside;
//! 2. the presentation and the candidate document of step 18
//!    ([`present`], [`approval_document`]) computed from the checked
//!    snapshot, and the plan of one document: `@created`, or `@changed` with
//!    the revision of the approval found;
//! 3. then the one commit gate of [`apply`], item for
//!    item: the largest result rendered into the caller's bound; the
//!    expected revision; the pin on the pre-state and on the result, a pin
//!    on the approval the write replaces refused; the destination rule; the
//!    replay of every observation the capture recorded, the approval
//!    documents read through the recording view included; the directory
//!    `approvals/` created when absent; the reserved file staged; the one
//!    move, its identity check, and its directory's flush.
//!
//! No second capture is taken and no second gate is written: what this
//! module adds to `apply` is the planner of the renewal and what a response
//! needs from it.

use std::cell::RefCell;
use std::path::Path;

use vibra_diagnostics::{ByteSpan, Diagnostic};

use crate::approval::{self, Approval, ApprovalState, EntryClaims, Expectations};
use crate::discovery::Discovery;
use crate::edit::apply::{self, Applied, Destinations, Request, Worst};
use crate::edit::plan::{Edit, PlanBuilder, Planned as Built};
use crate::edit::staged::StagedTree;
use crate::edit::{Planned, Proposal};
use crate::format_plan::WorkspaceCapture;
use crate::present::{Presentation, approval_document, present};
use crate::project::TargetKind;
use crate::semantic::{WorkspaceCheck, check_snapshot};
use crate::snapshot::SourceSnapshot;
use crate::tree::{FileTree, RealTree};

/// What a renewal needs: the directory the command was invoked in, how the
/// project is found from it, the target, the caller's expectations, and the
/// caller's bound on the largest result.
pub struct ApprovalRequest<'a> {
    /// The directory the command was invoked in.
    pub workspace: &'a Path,
    /// How the project is found from it.
    pub discovery: Discovery,
    /// The binary target whose approval is written, an atom.
    pub target: &'a str,
    /// The caller's expected revision and pin.
    pub expectations: &'a Expectations,
    /// Whether the largest result the write can end with fits the output
    /// bound (Q58).
    pub fits: &'a dyn Fn(&WorstApproval<'_>) -> bool,
}

impl std::fmt::Debug for ApprovalRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ApprovalRequest")
            .field("workspace", &self.workspace)
            .field("target", &self.target)
            .field("expectations", &self.expectations)
            .finish_non_exhaustive()
    }
}

/// The largest result a renewal can end with, which the caller renders into
/// its bounded sink before the move: the plan's worst result and the
/// renewal it writes.
#[derive(Debug)]
pub struct WorstApproval<'a> {
    /// The worst result of the one-document plan, as `apply` gives it.
    pub worst: &'a Worst<'a>,
    /// The renewal: the presentation and the document written.
    pub renewal: &'a Renewal,
}

/// The renewal of a target that checked: what the command presents and the
/// document it writes.
#[derive(Clone, Debug)]
pub struct Renewal {
    /// The presentation of the target, its `approval` the approval found.
    pub presentation: Presentation,
    /// The document the write installs.
    pub candidate: Approval,
    /// The check's diagnostics: warnings only, since an error refuses.
    pub diagnostics: Vec<Diagnostic>,
    /// The approvals the check stated for the captured snapshot.
    pub approvals: Vec<ApprovalState>,
    /// The entry claims the check decided, for the targets an approval of
    /// the captured tree names; the written document changes no source, so
    /// they hold for the written tree too.
    pub claims: EntryClaims,
    /// The snapshot the write produces: the captured one with the document.
    pub staged: Option<SourceSnapshot>,
}

impl Renewal {
    /// The state of every approval of the tree the write produces, under the
    /// claims the check decided and the target's own, which the written
    /// document records: the written approval is `@current`.
    #[must_use]
    pub fn approvals_after(&self) -> Vec<ApprovalState> {
        let mut claims = self.claims.clone();
        claims.insert(
            self.candidate.target(),
            self.candidate.entry(),
            self.candidate.claim(),
        );
        self.staged
            .as_ref()
            .map(|staged| approval::state(staged, Some(&claims)))
            .unwrap_or_default()
    }
}

/// What the check under the hold decided about the target.
#[derive(Clone, Debug)]
pub enum Checked {
    /// The name is no binary target of the project: invalid input, and why.
    NotATarget(String),
    /// No snapshot, or the check reported an error: refused with nothing
    /// written. The diagnostics, the approvals the check stated, and the
    /// limits it reached.
    Refused {
        /// The capture's or the check's diagnostics.
        diagnostics: Vec<Diagnostic>,
        /// The approvals the check stated; empty with no snapshot.
        approvals: Vec<ApprovalState>,
        /// The limits the capture or the check reached.
        limits_reached: Vec<String>,
    },
    /// A defect of the toolchain: the check passed and no presentation or
    /// candidate could be computed.
    Defect(String),
    /// The renewal to write.
    Renewal(Box<Renewal>),
}

/// The outcome of [`write_approval`].
#[derive(Clone, Debug)]
pub struct ApprovalOutcome {
    /// The capture under the hold.
    pub capture: WorkspaceCapture,
    /// What the check under the hold decided; `None` when no hold was taken.
    pub checked: Option<Checked>,
    /// What the write did.
    pub applied: Applied,
}

/// Writes the approval document of `request.target`, inside one exclusive
/// hold of the package set, through the one commit gate of
/// [`apply::publish_approval`].
#[must_use]
pub fn write_approval(request: &ApprovalRequest<'_>) -> ApprovalOutcome {
    renew(request, |request, target| {
        apply::publish_approval(request, target)
    })
}

/// The preview of [`write_approval`]: the same check, plan, and gate,
/// under a shared hold, stopping before the move with
/// [`Applied::Previewed`] or with the refusal the write gives
/// ([`apply::preview_approval`]).
#[must_use]
pub fn preview_approval(request: &ApprovalRequest<'_>) -> ApprovalOutcome {
    renew(request, |request, target| {
        apply::preview_approval(request, target)
    })
}

/// The renewal of `request.target` through `commit`, the write or the
/// preview of [`apply`].
fn renew(
    request: &ApprovalRequest<'_>,
    commit: fn(&Request<'_>, &str) -> apply::Outcome,
) -> ApprovalOutcome {
    let checked: RefCell<Option<Checked>> = RefCell::new(None);
    let plan = |capture: &WorkspaceCapture| {
        let (decided, planned) = renewal(capture, request.target);
        *checked.borrow_mut() = Some(decided);
        planned
    };
    let fits = |worst: &Worst<'_>| match &*checked.borrow() {
        Some(Checked::Renewal(renewal)) => {
            (request.fits)(&WorstApproval { worst, renewal })
        }
        _ => false,
    };
    let outcome = commit(
        &Request {
            workspace: request.workspace,
            discovery: request.discovery,
            expectations: request.expectations,
            destinations: Destinations::Approval(apply::approval_path(request.target)),
            fits: &fits,
            plan: &plan,
        },
        request.target,
    );
    ApprovalOutcome {
        capture: outcome.capture,
        checked: checked.into_inner(),
        applied: outcome.applied,
    }
}

/// The one check of `approve`, shared by the preview and the write: the
/// check of the whole workspace, every local target and `@tests`, that
/// `check` runs, with the pin `expectations` names (Q8). Every error of it
/// refuses, an error in another target's own module included, so the
/// preview states exactly the diagnostics the write would refuse with.
#[must_use]
pub fn approval_check(
    snapshot: &SourceSnapshot,
    expectations: &Expectations,
) -> WorkspaceCheck {
    check_snapshot(snapshot, None, expectations)
}

/// The check of `target` on `capture` and, when it passes, the plan of its
/// one document; anything else answers no plan, and the decision says why.
fn renewal(capture: &WorkspaceCapture, target: &str) -> (Checked, Planned) {
    let no_plan = |why: &str| Planned::InvalidInput(why.to_owned());
    let (Some(snapshot), Some(root)) = (capture.snapshot(), capture.root()) else {
        return (
            Checked::Refused {
                diagnostics: capture.diagnostics().to_vec(),
                approvals: Vec::new(),
                limits_reached: capture.limits_reached(),
            },
            no_plan("no project was captured"),
        );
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
        let why = format!(
            "`{target}` is no binary target: approve writes a binary target's approval"
        );
        let planned = no_plan(&why);
        return (Checked::NotATarget(why), planned);
    }
    // The pin is the gate's to decide, once, on the states of the whole
    // workspace (Q40).
    let check = approval_check(snapshot, &Expectations::default());
    if check.has_errors() {
        return (
            Checked::Refused {
                diagnostics: check.diagnostics().to_vec(),
                approvals: check.approvals().to_vec(),
                limits_reached: check.limits_reached().to_vec(),
            },
            no_plan("the target does not check"),
        );
    }
    let presented = present(snapshot, &check, target)
        .map_err(|refusal| refusal.to_string())
        .and_then(|presentation| {
            approval_document(&presentation, snapshot)
                .map(|candidate| (presentation, candidate))
                .map_err(|error| error.to_string())
        });
    let (presentation, candidate) = match presented {
        Ok(presented) => presented,
        Err(defect) => {
            let planned = no_plan(&defect);
            return (Checked::Defect(defect), planned);
        }
    };
    let path = apply::approval_path(target);
    let text = candidate.canonical_bytes();
    let found = snapshot
        .approval_records()
        .iter()
        .find(|record| record.source_id() == path)
        .map(|record| record.bytes().to_vec());
    let mut builder = PlanBuilder::new(
        env!("CARGO_PKG_VERSION"),
        capture.revision().map(str::to_owned),
    );
    let edit = match &found {
        Some(bytes) => {
            builder = builder.captured(path.clone(), bytes);
            Edit::of_document(
                path.clone(),
                ByteSpan::new(0, bytes.len()),
                text.clone(),
                "@data",
                bytes,
            )
        }
        None => Some(Edit::create(path.clone(), text.clone(), "@data")),
    };
    let Some(edit) = edit else {
        let why = "the approval found cannot be replaced whole".to_owned();
        let planned = no_plan(&why);
        return (Checked::Defect(why), planned);
    };
    builder = builder.edit(edit);
    // The result: the captured tree with the document, captured through the
    // recording view, so its observations are replayed before the move.
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    tree.write(
        path.split('/')
            .fold(root.to_path_buf(), |at, part| at.join(part)),
        text.as_bytes().to_vec(),
    );
    let staged = WorkspaceCapture::capture_in(&tree, root, Discovery::Exact);
    if staged.snapshot().is_none() {
        builder = builder
            .diagnostics(staged.diagnostics().to_vec())
            .incomplete();
    }
    let mut observations = capture.observations().to_vec();
    observations.extend(tree.observations());
    let mut overlay = std::collections::BTreeMap::new();
    overlay.insert(path, Some(text.into_bytes()));
    let plan = match builder.build() {
        Built::Plan(plan) => plan,
        Built::Invalid(_, diagnostic) => {
            let why = diagnostic.message().to_owned();
            let planned = no_plan(&why);
            return (Checked::Defect(why), planned);
        }
    };
    let renewal = Renewal {
        presentation,
        candidate,
        diagnostics: check.diagnostics().to_vec(),
        approvals: check.approvals().to_vec(),
        claims: check.claims().clone(),
        staged: staged.snapshot().cloned(),
    };
    (
        Checked::Renewal(Box::new(renewal)),
        Planned::Plan(Box::new(Proposal {
            plan,
            observations,
            overlay,
            texts: std::collections::BTreeMap::new(),
        })),
    )
}
