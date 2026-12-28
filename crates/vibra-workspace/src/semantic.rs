//! The workspace check: a captured snapshot, resolved and type-checked.
//!
//! `docs/spec/05-tooling.md`, the `check` rule of "Command surface": the
//! check covers a target's units and their import closure, plus every
//! module of the embedded standard library. With no target named, every
//! local target and the `@tests` unit are covered; a named target covers
//! that target only. A binary target's entry and admission ceiling are
//! checked with its unit ([`crate::entry`]), and its recipes against the
//! entry's leaves ([`crate::binding`]).
//!
//! The approvals frame the check: the check decides the claim of each
//! approved target's entry ([`EntryClaims`]), [`approval::state`] states
//! every approval document under those claims, and [`approval::pin::admit`]
//! decides the pin of `--expect-approval` on those states before anything is
//! reported; a refused pin is the check's only diagnostic.

use std::collections::BTreeSet;

use vibra_diagnostics::{Diagnostic, DocumentRevision, Level};
use vibra_resolve::{Resolution, ResolvedDeclaration};
use vibra_syntax::parse_source;
use vibra_types::{CheckResult, check_targets};

use crate::approval::{self, Approval, ApprovalState, EntryClaims, Expectations};
use crate::entry::{EntryFacts, check_target, target_entry};
use crate::identity::claim::{ClaimInputs, claim_of};
use crate::project::{Target, TargetKind};
use crate::resolve::resolve_input;
use crate::snapshot::{SourceSnapshot, UnitKind};

/// The outcome of [`check_snapshot`].
#[derive(Clone, Debug)]
pub struct WorkspaceCheck {
    diagnostics: Vec<Diagnostic>,
    check: Option<CheckResult>,
    entries: Vec<EntryFacts>,
    covered: Vec<String>,
    limits: Vec<String>,
    claims: EntryClaims,
    approvals: Vec<ApprovalState>,
}

impl WorkspaceCheck {
    /// A check that stopped with `diagnostics` before anything was checked.
    fn stopped(diagnostics: Vec<Diagnostic>, limits: Vec<String>) -> Self {
        Self {
            diagnostics,
            check: None,
            entries: Vec::new(),
            covered: Vec::new(),
            limits,
            claims: EntryClaims::default(),
            approvals: Vec::new(),
        }
    }

    /// The names of the binary targets the check covered, in project order:
    /// the [`entries`](Self::entries) hold the facts of those of them whose
    /// entry and `effects` list check. Empty when nothing was checked.
    #[must_use]
    pub fn covered(&self) -> &[String] {
        &self.covered
    }

    /// The entry and claim identities of each approved binary target whose
    /// claim the check decided: what [`approval::state`] compares an
    /// approval with, and what [`approval::voided`] takes for a staged
    /// snapshot's check.
    #[must_use]
    pub const fn claims(&self) -> &EntryClaims {
        &self.claims
    }

    /// The state of every approval document the checked snapshot holds
    /// ([`approval::state`]), stated whether or not a pin was refused.
    #[must_use]
    pub fn approvals(&self) -> &[ApprovalState] {
        &self.approvals
    }

    /// Every diagnostic: those of the project file first, in the order of
    /// their spans, then the check's.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Whether any diagnostic is an error.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.level() == Level::Error)
    }

    /// Whether every error is `@tool.unavailable`.
    #[must_use]
    pub fn only_unavailable(&self) -> bool {
        vibra_diagnostics::only_unavailable(&self.diagnostics)
    }

    /// The check of the covered units, when the standard library loaded.
    #[must_use]
    pub const fn check(&self) -> Option<&CheckResult> {
        self.check.as_ref()
    }

    /// The limits checking reached, by the name `limits.reached` gives them,
    /// in the order first reached: those of the check of the covered units
    /// ([`CheckResult::limits_reached`]), and `sourceNesting` when a module
    /// is nested past the source nesting limit.
    #[must_use]
    pub fn limits_reached(&self) -> &[String] {
        &self.limits
    }

    /// The `@types.v2` document of the covered local declarations.
    #[must_use]
    pub fn types_document(&self) -> Option<&str> {
        self.check.as_ref().and_then(CheckResult::types_document)
    }

    /// The entry and the ceiling of each covered binary target whose entry
    /// and `effects` list check, in project order.
    #[must_use]
    pub fn entries(&self) -> &[EntryFacts] {
        &self.entries
    }
}

/// Checks `snapshot`: every local target and the `@tests` unit when
/// `target` is `None`, otherwise the target of that unit name only. A name
/// that is no target selects nothing. A snapshot with a module nested past
/// the source nesting limit is not checked: its diagnostics are the limit's
/// alone ([`SourceSnapshot::limit_faults`]). Every approval is stated under
/// the check, and the pin `expectations` names is decided on those states
/// before anything is reported: a refused pin is the check's only
/// diagnostic, and nothing it checked is kept.
///
/// The check records no node fact ([`vibra_types::without_facts`]), only
/// its checked edges: a query alone projects the facts, from a check of its
/// own that records them.
#[must_use]
pub fn check_snapshot(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
) -> WorkspaceCheck {
    vibra_types::without_facts(|| {
        check_snapshot_with_facts(snapshot, target, expectations)
    })
}

