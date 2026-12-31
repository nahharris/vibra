//! The checker's facts: one per checked node, each semantic field with its
//! own status; the checked edges of every choice the checker makes, each with
//! its site and instantiation; and the final verdict of each body.
//!
//! `docs/roadmap/v0.0.2/m3/architecture.md`, "Boundary types" (Facts) and
//! invariant I18; `docs/spec/05-tooling.md`, "Structural position and
//! semantic envelope"; `docs/spec/07-diagnostics-and-conformance.md`,
//! "Recovery". The checker calls one hook where it decides each fact: an
//! expression's type and what the name at its head binds to ([`record_expr`]),
//! a pattern or a bare name and the binders it introduces ([`record_pattern`]),
//! a function's header ([`record_header`]), a body's end ([`finish_body`]),
//! and every choice the source does not spell ([`record_choice`]). The hooks take the checker's own values, so the
//! decision of what a fact holds is made here and nowhere else.
//!
//! One check records into one [`Recording`], which [`begin`] opens before the
//! program is built and [`Recording::finish`] closes once every diagnostic
//! is known. The recording is the innermost of a per-thread stack, so a check
//! started inside another records into its own.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use vibra_diagnostics::{ByteSpan, Diagnostic, Level};
use vibra_ir::external::host::{host_row, test_world_row};
use vibra_ir::{
    CallTarget, Construction, EntityRef, Expr as IrExpr, FnType, NamedTypes, Node,
    Type, TypeId, encode_open_type,
};
use vibra_resolve::Resolution;
use vibra_syntax::SyntaxKind;
use vibra_syntax::source::{
    Body as Statements, Callable, CallableKind, Declaration, Expr, ExprForm, Given,
    Ident, Impl, Let, Module, Path, Pattern, PatternForm, Primary, Row, Statement,
    Suffix, TypeBody, TypeExpr, TypeForm,
};

use super::CheckResult;
use super::declare::{Entity, Program};
use super::effects::analysis::{Await, Hop, Performed, Via, chain};
use super::expr::{Layout, Target};
use super::lower::Pass;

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

    /// The fact decided from a sound input.
    #[must_use]
    pub const fn exact(value: T) -> Self {
        Self {
            status: FactStatus::Exact,
            value: Some(value),
        }
    }

    /// The fact decided while the checker recovered from a fault.
    #[must_use]
    pub const fn recovered(value: T) -> Self {
        Self {
            status: FactStatus::Recovered,
            value: Some(value),
        }
    }
}

impl<T> Default for Fact<T> {
    fn default() -> Self {
        Self::unavailable()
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

/// The role of a node, from its grammar slot (`docs/spec/05-tooling.md`,
/// "Roles").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeRole {
    /// `@atomValue`: an atom written as a value.
    AtomValue,
    /// `@entityReference`: a path an import or a typed slot resolves.
    EntityReference,
    /// `@codeReference`.
    CodeReference,
    /// `@literal`.
    Literal,
    /// `@localBinding`: the name a local binding introduces.
    LocalBinding,
    /// `@discard`: `_`.
    Discard,
    /// `@declaration`: the name a declaration introduces.
    Declaration,
    /// `@application`: a call, a construction, a projection, a lookup.
    Application,
    /// `@unknown`.
    Unknown,
}

impl NodeRole {
    /// The role's atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::AtomValue => "@atomValue",
            Self::EntityReference => "@entityReference",
            Self::CodeReference => "@codeReference",
            Self::Literal => "@literal",
            Self::LocalBinding => "@localBinding",
            Self::Discard => "@discard",
            Self::Declaration => "@declaration",
            Self::Application => "@application",
            Self::Unknown => "@unknown",
        }
    }
}

/// The context of a node: the form that encloses it
/// (`docs/spec/05-tooling.md`, "Contexts").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeContext {
    /// `module`.
    Module,
    /// `initializer`: a module value's initializer.
    Initializer,
    /// `function`: a `fn` body.
    Function,
    /// `proc`: a `proc` body.
    Proc,
    /// `parameter`.
    Parameter,
    /// `anonymousFunction`.
    AnonymousFunction,
    /// `letValue`: a `let` initializer.
    LetValue,
    /// `letElseFallback`: the `else` of a `let … else`.
    LetElseFallback,
    /// `returnOperand`.
    ReturnOperand,
    /// `branch`: an arm or a branch of a conditional.
    Branch,
    /// `argument`.
    Argument,
    /// `result`.
    Result,
    /// `contractPredicate`.
    ContractPredicate,
    /// `contractConsequence`.
    ContractConsequence,
    /// `trivia`.
    Trivia,
    /// `recovery`.
    Recovery,
}

impl NodeContext {
    /// The context's name as the envelope writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Initializer => "initializer",
            Self::Function => "function",
            Self::Proc => "proc",
            Self::Parameter => "parameter",
            Self::AnonymousFunction => "anonymousFunction",
            Self::LetValue => "letValue",
            Self::LetElseFallback => "letElseFallback",
            Self::ReturnOperand => "returnOperand",
            Self::Branch => "branch",
            Self::Argument => "argument",
            Self::Result => "result",
            Self::ContractPredicate => "contractPredicate",
            Self::ContractConsequence => "contractConsequence",
            Self::Trivia => "trivia",
            Self::Recovery => "recovery",
        }
    }
}

/// What a node is bound to or refers to (`docs/spec/05-tooling.md`,
/// "Identities").
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    /// A declaration, by its canonical logical identity.
    Declaration(String),
    /// A local, by its binder: `binder:<sourceId>:<start>-<end>`.
    Local(String),
}

impl Identity {
    /// The identity of the local bound at `span` of the module `source_id`.
    #[must_use]
    pub fn binder(source_id: &str, span: ByteSpan) -> Self {
        Self::Local(format!(
            "binder:{source_id}:{}-{}",
            span.start(),
            span.end()
        ))
    }

    /// The canonical text.
    #[must_use]
    pub fn canonical(&self) -> &str {
        match self {
            Self::Declaration(canonical) | Self::Local(canonical) => canonical,
        }
    }
}

/// The kind of an application (`docs/spec/05-tooling.md`, "Application
/// fact").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplicationKind {
    /// `@function`: a call of a `fn` or of a callable value.
    Function,
    /// `@procPlan`: the application of a `proc`, which builds a plan.
    ProcPlan,
    /// `@constructor`.
    Constructor,
    /// `@contract`: a call of an interface member.
    Contract,
    /// `@recordProjection`.
    RecordProjection,
    /// `@collectionLookup`.
    CollectionLookup,
}

impl ApplicationKind {
    /// The kind's atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Function => "@function",
            Self::ProcPlan => "@procPlan",
            Self::Constructor => "@constructor",
            Self::Contract => "@contract",
            Self::RecordProjection => "@recordProjection",
            Self::CollectionLookup => "@collectionLookup",
        }
    }
}

/// How a contract call selects its implementation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Selection {
    /// `static`: an implementation's member, chosen by the checker.
    Static,
    /// `default`: the interface's default member, instantiated for the
    /// receiver.
    Default,
    /// `dynamic`: through an interface value, chosen at run time.
    Dynamic,
    /// `closed`: through a bound in scope, chosen by the closed substitution
    /// of the activation.
    Closed,
}

impl Selection {
    /// The selection's name as the envelope writes it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Static => "static",
            Self::Default => "default",
            Self::Dynamic => "dynamic",
            Self::Closed => "closed",
        }
    }
}

/// The dispatch of a contract call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    /// The interface's identity.
    pub contract: String,
    /// The member's identity.
    pub member: String,
    /// The receiver.
    pub receiver: Type,
    /// How the implementation is selected.
    pub selection: Selection,
    /// Whether the member has no receiver slot and was chosen by the
    /// expected type.
    pub destination: bool,
    /// The identity of the member the selection executes, where a record
    /// can state it: the `impl` member a `static` selection chose in an
    /// `impl` block, or the interface's own member a `default` one takes.
    /// None for a structural selection, whose generated member is declared
    /// nowhere, and for a `closed` or `dynamic` one, decided by the
    /// activation's evidence or at run time.
    pub selected: Option<String>,
}

/// The application fact of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplicationFact {
    /// What is applied.
    pub kind: ApplicationKind,
    /// The identity of the one declaration applied, when there is one.
    pub callee: Option<String>,
    /// The type of the value applied, at the application's instantiation:
    /// a function's, a record projection's record, a collection lookup's
    /// collection; None where what is applied is not a value, a
    /// constructor or a contract.
    pub callee_type: Option<Type>,
    /// The types of the positional operands, in written order.
    pub positional: Vec<Type>,
    /// The labelled operands' types, in written order.
    pub labels: Vec<(String, Type)>,
    /// The type the application produces.
    pub result_type: Option<Type>,
    /// The dispatch of a contract call: `None` inside an exact fact when the
    /// application is not one; unavailable when the call failed before a
    /// selection.
    pub dispatch: Fact<Option<Dispatch>>,
}

/// The kind of a pattern (`docs/spec/05-tooling.md`, "Pattern fact").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    /// `@wildcard`.
    Wildcard,
    /// `@binding`.
    Binding,
    /// `@literal`.
    Literal,
    /// `@constant`.
    Constant,
    /// `@variant`.
    Variant,
    /// `@record`.
    Record,
    /// `@tuple`.
    Tuple,
    /// `@wrapper`.
    Wrapper,
    /// `@list`.
    List,
}

impl PatternKind {
    /// The kind's atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Wildcard => "@wildcard",
            Self::Binding => "@binding",
            Self::Literal => "@literal",
            Self::Constant => "@constant",
            Self::Variant => "@variant",
            Self::Record => "@record",
            Self::Tuple => "@tuple",
            Self::Wrapper => "@wrapper",
            Self::List => "@list",
        }
    }
}

/// The pattern fact of a node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternFact {
    /// The pattern's kind.
    pub kind: PatternKind,
    /// The type it is matched against.
    pub scrutinee_type: Type,
    /// The identities it binds and their types, in order.
    pub bindings: Vec<(Identity, Type)>,
    /// The resolved constructor, when it names one.
    pub constructor: Option<String>,
}

/// The facts of one checked node, each field with its own status.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NodeFact {
    /// The role, from the grammar slot.
    pub role: Fact<NodeRole>,
    /// The context, from the enclosing form.
    pub context: Fact<NodeContext>,
    /// The type the context expected, and whether it was written.
    pub expected: Fact<(Type, bool)>,
    /// The type the node has.
    pub observed: Fact<Type>,
    /// What the node binds or refers to; unavailable when it has none.
    pub identity: Fact<Identity>,
    /// Its application, when it is one.
    pub application: Fact<Box<ApplicationFact>>,
    /// The plan an `await` runs: the plan's type, which holds its row.
    pub awaited: Fact<Type>,
    /// Its pattern, when it is one.
    pub pattern: Fact<Box<PatternFact>>,
    /// The identity of the declaration whose body or header holds it.
    pub enclosing: Option<Arc<str>>,
}

/// What kind of choice a checked edge records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    /// `@implementationMember`: a member an implementation supplies.
    ImplementationMember,
    /// `@defaultMember`: an interface's default member.
    DefaultMember,
    /// `@conformance`: the implementation a conformance rests on.
    Conformance,
    /// `@generatedMember`: a member the checker supplies without source. The
    /// checker supplies none in this release, so no edge has this kind.
    GeneratedMember,
}

impl EdgeKind {
    /// The kind's atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::ImplementationMember => "@implementationMember",
            Self::DefaultMember => "@defaultMember",
            Self::Conformance => "@conformance",
            Self::GeneratedMember => "@generatedMember",
        }
    }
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
    /// At which receiver and type arguments: the list of the open type
    /// encodings of the receiver, then of every interface argument, then of
    /// every member type argument or implementation binder.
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

/// What kind of body a position lies in, as the effects projection names
/// it (`docs/spec/05-tooling.md`, "Effect and authority projections").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BodyKind {
    /// `function`: a `fn`.
    Function,
    /// `proc`: a `proc` that is no member of an interface or an
    /// implementation.
    Proc,
    /// `operation`: a `proc` member of an interface or of an implementation
    /// of one, whose ceiling includes its owner.
    Operation,
    /// `anonymousFunction`: an anonymous `fn` or `proc`.
    AnonymousFunction,
    /// `test`.
    Test,
}

impl BodyKind {
    /// The kind's name in a payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Proc => "proc",
            Self::Operation => "operation",
            Self::AnonymousFunction => "anonymousFunction",
            Self::Test => "test",
        }
    }
}

/// What one hop of a witness chain calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalleeKind {
    /// `function`: a `fn`.
    Function,
    /// `proc`: a named `proc` applied directly.
    Proc,
    /// `operation`: an operation member, applied at a closed receiver or
    /// directly.
    Operation,
    /// `functionValue`: a callback or a plan value, whose callee is not
    /// statically known.
    FunctionValue,
    /// `contractMember`: an interface member applied at an open or `Self`
    /// receiver or through an interface value.
    ContractMember,
}

impl CalleeKind {
    /// The kind's name in a payload.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Function => "function",
            Self::Proc => "proc",
            Self::Operation => "operation",
            Self::FunctionValue => "functionValue",
            Self::ContractMember => "contractMember",
        }
    }
}

/// One hop of a witness chain: the awaited operand and what it calls.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WitnessHop {
    /// The source the operand is written in.
    pub source_id: Arc<str>,
    /// The awaited operand.
    pub span: ByteSpan,
    /// What it calls.
    pub callee: CalleeKind,
    /// The identity of the declaration it calls, when one is statically
    /// known.
    pub identity: Option<String>,
    /// Whether the hop is marked indirect.
    pub indirect: bool,
}

/// The witness of one performed root: the chain of calls that
/// `@effect.outsideCeiling` reports, from the earliest `await` that
/// contributes the root.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EffectWitness {
    /// The operation interface.
    pub root: EntityRef,
    /// The chain, never empty.
    pub hops: Vec<WitnessHop>,
}

/// One `await` of a body: where it is written, its operand, and the
/// complete row of the plan it runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AwaitFact {
    /// The `await` expression.
    pub span: ByteSpan,
    /// Its operand.
    pub operand: ByteSpan,
    /// The row the `await` contributes.
    pub row: vibra_ir::Row,
    /// The host operation its operand applies, when it applies a member
    /// bound with `external @host`.
    pub operation: Option<HostOperation>,
}

/// The host operation an `await` runs: the row of the host registry or of
/// the test world that a member bound with `external @host` names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostOperation {
    /// The wire symbol, such as `fs.readText`.
    pub symbol: &'static str,
    /// The delivery class.
    pub delivery: vibra_ir::external::host::Delivery,
    /// The operand written for the member's grant, its first positional
    /// argument, when it is written.
    pub receiver: Option<ByteSpan>,
}

