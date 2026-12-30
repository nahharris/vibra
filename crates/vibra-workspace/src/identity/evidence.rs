//! The `evidence` record of a build manifest
//! (`docs/spec/04-programs-and-packages.md`, "Target evidence").
//!
//! It states which checked declarations the entry of a target depends on,
//! under which recipes and policies, and which approval the snapshot holds.
//! The closure is read from the `@witness.v2` records themselves: from the
//! entry, every declaration a `uses` or a `choices` entry of a member names,
//! through the dependencies and the embedded standard library.
//!
//! An identity that should exist and is not decided is an error, never an
//! omitted field: an omission says that the declaration has none.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use vibra_host::policy;
use vibra_host::recipe::BindingPlan;
use vibra_syntax::canonical_string;
use vibra_types::CheckResult;

use super::claim::{ClaimInputs, claim_of};
use super::settled_witnesses;
use crate::approval::{ApprovalState, ApprovalStatus};
use crate::entry::EntryFacts;
use crate::resolve::resolve_input_of;
use crate::snapshot::SourceSnapshot;

/// What the evidence of one checked target is computed from.
pub(crate) struct PreparedEvidence<'a> {
    /// The snapshot the check read, which the caller has compared.
    pub(crate) snapshot: &'a SourceSnapshot,
    /// The source ids of the modules the check covered.
    pub(crate) sources: &'a BTreeSet<String>,
    /// The check of the target, `None` when nothing was checked.
    pub(crate) check: Option<&'a CheckResult>,
    /// The entry facts that check decided.
    pub(crate) entries: &'a [EntryFacts],
    /// The binary targets it covered.
    pub(crate) covered: &'a [String],
    /// The entry facts of the target.
    pub(crate) facts: &'a EntryFacts,
    /// The state of every approval document of the snapshot.
    pub(crate) approvals: &'a [ApprovalState],
}

/// Why a target has no evidence: a fixed reason, and what it was found at.
#[derive(Debug)]
pub(crate) struct EvidenceError {
    reason: &'static str,
    detail: String,
}

impl EvidenceError {
    fn new(reason: &'static str, detail: impl Into<String>) -> Self {
        Self {
            reason,
            detail: detail.into(),
        }
    }

    /// The reason alone.
    pub(crate) const fn reason(&self) -> &'static str {
        self.reason
    }
}

impl fmt::Display for EvidenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} = {}", self.reason, self.detail)
    }
}

/// The canonical text of the `evidence` record of `prepared`: one line,
/// without a trailing newline.
///
/// # Errors
///
/// The library does not load, the entry is not resolved, or an identity the
/// record states is not decided.
pub(crate) fn evidence(
    prepared: &PreparedEvidence<'_>,
) -> Result<String, EvidenceError> {
    let (entry, declarations) = closure(prepared)?;
    let mut fields = vec![
        format!("entry = {}", canonical_string(&entry)),
        format!("declarations = [{}]", declarations.join(" ")),
        format!("bindings = [{}]", bindings(prepared.facts.plan()).join(" ")),
    ];
    fields.extend(approval(prepared.facts.target(), prepared.approvals)?);
    Ok(format!("{{{}}}", fields.join(" ")))
}

