//! The presentation of a binary target's authority for `approve`, and the
//! approval document a write would publish.
//!
//! `docs/spec/03-effects.md`, "Target admission" and "Filesystem policies"
//! ("Two limits of this design"), and `docs/spec/05-tooling.md`, "Command
//! payloads" (`approve`, `PresentedBinding`) and "Snapshot, claim and
//! witness identity" (the `@approval.v2` document), are the authority.
//!
//! Everything shown is read from a checked snapshot: the recipes of the
//! project file, as the binding plan admission reads holds them; the entry's
//! identity and claim; and the approval states the check stated. Nothing is
//! acquired: no context is made, no driver is asked, no admission is
//! decided, and no path or environment variable is read.

use std::collections::BTreeMap;

use vibra_diagnostics::Diagnostic;
use vibra_host::policy::{
    self, DirDepth, DirectoryRule, Expr, FileDepth, FileRule, NameTest, Policy,
};
use vibra_host::recipe::{Leaf, Limits};
use vibra_ir::EntityRef;
use vibra_syntax::canonical_string;

use crate::approval::{
    APPROVAL_FORMAT, APPROVALS, Approval, ApprovalState, ApprovalStatus,
    declared_tests, digest, pinned,
};
use crate::identity::claim::ClaimInputs;
use crate::project::TargetKind;
use crate::resolve::resolve_input;
use crate::revision::embedded_toolchain_record;
use crate::semantic::{WorkspaceCheck, entry_claim};
use crate::snapshot::{SourceSnapshot, UnitKind};

/// One limit of the design that a user approving a target is shown: its
/// atom and its sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DesignLimit {
    /// The limit's atom, `@` included.
    pub atom: &'static str,
    /// The sentence of chapter 03 that states it.
    pub sentence: &'static str,
}

/// The two limits of the design that chapter 03 requires in what a user is
/// shown when approving a target, in the chapter's order, each sentence the
/// text of the chapter's bullet without its emphasis.
pub const DESIGN_LIMITS: [DesignLimit; 2] = [
    DesignLimit {
        atom: "@authorityFollowsOpenedDirectory",
        sentence: "Authority follows the opened directory, not its path. If the directory \
                   is renamed, the grant still refers to it; if another directory takes its \
                   old path, the grant does not refer to that one.",
    },
    DesignLimit {
        atom: "@hardLinkReplaceDenied",
        sentence: "Hard links. A permitted file name can be a hard link to a file that also \
                   has a name elsewhere. Reading such a file is allowed: its content is an \
                   entry of the scoped directory, and a policy does not establish where data \
                   came from. Replacing it MUST be refused with `denied` when the platform \
                   reports a link count above one, because the change would be visible \
                   outside the scope. A read-only grant still cannot write.",
    },
];

/// The identity of a declaration: its kind atom and its canonical identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryIdentity {
    /// The declaration's kind atom, `@` included.
    pub kind: String,
    /// The declaration identity.
    pub canonical: String,
}

/// One leaf of a target, as `approve` presents it: the authority its recipe
/// would grant, read from the project file alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentedBinding {
    /// The leaf's atom, `@` included.
    pub leaf: String,
    /// The operation interface the leaf's grant permits.
    pub operation_interface: EntityRef,
    /// The provider atom, `@` included.
    pub provider: &'static str,
    /// The resource record as the recipe writes it, its canonical text.
    pub resource: String,
    /// The leaf whose grant performs the startup read that chooses the
    /// resource, when the resource is read from the process.
    pub source: Option<String>,
    /// The hash of the normalized policy, or the empty string for none.
    pub policy: String,
    /// The plain terms of the policy: the canonical text of the normalized
    /// `@scopePolicy.v1` document, `None` for none.
    pub terms: Option<String>,
    /// The policy's rules as lines of English, nested lines indented by two
    /// spaces, for the human format; their wording is not a contract.
    pub rules: Vec<String>,
    /// The recipe's limits.
    pub limits: Limits,
    /// The leaves this one is acquired after, as written.
    pub after: Vec<String>,
}

/// A binary target's authority as `approve` shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presentation {
    /// The target, an atom.
    pub target: String,
    /// The entry's declaration identity.
    pub entry: EntryIdentity,
    /// The entry's claim identity.
    pub claim: String,
    /// One binding per leaf, in startup order.
    pub bindings: Vec<PresentedBinding>,
    /// The two limits of the design.
    pub design_limits: [DesignLimit; 2],
    /// The units whose modules an approval does not pin, the project's own
    /// targets, sorted by the UTF-8 bytes of their names.
    pub code_under_repair: Vec<String>,
    /// The state of the target's approval document, `None` when the
    /// snapshot holds none; never `@unchecked`, since the claim was decided.
    pub approval: Option<ApprovalState>,
}