/// The effects of one body: its ceiling and, once its verdict is known, the
/// row it performs, the witness of each root, and its `await` nodes. A
/// rejected body's performed row, witnesses, and `await` rows are
/// unavailable, never a partial exact row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyEffects {
    /// The source the body is written in.
    pub source_id: Arc<str>,
    /// The declaration or the anonymous callable.
    pub span: ByteSpan,
    /// The declaration's identity; `None` for an anonymous callable.
    pub identity: Option<String>,
    /// What kind of body it is.
    pub kind: BodyKind,
    /// Its ceiling: the written row, an operation's owner included.
    pub ceiling: Fact<vibra_ir::Row>,
    /// The row it performs.
    pub performed: Fact<vibra_ir::Row>,
    /// The witness of each performed root, in the identity order of the
    /// roots.
    pub witnesses: Fact<Vec<EffectWitness>>,
    /// Its own `await` nodes, in source order.
    pub awaits: Fact<Vec<AwaitFact>>,
    /// The grant `Self` denotes in it: the owner of a default member of an
    /// operation interface, and of an anonymous callable written in one.
    pub receiver: Option<vibra_ir::EntityRef>,
    /// The declaration whose errors decide the verdict: the body's own, or
    /// the one that holds an anonymous callable.
    verdict: ByteSpan,
}

/// Every fact of one check.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    nodes: BTreeMap<NodeKey, NodeFact>,
    edges: Vec<CheckedEdge>,
    verdicts: BTreeMap<String, BodyVerdict>,
    effects: Vec<BodyEffects>,
    /// Each local declaration none of whose facts is known: one a
    /// resolution error lies in, or one that reads the signature of a
    /// declaration a fault lies in the header of ([`broken`]).
    broken: Vec<NodeKey>,
    /// Where each error of the check in a local source that the checker
    /// recovered from lies ([`super::recovers`]): an error at whose site it
    /// recorded every fact as written is no fault.
    faults: Vec<NodeKey>,
    /// The node of every local declaration resolution knows, members,
    /// cases, and tests included.
    declarations: Vec<NodeKey>,
    /// The obligation of every bare-guard site of the local declarations,
    /// whether or not every type of the check is known.
    obligations: Vec<super::Obligation>,
    /// Each local declaration whose header is not decided: an error the
    /// checker recovered from lies in it outside its body, or in the header
    /// of a declaration nested in it, or its header refers to a declaration
    /// whose header is not decided ([`broken`]).
    headers: Vec<NodeKey>,
    /// The records of the local declarations the check could build.
    declared: Declared,
}

/// The records of the local declarations in scope that a check could build
/// from their headers, whatever else it found: what a claim of each is
/// computed from (`docs/spec/05-tooling.md`, "Snapshot, claim and witness
/// identity"). Each is decided exactly when its declaration's header is
/// ([`Facts::decided`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Declared {
    /// The canonical signature record of each declaration that has one, by
    /// identity, as its claim states it ([`super::lower::signature_records`]).
    pub(crate) signatures: BTreeMap<String, String>,
    /// The definition of each declared type, by identity.
    pub(crate) definitions: BTreeMap<String, vibra_ir::TypeDefinition>,
    /// The encoded implementation record of each usable `impl` block, with
    /// where the block is written.
    pub(crate) implementations: Vec<WrittenImplementation>,
    /// The interface member each member of an `impl` of a local module
    /// implements, by the member's identity, as the checker paired them.
    pub(crate) implemented: BTreeMap<String, String>,
}

/// The implementation record of one usable `impl` block of a local module,
/// as the `@types.v2` document lists it, and where the block is written: a
/// claim holds the records of the blocks written in its declaration,
/// whatever their receiver (`docs/spec/05-tooling.md`, the `implementations`
/// field of `@claim.v2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenImplementation {
    /// The source identity of the module the block is written in.
    pub source_id: Arc<str>,
    /// The block's head: the keyword `impl` and its target.
    pub head: ByteSpan,
    /// The canonical bytes of the encoded implementation record.
    pub record: String,
}

/// The status of a fact computed from facts of `inputs` statuses and
/// decided as `own` by its layer: the least upper bound of all of them in
/// the order `exact < recovered < unavailable` (`docs/spec/05-tooling.md`,
/// "Structural position and semantic envelope").
fn join(own: FactStatus, inputs: impl IntoIterator<Item = FactStatus>) -> FactStatus {
    let rank = |status: FactStatus| match status {
        FactStatus::Exact => 0,
        FactStatus::Recovered => 1,
        FactStatus::Unavailable => 2,
    };
    inputs.into_iter().fold(own, |joined, input| {
        if rank(input) > rank(joined) {
            input
        } else {
            joined
        }
    })
}

/// `fact` made no more certain than `inputs`: [`join`] of its status and
/// theirs, its value dropped when the join is `unavailable`.
fn joined<T>(fact: Fact<T>, inputs: impl IntoIterator<Item = FactStatus>) -> Fact<T> {
    match join(fact.status, inputs) {
        FactStatus::Unavailable => Fact::unavailable(),
        status => Fact {
            status,
            value: fact.value,
        },
    }
}

impl Facts {
    /// Whether the facts at `span` of `source_id` are known: `false` when it
    /// lies in a declaration that a resolution error lies in or that reads
    /// the signature of a broken declaration, whose every fact is
    /// unavailable.
    #[must_use]
    pub fn known(&self, source_id: &str, span: ByteSpan) -> bool {
        !self.broken.iter().any(|broken| {
            broken.source_id.as_ref() == source_id && broken.span.contains_span(span)
        })
    }

    /// Whether the declaration that holds `span` of `source_id` is sound:
    /// no error of the check lies in the innermost declaration that holds
    /// it, nor in `span` itself, and no declaration in it or around it is
    /// one whose facts are not [`known`](Self::known).
    #[must_use]
    pub fn sound(&self, source_id: &str, span: ByteSpan) -> bool {
        let region = self
            .declarations
            .iter()
            .filter(|declaration| {
                declaration.source_id.as_ref() == source_id
                    && declaration.span.contains_span(span)
            })
            .min_by_key(|declaration| declaration.span.len())
            .map_or(span, |declaration| declaration.span);
        let inside = |key: &NodeKey| {
            key.source_id.as_ref() == source_id && region.contains_span(key.span)
        };
        !self.faults.iter().any(inside)
            && !self.broken.iter().any(|broken| {
                broken.source_id.as_ref() == source_id
                    && (broken.span.contains_span(span)
                        || span.contains_span(broken.span))
            })
    }

    /// The obligation of every bare-guard site of the local declarations,
    /// sorted by declaration and then span, whether or not every type is
    /// known; an obligation of a declaration that is not
    /// [`sound`](Self::sound) is not complete.
    #[must_use]
    pub fn obligations(&self) -> &[super::Obligation] {
        &self.obligations
    }

    /// Whether the header of the local declaration written at `span` of
    /// `source_id` is decided, so that every record computed from it is:
    /// no error the checker recovered from lies in it outside its body, nor
    /// in the header of a declaration nested in it, and its header refers to
    /// no declaration whose header is not decided. An error in its body, or
    /// anywhere else, leaves it decided. A span that is no declaration's is
    /// decided.
    #[must_use]
    pub fn decided(&self, source_id: &str, span: ByteSpan) -> bool {
        !self
            .headers
            .iter()
            .any(|header| header.source_id.as_ref() == source_id && header.span == span)
    }

    /// Whether the header of the innermost local declaration that holds
    /// `span` of `source_id` is [`decided`](Self::decided); a span no
    /// declaration holds is decided.
    pub(crate) fn decided_at(&self, source_id: &str, span: ByteSpan) -> bool {
        self.declarations
            .iter()
            .filter(|declaration| {
                declaration.source_id.as_ref() == source_id
                    && declaration.span.contains_span(span)
            })
            .min_by_key(|declaration| declaration.span.len())
            .is_none_or(|declaration| self.decided(source_id, declaration.span))
    }

    /// The canonical signature record of the local declaration `identity`:
    /// a function, a member, a module value, a type, a case, an interface,
    /// or a test, when the check could build it (`docs/spec/06-runtime.md`,
    /// "Open signatures"). An associated type has none. Kept by every check,
    /// whatever it found; it is decided when the declaration's header is
    /// ([`decided`](Self::decided)).
    #[must_use]
    pub fn signature(&self, identity: &str) -> Option<&str> {
        self.declared.signatures.get(identity).map(String::as_str)
    }

    /// The definition of the local declared type `identity`, as its header
    /// gives it, when the check could build it: its binders, its body, and
    /// the visibility of its representation. Kept by every check; decided
    /// when the type's header is.
    #[must_use]
    pub fn definition(&self, identity: &str) -> Option<&vibra_ir::TypeDefinition> {
        self.declared.definitions.get(identity)
    }

    /// The encoded implementation record of every usable `impl` block of the
    /// local modules the check could build, as the `@types.v2` document
    /// lists them, each with where its block is written. Kept by every
    /// check; a record is decided when the header of the declaration it is
    /// written in is.
    #[must_use]
    pub fn implementations(&self) -> &[WrittenImplementation] {
        &self.declared.implementations
    }

    /// The identity of the interface member that the member `identity` of
    /// an `impl` of a local module implements, as the checker paired them
    /// where it checks the implementation against its interface: `None` for
    /// a declaration that is no such member, and for a member the checker
    /// paired with no interface member (one with no name, or a name the
    /// interface does not declare). Kept by every check; decided when the
    /// header of the declaration the `impl` is written in is.
    #[must_use]
    pub fn implemented(&self, identity: &str) -> Option<&str> {
        self.declared.implemented.get(identity).map(String::as_str)
    }

    /// The identity of every member of an `impl` of a local module that
    /// implements the interface member `identity`, sorted: the converse of
    /// [`implemented`](Self::implemented).
    #[must_use]
    pub fn implementers(&self, identity: &str) -> Vec<&str> {
        self.declared
            .implemented
            .iter()
            .filter(|(_, implemented)| implemented.as_str() == identity)
            .map(|(member, _)| member.as_str())
            .collect()
    }

    /// Keeps `obligations`, every obligation the check found.
    pub(crate) fn keep_obligations(&mut self, obligations: Vec<super::Obligation>) {
        self.obligations = obligations;
    }

    /// Keeps `declared`, the records of the local declarations.
    pub(crate) fn keep_declared(&mut self, declared: Declared) {
        self.declared = declared;
    }

    /// The facts of the node `key`, when it was checked.
    #[must_use]
    pub fn node(&self, key: &NodeKey) -> Option<&NodeFact> {
        self.nodes.get(key)
    }

    /// Every node with facts, in source and span order.
    pub fn nodes(&self) -> impl Iterator<Item = (&NodeKey, &NodeFact)> {
        self.nodes.iter()
    }

    /// The checked edges, in the order the choices were made.
    #[must_use]
    pub fn edges(&self) -> &[CheckedEdge] {
        &self.edges
    }

    /// The final verdict of the body of `declaration`, by its identity;
    /// `None` before the body's end or for a declaration with no body.
    #[must_use]
    pub fn verdict(&self, declaration: &str) -> Option<BodyVerdict> {
        self.verdicts.get(declaration).copied()
    }

    /// The effects of every local body of a check that recorded them, each
    /// finalized after its verdict.
    #[must_use]
    pub fn effects(&self) -> &[BodyEffects] {
        &self.effects
    }
}

impl CheckResult {
    /// The facts of the check.
    #[must_use]
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// The checked edges of every choice the check made, in the order they
    /// were made.
    #[must_use]
    pub fn checked_edges(&self) -> &[CheckedEdge] {
        self.facts.edges()
    }
}

/// What a body is, for the verdicts and the enclosing declaration of a
/// node.
#[derive(Clone, Debug)]
struct Body {
    source_id: Arc<str>,
    span: ByteSpan,
    identity: Arc<str>,
}

/// How a function of the program is reached by a contract call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    /// An ordinary function.
    Plain,
    /// A member of an implementation.
    Member,
    /// The default member of an interface.
    Default,
}

/// One function of the program, as the facts name it.
#[derive(Clone, Debug)]
struct Function {
    identity: String,
    role: Role,
    proc: bool,
}

/// What the recording knows of the program once it is built.
#[derive(Clone, Debug, Default)]
struct Tables {
    functions: Vec<Function>,
    implementations: Vec<String>,
    interfaces: Vec<Option<String>>,
    /// The name and the identity of each member of each interface.
    interface_members: Vec<Vec<(String, String)>>,
    /// Each interface member that has no receiver slot.
    destinations: Vec<(usize, String)>,
    bodies: Vec<Body>,
    /// The position in `bodies` of each body of each source.
    by_source: BTreeMap<Arc<str>, Vec<usize>>,
    /// The source identities whose nodes are recorded: the modules that are
    /// not the embedded library's.
    local: Vec<Arc<str>>,
    /// The body after `do` of each local function and test: a fault in it
    /// is no fault of the declaration's header.
    statements: Vec<NodeKey>,
}

/// The member choice made at one site, which the site's dispatch reads.
#[derive(Clone, Debug)]
struct MemberChoice {
    interface: usize,
    member: String,
    receiver: Type,
    selection: Option<Selection>,
    selected: Option<String>,
}

/// The program index of each function and of each module value by its
/// layout index, for the layout at one address.
type Inverse = (usize, Vec<Option<usize>>, Vec<Option<usize>>);

/// The recording of one check.
#[derive(Debug, Default)]
struct Recorder {
    tables: Tables,
    facts: Facts,
    /// The headers read before the tables exist.
    headers: Vec<(usize, FnType)>,
    members: BTreeMap<NodeKey, MemberChoice>,
    /// The type of the value a postfix suffix applies, by the span of that
    /// value: the head a field is read from, a collection is looked up in, or
    /// a function value is called through, which is no expression of its
    /// own ([`record_applied`]).
    applied: BTreeMap<NodeKey, Type>,
    /// The program index of each function and module value by its layout
    /// index, built once per layout.
    inverse: Option<Inverse>,
    /// The name of each member of an interface, a type, or an `impl` block,
    /// and of each case, where it is declared, with its text: resolution
    /// gives its identity when the facts settle.
    names: Vec<(NodeKey, String)>,
    /// Whether this recording records its checked edges alone
    /// ([`without_facts`]).
    off: bool,
}

thread_local! {
    static RECORDERS: RefCell<Vec<Recorder>> = const { RefCell::new(Vec::new()) };
}

/// Runs `body` on the innermost recording of this thread, when there is one.
fn with_recorder(body: impl FnOnce(&mut Recorder)) {
    RECORDERS.with(|recorders| {
        if let Some(recorder) = recorders.borrow_mut().last_mut()
            && !recorder.off
        {
            body(recorder);
        }
    });
}

/// The recording of one check, from [`begin`] to [`Recording::finish`].
#[derive(Debug)]
pub(crate) struct Recording {
    /// Its position in the per-thread stack.
    depth: usize,
}