/// The entry's identity, and the record of each declaration of its closure,
/// by path and then by identity.
fn closure(
    prepared: &PreparedEvidence<'_>,
) -> Result<(String, Vec<String>), EvidenceError> {
    let checked = prepared
        .check
        .ok_or_else(|| EvidenceError::new("the target was not checked", "no check"))?;
    // Only the modules the check covered are read: a declaration refers to
    // nothing outside them, so its records are those of the whole snapshot.
    let input = resolve_input_of(prepared.snapshot, &|module| {
        prepared.sources.contains(module.source_id())
    })
    .map_err(|error| {
        EvidenceError::new(
            "the standard library does not load",
            error.diagnostic().message(),
        )
    })?;
    let resolution = vibra_resolve::resolve(&input);
    let witnesses =
        settled_witnesses(&input, &resolution, checked).map_err(|error| {
            EvidenceError::new("the witnesses are not decided", error.to_string())
        })?;
    let inputs = ClaimInputs::new(
        prepared.snapshot,
        &resolution,
        Some(checked),
        prepared.entries,
    )
    .covering(prepared.covered)
    .with_library(&input);
    let resolved = resolution
        .declarations()
        .iter()
        .chain(resolution.library_declarations())
        .map(|declaration| (declaration.identity().as_str(), declaration))
        .collect::<BTreeMap<_, _>>();
    let entry = prepared
        .facts
        .declaration(&resolution)
        .ok_or_else(|| {
            EvidenceError::new(
                "the entry has no declaration",
                prepared.facts.signature().function(),
            )
        })?
        .identity()
        .as_str();

    let mut listed = Vec::new();
    let mut seen = BTreeSet::from([entry]);
    let mut pending = vec![entry];
    while let Some(seed) = pending.pop() {
        let member = witnesses
            .record(seed)
            .and_then(|record| {
                record
                    .members()
                    .iter()
                    .find(|member| member.declaration == seed)
            })
            .ok_or_else(|| {
                EvidenceError::new("a declaration has no witness record", seed)
            })?;
        let named = member
            .uses
            .iter()
            .map(|used| used.declaration.as_str())
            .chain(
                member
                    .choices
                    .iter()
                    .map(|choice| choice.declaration.as_str()),
            );
        for to in named {
            if seen.insert(to) {
                pending.push(to);
            }
        }
        let witness = witnesses.witness(seed).ok_or_else(|| {
            let why = witnesses.undecided(seed).unwrap_or("it has no group");
            EvidenceError::new(
                "a declaration's witness is not decided",
                format!("{}: {why}", member.path),
            )
        })?;
        // Every node of the witness graph that is no resolved declaration is
        // an `impl` block, which has no claim.
        let claim = resolved
            .get(seed)
            .map(|declaration| {
                claim_of(declaration, &inputs)
                    .map(|record| record.identity())
                    .map_err(|omission| {
                        EvidenceError::new(
                            "a declaration's claim is not decided",
                            format!("{} = {}", member.path, omission.0),
                        )
                    })
            })
            .transpose()?;
        listed.push((member.path.as_str(), seed, claim, witness));
    }
    listed.sort();
    let declarations = listed
        .into_iter()
        .map(|(path, seed, claim, witness)| {
            let claim = claim
                .map(|claim| format!(" claim = {}", canonical_string(&claim)))
                .unwrap_or_default();
            format!(
                "{{path = {path} seed = {}{claim} witness = {}}}",
                canonical_string(seed),
                canonical_string(witness)
            )
        })
        .collect();
    Ok((entry.to_owned(), declarations))
}

/// The record of each grant leaf of `plan`, by leaf.
fn bindings(plan: &BindingPlan) -> Vec<String> {
    let mut leaves = plan.leaves.iter().collect::<Vec<_>>();
    leaves.sort_by(|left, right| {
        left.name
            .as_str()
            .as_bytes()
            .cmp(right.name.as_str().as_bytes())
    });
    leaves
        .into_iter()
        .map(|leaf| {
            let policy = leaf
                .policy
                .as_ref()
                .map(|policy| {
                    format!(" policy = {}", canonical_string(&policy::hash(policy)))
                })
                .unwrap_or_default();
            format!(
                "{{leaf = {} recipe = {}{policy}}}",
                leaf.name,
                canonical_string(&leaf.recipe_identity)
            )
        })
        .collect()
}

/// The `approval` field: the state the check decided of the approval of
/// `target`, or `None` when the snapshot holds none.
fn approval(
    target: &str,
    approvals: &[ApprovalState],
) -> Result<Option<String>, EvidenceError> {
    let Some(found) = approvals.iter().find(|approval| approval.target == target)
    else {
        return Ok(None);
    };
    if found.state == ApprovalStatus::Unchecked {
        return Err(EvidenceError::new(
            "the approval of the target was not checked",
            target,
        ));
    }
    Ok(Some(format!(
        "approval = {{identity = {} state = {}}}",
        canonical_string(&found.identity),
        found.state.as_atom()
    )))
}

#[cfg(test)]
#[expect(
    clippy::expect_used,
    reason = "tests assert by panicking on the fixtures they build"
)]
mod tests {
    //! The claims of the embedded library's declarations, which only the
    //! evidence states. The records are written by hand from
    //! `docs/spec/05-tooling.md`, "Claim and witness".

    use vibra_resolve::Resolution;

    use super::super::settled_witnesses;
    use crate::approval::Expectations;
    use crate::identity::claim::{ClaimInputs, claim_of};
    use crate::resolve::resolve_input;
    use crate::semantic::check_snapshot;
    use crate::test_tree::Tree;

