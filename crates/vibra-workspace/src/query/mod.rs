//! Workspace queries: the dispatcher of every include and expansion.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33. [`query`] resolves the
//! subject ([`subject::resolve_subject`]) and walks [`INCLUDES`] and [`EXPANSIONS`]:
//! one entry per name, each a [`MemberFn`] in the member's own module, so the
//! step that produces a member fills its module and no other file. Every
//! member is unavailable until its step.

pub mod effects;
pub mod expansions;
pub mod index;
pub mod semantic;
pub mod structural;
pub mod subject;

use std::sync::Arc;

use crate::format_plan::WorkspaceCapture;

/// One value of `--include`, in the order of the option table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Include {
    /// The structural record of a position.
    Syntax,
    /// The node, its role and context, and what is visible there.
    Context,
    /// The span and text.
    Source,
    /// The signature of the resolved declaration.
    Signature,
    /// The expected and observed types.
    Type,
    /// The effects value.
    Effects,
    /// The access and the representation.
    Visibility,
    /// The diagnostics at the position or in the entity.
    Diagnostics,
    /// The registry entry of a code subject.
    Diagnostic,
    /// The workspace index.
    Index,
}

impl Include {
    /// Every value, in the order of the option table.
    pub const ALL: [Self; 10] = [
        Self::Syntax,
        Self::Context,
        Self::Source,
        Self::Signature,
        Self::Type,
        Self::Effects,
        Self::Visibility,
        Self::Diagnostics,
        Self::Diagnostic,
        Self::Index,
    ];

    /// The value's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Context => "context",
            Self::Source => "source",
            Self::Signature => "signature",
            Self::Type => "type",
            Self::Effects => "effects",
            Self::Visibility => "visibility",
            Self::Diagnostics => "diagnostics",
            Self::Diagnostic => "diagnostic",
            Self::Index => "index",
        }
    }
}

/// One value of `--expand`, in the order of the option table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Expand {
    /// Every resolved reference.
    References,
    /// The members of a declaration.
    Members,
    /// The calls.
    Calls,
    /// The applications.
    Applications,
    /// The witnesses of the effects.
    EffectWitnesses,
    /// The declarations.
    Declarations,
}

impl Expand {
    /// Every value, in the order of the option table.
    pub const ALL: [Self; 6] = [
        Self::References,
        Self::Members,
        Self::Calls,
        Self::Applications,
        Self::EffectWitnesses,
        Self::Declarations,
    ];

    /// The value's name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::References => "references",
            Self::Members => "members",
            Self::Calls => "calls",
            Self::Applications => "applications",
            Self::EffectWitnesses => "effectWitnesses",
            Self::Declarations => "declarations",
        }
    }
}

/// The includes and expansions a query asks for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryOptions {
    /// The members of `metadata`.
    pub include: Vec<Include>,
    /// The members of `expansions`.
    pub expand: Vec<Expand>,
}

/// The kind of thing a subject resolved to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResolvedKind {
    /// The smallest node at a position.
    Position,
    /// A declaration named by its entity path.
    Entity,
    /// A section, a data value, a module, an import, a test, an `impl`
    /// block, or another slot of Q48.
    Slot,
    /// A registered diagnostic code.
    DiagnosticCode,
    /// `@workspace`.
    Workspace,
}

impl ResolvedKind {
    /// The kind's name in a payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Position => "position",
            Self::Entity => "entity",
            Self::Slot => "slot",
            Self::DiagnosticCode => "diagnosticCode",
            Self::Workspace => "workspace",
        }
    }
}

/// An identity `{kind, canonical}`: a declaration's kind atom and identity,
/// or `@diagnosticCode` and the code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Identity {
    /// The kind atom, `@` included.
    pub kind: String,
    /// The canonical identity.
    pub canonical: String,
}