thread_local! {
    /// Whether the checks of this thread record nothing, to measure what
    /// recording costs.
    static OFF: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `body` with no check it starts on this thread recording a node
/// fact, a verdict, or a dispatch: the facts of a check run here hold what
/// every check outputs, its checked edges ([`CheckResult::checked_edges`]),
/// the records of its declarations ([`Facts::signature`]), and which of them
/// an error leaves undecided ([`Facts::decided`], [`Facts::sound`]), and
/// [`Facts::nodes`] is empty.
pub fn without_facts<R>(body: impl FnOnce() -> R) -> R {
    let outer = OFF.with(|off| off.replace(true));
    let value = body();
    OFF.with(|off| off.set(outer));
    value
}

/// Whether the checks this thread starts record nothing but their checked
/// edges ([`without_facts`]).
pub(crate) fn off() -> bool {
    OFF.with(std::cell::Cell::get)
}

/// The number of checked edges the innermost recording of this thread holds.
pub(crate) fn edge_mark() -> usize {
    RECORDERS.with(|recorders| {
        recorders
            .borrow()
            .last()
            .map_or(0, |recorder| recorder.facts.edges.len())
    })
}

/// The checked edges the innermost recording of this thread took since it
/// held `mark` of them.
pub(crate) fn edges_since(mark: usize) -> Vec<CheckedEdge> {
    RECORDERS.with(|recorders| {
        recorders
            .borrow()
            .last()
            .and_then(|recorder| recorder.facts.edges.get(mark..))
            .map(<[CheckedEdge]>::to_vec)
            .unwrap_or_default()
    })
}

/// Hands the innermost recording of this thread `edges`, which a check of
/// the same bodies against the same declarations recorded
/// ([`super::session`]).
pub(crate) fn replay_edges(edges: &[CheckedEdge]) {
    if edges.is_empty() {
        return;
    }
    RECORDERS.with(|recorders| {
        if let Some(recorder) = recorders.borrow_mut().last_mut() {
            recorder.facts.edges.extend(edges.iter().cloned());
        }
    });
}

/// Opens the recording of one check.
pub(crate) fn begin() -> Recording {
    RECORDERS.with(|recorders| {
        let mut recorders = recorders.borrow_mut();
        let recorder = Recorder {
            off: OFF.with(std::cell::Cell::get),
            ..Recorder::default()
        };
        recorders.push(recorder);
        Recording {
            depth: recorders.len(),
        }
    })
}

impl Recording {
    /// Reads what the facts name from the built `program`: each function's
    /// and implementation's identity, each body's span, and the modules
    /// whose nodes are recorded.
    pub(crate) fn index(&self, program: &Program<'_>) {
        let tables = tables(program);
        RECORDERS.with(|recorders| {
            if let Some(recorder) = recorders.borrow_mut().get_mut(self.depth - 1) {
                // The tables name the checked edges, which every check
                // records; the rest only a recording of facts reads.
                recorder.tables = tables;
                if !recorder.recording() {
                    return;
                }
                let headers = std::mem::take(&mut recorder.headers);
                for (function, signature) in headers {
                    recorder.header(program, function, &signature);
                }
                recorder.declarations(program);
                recorder.slots(program);
            }
        });
    }

    /// Closes the recording once `diagnostics`, every diagnostic of the
    /// check, are known, `decided` those of them that reject nothing
    /// ([`super::CheckResult::decided`]), and `exact` those at whose site
    /// every fact is as written ([`super::recovers`]): every body ends
    /// ([`finish_body`]), each declaration [`broken`] finds loses every
    /// fact, and the facts are final. `resolution` is the resolution the
    /// check started from. Where each error lies and which declarations it
    /// leaves undecided are kept by every check, recording or not.
    pub(crate) fn finish(
        self,
        diagnostics: &[Diagnostic],
        decided: &[Diagnostic],
        exact: &[Diagnostic],
        resolution: &Resolution,
    ) -> Facts {
        let identities = RECORDERS.with(|recorders| {
            recorders
                .borrow()
                .get(self.depth - 1)
                .map(|recorder| {
                    recorder
                        .tables
                        .bodies
                        .iter()
                        .map(|body| body.identity.clone())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        for identity in identities {
            finish_body(&identity, diagnostics, decided);
        }
        finish_effects(diagnostics, decided);
        RECORDERS.with(|recorders| {
            let mut recorders = recorders.borrow_mut();
            let facts = recorders
                .get_mut(self.depth - 1)
                .map(|recorder| {
                    recorder.settle(diagnostics, exact, resolution);
                    std::mem::take(&mut recorder.facts)
                })
                .unwrap_or_default();
            recorders.truncate(self.depth - 1);
            facts
        })
    }
}

/// The local declarations of `resolution` that no fact of may be known, by
/// the rule of `docs/spec/05-tooling.md`, "Structural position and semantic
/// envelope": the status of a fact is the join of its own and of the facts
/// it is computed from, and the facts of a declaration are computed from its
/// own subtree and from the signatures of the declarations it refers to.
///
/// A declaration is broken when a resolution error (one of `resolution`'s
/// own diagnostics) lies in its own subtree, the innermost declaration that
/// holds the error: the checker cannot tell which of its facts rest on it.
/// A declaration's header is broken when any error of `diagnostics` lies in
/// it outside the body after `do` of `statements`, or in the header of a
/// declaration nested in it, or when it refers in its header to a
/// declaration whose header is broken. A declaration that refers anywhere
/// to one whose header is broken is broken as well: it reads that
/// signature. A body fault alone breaks no header, so the caller of a
/// rejected body keeps its facts. An error of `exact`, at whose site the
/// checker recorded every fact as written, breaks nothing
/// ([`super::recovers`]).
///
/// The second list is every declaration whose header is broken.
fn broken(
    resolution: &Resolution,
    diagnostics: &[Diagnostic],
    exact: &[Diagnostic],
    statements: &[NodeKey],
) -> (Vec<NodeKey>, Vec<NodeKey>) {
    let errors = diagnostics
        .iter()
        .filter(|diagnostic| super::recovers(diagnostic, exact))
        .collect::<Vec<_>>();
    if errors.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let declarations = resolution
        .declarations()
        .iter()
        .map(|declaration| {
            (
                declaration.source_id(),
                declaration.span(),
                declaration.identity().as_str(),
            )
        })
        .collect::<Vec<_>>();
    let innermost = |source_id: &str, span: ByteSpan, except: Option<usize>| {
        declarations
            .iter()
            .enumerate()
            .filter(|(at, (source, declared, _))| {
                Some(*at) != except
                    && *source == source_id
                    && declared.contains_span(span)
                    && except
                        .and_then(|except| declarations.get(except))
                        .is_none_or(|(_, inner, _)| declared.len() > inner.len())
            })
            .min_by_key(|(_, (_, declared, _))| declared.len())
            .map(|(at, _)| at)
    };
    let in_body = |at: usize, span: ByteSpan| {
        declarations
            .get(at)
            .is_some_and(|(source_id, declared, _)| {
                statements.iter().any(|body| {
                    body.source_id.as_ref() == *source_id
                        && declared.contains_span(body.span)
                        && body.span.contains_span(span)
                })
            })
    };
    let mut whole = vec![false; declarations.len()];
    let mut header = vec![false; declarations.len()];
    // A broken header breaks the header of each declaration it is nested in.
    let break_header = |mut at: usize, header: &mut Vec<bool>| loop {
        match header.get_mut(at) {
            Some(slot) if !*slot => *slot = true,
            _ => return,
        }
        let Some((source_id, span, _)) = declarations.get(at) else {
            return;
        };
        match innermost(source_id, *span, Some(at)) {
            Some(owner) => at = owner,
            None => return,
        }
    };
    let resolving = resolution.diagnostics();
    for error in errors {
        let Some(source_id) = error.source_id() else {
            continue;
        };
        let span = error.primary_span();
        let Some(at) = innermost(source_id, span, None) else {
            continue;
        };
        if resolving.contains(error)
            && let Some(slot) = whole.get_mut(at)
        {
            *slot = true;
        }
        if !in_body(at, span) {
            break_header(at, &mut header);
        }
    }
    let references = resolution
        .references()
        .iter()
        .filter_map(|reference| {
            let holder = innermost(reference.source_id(), reference.span(), None)?;
            let targets = declarations
                .iter()
                .enumerate()
                .filter(|(_, (_, _, identity))| *identity == reference.to().as_str())
                .map(|(at, _)| at)
                .collect::<Vec<_>>();
            Some((holder, reference.span(), targets))
        })
        .collect::<Vec<_>>();
    let mut changed = true;
    while changed {
        changed = false;
        for (holder, span, targets) in &references {
            if !targets
                .iter()
                .any(|target| header.get(*target).copied().unwrap_or(false))
            {
                continue;
            }
            if let Some(slot) = whole.get_mut(*holder)
                && !*slot
            {
                *slot = true;
                changed = true;
            }
            if !in_body(*holder, *span) && !header.get(*holder).copied().unwrap_or(true)
            {
                break_header(*holder, &mut header);
                changed = true;
            }
        }
    }
    let keys = |marks: Vec<bool>| {
        declarations
            .iter()
            .zip(marks)
            .filter(|(_, marked)| *marked)
            .map(|((source_id, span, _), _)| {
                NodeKey::new(&Arc::from(*source_id), *span)
            })
            .collect()
    };
    (keys(whole), keys(header))
}

impl Drop for Recording {
    fn drop(&mut self) {
        RECORDERS.with(|recorders| {
            if let Ok(mut recorders) = recorders.try_borrow_mut() {
                recorders.truncate(self.depth.saturating_sub(1));
            }
        });
    }
}

/// The tables of `program`.
fn tables(program: &Program<'_>) -> Tables {
    let functions = program
        .functions
        .iter()
        .map(|data| Function {
            identity: data.identity.clone(),
            role: if data.contract.is_some() {
                Role::Default
            } else if data.implements.is_some() {
                Role::Member
            } else {
                Role::Plain
            },
            proc: super::effects::procs::identity_kind(&data.view) == "@proc",
        })
        .collect();
    let implementations = program
        .impls
        .iter()
        .map(|data| implementation_identity(program, data.module, data.head))
        .collect();
    let interfaces = (0..program.interfaces.len())
        .map(|index| program.interface_identity(index))
        .collect();
    let interface_members = program
        .interfaces
        .iter()
        .enumerate()
        .map(|(index, data)| {
            data.members
                .iter()
                .filter_map(|member| {
                    let identity = member_identity(program, index, &member.name)?;
                    Some((member.name.clone(), identity))
                })
                .collect()
        })
        .collect();
    let destinations = program
        .interfaces
        .iter()
        .enumerate()
        .flat_map(|(index, data)| {
            data.members
                .iter()
                .filter(|member| member.receiver.is_none())
                .map(move |member| (index, member.name.clone()))
        })
        .collect();
    let source = |module: usize| {
        program
            .modules
            .get(module)
            .map(|data| Arc::clone(&data.source_id))
    };
    let mut bodies = Vec::new();
    for data in &program.functions {
        if let Some(source_id) = source(data.module) {
            bodies.push(Body {
                source_id,
                span: data.view.construct().span(),
                identity: Arc::from(data.identity.as_str()),
            });
        }
    }
    for data in &program.values {
        if let Some(source_id) = source(data.module) {
            bodies.push(Body {
                source_id,
                span: data.view.node().span(),
                identity: Arc::from(data.identity.as_str()),
            });
        }
    }
    for data in &program.types {
        if data.view.is_some()
            && let Some(source_id) = source(data.module)
        {
            bodies.push(Body {
                source_id,
                span: data.origin,
                identity: Arc::from(data.identity.as_str()),
            });
        }
    }
    // A test is a body too: a choice made in it is an edge from the test.
    for data in &program.tests {
        if let (Some(source_id), Some(module)) =
            (source(data.module), program.modules.get(data.module))
        {
            bodies.push(Body {
                source_id,
                span: data.view.node().span(),
                identity: Arc::from(
                    program
                        .identity_of(
                            &module.path,
                            module.embedded,
                            "",
                            "@test",
                            &data.name,
                        )
                        .as_str(),
                ),
            });
        }
    }
    let local = program
        .modules
        .iter()
        .filter(|data| !data.embedded)
        .map(|data| Arc::clone(&data.source_id))
        .collect();
    let own = |module: usize| source(module).filter(|_| local_module(program, module));
    let statements = program
        .functions
        .iter()
        .filter_map(|data| Some((own(data.module)?, data.view.body()?)))
        .chain(
            program
                .tests
                .iter()
                .filter_map(|data| Some((own(data.module)?, data.view.body()?))),
        )
        .map(|(source_id, body)| NodeKey::new(&source_id, body.node().span()))
        .collect();
    let mut by_source: BTreeMap<Arc<str>, Vec<usize>> = BTreeMap::new();
    for (at, body) in bodies.iter().enumerate() {
        by_source
            .entry(Arc::clone(&body.source_id))
            .or_default()
            .push(at);
    }
    Tables {
        functions,
        implementations,
        interfaces,
        interface_members,
        destinations,
        bodies,
        by_source,
        local,
        statements,
    }
}

/// The identity of the `impl` block whose head is `head` in `module`: the
/// one derivation of [`Program::implementation_identity`], over the type or
/// interface it is nested in and the block's name.
fn implementation_identity(
    program: &Program<'_>,
    module: usize,
    head: ByteSpan,
) -> String {
    let within =
        |span: ByteSpan| span.start() <= head.start() && head.end() <= span.end();
    let text = program
        .modules
        .get(module)
        .and_then(|data| data.text)
        .unwrap_or_default();
    let hosts = program
        .types
        .iter()
        .filter(|data| data.module == module && within(data.origin))
        .filter_map(|data| Some((data.name.clone(), data.view?.impls())))
        .chain(
            program
                .interfaces
                .iter()
                .filter(|data| data.module == module && within(data.view.node().span()))
                .map(|data| (data.name.clone(), data.view.impls())),
        );
    for (host, blocks) in hosts {
        if let Some(block) =
            blocks.into_iter().find(|block| within(block.node().span()))
        {
            let name = super::interfaces::block_name(&block, text);
            return program.implementation_identity(module, &host, &name);
        }
    }
    String::new()
}

/// The innermost declaration of `tables` whose body or header holds `key`.
fn enclosing<'t>(tables: &'t Tables, key: &NodeKey) -> Option<&'t Body> {
    tables
        .by_source
        .get(&key.source_id)
        .into_iter()
        .flatten()
        .filter_map(|at| tables.bodies.get(*at))
        .filter(|body| {
            body.span.start() <= key.span.start() && key.span.end() <= body.span.end()
        })
        .min_by_key(|body| body.span.end() - body.span.start())
}

impl Recorder {
    /// Whether this recording records.
    const fn recording(&self) -> bool {
        !self.off
    }

    /// Settles the facts once `diagnostics`, every diagnostic of the check,
    /// are known: keeps where each local error lies and the node of every
    /// local declaration of `resolution`, gives each member and case name
    /// where it is declared its role and the identity of the innermost
    /// declaration of `resolution` it names, and empties every fact of each
    /// declaration [`broken`] finds, its body's rows and verdict included.
    fn settle(
        &mut self,
        diagnostics: &[Diagnostic],
        exact: &[Diagnostic],
        resolution: &Resolution,
    ) {
        for (key, name) in std::mem::take(&mut self.names) {
            let identity = resolution
                .declarations()
                .iter()
                .filter(|declaration| {
                    declaration.source_id() == key.source_id.as_ref()
                        && declaration.span().contains_span(key.span)
                        && declaration.anchor().name() == name
                })
                .min_by_key(|declaration| {
                    declaration
                        .span()
                        .end()
                        .saturating_sub(declaration.span().start())
                })
                .map(|declaration| declaration.identity().as_str().to_owned());
            let fact = self.node(key);
            fact.role = Fact::exact(NodeRole::Declaration);
            fact.context = Fact::exact(NodeContext::Module);
            fact.identity = identity.map_or_else(Fact::unavailable, |identity| {
                Fact::exact(Identity::Declaration(identity))
            });
        }
        let (broken, headers) =
            broken(resolution, diagnostics, exact, &self.tables.statements);
        self.facts.headers = headers;
        self.facts.faults = diagnostics
            .iter()
            .filter(|diagnostic| super::recovers(diagnostic, exact))
            .filter_map(|diagnostic| {
                let source_id = diagnostic.source_id()?;
                self.local(source_id).then(|| {
                    NodeKey::new(&Arc::from(source_id), diagnostic.primary_span())
                })
            })
            .collect();
        self.facts.declarations = resolution
            .declarations()
            .iter()
            .map(|declaration| {
                NodeKey::new(&Arc::from(declaration.source_id()), declaration.span())
            })
            .collect();
        let within = |key: &NodeKey| {
            broken.iter().any(|broken| {
                broken.source_id == key.source_id && broken.span.contains_span(key.span)
            })
        };
        for (key, fact) in &mut self.facts.nodes {
            if within(key) {
                *fact = NodeFact {
                    enclosing: fact.enclosing.take(),
                    ..NodeFact::default()
                };
            }
        }
        for body in &mut self.facts.effects {
            if within(&NodeKey::new(&body.source_id, body.span)) {
                body.ceiling = Fact::unavailable();
                body.performed = Fact::unavailable();
                body.witnesses = Fact::unavailable();
                body.awaits = Fact::unavailable();
            }
        }
        for body in &self.tables.bodies {
            if within(&NodeKey::new(&body.source_id, body.span)) {
                self.facts
                    .verdicts
                    .insert(body.identity.to_string(), BodyVerdict::Rejected);
            }
        }
        self.facts.broken = broken;
    }

    /// Whether the nodes of `source_id` are recorded.
    fn local(&self, source_id: &str) -> bool {
        self.tables
            .local
            .iter()
            .any(|local| local.as_ref() == source_id)
    }

    /// The innermost declaration whose body or header holds `key`.
    fn enclosing(&self, key: &NodeKey) -> Option<&Body> {
        enclosing(&self.tables, key)
    }

    /// The program index of the function and of the module value at each
    /// layout index of `layout`.
    fn inverse(&mut self, layout: &Layout) -> (&[Option<usize>], &[Option<usize>]) {
        let address = std::ptr::from_ref(layout) as usize;
        if self
            .inverse
            .as_ref()
            .is_none_or(|(cached, _, _)| *cached != address)
        {
            let invert = |indices: &[Option<usize>]| {
                let mut inverse =
                    vec![None; indices.iter().flatten().max().map_or(0, |max| max + 1)];
                for (program, layout) in indices.iter().enumerate() {
                    if let Some(slot) =
                        layout.and_then(|layout| inverse.get_mut(layout))
                    {
                        *slot = Some(program);
                    }
                }
                inverse
            };
            self.inverse =
                Some((address, invert(&layout.functions), invert(&layout.globals)));
        }
        self.inverse
            .as_ref()
            .map_or((&[], &[]), |(_, functions, globals)| {
                (functions.as_slice(), globals.as_slice())
            })
    }

    /// The fact of the node `key`, created once.
    fn node(&mut self, key: NodeKey) -> &mut NodeFact {
        match self.facts.nodes.entry(key) {
            std::collections::btree_map::Entry::Occupied(fact) => fact.into_mut(),
            std::collections::btree_map::Entry::Vacant(vacant) => {
                let enclosing = enclosing(&self.tables, vacant.key())
                    .map(|body| Arc::clone(&body.identity));
                vacant.insert(NodeFact {
                    enclosing,
                    ..NodeFact::default()
                })
            }
        }
    }

    /// Records the header of `function`.
    fn header(&mut self, program: &Program<'_>, function: usize, signature: &FnType) {
        let Some(data) = program.functions.get(function) else {
            return;
        };
        let Some(module) = program.modules.get(data.module) else {
            return;
        };
        if module.embedded {
            return;
        }
        let Some(name) = data.view.name() else {
            return;
        };
        let key = NodeKey::new(&module.source_id, name.span());
        let identity = data.identity.clone();
        let observed =
            super::effects::procs::callable_type(program, data, signature.clone());
        let fact = self.node(key);
        fact.role = Fact::exact(NodeRole::Declaration);
        fact.context = Fact::exact(NodeContext::Module);
        fact.identity = Fact::exact(Identity::Declaration(identity));
        fact.observed = Fact::exact(observed);
    }

    /// Records the name of every local type, interface, and module value as
    /// the declaration it introduces; a module value's written type is its
    /// observed type.
    fn declarations(&mut self, program: &Program<'_>) {
        let local = |module: usize| {
            program
                .modules
                .get(module)
                .filter(|data| !data.embedded)
                .map(|data| Arc::clone(&data.source_id))
        };
        let mut named = Vec::new();
        for data in &program.types {
            if let (Some(source_id), Some(name)) =
                (local(data.module), data.view.and_then(|v| v.name()))
            {
                named.push((source_id, name.span(), data.identity.clone(), None));
            }
        }
        for (index, data) in program.interfaces.iter().enumerate() {
            if let (Some(source_id), Some(name), Some(identity)) = (
                local(data.module),
                data.view.name(),
                program.interface_identity(index),
            ) {
                named.push((source_id, name.span(), identity, None));
            }
        }
        for data in &program.values {
            if let (Some(source_id), Some(name)) =
                (local(data.module), data.view.name())
            {
                named.push((
                    source_id,
                    name.span(),
                    data.identity.clone(),
                    data.ty.clone(),
                ));
            }
        }
        for (source_id, span, identity, ty) in named {
            let fact = self.node(NodeKey::new(&source_id, span));
            fact.role = Fact::exact(NodeRole::Declaration);
            fact.context = Fact::exact(NodeContext::Module);
            fact.identity = Fact::exact(Identity::Declaration(identity));
            if let Some(ty) = ty {
                fact.observed = Fact::exact(ty);
            }
        }
    }
}

/// One part of a body still to walk for its grammar slots, with the
/// context the slot that holds it gives.
enum Slot<'a> {
    /// An expression.
    Expr(Expr<'a>, NodeContext),
    /// A sequence of statements.
    Body(Statements<'a>, NodeContext),
    /// A callable: its labelled defaults, guards, and body.
    Callable(Callable<'a>, NodeContext),
    /// A pattern, whose discards and binders it holds.
    Pattern(Pattern<'a>, NodeContext),
    /// A type expression, whose names refer to declarations.
    Type(TypeExpr<'a>, NodeContext),
    /// A row, whose entries refer to interfaces.
    Row(Row<'a>, NodeContext),
    /// A path in a type position or a row.
    Name(Path<'a>, NodeContext),
}

impl Recorder {
    /// Records the role and the context of every expression of the local
    /// modules from its grammar slot, whatever the checker finds of it, and
    /// the path of every import as an entity reference. The innermost slot
    /// decides the context: an argument of a call in a `return` is an
    /// argument. The walk keeps its own stack, so its depth on the host
    /// stack does not grow with the source's.
    fn slots(&mut self, program: &Program<'_>) {
        for module in &program.modules {
            if module.embedded {
                continue;
            }
            let source_id = Arc::clone(&module.source_id);
            if let Some(view) = &module.view {
                for used in view.uses() {
                    if let Some(locator) = used.locator() {
                        let fact = self.node(NodeKey::new(&source_id, locator.span()));
                        fact.role = Fact::exact(NodeRole::EntityReference);
                        fact.context = Fact::exact(NodeContext::Module);
                    }
                }
            }
            let index = program
                .modules
                .iter()
                .position(|data| data.source_id == source_id);
            let mut roots = Vec::new();
            if let Some(view) = &module.view {
                self.declaration_roots(program, index, &source_id, view, &mut roots);
            }
            for data in &program.values {
                if Some(data.module) == index
                    && let Some(value) = data.view.value()
                {
                    roots.push((
                        Slot::Expr(value, NodeContext::Initializer),
                        TypeScope::default(),
                    ));
                }
            }
            for (root, scope) in roots {
                self.walk(program, index, &source_id, root, &scope);
            }
        }
    }

    /// Walks the slot `root` of the module at `index` and every slot it
    /// holds, the type parameters and the `Self` of `scope` in scope.
    fn walk<'a>(
        &mut self,
        program: &Program<'_>,
        index: Option<usize>,
        source_id: &Arc<str>,
        root: Slot<'a>,
        scope: &TypeScope,
    ) {
        let mut walk = vec![root];
        while let Some(slot) = walk.pop() {
            match slot {
                Slot::Callable(callable, context) => {
                    for (pattern, written) in callable.takes() {
                        walk.push(Slot::Type(written, NodeContext::Parameter));
                        walk.push(Slot::Pattern(pattern, NodeContext::Parameter));
                    }
                    for (name, written, default) in callable.labelled() {
                        self.node(NodeKey::new(source_id, name.span())).context =
                            Fact::exact(NodeContext::Parameter);
                        walk.push(Slot::Type(written, NodeContext::Parameter));
                        walk.push(Slot::Expr(default, NodeContext::Parameter));
                    }
                    if let Some((name, written)) = callable.result() {
                        let span = name.span();
                        let fact = self.node(NodeKey::new(source_id, span));
                        fact.role = Fact::exact(NodeRole::LocalBinding);
                        fact.identity = Fact::exact(Identity::binder(source_id, span));
                        fact.context = Fact::exact(NodeContext::Result);
                        walk.push(Slot::Type(written, NodeContext::Result));
                    }
                    if let Some(row) = callable.performs() {
                        let header = if callable.is_anonymous() {
                            NodeContext::AnonymousFunction
                        } else {
                            NodeContext::Module
                        };
                        walk.push(Slot::Row(row, header));
                    }
                    if let Some(given) = callable.given() {
                        let header = if callable.is_anonymous() {
                            NodeContext::AnonymousFunction
                        } else {
                            NodeContext::Module
                        };
                        let params =
                            scope
                                .params
                                .iter()
                                .cloned()
                                .chain(callable.params().into_iter().map(|param| {
                                    (param.text().to_owned(), param.span())
                                }))
                                .collect::<Vec<_>>();
                        for (param, bound) in given.entries() {
                            self.given_param(source_id, &param, &params, header);
                            walk.push(Slot::Type(bound, header));
                        }
                    }
                    for guard in callable
                        .preconditions()
                        .into_iter()
                        .chain(callable.ensures())
                    {
                        walk.extend(guard.predicate().map(|predicate| {
                            Slot::Expr(predicate, NodeContext::ContractPredicate)
                        }));
                        walk.extend(guard.consequence().map(|consequence| {
                            Slot::Expr(consequence, NodeContext::ContractConsequence)
                        }));
                    }
                    walk.extend(callable.body().map(|body| Slot::Body(body, context)));
                }
                Slot::Body(body, context) => {
                    for statement in body.statements() {
                        match statement {
                            Statement::Let(binding) => {
                                push_let(&mut walk, &binding, context)
                            }
                            Statement::Expr(expr) => {
                                walk.push(Slot::Expr(expr, context))
                            }
                        }
                    }
                }
                Slot::Expr(expr, context) => {
                    let key = NodeKey::new(source_id, super::expr::expr_span(&expr));
                    let role = role(&expr);
                    let fact = self.node(key);
                    if let Some(role) = role {
                        fact.role = Fact::exact(role);
                    }
                    fact.context = Fact::exact(context);
                    push_children(&mut walk, &expr, context);
                }
                Slot::Type(written, context) => {
                    written_type(written, context, &mut walk);
                }
                Slot::Name(path, context) => {
                    self.named_path(program, index, source_id, &path, context, scope);
                }
                Slot::Row(row, context) => {
                    walk.extend(
                        row.paths()
                            .into_iter()
                            .map(|path| Slot::Name(path, context)),
                    );
                }
                Slot::Pattern(pattern, context) => match pattern.form() {
                    PatternForm::Discard => {
                        let key = NodeKey::new(source_id, pattern.node().span());
                        let fact = self.node(key);
                        fact.role = Fact::exact(NodeRole::Discard);
                        fact.context = Fact::exact(context);
                    }
                    PatternForm::Apply {
                        positional,
                        labelled,
                        ..
                    } => walk.extend(
                        positional
                            .into_iter()
                            .chain(labelled.into_iter().map(|(_, pattern)| pattern))
                            .map(|pattern| Slot::Pattern(pattern, context)),
                    ),
                    PatternForm::Tuple(items) | PatternForm::List(items) => {
                        walk.extend(
                            items
                                .into_iter()
                                .map(|pattern| Slot::Pattern(pattern, context)),
                        );
                    }
                    PatternForm::Record(fields) => walk.extend(
                        fields
                            .into_iter()
                            .map(|(_, pattern)| Slot::Pattern(pattern, context)),
                    ),
                    PatternForm::Path(path) => {
                        if let [name] = path.segments().as_slice() {
                            self.node(NodeKey::new(source_id, name.span())).context =
                                Fact::exact(context);
                        }
                    }
                    PatternForm::Literal(_) => {
                        let key = NodeKey::new(source_id, pattern.node().span());
                        let fact = self.node(key);
                        fact.role = Fact::exact(NodeRole::Literal);
                        fact.context = Fact::exact(context);
                    }
                },
            }
        }
    }

    /// The slots of the declarations of `view`, the module at `index`, each
    /// with the type parameters and the `Self` in scope in it; the name of
    /// each type parameter is recorded as its binder.
    fn declaration_roots<'a>(
        &mut self,
        program: &Program<'_>,
        index: Option<usize>,
        source_id: &Arc<str>,
        view: &Module<'a>,
        roots: &mut Vec<(Slot<'a>, TypeScope)>,
    ) {
        for declaration in view.declarations() {
            match declaration {
                Declaration::Fn(callable) | Declaration::Proc(callable) => {
                    self.callable_root(
                        source_id,
                        callable,
                        &TypeScope::default(),
                        roots,
                    );
                }
                Declaration::Type(decl) => {
                    let host = decl.name().and_then(|name| {
                        program.types.iter().position(|data| {
                            Some(data.module) == index && data.name == name.text()
                        })
                    });
                    let scope = TypeScope {
                        params: self.type_binders(source_id, decl.params()),
                        self_bound: host.map(Bound::Type),
                        associated: Vec::new(),
                    };
                    self.given_roots(source_id, decl.given(), &scope, roots);
                    let mut written = Vec::new();
                    match decl.body() {
                        Some(TypeBody::Of(of)) => written.push(of),
                        Some(TypeBody::Cases(cases)) => {
                            for case in cases {
                                if let Some(name) = case.name() {
                                    self.declared_name(source_id, &name);
                                }
                                written.extend(case.positional());
                                written.extend(
                                    case.fields()
                                        .unwrap_or_default()
                                        .into_iter()
                                        .map(|(_, field)| field),
                                );
                            }
                        }
                        Some(TypeBody::Intrinsic(_)) | None => {}
                    }
                    roots.extend(written.into_iter().map(|written| {
                        (Slot::Type(written, NodeContext::Module), scope.clone())
                    }));
                    if let Some(invariant) = decl.invariant() {
                        roots.extend(invariant.predicate().map(|predicate| {
                            (
                                Slot::Expr(predicate, NodeContext::ContractPredicate),
                                scope.clone(),
                            )
                        }));
                        roots.extend(invariant.consequence().map(|consequence| {
                            (
                                Slot::Expr(
                                    consequence,
                                    NodeContext::ContractConsequence,
                                ),
                                scope.clone(),
                            )
                        }));
                    }
                    for member in decl.members() {
                        if let Some(name) = member.name() {
                            self.declared_name(source_id, &name);
                        }
                        self.callable_root(source_id, member, &scope, roots);
                    }
                    for block in decl.impls() {
                        self.impl_roots(
                            program, index, source_id, block, &scope, None, roots,
                        );
                    }
                }
                Declaration::Interface(decl) => {
                    let host = decl.name().and_then(|name| {
                        program.interfaces.iter().position(|data| {
                            Some(data.module) == index && data.name == name.text()
                        })
                    });
                    let scope = TypeScope {
                        params: self.type_binders(source_id, decl.params()),
                        self_bound: host.map(Bound::Interface),
                        associated: host
                            .map(|host| associated_types(program, host))
                            .unwrap_or_default(),
                    };
                    for assoc in decl.assoc_types() {
                        let Some(name) = assoc.name() else {
                            continue;
                        };
                        let identity = scope
                            .associated
                            .iter()
                            .find(|(associated, _)| associated == name.text())
                            .map(|(_, identity)| identity.clone());
                        let fact = self.node(NodeKey::new(source_id, name.span()));
                        fact.role = Fact::exact(NodeRole::Declaration);
                        fact.context = Fact::exact(NodeContext::Module);
                        fact.identity = identity
                            .map_or_else(Fact::unavailable, |identity| {
                                Fact::exact(Identity::Declaration(identity))
                            });
                    }
                    self.given_roots(source_id, decl.given(), &scope, roots);
                    for member in decl.members() {
                        if let Some(name) = member.name() {
                            self.declared_name(source_id, &name);
                        }
                        self.callable_root(source_id, member, &scope, roots);
                    }
                    for block in decl.impls() {
                        self.impl_roots(
                            program, index, source_id, block, &scope, host, roots,
                        );
                    }
                }
                Declaration::Use(_) | Declaration::Let(_) | Declaration::Test(_) => {}
            }
        }
    }

    /// The slot of the named callable `callable`, declared in `host`: its
    /// own type parameters join the host's.
    fn callable_root<'a>(
        &mut self,
        source_id: &Arc<str>,
        callable: Callable<'a>,
        host: &TypeScope,
        roots: &mut Vec<(Slot<'a>, TypeScope)>,
    ) {
        let context = if super::effects::procs::identity_kind(&callable) == "@proc" {
            NodeContext::Proc
        } else {
            NodeContext::Function
        };
        let mut scope = host.clone();
        scope
            .params
            .extend(self.type_binders(source_id, callable.params()));
        roots.push((Slot::Callable(callable, context), scope));
    }

    /// The slots of the `impl` block `block` of the module at `module`,
    /// nested in `host`: its target and its members. In the `impl` of a
    /// type, the target is the interface implemented, whose associated types
    /// its members name. In the `impl` of the interface at `interface`, the
    /// target is the type implemented for, and `Self` names it as the target
    /// names it: a type with no declaration is a reference with no identity.
    #[expect(
        clippy::too_many_arguments,
        reason = "the walk's state and the block's host, each read once"
    )]
    fn impl_roots<'a>(
        &mut self,
        program: &Program<'_>,
        module: Option<usize>,
        source_id: &Arc<str>,
        block: Impl<'a>,
        host: &TypeScope,
        interface: Option<usize>,
        roots: &mut Vec<(Slot<'a>, TypeScope)>,
    ) {
        let target = block.target();
        let named = target.and_then(|target| match target.form() {
            Some(TypeForm::Path { path, .. }) => {
                Some(module.and_then(|module| path_bound(program, module, &path)))
            }
            _ => None,
        });
        let mut scope = host.clone();
        if interface.is_some() {
            scope.self_bound = Some(named.flatten().unwrap_or(Bound::Declared(None)));
        } else if let Some(Some(Bound::Interface(implemented))) = named {
            scope.associated = associated_types(program, implemented);
        }
        if let Some(target) = target {
            roots.push((Slot::Type(target, NodeContext::Module), host.clone()));
        }
        for member in block.members() {
            if let Some(name) = member.name() {
                self.declared_name(source_id, &name);
            }
            self.callable_root(source_id, member, &scope, roots);
        }
    }

    /// Keeps `name`, the name of a member or a case where it is declared,
    /// for [`Self::settle`] to give it its role and identity.
    fn declared_name(&mut self, source_id: &Arc<str>, name: &Ident<'_>) {
        self.names
            .push((NodeKey::new(source_id, name.span()), name.text().to_owned()));
    }

    /// The slots of the `given` section `given` of a declaration whose scope
    /// is `scope`: each entry's parameter is recorded as a use of the type
    /// parameter it names, in the header's context, and its bound is a type
    /// position.
    fn given_roots<'a>(
        &mut self,
        source_id: &Arc<str>,
        given: Option<Given<'a>>,
        scope: &TypeScope,
        roots: &mut Vec<(Slot<'a>, TypeScope)>,
    ) {
        for (param, bound) in given.map(|given| given.entries()).unwrap_or_default() {
            self.given_param(source_id, &param, &scope.params, NodeContext::Module);
            roots.push((Slot::Type(bound, NodeContext::Module), scope.clone()));
        }
    }

    /// Records the parameter `param` of a `given` entry, written in
    /// `context`, as a use of the type parameter of `params` it names; a
    /// name no parameter has is not recorded.
    fn given_param(
        &mut self,
        source_id: &Arc<str>,
        param: &Ident<'_>,
        params: &[(String, ByteSpan)],
        context: NodeContext,
    ) {
        let Some((_, binder)) =
            params.iter().rev().find(|(name, _)| name == param.text())
        else {
            return;
        };
        let fact = self.node(NodeKey::new(source_id, param.span()));
        fact.role = Fact::exact(NodeRole::LocalBinding);
        fact.identity = Fact::exact(Identity::binder(source_id, *binder));
        fact.context = Fact::exact(context);
    }

    /// Records the name of each type parameter of `params` as its binder,
    /// in the context of the header that declares it, and returns each
    /// name with its span.
    fn type_binders(
        &mut self,
        source_id: &Arc<str>,
        params: Vec<Ident<'_>>,
    ) -> Vec<(String, ByteSpan)> {
        params
            .into_iter()
            .map(|param| {
                let span = param.span();
                let fact = self.node(NodeKey::new(source_id, span));
                fact.role = Fact::exact(NodeRole::LocalBinding);
                fact.identity = Fact::exact(Identity::binder(source_id, span));
                fact.context = Fact::exact(NodeContext::Module);
                (param.text().to_owned(), span)
            })
            .collect()
    }
}

/// The type parameters a declaration's header and body may name, each with
/// the span of the name that declares it, the host's first; what `Self`
/// names there; and the associated types named by their bare names there,
/// each with its identity: an interface's own, in its members and its
/// `impl` blocks, and the implemented interface's, in a type's `impl`.
#[derive(Clone, Debug, Default)]
struct TypeScope {
    params: Vec<(String, ByteSpan)>,
    self_bound: Option<Bound>,
    associated: Vec<(String, String)>,
}

/// The associated types of the interface at `interface`, each with its
/// identity, in declaration order.
fn associated_types(program: &Program<'_>, interface: usize) -> Vec<(String, String)> {
    let Some(data) = program.interfaces.get(interface) else {
        return Vec::new();
    };
    let Some(module) = program.modules.get(data.module) else {
        return Vec::new();
    };
    data.associated
        .iter()
        .map(|(name, _)| {
            let identity = program.identity_of(
                &module.path,
                module.embedded,
                &data.name,
                "@associatedType",
                name,
            );
            (name.clone(), identity)
        })
        .collect()
}

/// Pushes the paths of the type expression `written`, each in `context`,
/// and the types and rows it nests.
fn written_type<'a>(
    written: TypeExpr<'a>,
    context: NodeContext,
    walk: &mut Vec<Slot<'a>>,
) {
    let Some(form) = written.form() else {
        return;
    };
    let nested = |types: Vec<TypeExpr<'a>>| {
        types
            .into_iter()
            .map(move |written| Slot::Type(written, context))
    };
    match form {
        TypeForm::Path {
            path,
            positional,
            labelled,
        } => {
            walk.push(Slot::Name(path, context));
            walk.extend(nested(positional));
            walk.extend(nested(labelled.into_iter().map(|(_, ty)| ty).collect()));
        }
        TypeForm::Atom(_) => {}
        TypeForm::Tuple(items) => walk.extend(nested(items)),
        TypeForm::Record(fields) | TypeForm::Enum(fields) => {
            walk.extend(nested(fields.into_iter().map(|(_, ty)| ty).collect()));
        }
        TypeForm::Fn { inputs, result } => {
            walk.extend(nested(inputs.positional()));
            walk.extend(nested(
                inputs.labelled().into_iter().map(|(_, ty)| ty).collect(),
            ));
            walk.push(Slot::Type(result, context));
        }
        TypeForm::Proc {
            inputs,
            result,
            row,
        } => {
            walk.extend(nested(inputs.positional()));
            walk.extend(nested(
                inputs.labelled().into_iter().map(|(_, ty)| ty).collect(),
            ));
            walk.push(Slot::Type(result, context));
            walk.extend(row.map(|row| Slot::Row(row, context)));
        }
        TypeForm::Intent { result, row } => {
            walk.push(Slot::Type(result, context));
            walk.extend(row.map(|row| Slot::Row(row, context)));
        }
    }
}

impl Recorder {
    /// Records the path `path` of a type position or a row of the module at
    /// `module`, in `context`, as what it binds to: `Self` and a type
    /// parameter of `scope`, then the module scope. A name none of them
    /// holds, such as an associated type, is not recorded.
    fn named_path(
        &mut self,
        program: &Program<'_>,
        module: Option<usize>,
        source_id: &Arc<str>,
        path: &Path<'_>,
        context: NodeContext,
        scope: &TypeScope,
    ) {
        let segments = path.segments();
        let lexical = match segments.as_slice() {
            [name] if name.text() == "Self" => scope.self_bound.clone(),
            [name] => scope
                .params
                .iter()
                .find(|(param, _)| param == name.text())
                .map(|(_, binder)| Bound::Local(Some(*binder)))
                .or_else(|| {
                    scope
                        .associated
                        .iter()
                        .find(|(associated, _)| associated == name.text())
                        .map(|(_, identity)| Bound::Declared(Some(identity.clone())))
                }),
            _ => None,
        };
        let Some(bound) = lexical
            .or_else(|| module.and_then(|module| path_bound(program, module, path)))
        else {
            return;
        };
        let (role, identity) = bound_fact(program, source_id, &bound);
        let fact = self.node(NodeKey::new(source_id, path.node().span()));
        fact.role = Fact::exact(role);
        fact.identity = identity;
        fact.context = Fact::exact(context);
    }
}

/// Pushes the parts of the `let` statement `binding`, written in
/// `context`: its pattern, its initializer, and its fallback.
fn push_let<'a>(walk: &mut Vec<Slot<'a>>, binding: &Let<'a>, context: NodeContext) {
    walk.extend(
        binding
            .pattern()
            .map(|pattern| Slot::Pattern(pattern, context)),
    );
    walk.extend(
        binding
            .written_type()
            .map(|written| Slot::Type(written, context)),
    );
    walk.extend(
        binding
            .fallback()
            .map(|fallback| Slot::Body(fallback, NodeContext::LetElseFallback)),
    );
    walk.extend(
        binding
            .value()
            .map(|value| Slot::Expr(value, NodeContext::LetValue)),
    );
}

/// Pushes the sub-expressions and bodies of `expr`, which is in `context`,
/// each with the context of its slot.
fn push_children<'a>(walk: &mut Vec<Slot<'a>>, expr: &Expr<'a>, context: NodeContext) {
    let postfix = match expr.form() {
        ExprForm::Return(operand) => {
            walk.push(Slot::Expr(operand, NodeContext::ReturnOperand));
            return;
        }
        ExprForm::Try(operand) | ExprForm::Await(operand) => {
            walk.push(Slot::Expr(operand, context));
            return;
        }
        ExprForm::Let(binding) => {
            push_let(walk, &binding, context);
            return;
        }
        ExprForm::Postfix(postfix) => postfix,
    };
    for suffix in postfix.suffixes().into_iter().rev() {
        if let Suffix::Call(arguments) = suffix {
            for argument in arguments.into_iter().rev() {
                walk.push(Slot::Expr(argument.value, NodeContext::Argument));
            }
        }
    }
    let Some(primary) = postfix.primary() else {
        return;
    };
    match primary {
        Primary::Constant(..)
        | Primary::Anonymous(_)
        | Primary::Name(_)
        | Primary::Literal(_) => {}
        Primary::Tuple(items) | Primary::List(items) => {
            walk.extend(
                items
                    .into_iter()
                    .rev()
                    .map(|item| Slot::Expr(item, context)),
            );
        }
        Primary::Record(fields) => {
            walk.extend(
                fields
                    .into_iter()
                    .rev()
                    .map(|(_, value)| Slot::Expr(value, context)),
            );
        }
        Primary::Dict(entries) => {
            for (key, value) in entries.into_iter().rev() {
                walk.push(Slot::Expr(value, context));
                walk.push(Slot::Expr(key, context));
            }
        }
        Primary::If(conditional) => {
            walk.extend(
                conditional
                    .else_body()
                    .map(|body| Slot::Body(body, NodeContext::Branch)),
            );
            for (condition, body) in conditional.branches().into_iter().rev() {
                walk.push(Slot::Body(body, NodeContext::Branch));
                walk.push(Slot::Expr(condition, context));
            }
        }
        Primary::Match(choice) => {
            for arm in choice.arms().into_iter().rev() {
                walk.extend(
                    arm.body().map(|body| Slot::Body(body, NodeContext::Branch)),
                );
                walk.extend(
                    arm.guard()
                        .map(|guard| Slot::Expr(guard, NodeContext::Branch)),
                );
                walk.extend(
                    arm.pattern()
                        .map(|pattern| Slot::Pattern(pattern, NodeContext::Branch)),
                );
            }
            walk.extend(choice.subject().map(|subject| Slot::Expr(subject, context)));
        }
        Primary::Operand(expr) => walk.push(Slot::Expr(expr, context)),
        Primary::Do(block) => {
            walk.extend(block.body().map(|body| Slot::Body(body, context)))
        }
        Primary::Callable(callable) => {
            walk.push(Slot::Callable(callable, NodeContext::AnonymousFunction));
        }
    }
}

/// The role of an expression from its grammar slot, when the slot names
/// one: a literal, an atom written as a value, or an application. `None`
/// for the forms whose role the chapter does not name.
pub(crate) fn role(expr: &Expr<'_>) -> Option<NodeRole> {
    let ExprForm::Postfix(postfix) = expr.form() else {
        return None;
    };
    if postfix.suffixes().last().is_some() {
        return Some(NodeRole::Application);
    }
    match postfix.primary()? {
        Primary::Literal(node) if node.kind() == SyntaxKind::Atom => {
            Some(NodeRole::AtomValue)
        }
        Primary::Literal(_) => Some(NodeRole::Literal),
        _ => None,
    }
}

/// What the checker knows of an expression once its type is final.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ExprInputs<'i, 'p> {
    /// The program the expression is checked in.
    pub(crate) program: &'i Program<'p>,
    /// The layout its nodes index.
    pub(crate) layout: &'i Layout,
    /// Its role, from its grammar slot, when the slot names one ([`role`]).
    pub(crate) role: Option<NodeRole>,
    /// The type the context expected, when one was known.
    pub(crate) expected: Option<&'i Type>,
    /// Whether the expected type is written.
    pub(crate) written: bool,
    /// The type it has; `None` after a fault.
    pub(crate) observed: Option<&'i Type>,
    /// Its checked node, which holds what it refers to and, for an
    /// application, the call's target and instantiation; `None` after a
    /// fault.
    pub(crate) node: Option<&'i Node>,
    /// The path at its head, when it starts with a name, and what the
    /// checker's scope binds that name to.
    pub(crate) path: Option<&'i (ByteSpan, Bound)>,
}

/// What a name binds to, as the checker's scope finds it: a local by the
/// span of its binder, a declaration of the program by its index, or
/// nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    /// A local, with the span of the name that binds it when one is written.
    Local(Option<ByteSpan>),
    /// The function at this index of the program.
    Function(usize),
    /// The module value at this index.
    Value(usize),
    /// The type at this index.
    Type(usize),
    /// The interface at this index.
    Interface(usize),
    /// The member of this name of the interface at this index.
    Member(usize, String),
    /// The case of this name of the type at this index.
    Case(usize, String),
    /// The declaration of this identity, such as an associated type; `None`
    /// for a type with no declaration, such as a built-in type the library
    /// does not declare.
    Declared(Option<String>),
    /// Nothing in scope.
    Nothing,
}