    const PROJECT: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
        targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}";
    const MAIN: &str = "fn one returns r: U8 do return 1u8 endfn\n";

    /// Runs `test` on the resolution of a small project and its claim
    /// inputs, with the library's.
    fn with_library(test: impl FnOnce(&Resolution, &ClaimInputs<'_>, &[String])) {
        let tree = Tree::new(&[("project.vibon", PROJECT), ("src/app/main.vib", MAIN)])
            .expect("the tree");
        let snapshot = tree.snapshot().expect("the tree captures");
        let input = resolve_input(&snapshot).expect("the library loads");
        let resolution = vibra_resolve::resolve(&input);
        let check = check_snapshot(&snapshot, None, &Expectations::default());
        let checked = check.check().expect("the tree is checked");
        let witnesses =
            settled_witnesses(&input, &resolution, checked).expect("the witnesses");
        let without = resolution
            .library_declarations()
            .iter()
            .filter(|declaration| {
                witnesses.witness(declaration.identity().as_str()).is_none()
            })
            .map(|declaration| format!("{:?}", declaration.anchor()))
            .collect::<Vec<_>>();
        let inputs = ClaimInputs::new(&snapshot, &resolution, Some(checked), &[])
            .with_library(&input);
        test(&resolution, &inputs, &without);
    }

    /// No target's evidence can fail for a declaration of the library: each
    /// has a claim and a witness.
    #[test]
    fn every_library_declaration_has_a_claim_and_a_witness() {
        with_library(|resolution, inputs, without| {
            assert!(without.is_empty(), "no witness: {without:#?}");
            assert!(!resolution.library_declarations().is_empty());
            let faults = resolution
                .library_declarations()
                .iter()
                .filter_map(|declaration| {
                    let omission = claim_of(declaration, inputs).err()?;
                    Some(format!("{:?}: {}", declaration.anchor(), omission.0))
                })
                .collect::<Vec<_>>();
            assert!(faults.is_empty(), "no claim: {faults:#?}");
        });
    }

    /// The whole record of a wrapper, of a compiler-owned function and case,
    /// and the signature of a compiler-owned type and of an abstract member.
    #[test]
    fn library_claims_are_the_records_of_the_tooling_chapter() {
        with_library(|resolution, inputs, _| {
            let record = |module: &str, owner: &str, name: &str| {
                let declaration = resolution
                    .library_declarations()
                    .iter()
                    .find(|declaration| {
                        let anchor = declaration.anchor();
                        declaration.implementation().is_none()
                            && anchor.module() == module
                            && anchor.owner() == owner
                            && anchor.name() == name
                    })
                    .expect("a library declaration");
                let claim = claim_of(declaration, inputs).expect("a claim");
                (declaration.identity().to_string(), claim.canonical_bytes())
            };
            let rest = "defaults = [=] guards = [] implementations = [] targets = []}";
            for ((identity, bytes), fields) in [
                (
                    record("@std.process", "", "ExitCode"),
                    "kind = @type access = @public representationAccess = @public \
                     signature = {binders = [] typeInfo = @u8} order = []",
                ),
                (
                    record("@std.builtin", "I8", "neg"),
                    "kind = @fn access = @public signature = {binders = [] typeInfo = \
                     {kind = @fn parameters = [@i8] labels = [=] result = @i8}}",
                ),
                (
                    record("@std.env", "EnvError", "denied"),
                    "kind = @case access = @public signature = {binders = [] typeInfo = \
                     {kind = @tuple arguments = []}} order = []",
                ),
                (
                    record("@std.builtin", "", "Void"),
                    "kind = @type access = @public representationAccess = @public \
                     signature = {binders = []} order = []",
                ),
            ] {
                assert_eq!(
                    bytes,
                    format!(
                        "{{format = @claim.v2 declaration = \"{identity}\" {fields} {rest}"
                    )
                );
            }
            let (_, list) = record("@std.builtin", "", "List");
            assert!(
                list.contains(" signature = {binders = [{name = \"T\"}]} order = [] "),
                "{list}"
            );
            let (_, equal) = record("@std.core", "Equatable", "equal");
            assert!(
                equal.contains(
                    " signature = {binders = [] receiver = 0u64 typeInfo = {kind = @fn \
                     parameters = [{kind = @self} {kind = @self}] labels = [=] "
                ),
                "{equal}"
            );
        });
    }

    /// Without the library's inputs a declaration of the library has no
    /// claim, as before.
    #[test]
    fn the_library_is_claimed_on_request_only() {
        let tree = Tree::new(&[("project.vibon", PROJECT), ("src/app/main.vib", MAIN)])
            .expect("the tree");
        let snapshot = tree.snapshot().expect("the tree captures");
        let input = resolve_input(&snapshot).expect("the library loads");
        let resolution = vibra_resolve::resolve(&input);
        let check = check_snapshot(&snapshot, None, &Expectations::default());
        let inputs = ClaimInputs::new(&snapshot, &resolution, check.check(), &[]);
        assert!(
            resolution
                .library_declarations()
                .iter()
                .filter(|declaration| {
                    declaration.anchor().kind().as_atom() == "@type"
                })
                .all(|declaration| claim_of(declaration, &inputs).is_err())
        );
    }
}