/// [`check_snapshot`], recording the checker's semantic facts
/// ([`CheckResult::facts`]): the check behind a query that projects them.
/// It states the approvals and decides the pin as [`check_snapshot`] does.
#[must_use]
pub(crate) fn check_snapshot_with_facts(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
) -> WorkspaceCheck {
    check_mode(snapshot, target, expectations, false)
}

/// A diagnostic-only check that reports each deferred constant guard.
#[must_use]
pub fn check_feedback(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
) -> WorkspaceCheck {
    vibra_types::without_facts(|| check_mode(snapshot, target, expectations, true))
}

fn check_mode(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    expectations: &Expectations,
    feedback: bool,
) -> WorkspaceCheck {
    let mut checked = check_covered(snapshot, target, feedback);
    checked.diagnostics = with_fixes(snapshot, checked.diagnostics);
    checked.claims = entry_claims(snapshot, &checked);
    checked.approvals = approval::state(snapshot, Some(&checked.claims));
    if let Err(refusal) =
        approval::pin::admit(expectations, Some(snapshot), &checked.approvals, target)
    {
        let mut refused = WorkspaceCheck::stopped(vec![*refusal], Vec::new());
        refused.approvals = checked.approvals;
        return refused;
    }
    checked
}

/// `diagnostics` with the fix each one's code registers attached
/// ([`Diagnostic::with_registered_fix`]), computed against its document as
/// `snapshot` captured it: the revision a fix names is the digest of the
/// document's exact bytes (`docs/spec/07-diagnostics-and-conformance.md`,
/// "Diagnostic documents and spans"). The fix is attached by code and span
/// alone, so no diagnostic appears, disappears, or moves; one whose
/// document the snapshot does not hold offers none.
fn with_fixes(
    snapshot: &SourceSnapshot,
    diagnostics: Vec<Diagnostic>,
) -> Vec<Diagnostic> {
    if diagnostics
        .iter()
        .all(|diagnostic| diagnostic.code().fix_description().is_none())
    {
        return diagnostics;
    }
    let records = snapshot.revision_records();
    diagnostics
        .into_iter()
        .map(|diagnostic| {
            let bytes = diagnostic.source_id().and_then(|source_id| {
                snapshot
                    .modules()
                    .find(|module| module.source_id() == source_id)
                    .map(|module| module.bytes())
                    .or_else(|| {
                        records
                            .iter()
                            .find(|record| record.source_id() == source_id)
                            .map(crate::revision::RevisionRecord::bytes)
                    })
            });
            match bytes {
                Some(bytes) => diagnostic.with_registered_fix(DocumentRevision::new(
                    approval::digest(bytes),
                )),
                None => diagnostic,
            }
        })
        .collect()
}

/// The check of the targets `target` selects, with no approval stated.
fn check_covered(
    snapshot: &SourceSnapshot,
    target: Option<&str>,
    feedback: bool,
) -> WorkspaceCheck {
    if !snapshot.limit_faults().is_empty() {
        return WorkspaceCheck::stopped(
            snapshot.limit_faults().to_vec(),
            snapshot.limits_reached(),
        );
    }
    let project = snapshot.project().project();
    let covered = project
        .targets()
        .iter()
        .filter(|declared| target.is_none_or(|name| name == declared.name()))
        .collect::<Vec<_>>();
    let mut units = covered
        .iter()
        .map(|declared| declared.name().to_owned())
        .collect::<Vec<_>>();
    let binaries = covered
        .iter()
        .copied()
        .filter(|declared| declared.kind() == TargetKind::Bin)
        .collect::<Vec<&Target>>();
    if target.is_none() {
        units.extend(
            snapshot
                .units()
                .iter()
                .filter(|unit| unit.kind() == UnitKind::Tests)
                .map(|unit| unit.name().to_owned()),
        );
    }
    let mut diagnostics = snapshot.unavailable().to_vec();
    let input = match resolve_input(snapshot) {
        Ok(input) => input,
        Err(error) => {
            for binary in &binaries {
                diagnostics.extend(check_target(project, binary, None).0);
            }
            diagnostics.push(error.diagnostic().clone());
            return WorkspaceCheck::stopped(diagnostics, snapshot.limits_reached());
        }
    };
    let requests = binaries
        .iter()
        .map(|binary| target_entry(project, binary))
        .collect::<Vec<_>>();
    let check = if feedback {
        vibra_types::check_feedback(&input, &units, &requests)
    } else {
        check_targets(&input, &units, &requests)
    };
    let mut entries = Vec::new();
    for (index, binary) in binaries.iter().enumerate() {
        let found = check.targets().get(index);
        let (reported, facts) = check_target(project, binary, found);
        // A workspace that does not resolve is reported as resolution
        // reports it: what the check found of a target is a fact only.
        if check.resolved() {
            diagnostics.extend(reported);
        } else {
            diagnostics.extend(check_target(project, binary, None).0);
        }
        entries.extend(facts);
    }
    let covered = binaries
        .iter()
        .map(|binary| binary.name().to_owned())
        .collect();
    diagnostics.sort_by_key(|diagnostic| {
        (
            diagnostic.primary_span().start(),
            diagnostic.primary_span().end(),
        )
    });
    diagnostics.extend(check.diagnostics().iter().cloned());
    let mut limits = snapshot.limits_reached();
    limits.extend(
        check
            .limits_reached()
            .iter()
            .map(|limit| (*limit).to_owned()),
    );
    WorkspaceCheck {
        diagnostics,
        check: Some(check),
        entries,
        covered,
        limits,
        claims: EntryClaims::default(),
        approvals: Vec::new(),
    }
}