/// The role and the identity of a name of `source_id` that binds to
/// `bound`: a local's binder, a declaration's identity, or none.
fn bound_fact(
    program: &Program<'_>,
    source_id: &str,
    bound: &Bound,
) -> (NodeRole, Fact<Identity>) {
    let declaration = |identity: Option<String>| {
        identity.map_or_else(Fact::unavailable, |identity| {
            Fact::exact(Identity::Declaration(identity))
        })
    };
    let identity = match bound {
        Bound::Local(binder) => {
            return (
                NodeRole::LocalBinding,
                binder.map_or_else(Fact::unavailable, |binder| {
                    Fact::exact(Identity::binder(source_id, binder))
                }),
            );
        }
        Bound::Nothing => return (NodeRole::Unknown, Fact::unavailable()),
        Bound::Function(index) => program
            .functions
            .get(*index)
            .map(|data| data.identity.clone()),
        Bound::Value(index) => {
            program.values.get(*index).map(|data| data.identity.clone())
        }
        Bound::Type(index) => {
            program.types.get(*index).map(|data| data.identity.clone())
        }
        Bound::Interface(index) => program.interface_identity(*index),
        Bound::Member(index, name) => member_identity(program, *index, name),
        Bound::Case(index, case) => case_identity(program, *index, case),
        Bound::Declared(identity) => identity.clone(),
    };
    (NodeRole::CodeReference, declaration(identity))
}