/// A subject resolved against the capture ([`subject::resolve_subject`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub(crate) subject: String,
    pub(crate) kind: ResolvedKind,
    pub(crate) identity: Option<Identity>,
    pub(crate) node_id: Option<String>,
    pub(crate) code: Option<vibra_diagnostics::DiagnosticCode>,
    pub(crate) slot: Option<crate::slot::Slot>,
    pub(crate) revision: Option<String>,
    pub(crate) checked: Option<Checked>,
}

impl Resolved {
    /// The subject as written.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// What the subject resolved to.
    #[must_use]
    pub const fn kind(&self) -> ResolvedKind {
        self.kind
    }

    /// The identity of the entity, or of the declaration a position or a
    /// slot lies in; the code's for a code subject.
    #[must_use]
    pub const fn identity(&self) -> Option<&Identity> {
        self.identity.as_ref()
    }

    /// `<sourceId>#<start>-<end>` of the node, when the subject names one.
    #[must_use]
    pub fn node_id(&self) -> Option<&str> {
        self.node_id.as_deref()
    }

    /// The code of a code subject.
    #[must_use]
    pub const fn code(&self) -> Option<vibra_diagnostics::DiagnosticCode> {
        self.code
    }

    /// The slot of a position, entity, or slot subject.
    #[must_use]
    pub const fn slot(&self) -> Option<&crate::slot::Slot> {
        self.slot.as_ref()
    }
}

/// The status of one member: the status of the facts it projects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemberStatus {
    /// Every fact it holds is exact.
    Exact,
    /// A fact it holds was recovered.
    Recovered,
    /// It holds no fact.
    Unavailable,
}

impl MemberStatus {
    /// The status's name in a payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Recovered => "recovered",
            Self::Unavailable => "unavailable",
        }
    }
}

/// The value of a member: one variant per member, which its step adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemberValue {
    /// The registry entry of a code subject.
    Diagnostic(subject::RegistryEntry),
    /// The structural record of a position.
    Syntax(structural::Record),
    /// A semantic member (`context`, `source`, `signature`, `type`,
    /// `visibility`, `diagnostics`), as the JSON value it renders.
    Semantic(subject::Json),
}

/// One member of `metadata` or `expansions`: `{status, value}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    /// Its status.
    pub status: MemberStatus,
    /// Its value; `None` when it is unavailable.
    pub value: Option<MemberValue>,
}

impl Member {
    /// The member that holds no fact: `{status: "unavailable", value: null}`.
    #[must_use]
    pub const fn unavailable() -> Self {
        Self {
            status: MemberStatus::Unavailable,
            value: None,
        }
    }
}

/// The producer of one member.
pub type MemberFn = fn(&WorkspaceCapture, &Resolved, &QueryOptions) -> Member;

/// The producer of each include, in the order of the option table.
pub static INCLUDES: [(Include, MemberFn); 10] = [
    (Include::Syntax, structural::syntax),
    (Include::Context, semantic::context),
    (Include::Source, semantic::source),
    (Include::Signature, semantic::signature),
    (Include::Type, semantic::type_member),
    (Include::Effects, effects::effects),
    (Include::Visibility, semantic::visibility),
    (Include::Diagnostics, semantic::diagnostics),
    (Include::Diagnostic, subject::diagnostic),
    (Include::Index, index::index),
];

/// The producer of each expansion, in the order of the option table.
pub static EXPANSIONS: [(Expand, MemberFn); 6] = [
    (Expand::References, expansions::references),
    (Expand::Members, expansions::members),
    (Expand::Calls, expansions::calls),
    (Expand::Applications, expansions::applications),
    (Expand::EffectWitnesses, effects::witnesses),
    (Expand::Declarations, expansions::declarations),
];

/// Why a query has no result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QueryRefusal {
    /// The subject is ill-formed or selects nothing: invalid input, with no
    /// diagnostic.
    InvalidInput(String),
    /// A part of the subject selects several candidates and no ordinal
    /// settles which: one `@tool.invalidPlan` with no primary location and
    /// one related span per candidate, in source order (Q42).
    Ambiguous(Box<vibra_diagnostics::Diagnostic>),
    /// The workspace could not be captured: the capture's diagnostics, and
    /// no revision.
    CaptureFault(Vec<vibra_diagnostics::Diagnostic>),
    /// The snapshot holds a document past the source nesting limit: the
    /// limit alone, with the captured snapshot's revision (Q36).
    LimitExceeded(Vec<vibra_diagnostics::Diagnostic>),
}

