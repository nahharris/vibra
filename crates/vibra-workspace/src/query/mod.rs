//! Workspace queries: the dispatcher of every include and expansion.
//!
//! `docs/spec/05-tooling.md`, "Workspace queries", and
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33. [`query`] resolves the
//! subject ([`subject::resolve`]) and walks [`INCLUDES`] and [`EXPANSIONS`]:
//! one entry per name, each a [`MemberFn`] in the member's own module, so the
//! step that produces a member fills its module and no other file. Every
//! member is unavailable until its step.

pub mod effects;
pub mod expansions;
pub mod index;
pub mod semantic;
pub mod structural;
pub mod subject;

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

/// A subject resolved against the capture. Step 09 gives it its kind and
/// identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resolved {
    subject: String,
}

impl Resolved {
    /// The subject `subject`, resolved to nothing yet.
    #[must_use]
    pub fn new(subject: &str) -> Self {
        Self {
            subject: subject.to_owned(),
        }
    }

    /// The subject as written.
    #[must_use]
    pub fn subject(&self) -> &str {
        &self.subject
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
pub enum MemberValue {}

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
    /// The subject is ill-formed or selects nothing.
    InvalidInput(String),
}

/// The result of one query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueryResult {
    /// The subject as written.
    pub subject: String,
    /// Each member of `metadata` asked for, in the order of the option table.
    pub metadata: Vec<(Include, Member)>,
    /// Each member of `expansions` asked for, in the order of the option
    /// table.
    pub expansions: Vec<(Expand, Member)>,
}

/// Answers the query of `subject` with `options` against `capture`.
///
/// # Errors
///
/// The refusal of [`subject::resolve`].
pub fn query(
    capture: &WorkspaceCapture,
    subject: &str,
    options: &QueryOptions,
) -> Result<QueryResult, QueryRefusal> {
    let resolved = subject::resolve(capture, subject)?;
    let metadata = INCLUDES
        .iter()
        .filter(|(include, _)| options.include.contains(include))
        .map(|(include, member)| (*include, member(capture, &resolved, options)))
        .collect();
    let expansions = EXPANSIONS
        .iter()
        .filter(|(expand, _)| options.expand.contains(expand))
        .map(|(expand, member)| (*expand, member(capture, &resolved, options)))
        .collect();
    Ok(QueryResult {
        subject: resolved.subject().to_owned(),
        metadata,
        expansions,
    })
}

#[cfg(test)]
mod tests {
    use super::{EXPANSIONS, Expand, INCLUDES, Include, Member, QueryOptions, query};
    use crate::discovery::Discovery;
    use crate::format_plan::WorkspaceCapture;
    use crate::test_tree::Tree;

    /// The seams of step 02: every include and expansion has its entry, and
    /// each answers `{status: "unavailable", value: null}`.
    #[test]
    fn every_member_is_unavailable_through_the_table() -> Result<(), String> {
        let tree = Tree::new(&[(
            "project.vibon",
            "{format: @project.v2 package: {name: \"a\" version: \"0.1.0\"} targets: [] dependencies: [:]}",
        )])?;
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
        assert_eq!(
            result.metadata,
            Include::ALL.map(|include| (include, Member::unavailable()))
        );
        assert_eq!(
            result.expansions,
            Expand::ALL.map(|expand| (expand, Member::unavailable()))
        );
        Ok(())
    }
}