/// The identity of the member `name` of the interface at `index`.
fn member_identity(program: &Program<'_>, index: usize, name: &str) -> Option<String> {
    let data = program.interfaces.get(index)?;
    let member = data.member(name)?;
    let module = program.modules.get(data.module)?;
    let kind = if member.row.is_some() { "@proc" } else { "@fn" };
    Some(program.identity_of(&module.path, module.embedded, &data.name, kind, name))
}

/// The identity of the case `case` of the type at `index`.
fn case_identity(program: &Program<'_>, index: usize, case: &str) -> Option<String> {
    let data = program.types.get(index)?;
    let module = program.modules.get(data.module)?;
    Some(program.identity_of(&module.path, module.embedded, &data.name, "@case", case))
}

/// What the path `path`, written in a type position or a row of the module
/// `module`, binds to: the module scope's name, then each module's member.
/// `None` for a name the module scope does not hold, such as a type
/// parameter, and for a module.
fn path_bound(program: &Program<'_>, module: usize, path: &Path<'_>) -> Option<Bound> {
    let segments = path.segments();
    let (first, rest) = segments.split_first()?;
    let mut entity = program.lookup(module, first.text())?;
    for segment in rest {
        let Entity::Module(inner) = entity else {
            return Some(Bound::Nothing);
        };
        entity = match program
            .modules
            .get(inner)
            .and_then(|data| data.scope.get(segment.text()).copied())
        {
            Some(next) => next,
            None => return Some(Bound::Nothing),
        };
    }
    match entity {
        Entity::Type(index) => Some(Bound::Type(index)),
        Entity::Interface(index) => Some(Bound::Interface(index)),
        Entity::Value(index) => Some(Bound::Value(index)),
        Entity::Fn(index) => Some(Bound::Function(index)),
        Entity::Module(_) => None,
    }
}