/// Why a target has no presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The name is no binary target of the project.
    NotABinaryTarget,
    /// The check holds no entry facts of the target, or reported an error and
    /// left the entry's claim or binding plan undecided.
    NotChecked,
    /// The check passed but did not decide the entry's claim, or a leaf of
    /// the plan is no leaf of the entry: a defect of the toolchain.
    Undecided,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::NotABinaryTarget => "the name is no binary target of the project",
            Self::NotChecked => "the target does not check",
            Self::Undecided => "the check decided no claim of the target's entry",
        })
    }
}

impl std::error::Error for Refusal {}

/// Why no candidate approval document could be built.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CandidateError {
    /// The toolchain's embedded record does not decode.
    NoToolchain,
    /// The document built does not decode under its own schema.
    Invalid(Vec<Diagnostic>),
}

impl std::fmt::Display for CandidateError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoToolchain => {
                formatter.write_str("the toolchain record does not decode")
            }
            Self::Invalid(faults) => write!(
                formatter,
                "the candidate approval does not decode: {}",
                faults
                    .iter()
                    .map(Diagnostic::message)
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        }
    }
}

impl std::error::Error for CandidateError {}

/// The presentation of the binary target `target` of `snapshot`, which
/// `check` checked.
///
/// The bindings follow the startup order of the plan the check validated
/// from the project file; nothing else is read, and nothing is acquired.
///
/// # Errors
///
/// [`Refusal::NotABinaryTarget`] for a name that is no binary target of the
/// project; [`Refusal::NotChecked`] when the check holds no entry facts of
/// the target, or reported an error and left the entry's claim or binding
/// plan undecided; [`Refusal::Undecided`] when it reported no error and
/// decided no claim of the entry. An error that leaves both decided does not
/// refuse: the presentation is computed beside it.
pub fn present(
    snapshot: &SourceSnapshot,
    check: &WorkspaceCheck,
    target: &str,
) -> Result<Presentation, Refusal> {
    let project = snapshot.project().project();
    if !project
        .targets()
        .iter()
        .any(|declared| declared.name() == target && declared.kind() == TargetKind::Bin)
    {
        return Err(Refusal::NotABinaryTarget);
    }
    // An error elsewhere does not stop the presentation: it is refused only
    // where its inputs, the entry's claim and the binding plan, are not
    // decided. Undecided inputs beside no error are a defect.
    let undecided = || {
        if check.has_errors() {
            Refusal::NotChecked
        } else {
            Refusal::Undecided
        }
    };
    let facts = check
        .entries()
        .iter()
        .find(|facts| facts.target() == target)
        .ok_or(Refusal::NotChecked)?;
    let input = resolve_input(snapshot).map_err(|_| Refusal::NotChecked)?;
    let resolution = vibra_resolve::resolve(&input);
    let inputs =
        ClaimInputs::new(snapshot, &resolution, check.check(), check.entries())
            .covering(check.covered());
    let (declaration, claim) =
        entry_claim(snapshot, &resolution, &inputs, facts).ok_or_else(undecided)?;
    let interfaces = facts
        .leaves()
        .into_iter()
        .map(|leaf| (leaf.name().to_owned(), leaf.leaf().interface().clone()))
        .collect::<BTreeMap<_, _>>();
    let bindings = facts
        .plan()
        .order()
        .into_iter()
        .map(|leaf| presented(leaf, &interfaces))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(undecided)?;
    let approval = match check
        .approvals()
        .iter()
        .find(|approval| approval.target == target)
    {
        None => None,
        Some(state) if state.state == ApprovalStatus::Unchecked => {
            return Err(undecided());
        }
        Some(state) => Some(state.clone()),
    };
    let mut code_under_repair = snapshot
        .units()
        .iter()
        .filter(|unit| matches!(unit.kind(), UnitKind::Bin | UnitKind::Lib))
        .map(|unit| unit.name().to_owned())
        .collect::<Vec<_>>();
    code_under_repair.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    code_under_repair.dedup();
    Ok(Presentation {
        target: target.to_owned(),
        entry: EntryIdentity {
            kind: declaration.anchor().kind().as_atom().to_owned(),
            canonical: declaration.identity().as_str().to_owned(),
        },
        claim,
        bindings,
        design_limits: DESIGN_LIMITS,
        code_under_repair,
        approval,
    })
}

