//! The checker's facts: one per checked node, each semantic field with its
//! own status; the checked edges of every choice the checker makes, each with
//! its site and instantiation; and the final verdict of each body.
//!
//! `docs/roadmap/v0.0.2/m3/architecture.md`, "Boundary types" (Facts) and
//! invariant I18. The checker calls one hook where it decides each fact: an
//! expression's type ([`record_expr`]), a match's coverage
//! ([`record_pattern`]), a function's header ([`record_header`]), a body's end
//! ([`finish_body`]), and every choice the source does not spell
//! ([`record_choice`]). Each hook records nothing until step 12 fills this
//! module, and [`CheckResult::facts`] and [`CheckResult::checked_edges`]
//! answer the empty tables. The hooks take the checker's own values, so the
//! decision of what a fact holds is made here and nowhere else.

use std::collections::BTreeMap;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic};
use vibra_ir::{FnType, NamedTypes, Node, Type};

use super::CheckResult;
use super::pattern::MatchCoverage;

/// How a fact was established.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactStatus {
    /// The layer that decides it decided it from a sound input.
    Exact,
    /// It was decided while the checker recovered from a fault.
    Recovered,
    /// Nothing decided it.
    Unavailable,
}

/// One semantic field of a node, with its own status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact<T> {
    /// How it was established.
    pub status: FactStatus,
    /// The value; `None` when it is unavailable.
    pub value: Option<T>,
}

impl<T> Fact<T> {
    /// The fact nothing decided.
    #[must_use]
    pub const fn unavailable() -> Self {
        Self {
            status: FactStatus::Unavailable,
            value: None,
        }
    }
}

/// The node a fact or a choice belongs to: its source and its span.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeKey {
    /// The source identity of the module.
    pub source_id: Arc<str>,
    /// The node's span in it.
    pub span: ByteSpan,
}

impl NodeKey {
    /// The node at `span` of the module `source_id`.
    #[must_use]
    pub fn new(source_id: &Arc<str>, span: ByteSpan) -> Self {
        Self {
            source_id: Arc::clone(source_id),
            span,
        }
    }
}

/// The facts of one checked node. Its fields, each a [`Fact`], are step 12's:
/// the role, the context, the expected and observed types, the identity,
/// the application, the pattern, and the enclosing declaration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeFact {}

/// What kind of choice a checked edge records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    /// A member an implementation supplies.
    ImplementationMember,
    /// An interface's default member.
    DefaultMember,
    /// The implementation a conformance rests on.
    Conformance,
    /// A member the toolchain generates.
    GeneratedMember,
}

/// One choice the checker made that the source does not spell: `site` is
/// the node it was made at and `instantiation` the canonical text of the
/// receiver and type arguments, so two sites that select one declaration at
/// different instantiations are two edges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckedEdge {
    /// The identity of the declaration that made the choice.
    pub from: String,
    /// The identity of the declaration chosen.
    pub to: String,
    /// What was chosen.
    pub kind: EdgeKind,
    /// Where.
    pub site: NodeKey,
    /// At which receiver and type arguments.
    pub instantiation: String,
}

/// The final verdict of one body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyVerdict {
    /// The body checked.
    Accepted,
    /// The body was rejected: its rows are unavailable.
    Rejected,
}

/// Every fact of one check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    nodes: BTreeMap<NodeKey, NodeFact>,
    edges: Vec<CheckedEdge>,
    verdicts: BTreeMap<String, BodyVerdict>,
}

impl Facts {
    /// The facts of the node `key`, when it was checked.
    #[must_use]
    pub fn node(&self, key: &NodeKey) -> Option<&NodeFact> {
        self.nodes.get(key)
    }

    /// The checked edges, in the order the choices were made.
    #[must_use]
    pub fn edges(&self) -> &[CheckedEdge] {
        &self.edges
    }

    /// The final verdict of the body of `declaration`, by its identity.
    #[must_use]
    pub fn verdict(&self, declaration: &str) -> Option<BodyVerdict> {
        self.verdicts.get(declaration).copied()
    }
}

/// The tables every check answers until step 12.
static EMPTY: Facts = Facts {
    nodes: BTreeMap::new(),
    edges: Vec::new(),
    verdicts: BTreeMap::new(),
};

impl CheckResult {
    /// The facts of the check: empty until step 12.
    #[must_use]
    pub fn facts(&self) -> &Facts {
        let _ = self;
        &EMPTY
    }

    /// The checked edges of every choice the check made: empty until step
    /// 12.
    #[must_use]
    pub fn checked_edges(&self) -> &[CheckedEdge] {
        self.facts().edges()
    }
}

/// What the checker knows of an expression once its type is final.
#[derive(Clone, Copy, Debug)]
#[expect(dead_code, reason = "the hook reads its inputs once step 12 fills it")]
pub(crate) struct ExprInputs<'a> {
    /// The type the context expected, when one was known.
    pub(crate) expected: Option<&'a Type>,
    /// The type it has; `None` after a fault.
    pub(crate) observed: Option<&'a Type>,
    /// Its checked node, which holds what it refers to and, for an
    /// application, the call's target and instantiation.
    pub(crate) node: Option<&'a Node>,
}

/// Records the fact of the expression at `node`.
pub(crate) fn record_expr(node: NodeKey, inputs: &ExprInputs<'_>) {
    let _ = (node, inputs);
}

/// What the checker knows of the arms of a `match` once their coverage is
/// decided.
#[derive(Clone, Copy, Debug)]
#[expect(dead_code, reason = "the hook reads its inputs once step 12 fills it")]
pub(crate) struct PatternInputs<'a> {
    /// The type of the scrutinee.
    pub(crate) scrutinee: &'a Type,
    /// The number of arms.
    pub(crate) arms: usize,
    /// Their coverage.
    pub(crate) coverage: &'a MatchCoverage,
}