/// Whether the innermost recording of this thread records the nodes of
/// `source_id`, so the checker hands it the expressions of that module.
pub(crate) fn records(source_id: &str) -> bool {
    RECORDERS.with(|recorders| {
        recorders
            .borrow()
            .last()
            .is_some_and(|recorder| recorder.recording() && recorder.local(source_id))
    })
}

/// Records the fact of the expression at `node`, by its written span.
pub(crate) fn record_expr(node: NodeKey, inputs: &ExprInputs<'_, '_>) {
    with_recorder(|recorder| {
        if !recorder.local(&node.source_id) {
            return;
        }
        let checked = inputs.node.is_some();
        let status = |ty: &Type| {
            if checked {
                Fact::exact(ty.clone())
            } else {
                Fact::recovered(ty.clone())
            }
        };
        let rests = rests_on(recorder, inputs, &node);
        let observed = joined(
            inputs.observed.map_or_else(Fact::unavailable, status),
            rests.iter().copied(),
        );
        let expected = inputs.expected.map_or_else(Fact::unavailable, |ty| {
            Fact::exact((ty.clone(), inputs.written))
        });
        let identity = inputs
            .node
            .and_then(|checked| reference(recorder, inputs, checked))
            .map_or_else(Fact::unavailable, Fact::exact);
        let application = joined(application(recorder, inputs, &node), rests);
        let awaited = match inputs.node.map(|checked| &checked.expr) {
            Some(IrExpr::Await { plan }) => recorder
                .facts
                .nodes
                .get(&NodeKey::new(&node.source_id, plan.origin.span()))
                .map_or_else(Fact::unavailable, |fact| fact.observed.clone()),
            _ => Fact::unavailable(),
        };
        let path = inputs.path.map(|(span, bound)| {
            (*span, bound_fact(inputs.program, &node.source_id, bound))
        });
        // The value at the head of a projection, a lookup, or a call through
        // a value: the type the checker applied the suffix to, no more
        // certain than the local the head reads.
        let head_observed = inputs
            .path
            .filter(|(span, _)| *span != node.span)
            .and_then(|(span, bound)| {
                let ty = recorder
                    .applied
                    .get(&NodeKey::new(&node.source_id, *span))?
                    .clone();
                let binder = match bound {
                    Bound::Local(Some(binder)) => recorder
                        .facts
                        .nodes
                        .get(&NodeKey::new(&node.source_id, *binder))
                        .map(|fact| fact.observed.status),
                    _ => None,
                };
                Some(joined(
                    Fact::exact(ty),
                    binder.filter(|status| *status == FactStatus::Recovered),
                ))
            });
        let source_id = Arc::clone(&node.source_id);
        let whole = node.span;
        let fact = recorder.node(node);
        if let Some(role) = inputs.role {
            fact.role = Fact::exact(role);
        }
        fact.expected = expected;
        fact.observed = observed;
        fact.identity = identity;
        fact.application = application;
        fact.awaited = awaited;
        // The name at the head: the whole expression when it is a path, its
        // own node before a call, a projection, or a lookup.
        match path {
            Some((span, (role, identity))) if span == whole => {
                fact.role = Fact::exact(role);
                fact.identity = identity;
            }
            Some((span, (role, identity))) => {
                let context = fact.context.clone();
                let named = recorder.node(NodeKey::new(&source_id, span));
                named.role = Fact::exact(role);
                named.identity = identity;
                named.context = context;
                if let Some(observed) = head_observed {
                    named.observed = observed;
                }
            }
            None => {}
        }
    });
}

/// The statuses of the facts the type of the expression at `key` is
/// computed from: the type of the local its head reads, and the types of
/// the operands of an application (a call's arguments and callee value, a
/// construction's fields, a projection's record, a lookup's collection and
/// key, a list's elements, a dict's entries). An input counts when its type
/// is `recovered`: where the checker read a local or checked an application
/// it knew the type of each input, even where no fact of the input's own
/// records it, as for the head of a projection.
fn rests_on(
    recorder: &Recorder,
    inputs: &ExprInputs<'_, '_>,
    key: &NodeKey,
) -> Vec<FactStatus> {
    let status = |span: ByteSpan| {
        recorder
            .facts
            .nodes
            .get(&NodeKey::new(&key.source_id, span))
            .map(|fact| fact.observed.status)
    };
    let mut statuses = Vec::new();
    if let Some((_, Bound::Local(Some(binder)))) = inputs.path {
        statuses
            .extend(status(*binder).filter(|status| *status == FactStatus::Recovered));
    }
    let Some(checked) = inputs.node else {
        return statuses;
    };
    let operands: Vec<&Node> = match &checked.expr {
        IrExpr::Call { target, arguments } | IrExpr::TailCall { target, arguments } => {
            let mut operands: Vec<&Node> = arguments.positional.iter().collect();
            operands.extend(arguments.labelled.iter().map(|(_, node)| node));
            if let CallTarget::Value(callee) = target {
                operands.push(callee);
            }
            operands
        }
        IrExpr::Construct { construction, .. } => match construction {
            Construction::Wrapper(node) => vec![node],
            Construction::Tuple(nodes) => nodes.iter().collect(),
            Construction::Record(fields) | Construction::Case { fields, .. } => {
                fields.iter().map(|(_, node)| node).collect()
            }
            Construction::List(nodes) => nodes.iter().collect(),
            Construction::Dict(entries) => entries
                .iter()
                .flat_map(|(key, value)| [key, value])
                .collect(),
        },
        IrExpr::Field { record, .. } => vec![record],
        IrExpr::Lookup { collection, key } => vec![collection, key],
        _ => Vec::new(),
    };
    statuses.extend(
        operands
            .into_iter()
            .filter_map(|operand| status(operand.origin.span()))
            .filter(|status| *status == FactStatus::Recovered),
    );
    statuses
}

/// The declaration a checked node refers to: a module function or value.
fn reference(
    recorder: &mut Recorder,
    inputs: &ExprInputs<'_, '_>,
    checked: &Node,
) -> Option<Identity> {
    let (functions, globals) = recorder.inverse(inputs.layout);
    let program = inputs.program;
    match &checked.expr {
        IrExpr::Function { function, .. } => {
            let index = functions.get(*function).copied().flatten()?;
            program
                .functions
                .get(index)
                .map(|data| Identity::Declaration(data.identity.clone()))
        }
        IrExpr::Global(global) => {
            let index = globals.get(*global).copied().flatten()?;
            program
                .values
                .get(index)
                .map(|data| Identity::Declaration(data.identity.clone()))
        }
        _ => None,
    }
}

/// Records `ty`, the type of the value a postfix suffix applies at `span` of
/// `source_id`: the head a field is read from, a collection is looked up in,
/// or a function value is called through. The checker typed it, and it is no
/// expression of its own, so the application fact of the suffix reads its
/// type here.
pub(crate) fn record_applied(source_id: &Arc<str>, span: ByteSpan, ty: &Type) {
    with_recorder(|recorder| {
        if recorder.local(source_id) {
            recorder
                .applied
                .insert(NodeKey::new(source_id, span), ty.clone());
        }
    });
}