/// The result of one query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryResult {
    /// The subject as written.
    pub subject: String,
    /// What the subject resolved to.
    pub resolved_kind: ResolvedKind,
    /// The identity of the entity, or of the declaration a position or a
    /// slot lies in.
    pub identity: Option<Identity>,
    /// `<sourceId>#<start>-<end>` of the node the subject names.
    pub node_id: Option<String>,
    /// The revision of the snapshot the answer is from; `None` for a code
    /// subject, which takes none.
    pub workspace_revision: Option<String>,
    /// Each member of `metadata` asked for, in the order of the option
    /// table; for a code subject, `diagnostic` whether asked or not (Q37).
    pub metadata: Vec<(Include, Member)>,
    /// Each member of `expansions` asked for, in the order of the option
    /// table.
    pub expansions: Vec<(Expand, Member)>,
    /// The state of every approval of the snapshot as the check this query
    /// ran for its members decided; `None` when it ran no check.
    pub approvals: Option<Vec<crate::approval::ApprovalState>>,
}

/// What the semantic members read: one check of the snapshot and its
/// resolution, made once per query that includes a member that reads them
/// (`context`, `signature`, `type`, `visibility`, or `diagnostics`). The
/// members project these results; none of them checks or resolves.
#[derive(Clone, Debug)]
pub struct Checked(Arc<CheckedInputs>);

/// The results [`Checked`] shares.
#[derive(Debug)]
pub(crate) struct CheckedInputs {
    /// The check of every local target and the `@tests` unit; its facts are
    /// recorded only when a member projects them.
    pub(crate) check: crate::WorkspaceCheck,
    /// The resolution of the snapshot, when the embedded library loaded.
    pub(crate) resolution: Option<vibra_resolve::Resolution>,
}

impl Checked {
    /// The shared results.
    pub(crate) fn inputs(&self) -> &CheckedInputs {
        &self.0
    }
}