/// Records the facts of the patterns of one `match`.
pub(crate) fn record_pattern(inputs: &PatternInputs<'_>) {
    let _ = inputs;
}

/// Records the header of the function `function`, by its index in the
/// program, once its signature is read.
pub(crate) fn record_header(function: usize, signature: &FnType) {
    let _ = (function, signature);
}

/// Ends the body of `declaration`, by its identity: its verdict follows from
/// `diagnostics`, every diagnostic of the check, after which the body's
/// effect facts are final and a rejected body's rows are unavailable.
pub(crate) fn finish_body(declaration: &str, diagnostics: &[Diagnostic]) {
    let _ = (declaration, diagnostics);
}

/// The view a contract call was checked against, as a choice records it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChoiceView<'a> {
    /// Through an interface value in the receiver slot.
    Public,
    /// By a bound in scope, or `Self` in a default member.
    Evidence,
    /// By the implementation `implementation`, at the types its binders take.
    Selected {
        /// The implementation's index in the program.
        implementation: usize,
        /// The type each of its binders takes.
        binders: &'a [Option<Type>],
    },
    /// By a structural conformance.
    Structural,
    /// No view was found.
    Unresolved,
}

/// The inputs of one choice, at the moment it becomes final and before the
/// checker drops what it chose with: the full instantiation and the chosen
/// identity.
#[derive(Clone, Copy, Debug)]
#[expect(dead_code, reason = "the hook reads its inputs once step 12 fills it")]
pub(crate) enum ChoiceInputs<'a> {
    /// The function a contract call reaches: the selected implementation's
    /// member, the interface's default, or a generated member.
    Member {
        /// The interface's index in the program.
        interface: usize,
        /// The member's name.
        member: &'a str,
        /// The receiver.
        receiver: &'a Type,
        /// The interface's positional arguments.
        arguments: &'a [Type],
        /// The member's own type arguments.
        member_arguments: &'a [Type],
        /// The choice of each associated type.
        choices: &'a NamedTypes,
        /// The view of the call.
        view: ChoiceView<'a>,
        /// The function chosen and its type arguments, when one was.
        target: Option<(usize, &'a [Type])>,
    },
    /// The implementation a conformance rests on, for a bound or for an
    /// implementation's own bound, at an application.
    Conformance {
        /// The receiver of the goal.
        receiver: &'a Type,
        /// The interface's index in the program.
        interface: usize,
        /// The interface's arguments the goal names.
        arguments: &'a [Option<Type>],
        /// The implementation's index in the program.
        implementation: usize,
        /// The type each of its binders takes.
        assignment: &'a [Option<Type>],
    },
}

/// Records the choice `inputs` made at `site`.
pub(crate) fn record_choice(site: NodeKey, inputs: &ChoiceInputs<'_>) {
    #[cfg(test)]
    observe::note(&site, inputs);
    let _ = (site, inputs);
}

/// The test hook of [`record_choice`]: what each call was given, on this
/// thread, while [`observe::choices`] runs.
#[cfg(test)]
pub(crate) mod observe {
    use std::cell::RefCell;

    use super::{ChoiceInputs, NodeKey};

    /// One recorded call, its borrowed inputs rendered.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub(crate) struct Choice {
        /// The site.
        pub(crate) site: NodeKey,
        /// `member` from `contract_target`, `conformance` from the goal loop.
        pub(crate) kind: &'static str,
        /// The receiver.
        pub(crate) receiver: String,
        /// Every type argument, `_` where one is open.
        pub(crate) arguments: Vec<String>,
        /// The implementation chosen, when one was.
        pub(crate) implementation: Option<usize>,
    }

    thread_local! {
        static CHOICES: RefCell<Option<Vec<Choice>>> = const { RefCell::new(None) };
    }

    fn spell(ty: Option<&vibra_ir::Type>) -> String {
        ty.map_or_else(|| "_".to_owned(), ToString::to_string)
    }

    pub(super) fn note(site: &NodeKey, inputs: &ChoiceInputs<'_>) {
        let choice = match inputs {
            ChoiceInputs::Member {
                receiver,
                arguments,
                member_arguments,
                view,
                ..
            } => Choice {
                site: site.clone(),
                kind: "member",
                receiver: receiver.to_string(),
                arguments: arguments
                    .iter()
                    .chain(member_arguments.iter())
                    .map(|ty| spell(Some(ty)))
                    .collect(),
                implementation: match view {
                    super::ChoiceView::Selected { implementation, .. } => {
                        Some(*implementation)
                    }
                    _ => None,
                },
            },
            ChoiceInputs::Conformance {
                receiver,
                arguments,
                implementation,
                assignment,
                ..
            } => Choice {
                site: site.clone(),
                kind: "conformance",
                receiver: receiver.to_string(),
                arguments: arguments
                    .iter()
                    .chain(assignment.iter())
                    .map(Option::as_ref)
                    .map(spell)
                    .collect(),
                implementation: Some(*implementation),
            },
        };
        CHOICES.with(|choices| {
            if let Some(choices) = choices.borrow_mut().as_mut() {
                choices.push(choice);
            }
        });
    }

    /// Runs `body` and returns what it returned with every choice recorded
    /// on this thread meanwhile, in order.
    pub(crate) fn choices<R>(body: impl FnOnce() -> R) -> (R, Vec<Choice>) {
        let outer = CHOICES.with(|choices| choices.replace(Some(Vec::new())));
        let value = body();
        let recorded = CHOICES.with(|choices| choices.replace(outer));
        (value, recorded.unwrap_or_default())
    }
}