/// The application fact of the expression at `key`.
fn application(
    recorder: &mut Recorder,
    inputs: &ExprInputs<'_, '_>,
    key: &NodeKey,
) -> Fact<Box<ApplicationFact>> {
    // A failed application has no checked node, so nothing decided its
    // kind, its operands, or its dispatch.
    let Some(checked) = inputs.node else {
        return Fact::unavailable();
    };
    let result_type = inputs.observed.cloned();
    let operand = |recorder: &Recorder, node: &Node| {
        let at = NodeKey::new(&key.source_id, node.origin.span());
        recorder
            .facts
            .nodes
            .get(&at)
            .and_then(|fact| fact.observed.value.clone())
            .or_else(|| recorder.applied.get(&at).cloned())
    };
    let exact_none = || Fact::exact(None);
    let fact = match &checked.expr {
        IrExpr::Call { target, arguments } | IrExpr::TailCall { target, arguments } => {
            let positional = arguments
                .positional
                .iter()
                .filter_map(|node| operand(recorder, node))
                .collect();
            let labels = arguments
                .labelled
                .iter()
                .filter(|(_, node)| !matches!(node.expr, IrExpr::Default(_)))
                .filter_map(|(label, node)| {
                    Some((label.clone(), operand(recorder, node)?))
                })
                .collect();
            match target {
                CallTarget::Direct {
                    function,
                    type_arguments,
                } => {
                    let (functions, _) = recorder.inverse(inputs.layout);
                    let index = functions.get(*function).copied().flatten();
                    let data =
                        index.and_then(|index| inputs.program.functions.get(index));
                    let proc = index
                        .and_then(|index| recorder.tables.functions.get(index))
                        .is_some_and(|function| function.proc);
                    ApplicationFact {
                        kind: if proc {
                            ApplicationKind::ProcPlan
                        } else {
                            ApplicationKind::Function
                        },
                        callee: data.map(|data| data.identity.clone()),
                        callee_type: data.and_then(|data| {
                            let signature = data.signature.clone()?;
                            Some(
                                super::effects::procs::callable_type(
                                    inputs.program,
                                    data,
                                    signature,
                                )
                                .instantiate(type_arguments),
                            )
                        }),
                        positional,
                        labels,
                        result_type,
                        dispatch: exact_none(),
                    }
                }
                CallTarget::Value(callee) => ApplicationFact {
                    kind: ApplicationKind::Function,
                    callee: None,
                    callee_type: operand(recorder, callee),
                    positional,
                    labels,
                    result_type,
                    dispatch: exact_none(),
                },
                CallTarget::Contract(_) => {
                    let dispatch = recorder.members.get(key).and_then(|choice| {
                        Some(Dispatch {
                            contract: recorder
                                .tables
                                .interfaces
                                .get(choice.interface)
                                .cloned()
                                .flatten()?,
                            member: recorder
                                .tables
                                .interface_members
                                .get(choice.interface)?
                                .iter()
                                .find(|(name, _)| *name == choice.member)?
                                .1
                                .clone(),
                            receiver: choice.receiver.clone(),
                            selection: choice.selection?,
                            selected: choice.selected.clone(),
                            destination: recorder.tables.destinations.iter().any(
                                |(interface, member)| {
                                    *interface == choice.interface
                                        && *member == choice.member
                                },
                            ),
                        })
                    });
                    ApplicationFact {
                        kind: ApplicationKind::Contract,
                        callee: None,
                        callee_type: None,
                        positional,
                        labels,
                        result_type,
                        dispatch: dispatch.map_or_else(Fact::unavailable, |dispatch| {
                            Fact::exact(Some(dispatch))
                        }),
                    }
                }
            }
        }
        IrExpr::Construct {
            value_type,
            construction,
        } => {
            let Type::Declared(id, _) = value_type else {
                return Fact::unavailable();
            };
            if inputs.role != Some(NodeRole::Application) {
                return Fact::unavailable();
            }
            let (positional, labels) = match construction {
                Construction::Wrapper(node) => {
                    (operand(recorder, node).into_iter().collect(), Vec::new())
                }
                Construction::Tuple(nodes) => (
                    nodes
                        .iter()
                        .filter_map(|node| operand(recorder, node))
                        .collect(),
                    Vec::new(),
                ),
                Construction::Record(fields) | Construction::Case { fields, .. } => (
                    Vec::new(),
                    fields
                        .iter()
                        .filter_map(|(label, node)| {
                            Some((label.clone(), operand(recorder, node)?))
                        })
                        .collect(),
                ),
                Construction::List(_) | Construction::Dict(_) => {
                    (Vec::new(), Vec::new())
                }
            };
            let case = match construction {
                Construction::Case { case, .. } => Some(case.as_str()),
                _ => None,
            };
            ApplicationFact {
                kind: ApplicationKind::Constructor,
                callee: constructor_identity(inputs.program, id, case),
                callee_type: None,
                positional,
                labels,
                // The construction's type is `T`; the expression's is
                // `Result(T E)` under a `where … else`.
                result_type: result_type.or_else(|| Some(value_type.clone())),
                dispatch: exact_none(),
            }
        }
        IrExpr::Field { record, .. } => ApplicationFact {
            kind: ApplicationKind::RecordProjection,
            callee: None,
            // The value applied is the record, as a lookup's is its
            // collection.
            callee_type: operand(recorder, record),
            positional: operand(recorder, record).into_iter().collect(),
            labels: Vec::new(),
            result_type,
            dispatch: exact_none(),
        },
        IrExpr::Lookup {
            collection,
            key: at,
        } => ApplicationFact {
            kind: ApplicationKind::CollectionLookup,
            callee: None,
            callee_type: operand(recorder, collection),
            positional: operand(recorder, at).into_iter().collect(),
            labels: Vec::new(),
            result_type,
            dispatch: exact_none(),
        },
        _ => return Fact::unavailable(),
    };
    Fact::exact(Box::new(fact))
}

/// The identity of the declared type `id`, or of its case `case`.
fn constructor_identity(
    program: &Program<'_>,
    id: &TypeId,
    case: Option<&str>,
) -> Option<String> {
    let index = program
        .types
        .iter()
        .position(|data| data.id.as_ref() == Some(id))?;
    match case {
        Some(case) => case_identity(program, index, case),
        None => program.types.get(index).map(|data| data.identity.clone()),
    }
}

/// What the checker found one level of a pattern to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A fault, or a level whose kind is not decided.
    Undecided,
    /// `_`.
    Discard,
    /// A name that binds.
    Bind,
    /// A literal, or a constant expanded to its value.
    Literal,
    /// A wrapper's constructor.
    Wrapper,
    /// A tuple, or a declared tuple's constructor.
    Tuple,
    /// A record, or a declared record's constructor.
    Record,
    /// The case of this name.
    Case(String),
    /// A list.
    List,
}

/// One level of a typed pattern: its syntax, where it is written, the type
/// it was matched against, and what the checker found it to be.
pub(crate) type PatternLevel<'a> = (Pattern<'a>, ByteSpan, Option<Type>, Shape);

/// What the checker knows of one place that binds names, once it is typed:
/// a pattern, its levels, and the binders it introduces, or a bare name
/// that binds (a labelled parameter, a result name, a generic `let`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PatternInputs<'i, 'a> {
    /// The program it is checked in.
    pub(crate) program: &'i Program<'a>,
    /// The module it is written in.
    pub(crate) module: usize,
    /// That module's source identity.
    pub(crate) source_id: &'i Arc<str>,
    /// Each level of the pattern, outermost first; none for a bare name.
    pub(crate) levels: &'i [PatternLevel<'a>],
    /// Each name it binds, in the checker's order: the span of the name and
    /// the type bound.
    pub(crate) bindings: &'i [(ByteSpan, Option<&'i Type>)],
    /// The span of the expression whose type the bound types are computed
    /// from: an untyped `let`'s initializer or a `match`'s subject. `None`
    /// where a written type decides them, as for a parameter.
    pub(crate) source: Option<ByteSpan>,
}

/// Records the facts of one place that binds names: each binder is a local
/// binding whose identity is its own span, and each level of a pattern, at
/// any depth, has its own pattern fact and the constructor or constant its
/// path names. A binder's type and a level's pattern fact are computed from
/// the type of the pattern's source, so neither is more certain than it
/// ([`join`]).
pub(crate) fn record_pattern(inputs: &PatternInputs<'_, '_>) {
    with_recorder(|recorder| {
        let source_id = inputs.source_id;
        if !recorder.local(source_id) {
            return;
        }
        let from = inputs.source.and_then(|span| {
            recorder
                .facts
                .nodes
                .get(&NodeKey::new(source_id, span))
                .map(|fact| fact.observed.status)
        });
        let binder_fact = |fact: &mut NodeFact, binder: ByteSpan, ty: Option<&Type>| {
            fact.role = Fact::exact(NodeRole::LocalBinding);
            fact.identity = Fact::exact(Identity::binder(source_id, binder));
            fact.observed = joined(
                ty.map_or_else(Fact::unavailable, |ty| Fact::exact(ty.clone())),
                from,
            );
        };
        if inputs.levels.is_empty() {
            for (binder, ty) in inputs.bindings {
                binder_fact(
                    recorder.node(NodeKey::new(source_id, *binder)),
                    *binder,
                    *ty,
                );
            }
            return;
        }
        let within = |inner: ByteSpan, outer: ByteSpan| {
            outer.start() <= inner.start() && inner.end() <= outer.end()
        };
        let faulty = inputs
            .levels
            .iter()
            .any(|(_, _, _, shape)| *shape == Shape::Undecided);
        for level in inputs.levels {
            let (_, span, scrutinee, shape) = level;
            let mut held = inputs
                .bindings
                .iter()
                .filter(|(binder, _)| within(*binder, *span));
            if *shape == Shape::Bind {
                let Some((binder, ty)) = held.next() else {
                    continue;
                };
                let fact = recorder.node(NodeKey::new(source_id, *binder));
                binder_fact(fact, *binder, *ty);
                let pattern = match (scrutinee, ty) {
                    (Some(scrutinee), Some(ty)) => {
                        let identity = fact.identity.value.clone();
                        identity.map_or_else(Fact::unavailable, |identity| {
                            Fact::exact(Box::new(PatternFact {
                                kind: PatternKind::Binding,
                                scrutinee_type: scrutinee.clone(),
                                bindings: vec![(identity, (*ty).clone())],
                                constructor: None,
                            }))
                        })
                    }
                    _ => Fact::unavailable(),
                };
                fact.pattern = joined(pattern, from);
                continue;
            }
            let (kind, constructor, at) = {
                let Some((kind, constructor, named)) = level_kind(inputs, level) else {
                    continue;
                };
                if let Some((path, identity)) = named {
                    let fact = recorder.node(NodeKey::new(source_id, path));
                    fact.role = Fact::exact(NodeRole::CodeReference);
                    fact.identity = identity
                        .map_or_else(Fact::unavailable, |identity| {
                            Fact::exact(Identity::Declaration(identity))
                        });
                }
                (kind, constructor, *span)
            };
            let fact = recorder.node(NodeKey::new(source_id, at));
            let Some(scrutinee) = scrutinee else {
                fact.pattern = Fact::unavailable();
                continue;
            };
            let mut complete = !faulty
                || !inputs.levels.iter().any(|(_, fault, _, shape)| {
                    *shape == Shape::Undecided && within(*fault, *span)
                });
            let bindings = held
                .by_ref()
                .filter_map(|(binder, ty)| {
                    let ty = (*ty).cloned();
                    complete &= ty.is_some();
                    Some((Identity::binder(source_id, *binder), ty?))
                })
                .collect::<Vec<_>>();
            let value = Box::new(PatternFact {
                kind,
                scrutinee_type: scrutinee.clone(),
                bindings,
                constructor,
            });
            let pattern = if complete {
                Fact::exact(value)
            } else {
                Fact::recovered(value)
            };
            fact.pattern = joined(pattern, from);
        }
    });
}

/// The span of the path a pattern names, with the identity it binds to.
type Named = Option<(ByteSpan, Option<String>)>;

/// The kind of the pattern level `level`, the constructor it names, and the
/// span of the path it names with the identity that path binds to: a
/// constructor's or a constant's. `None` when a fault leaves its kind
/// undecided.
fn level_kind(
    inputs: &PatternInputs<'_, '_>,
    level: &PatternLevel<'_>,
) -> Option<(PatternKind, Option<String>, Named)> {
    let (pattern, _, scrutinee, shape) = level;
    let program = inputs.program;
    let constructor = |case: Option<&str>| match scrutinee {
        Some(Type::Declared(id, _)) => constructor_identity(program, id, case),
        _ => None,
    };
    let path = match shape {
        Shape::Undecided | Shape::Discard | Shape::Bind | Shape::List => None,
        _ => match pattern.form() {
            PatternForm::Path(path) | PatternForm::Apply { path, .. } => Some(path),
            _ => None,
        },
    };
    let named = |identity: Option<String>| {
        path.as_ref()
            .map(|path| (path.node().span(), identity.clone()))
    };
    Some(match shape {
        Shape::Undecided => return None,
        Shape::Discard => (PatternKind::Wildcard, None, None),
        Shape::Bind => (PatternKind::Binding, None, None),
        Shape::List => (PatternKind::List, None, None),
        Shape::Literal => match &path {
            Some(path) => {
                let identity = match path_bound(program, inputs.module, path) {
                    Some(Bound::Value(index)) => {
                        program.values.get(index).map(|data| data.identity.clone())
                    }
                    _ => None,
                };
                (PatternKind::Constant, None, named(identity))
            }
            None => (PatternKind::Literal, None, None),
        },
        Shape::Case(case) => {
            let identity = constructor(Some(case));
            (PatternKind::Variant, identity.clone(), named(identity))
        }
        Shape::Wrapper | Shape::Tuple | Shape::Record => {
            let kind = match shape {
                Shape::Wrapper => PatternKind::Wrapper,
                Shape::Tuple => PatternKind::Tuple,
                _ => PatternKind::Record,
            };
            match path {
                Some(_) => {
                    let identity = constructor(None);
                    (kind, identity.clone(), named(identity))
                }
                None => (kind, None, None),
            }
        }
    })
}

/// Records the header of the function `function`, by its index in the
/// program, once its signature is read. The program is still being built,
/// so the header is kept until [`Recording::index`] reads it.
pub(crate) fn record_header(function: usize, signature: &FnType) {
    with_recorder(|recorder| recorder.headers.push((function, signature.clone())));
}

/// Ends the body of `declaration`, by its identity: its verdict follows from
/// `diagnostics`, every diagnostic of the check. The body is rejected when
/// an error lies within it, other than one of `decided`, which breaks
/// nothing ([`super::recovers`]). After its end the body's verdict is
/// readable; the other facts of its nodes keep the status each has.
pub(crate) fn finish_body(
    declaration: &str,
    diagnostics: &[Diagnostic],
    decided: &[Diagnostic],
) {
    with_recorder(|recorder| {
        let rejected = recorder
            .tables
            .bodies
            .iter()
            .filter(|body| body.identity.as_ref() == declaration)
            .any(|body| {
                diagnostics.iter().any(|diagnostic| {
                    diagnostic.level() == Level::Error
                        && !decided.contains(diagnostic)
                        && diagnostic.source_id() == Some(body.source_id.as_ref())
                        && body.span.start() <= diagnostic.primary_span().start()
                        && diagnostic.primary_span().end() <= body.span.end()
                })
            });
        recorder.facts.verdicts.insert(
            declaration.to_owned(),
            if rejected {
                BodyVerdict::Rejected
            } else {
                BodyVerdict::Accepted
            },
        );
    });
}