impl PartialEq for Checked {
    /// Two handles are equal when they share one check.
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Checked {}

/// The check and the resolution the members of `options` read, for a
/// subject that names a node; `None` when no member reads them. The check
/// records the semantic facts for a position, whose `nodeId` names the node
/// whose facts its answer holds (RQ-09 of the step 27 review), or when
/// `context`, `signature`, `type`, `effects`, or `index` is asked for, or the
/// `effectWitnesses` expansion, or an expansion of [`expansions`] that reads
/// them: every other command and member checks without them.
fn checked(
    capture: &WorkspaceCapture,
    resolved: &Resolved,
    options: &QueryOptions,
) -> Option<Checked> {
    let reads = |includes: &[Include]| {
        options
            .include
            .iter()
            .any(|include| includes.contains(include))
    };
    let facts = resolved.kind() == ResolvedKind::Position
        || reads(&[
            Include::Context,
            Include::Signature,
            Include::Type,
            Include::Effects,
            Include::Index,
        ])
        || options.expand.contains(&Expand::EffectWitnesses)
        || expansions::reads_facts(&options.expand);
    let resolves = options.expand.contains(&Expand::References);
    if !(facts || resolves || reads(&[Include::Visibility, Include::Diagnostics]))
        || (resolved.slot().is_none()
            && !expansions::reads_the_package(&options.expand)
            && !reads(&[Include::Index]))
    {
        return None;
    }
    let snapshot = capture.snapshot()?;
    let expectations = crate::Expectations::default();
    let check = if facts {
        crate::semantic::check_snapshot_with_facts(snapshot, None, &expectations)
    } else {
        crate::check_snapshot(snapshot, None, &expectations)
    };
    let resolution = crate::resolve_input(snapshot)
        .ok()
        .map(|input| vibra_resolve::resolve(&input));
    Some(Checked(Arc::new(CheckedInputs { check, resolution })))
}

/// Answers the query of `subject` with `options` against `capture`.
///
/// # Errors
///
/// The refusal of [`subject::resolve_subject`].
pub fn query(
    capture: &WorkspaceCapture,
    subject: &str,
    options: &QueryOptions,
) -> Result<QueryResult, QueryRefusal> {
    let mut resolved = subject::resolve_subject(capture, subject)?;
    resolved.checked = checked(capture, &resolved, options);
    let code = resolved.code().is_some();
    let metadata = INCLUDES
        .iter()
        .filter(|(include, _)| {
            options.include.contains(include)
                || (code && *include == Include::Diagnostic)
        })
        .map(|(include, member)| (*include, member(capture, &resolved, options)))
        .collect();
    let expansions = EXPANSIONS
        .iter()
        .filter(|(expand, _)| options.expand.contains(expand))
        .map(|(expand, member)| (*expand, member(capture, &resolved, options)))
        .collect();
    Ok(QueryResult {
        subject: resolved.subject().to_owned(),
        resolved_kind: resolved.kind(),
        identity: resolved.identity().cloned(),
        node_id: semantic::envelope(capture, &resolved)
            .map(|envelope| envelope.node_id)
            .or_else(|| resolved.node_id().map(str::to_owned)),
        workspace_revision: resolved.revision.clone(),
        metadata,
        expansions,
        approvals: resolved
            .checked
            .as_ref()
            .map(|checked| checked.inputs().check.approvals().to_vec()),
    })
}

#[cfg(test)]
mod tests {
    use super::{EXPANSIONS, Expand, INCLUDES, Include, Member, QueryOptions, query};
    use crate::discovery::Discovery;
    use crate::format_plan::WorkspaceCapture;
    use crate::test_tree::Tree;

    /// The seams of step 02: every include and expansion has its entry, and
    /// at `@workspace` each answers `{status: "unavailable", value: null}`
    /// but `declarations` and `index`, which read the whole package.
    #[test]
    fn every_member_is_unavailable_through_the_table() -> Result<(), String> {
        let tree = Tree::new(&[
            (
                "project.vibon",
                "{format = @project.v2 package = {name = \"a\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}",
            ),
            (
                "src/app/main.vib",
                "fn one returns r: I32 do return 1i32 endfn\n",
            ),
        ])?;
        let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
        assert_eq!(INCLUDES.map(|(include, _)| include), Include::ALL);
        assert_eq!(EXPANSIONS.map(|(expand, _)| expand), Expand::ALL);
        let options = QueryOptions {
            include: Include::ALL.to_vec(),
            expand: Expand::ALL.to_vec(),
        };
        let result = query(&capture, "@workspace", &options)
            .map_err(|refusal| format!("{refusal:?}"))?;
        assert_eq!(result.subject, "@workspace");
        // `index` reads the whole package, so `@workspace` answers it.
        for (include, member) in &result.metadata {
            if *include == Include::Index {
                assert!(member.value.is_some(), "{member:?}");
            } else {
                assert_eq!(member, &Member::unavailable(), "{include:?}");
            }
        }
        assert_eq!(
            result
                .metadata
                .iter()
                .map(|(include, _)| *include)
                .collect::<Vec<_>>(),
            Include::ALL
        );
        // `declarations` reads the whole package, so `@workspace` answers it.
        for (expand, member) in &result.expansions {
            if *expand == Expand::Declarations {
                assert!(member.value.is_some(), "{member:?}");
            } else {
                assert_eq!(member, &Member::unavailable(), "{expand:?}");
            }
        }
        assert_eq!(
            result
                .expansions
                .iter()
                .map(|(expand, _)| *expand)
                .collect::<Vec<_>>(),
            Expand::ALL
        );
        Ok(())
    }
}