/// The presented binding of `leaf`, whose interface is the one the entry
/// gives it in `interfaces`; `None` for a leaf the entry does not have.
fn presented(
    leaf: &Leaf,
    interfaces: &BTreeMap<String, EntityRef>,
) -> Option<PresentedBinding> {
    let operation_interface = interfaces.get(leaf.name.as_str())?.clone();
    Some(PresentedBinding {
        leaf: leaf.name.as_str().to_owned(),
        operation_interface,
        provider: leaf.provider.atom(),
        resource: leaf.resource.canonical_bytes(),
        source: leaf
            .resource
            .source()
            .map(|source| source.as_str().to_owned()),
        policy: leaf.policy.as_ref().map(policy::hash).unwrap_or_default(),
        terms: leaf.policy.as_ref().map(Policy::canonical_bytes),
        rules: leaf.policy.as_ref().map(rules_of).unwrap_or_default(),
        limits: leaf.limits,
        after: leaf
            .after
            .iter()
            .map(|before| before.as_str().to_owned())
            .collect(),
    })
}

/// The rules of the policy whose plain terms are `terms`, the canonical
/// text of a normalized `@scopePolicy.v1` document, as lines of English, as
/// [`PresentedBinding::rules`] holds them; a text that is no policy is its
/// one line. Their wording is not a contract.
#[must_use]
pub fn plain_terms(terms: &str) -> Vec<String> {
    policy::decode(terms.as_bytes())
        .map_or_else(|_| vec![terms.to_owned()], |policy| rules_of(&policy))
}

/// The rules of `policy` as lines of English, each wrapper a line that
/// introduces its items, indented two spaces further, found with an
/// explicit stack.
fn rules_of(policy: &Policy) -> Vec<String> {
    let mut lines = Vec::new();
    let mut stack = vec![(policy.expression(), 0_usize)];
    while let Some((node, depth)) = stack.pop() {
        let indent = "  ".repeat(depth);
        let line = match node {
            Expr::None => "nothing".to_owned(),
            Expr::AllOf(items) if items.is_empty() => "everything".to_owned(),
            Expr::AnyOf(items) if items.is_empty() => "nothing".to_owned(),
            Expr::AllOf(items) | Expr::AnyOf(items) => {
                let deeper = depth.saturating_add(1);
                stack.extend(items.iter().rev().map(|item| (item, deeper)));
                if matches!(node, Expr::AllOf(_)) {
                    "all of:".to_owned()
                } else {
                    "any of:".to_owned()
                }
            }
            Expr::FileRule(rule) => file_rule(rule),
            Expr::DirectoryRule(rule) => directory_rule(rule),
        };
        lines.push(format!("{indent}{line}"));
    }
    lines
}

/// The directory a rule's `root` and `prefix` name.
fn place(root: &str, prefix: &vibra_host::path::RelativeNames) -> String {
    if prefix.is_empty() {
        format!("the directory of {root}")
    } else {
        let names = prefix
            .names()
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>()
            .join("/");
        format!("{names}/ in the directory of {root}")
    }
}

/// The actions of a rule, without their `@`, or `no action` for none.
fn actions<'a>(atoms: impl Iterator<Item = &'a str>) -> String {
    let words = atoms
        .map(|atom| atom.trim_start_matches('@'))
        .collect::<Vec<_>>();
    if words.is_empty() {
        "no action on".to_owned()
    } else {
        words.join(", ")
    }
}

/// A file rule in English: `read files directly in the directory of
/// @notes.reader, names ending in ".txt"`.
fn file_rule(rule: &FileRule) -> String {
    let depth = match rule.depth {
        FileDepth::Children => "directly in",
        FileDepth::Tree => "at any depth below",
    };
    format!(
        "{} files {depth} {}, names {}",
        actions(rule.actions.iter().map(|action| action.atom())),
        place(&rule.root, &rule.prefix),
        names(&rule.names)
    )
}

/// A directory rule in English.
fn directory_rule(rule: &DirectoryRule) -> String {
    let at = place(&rule.root, &rule.prefix);
    let verb = actions(rule.actions.iter().map(|action| action.atom()));
    match rule.depth {
        DirDepth::Itself => format!("{verb} {at}"),
        DirDepth::Children => format!("{verb} the directories directly in {at}"),
        DirDepth::Tree => format!("{verb} {at} and every directory below it"),
    }
}