/// Finalizes the effects of every body once `diagnostics`, every diagnostic
/// of the check, are known: a body with an error within the declaration
/// that decides its verdict is rejected, and its performed row, witnesses,
/// and `await` rows become unavailable. An error of `decided` leaves what
/// it describes exact, so it rejects nothing ([`super::recovers`]).
fn finish_effects(diagnostics: &[Diagnostic], decided: &[Diagnostic]) {
    with_recorder(|recorder| {
        for body in &mut recorder.facts.effects {
            let rejected = diagnostics.iter().any(|diagnostic| {
                diagnostic.level() == Level::Error
                    && !decided.contains(diagnostic)
                    && diagnostic.source_id() == Some(body.source_id.as_ref())
                    && body.verdict.contains_span(diagnostic.primary_span())
            });
            if rejected {
                body.performed = Fact::unavailable();
                body.witnesses = Fact::unavailable();
                body.awaits = Fact::unavailable();
            }
        }
    });
}

/// One body the effects analysis checked, as [`record_effects`] takes it.
pub(crate) struct EffectsInput<'b> {
    /// The declaration whose body it is or holds it.
    pub(crate) target: Target,
    /// The module it is written in.
    pub(crate) module: usize,
    /// Its ceiling.
    pub(crate) ceiling: &'b vibra_ir::Row,
    /// Its own `await` nodes.
    pub(crate) awaits: &'b [Await],
    /// The anonymous `fn` or `proc`, when it is one.
    pub(crate) anonymous: Option<ByteSpan>,
}

/// Whether the innermost recording of this thread records facts, so that
/// the effects analysis hands it its bodies ([`record_effects`]).
pub(crate) fn records_effects() -> bool {
    RECORDERS
        .with(|recorders| recorders.borrow().last().is_some_and(Recorder::recording))
}

/// Records the effects of every local body of `pass`: each body of
/// `bodies`, which runs in a procedure context or is an anonymous `fn`,
/// with its ceiling, the row
/// its `await` nodes perform, and the witness chain of each root
/// ([`analysis::chain`]); each `fn`, whose rows are empty; and each
/// declaration whose body was not checked, whose rows are unavailable.
/// [`finish_effects`] finalizes them after the verdict.
pub(crate) fn record_effects(
    program: &Program<'_>,
    pass: &Pass,
    bodies: &[EffectsInput<'_>],
) {
    if !records_effects() {
        return;
    }
    let mut found = Vec::new();
    for body in bodies {
        let Some(module) = program.modules.get(body.module).filter(|m| !m.embedded)
        else {
            continue;
        };
        let Some((identity, kind, span, verdict)) = declared(program, body.target)
        else {
            continue;
        };
        let (identity, kind, span) = match body.anonymous {
            Some(anonymous) => (None, BodyKind::AnonymousFunction, anonymous),
            None => (identity, kind, span),
        };
        let performed = Performed::of(body.awaits);
        let mut witnesses = performed
            .roots
            .iter()
            .map(|(root, witness)| EffectWitness {
                root: root.clone(),
                hops: chain(program, pass, body.module, &witness.via, root)
                    .into_iter()
                    .map(|(at, hop)| witness_hop(program, at, &hop))
                    .collect(),
            })
            .collect::<Vec<_>>();
        witnesses.sort_by(|left, right| left.root.seed().cmp(right.root.seed()));
        let mut awaits = body
            .awaits
            .iter()
            .map(|awaited| AwaitFact {
                span: awaited.span,
                operand: awaited.hop.span,
                row: awaited.plan.effects.clone(),
                operation: host_operation(program, &awaited.hop),
            })
            .collect::<Vec<_>>();
        awaits.sort_by_key(|awaited| (awaited.span.start(), awaited.span.end()));
        found.push(BodyEffects {
            source_id: Arc::clone(&module.source_id),
            span,
            identity,
            kind,
            ceiling: Fact::exact(body.ceiling.clone()),
            performed: Fact::exact(
                vibra_ir::Row::new(performed.roots.keys().cloned()).unwrap_or_default(),
            ),
            witnesses: Fact::exact(witnesses),
            awaits: Fact::exact(awaits),
            receiver: receiver_grant(program, body.target),
            verdict,
        });
    }
    let checked = |target: Target| {
        bodies
            .iter()
            .any(|body| body.target == target && body.anonymous.is_none())
    };
    let functions = (0..program.functions.len()).map(Target::Function);
    let tests = (0..program.tests.len()).map(Target::Test);
    for target in functions.chain(tests) {
        if checked(target) {
            continue;
        }
        let (local, external) = match target {
            Target::Function(index) => {
                program.functions.get(index).map_or((false, true), |data| {
                    (local_module(program, data.module), data.external.is_some())
                })
            }
            Target::Test(index) => {
                program.tests.get(index).map_or((false, true), |data| {
                    (local_module(program, data.module), false)
                })
            }
            Target::Value(_) => (false, true),
        };
        let Some((identity, kind, span, verdict)) =
            declared(program, target).filter(|_| local && !external)
        else {
            continue;
        };
        let Some(source_id) = source_of(program, target) else {
            continue;
        };
        // A `fn` whose body was checked performs nothing; any other body
        // the analysis did not see has no known row.
        let pure = kind == BodyKind::Function
            && matches!(target, Target::Function(index) if pass.functions.contains_key(&index));
        let known = |value: vibra_ir::Row| {
            if pure {
                Fact::exact(value)
            } else {
                Fact::unavailable()
            }
        };
        found.push(BodyEffects {
            source_id,
            span,
            identity,
            kind,
            ceiling: known(vibra_ir::Row::empty()),
            performed: known(vibra_ir::Row::empty()),
            witnesses: if pure {
                Fact::exact(Vec::new())
            } else {
                Fact::unavailable()
            },
            awaits: if pure {
                Fact::exact(Vec::new())
            } else {
                Fact::unavailable()
            },
            receiver: receiver_grant(program, target),
            verdict,
        });
    }
    with_recorder(|recorder| recorder.facts.effects.extend(found));
}

/// Whether the module at `module` is one of the local units'.
fn local_module(program: &Program<'_>, module: usize) -> bool {
    program
        .modules
        .get(module)
        .is_some_and(|data| !data.embedded)
}

/// The source of the declaration `target`.
fn source_of(program: &Program<'_>, target: Target) -> Option<Arc<str>> {
    let module = match target {
        Target::Function(index) => program.functions.get(index)?.module,
        Target::Test(index) => program.tests.get(index)?.module,
        Target::Value(index) => program.values.get(index)?.module,
    };
    program
        .modules
        .get(module)
        .map(|data| Arc::clone(&data.source_id))
}

/// The identity, the kind, the span of the body of the declaration
/// `target`, and the span whose errors decide its verdict, which is its own.
/// A module value holds anonymous callables only, so its kind is never read.
fn declared(
    program: &Program<'_>,
    target: Target,
) -> Option<(Option<String>, BodyKind, ByteSpan, ByteSpan)> {
    match target {
        Target::Function(index) => {
            let data = program.functions.get(index)?;
            let kind = if data.view.kind() == CallableKind::Fn {
                BodyKind::Function
            } else if data.contract.or(data.implements).is_some() {
                BodyKind::Operation
            } else {
                BodyKind::Proc
            };
            let span = data.view.construct().span();
            Some((Some(data.identity.clone()), kind, span, span))
        }
        Target::Test(index) => {
            let test = program.tests.get(index)?;
            let module = program.modules.get(test.module)?;
            let identity = program.identity_of(
                &module.path,
                module.embedded,
                "",
                "@test",
                &test.name,
            );
            let span = test.view.construct().span();
            Some((Some(identity), BodyKind::Test, span, span))
        }
        Target::Value(index) => {
            let span = program.values.get(index)?.view.node().span();
            Some((None, BodyKind::AnonymousFunction, span, span))
        }
    }
}

/// The hop `hop` of a witness chain, written in the module at `module`.
/// The operation interface whose default member `target` is: the grant
/// its receiver slot `Self` denotes. `None` for any other declaration.
fn receiver_grant(
    program: &Program<'_>,
    target: Target,
) -> Option<vibra_ir::EntityRef> {
    let Target::Function(index) = target else {
        return None;
    };
    let interface = program.functions.get(index)?.contract?;
    if !super::effects::rows::is_operation_interface(program, interface) {
        return None;
    }
    let id = program.interfaces.get(interface)?.id.as_ref()?;
    Some(id.entity().clone())
}

/// The host operation the awaited `hop` applies: a member of an interface
/// bound with `external @host` to a row of the host registry or of the test
/// world, applied to a receiver that may be a sealed grant, an interface
/// value or an open type. `None` for any other call, among them a member a
/// known type implements, which dispatch selects instead of the binding
/// (`docs/spec/03-effects.md`, "Operation interfaces").
fn host_operation(program: &Program<'_>, hop: &Hop) -> Option<HostOperation> {
    let Via::Member {
        interface,
        member,
        indirect: true,
    } = &hop.via
    else {
        return None;
    };
    let data = program
        .functions
        .iter()
        .find(|data| data.contract == Some(*interface) && data.name == *member)?;
    if data.view.external()?.tag()?.text() != "@host" {
        return None;
    }
    let symbol = data.view.symbol()?.value()?;
    let (symbol, delivery) = match (host_row(&symbol), test_world_row(&symbol)) {
        (Some(row), _) => (row.symbol, row.delivery),
        (None, Some(row)) => (row.symbol, row.delivery),
        (None, None) => return None,
    };
    Some(HostOperation {
        symbol,
        delivery,
        receiver: hop.receiver,
    })
}

fn witness_hop(program: &Program<'_>, module: usize, hop: &Hop) -> WitnessHop {
    let (callee, identity) = match &hop.via {
        Via::Direct(function) => {
            let data = program.functions.get(*function);
            let kind = match data {
                Some(data) if data.view.kind() == CallableKind::Fn => {
                    CalleeKind::Function
                }
                Some(data) if data.contract.or(data.implements).is_some() => {
                    CalleeKind::Operation
                }
                _ => CalleeKind::Proc,
            };
            (kind, data.map(|data| data.identity.clone()))
        }
        Via::Member {
            interface,
            member,
            indirect,
        } => (
            if *indirect {
                CalleeKind::ContractMember
            } else {
                CalleeKind::Operation
            },
            member_identity(program, *interface, member),
        ),
        Via::Value | Via::Callback(_) => (CalleeKind::FunctionValue, None),
    };
    WitnessHop {
        source_id: program
            .modules
            .get(module)
            .map_or_else(|| Arc::from(""), |data| Arc::clone(&data.source_id)),
        span: hop.span,
        callee,
        identity,
        indirect: hop.via.indirect(),
    }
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
        #[expect(
            dead_code,
            reason = "the receiver and arguments determine the choices"
        )]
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
        #[expect(dead_code, reason = "the implementation names its interface")]
        interface: usize,
        /// The interface's arguments the goal names.
        arguments: &'a [Option<Type>],
        /// The implementation's index in the program.
        implementation: usize,
        /// The type each of its binders takes.
        assignment: &'a [Option<Type>],
    },
}

/// The canonical text of one instantiation: the open type encoding of each
/// type, `_` for one still open, as one VIBON list.
fn instantiation<'t>(types: impl IntoIterator<Item = Option<&'t Type>>) -> String {
    let parts = types
        .into_iter()
        .map(|ty| {
            ty.map_or_else(
                || "_".to_owned(),
                |ty| encode_open_type(ty).unwrap_or_else(|_| format!("\"{ty}\"")),
            )
        })
        .collect::<Vec<_>>();
    format!("[{}]", parts.join(" "))
}

/// Records the choice `inputs` made at `site`: the checked edge it exports,
/// when the choice is final and selected a declaration, and the dispatch of
/// the site's application.
pub(crate) fn record_choice(site: NodeKey, inputs: &ChoiceInputs<'_>) {
    #[cfg(test)]
    observe::note(&site, inputs);
    // A choice's checked edge is recorded even under [`without_facts`].
    RECORDERS.with(|recorders| {
        if let Some(recorder) = recorders.borrow_mut().last_mut() {
            recorder.choice(site, inputs);
        }
    });
}

impl Recorder {
    /// [`record_choice`] on this recording.
    fn choice(&mut self, site: NodeKey, inputs: &ChoiceInputs<'_>) {
        let from = self.enclosing(&site).map(|body| body.identity.clone());
        let edge = match *inputs {
            ChoiceInputs::Member {
                interface,
                member,
                receiver,
                arguments,
                member_arguments,
                view,
                target,
                ..
            } => {
                let chosen = target.and_then(|(function, _)| {
                    Some((function, self.tables.functions.get(function)?.clone()))
                });
                let selection = match (view, chosen.as_ref().map(|(_, data)| data.role))
                {
                    (ChoiceView::Unresolved, _) => None,
                    (_, Some(Role::Default)) => Some(Selection::Default),
                    (ChoiceView::Selected { .. } | ChoiceView::Structural, _) => {
                        Some(Selection::Static)
                    }
                    (ChoiceView::Evidence, _) => Some(Selection::Closed),
                    (ChoiceView::Public, _) => Some(Selection::Dynamic),
                };
                // The member executed, where a record states it: the same
                // function the checked edge below names.
                let selected = match (view, chosen.as_ref().map(|(_, data)| data.role))
                {
                    (ChoiceView::Unresolved, _) => None,
                    (_, Some(Role::Default))
                    | (ChoiceView::Selected { .. }, Some(Role::Member)) => {
                        chosen.as_ref().map(|(_, data)| data.identity.clone())
                    }
                    _ => None,
                };
                if self.recording() {
                    self.members.insert(
                        site.clone(),
                        MemberChoice {
                            interface,
                            member: member.to_owned(),
                            receiver: receiver.clone(),
                            selection,
                            selected,
                        },
                    );
                }
                let kind = match (view, chosen.as_ref().map(|(_, data)| data.role)) {
                    (ChoiceView::Unresolved, _) | (_, None) => None,
                    (_, Some(Role::Default)) => Some(EdgeKind::DefaultMember),
                    (ChoiceView::Selected { .. }, Some(Role::Member)) => {
                        Some(EdgeKind::ImplementationMember)
                    }
                    (ChoiceView::Structural, Some(_)) => {
                        Some(EdgeKind::GeneratedMember)
                    }
                    _ => None,
                };
                kind.zip(chosen).map(|(kind, (_, data))| {
                    let text = instantiation(
                        std::iter::once(receiver)
                            .chain(arguments)
                            .chain(member_arguments)
                            .map(Some),
                    );
                    (kind, data.identity, text)
                })
            }
            ChoiceInputs::Conformance {
                receiver,
                arguments,
                implementation,
                assignment,
                ..
            } => self.tables.implementations.get(implementation).map(|to| {
                let text = instantiation(
                    std::iter::once(Some(receiver))
                        .chain(arguments.iter().map(Option::as_ref))
                        .chain(assignment.iter().map(Option::as_ref)),
                );
                (EdgeKind::Conformance, to.clone(), text)
            }),
        };
        if let (Some(from), Some((kind, to, instantiation))) = (from, edge) {
            self.facts.edges.push(CheckedEdge {
                from: from.to_string(),
                to,
                kind,
                site,
                instantiation,
            });
        }
    }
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