/// The entry's declaration identity and claim identity of each binary
/// target an approval of `snapshot` names that `check` covered, when the
/// check decided that claim ([`claim_of`]); each other covered target is
/// known to have no claim ([`EntryClaims::undecided`]). A target the check
/// did not cover is absent from both: nothing about its claim is known.
/// With no approval nothing is resolved.
fn entry_claims(snapshot: &SourceSnapshot, check: &WorkspaceCheck) -> EntryClaims {
    let mut claims = EntryClaims::default();
    let found = approval::approvals(snapshot);
    let wanted = found
        .iter()
        .map(Approval::target)
        .filter(|target| check.covered().iter().any(|covered| covered == target))
        .collect::<BTreeSet<_>>();
    if wanted.is_empty() || check.check().is_none() {
        return claims;
    }
    let Ok(input) = resolve_input(snapshot) else {
        return claims;
    };
    let resolution = vibra_resolve::resolve(&input);
    let inputs =
        ClaimInputs::new(snapshot, &resolution, check.check(), check.entries())
            .covering(check.covered());
    for target in wanted {
        let claim = check
            .entries()
            .iter()
            .find(|facts| facts.target() == target)
            .and_then(|facts| entry_claim(snapshot, &resolution, &inputs, facts));
        match claim {
            Some((declaration, claim)) => {
                claims.insert(target, declaration.identity().as_str(), &claim);
            }
            None => claims.undecided(target),
        }
    }
    claims
}

/// The source of the module of `resolution` that the locator `locator`
/// names, or that holds the declaration it names: the module whose path is
/// the locator or its longest prefix ending at a `.`.
fn module_of(resolution: &Resolution, locator: &str) -> Option<String> {
    resolution
        .modules()
        .iter()
        .filter(|module| {
            locator == module.path()
                || locator
                    .strip_prefix(module.path())
                    .is_some_and(|rest| rest.starts_with('.'))
        })
        .max_by_key(|module| module.path().len())
        .map(|module| module.source_id().to_owned())
}

/// Whether the closure of the entry of `facts` holds a module that does not
/// parse (Q67). The closure is what the entry's claim reads: the entry's
/// module and the module of each interface the target's `effects` names,
/// whose identities the claim's target fact records, and every module those
/// import, directly or through others. A module that does not parse leaves
/// its declarations unknown, so a claim that reads it is not decided; one
/// outside the closure leaves the claim decided. A module the snapshot does
/// not hold is the toolchain's own and parses.
fn closure_unparsed(
    snapshot: &SourceSnapshot,
    resolution: &Resolution,
    facts: &EntryFacts,
) -> bool {
    let effects = snapshot
        .project()
        .project()
        .targets()
        .iter()
        .filter(|target| target.name() == facts.target())
        .flat_map(|target| target.effects())
        .filter_map(|(path, _)| module_of(resolution, path));
    let mut pending = vec![facts.signature().source_id().to_owned()];
    pending.extend(effects);
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        if !seen.insert(current.clone()) {
            continue;
        }
        let rejected = snapshot
            .modules()
            .find(|module| module.source_id() == current)
            .is_some_and(|module| {
                !parse_source(Some(module.source_id()), module.bytes())
                    .diagnostics()
                    .is_empty()
            });
        if rejected {
            return true;
        }
        pending.extend(
            resolution
                .imports()
                .iter()
                .filter(|import| import.source_id() == current)
                .filter_map(|import| module_of(resolution, import.path())),
        );
    }
    false
}

/// The entry declaration of `facts` in `resolution`
/// ([`EntryFacts::declaration`]) and its claim identity under `inputs`, when
/// it has a claim ([`claim_of`]) and its closure in `snapshot` holds no
/// module that does not parse (Q67).
pub(crate) fn entry_claim<'r>(
    snapshot: &SourceSnapshot,
    resolution: &'r Resolution,
    inputs: &ClaimInputs<'_>,
    facts: &EntryFacts,
) -> Option<(&'r ResolvedDeclaration, String)> {
    if closure_unparsed(snapshot, resolution, facts) {
        return None;
    }
    let declaration = facts.declaration(resolution)?;
    let record = claim_of(declaration, inputs).ok()?;
    Some((declaration, record.identity()))
}