/// One step of [`names`]: a test to describe, or the last `count` phrases
/// to join with `word`.
enum Step<'a> {
    Visit(&'a NameTest),
    Join(&'static str, usize),
}

/// A name test in English, found with an explicit stack.
fn names(test: &NameTest) -> String {
    let mut steps = vec![Step::Visit(test)];
    let mut done: Vec<String> = Vec::new();
    while let Some(step) = steps.pop() {
        match step {
            Step::Visit(NameTest::AnyName) => done.push("any".to_owned()),
            Step::Visit(NameTest::Suffix(value)) => {
                done.push(format!("ending in {}", canonical_string(value)));
            }
            Step::Visit(NameTest::Exact(names)) if names.is_empty() => {
                done.push("none".to_owned());
            }
            Step::Visit(NameTest::Exact(names)) => done.push(format!(
                "exactly {}",
                names
                    .iter()
                    .map(|name| canonical_string(name))
                    .collect::<Vec<_>>()
                    .join(" or ")
            )),
            Step::Visit(NameTest::AllOf(items)) if items.is_empty() => {
                done.push("any".to_owned());
            }
            Step::Visit(NameTest::AnyOf(items)) if items.is_empty() => {
                done.push("none".to_owned());
            }
            Step::Visit(node @ (NameTest::AllOf(items) | NameTest::AnyOf(items))) => {
                let word = if matches!(node, NameTest::AllOf(_)) {
                    " and "
                } else {
                    " or "
                };
                steps.push(Step::Join(word, items.len()));
                steps.extend(items.iter().rev().map(Step::Visit));
            }
            Step::Join(word, count) => {
                let parts = done.split_off(done.len().saturating_sub(count));
                done.push(format!("({})", parts.join(word)));
            }
        }
    }
    done.pop().unwrap_or_default()
}

/// The `@approval.v2` document a write of `presentation` over `snapshot`
/// would publish (05 "Snapshot, claim and witness identity"; Q7): the
/// target, the entry and claim identities, the recipe identity of every
/// leaf sorted by leaf, the pinned set of `snapshot` with the digest of each
/// file's bytes ([`pinned`]), every test the modules of `@tests` declare as
/// the selection, and the digest of the toolchain record. It is built as
/// its canonical bytes, one line, and decoded under its schema, so its
/// identity is the SHA-256 of those bytes. Nothing is written.
///
/// # Errors
///
/// [`CandidateError::NoToolchain`] when the embedded toolchain record does
/// not decode, and [`CandidateError::Invalid`] when the bytes built do not
/// decode: both defects of the toolchain.
pub fn approval_document(
    presentation: &Presentation,
    snapshot: &SourceSnapshot,
) -> Result<Approval, CandidateError> {
    let toolchain = embedded_toolchain_record()
        .map(|record| digest(record.bytes()))
        .ok_or(CandidateError::NoToolchain)?;
    let leaves = snapshot
        .project()
        .project()
        .targets()
        .iter()
        .find(|declared| declared.name() == presentation.target)
        .map(crate::binding::recipe_identities)
        .unwrap_or_default();
    let mut bindings = leaves
        .into_iter()
        .filter_map(|(leaf, recipe)| recipe.map(|recipe| (leaf, recipe)))
        .collect::<Vec<_>>();
    bindings.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let record = |fields: &[(&str, String)]| {
        let inner = fields
            .iter()
            .map(|(name, value)| format!("{name} = {value}"))
            .collect::<Vec<_>>()
            .join(" ");
        format!("{{{inner}}}")
    };
    let list = |items: Vec<String>| format!("[{}]", items.join(" "));
    let text = record(&[
        ("format", APPROVAL_FORMAT.to_owned()),
        ("target", presentation.target.clone()),
        ("entry", canonical_string(&presentation.entry.canonical)),
        ("claim", canonical_string(&presentation.claim)),
        (
            "bindings",
            list(
                bindings
                    .iter()
                    .map(|(leaf, recipe)| {
                        record(&[
                            ("leaf", leaf.clone()),
                            ("recipe", canonical_string(recipe)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "files",
            list(
                pinned(snapshot)
                    .iter()
                    .map(|file| {
                        record(&[
                            ("sourceId", canonical_string(&file.source_id)),
                            ("digest", canonical_string(&file.digest)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "selection",
            list(declared_tests(snapshot).into_iter().collect()),
        ),
        ("toolchain", canonical_string(&toolchain)),
    ]);
    let source_id = format!(
        "{APPROVALS}/{}.vibon",
        presentation.target.trim_start_matches('@')
    );
    Approval::decode(&source_id, text.as_bytes()).map_err(CandidateError::Invalid)
}
