//! Lowers a checked program to the execution IR of `vibra-exec`.
//!
//! [`lower`] checks all reachable bodies against [`form::SLICE`] before
//! allocating any execution function. It refuses the first form in
//! [`form::REFUSED`], including unsupported subforms of a variant.
//!
//! A checked program holds the types of the entry's parameters and not the
//! names of the grant leaves that fill them. [`lower_with_leaves`] takes the
//! names from whoever holds the checked entry's shape.
//!
//! # The order of the walk
//!
//! The walk is fixed, so the form a program is refused for is a function of
//! the program alone:
//!
//! - **Bodies.** The bodies the entry reaches, in the order of
//!   `vibra_ir::CheckedProgram::reachable`: the entry function first; then
//!   each function, module value, and closure a walked body reaches, in the
//!   order the bodies were walked and, within one body, module values before
//!   functions before callable values, each by ascending index. A body that
//!   nothing walked reaches is never looked at.
//! - **A function.** Entry parameters, procedure body, then the defaults of its
//!   labelled parameters; its entry guard, then the guard's predicate and
//!   consequence; its exit guard, likewise; then its body.
//! - **A body.** A binding to a registry names its form, then the row it is
//!   bound to. A source body is walked node by node, and names its own form
//!   after them.
//! - **A node.** The variant a construction or a call target holds, then the
//!   node's own variant, then its operands in the order the checked IR
//!   declares them. A closure's captures come before the closure's own
//!   defaults, guards, and body.
//!
//! Nothing here recurses on the nesting of a body: the nodes still to walk
//! are a stack of the walk, and both passes share one ordered body list.
//!
//! The origin table records checked nodes in function and block order, one per
//! instruction followed by one for the terminator of that block. An intrinsic
//! and an `await` also name their own entry of it; no other instruction or
//! terminator has an origin operand.

mod compare;
mod dict;
mod emit;
mod layout;
mod select;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use vibra_exec::{EntryParam, INTRINSIC_ROWS, Program, TypeInterner, TypeRef};
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::{
    Arguments, Body, CallTarget, CheckedFunction, CheckedModuleSet, CheckedProgram,
    ClosureBody, Construction, ExitGuard, Expr, FunctionBody, Guard, HostBinding,
    Library, MatchArm, Node, Pattern, SourceOrigin, Type,
};

/// Each name belongs to exactly one side of the partition.
macro_rules! forms {
    ($($list:ident { $($(#[$meta:meta])* $name:ident = $text:literal;)* })*) => {
        /// The closed vocabulary of the pre-pass. A variant with a narrower
        /// supported domain has an additional name for the excluded subform.
        pub mod form {
            $(
                $($(#[$meta])* pub const $name: &str = $text;)*
                #[doc = concat!("The ", stringify!($list), " forms in declaration order.")]
                pub const $list: &[&str] = &[$($name),*];
            )*
        }
    };
}

forms! {
    SLICE {
        /// A constant.
        LITERAL = "Expr::Literal";
        /// An application of a supported `@compiler` row.
        INTRINSIC = "Expr::Intrinsic";
        /// Statements run first to last.
        SEQUENCE = "Expr::Sequence";
        /// A read of a slot of the activation.
        VARIABLE = "Expr::Variable";
        /// A read of a module value.
        GLOBAL = "Expr::Global";
        /// A module function as a value, a procedure among them: a value over
        /// a wrapper that holds the descriptor of each type argument.
        FUNCTION = "Expr::Function";
        /// An anonymous callable and the values it captures, a plan among
        /// them, with the descriptors of its creator.
        CLOSURE = "Expr::Closure";
        /// A read of the environment of the closure being run.
        CAPTURED = "Expr::Captured";
        /// A `let`.
        LET = "Expr::Let";
        /// A refutable `let … else`.
        LET_ELSE = "Expr::LetElse";
        /// A `match` of two or more arms, or one whose pattern can fail: its
        /// arms are tried in order on one subject.
        MATCH = "Expr::Match";
        /// An `if`.
        IF = "Expr::If";
        /// A construction.
        CONSTRUCT = "Expr::Construct";
        /// A field read of a record.
        FIELD = "Expr::Field";
        /// A lookup by application: an index of a list, a text or a byte
        /// buffer, or a key of a dict, by the comparison of its key type.
        LOOKUP = "Expr::Lookup";
        /// A call that is not in tail position.
        CALL = "Expr::Call";
        /// A call in tail position.
        TAIL_CALL = "Expr::TailCall";
        /// An `await`.
        AWAIT = "Expr::Await";
        /// A `return`.
        RETURN = "Expr::Return";
        /// A `try`.
        TRY = "Expr::Try";
        /// A value of a closed type widened to an interface value type.
        WIDEN_TO_INTERFACE = "Expr::WidenToInterface";
        /// An atom-singleton value widened to `Atom`.
        WIDEN_ATOM = "Expr::WidenAtom";
        /// The callee's default for a labelled argument not written.
        DEFAULT = "Expr::Default";
        /// The construction of a tuple.
        CONSTRUCTION_TUPLE = "Construction::Tuple";
        /// The construction of a record.
        CONSTRUCTION_RECORD = "Construction::Record";
        /// The construction of a wrapper.
        CONSTRUCTION_WRAPPER = "Construction::Wrapper";
        /// The construction of a case of a variant type.
        CONSTRUCTION_CASE = "Construction::Case";
        /// The construction of a list.
        CONSTRUCTION_LIST = "Construction::List";
        /// The construction of a dict whose key's comparison is one static
        /// call: its pairs, in written order, then their insertion in key
        /// order.
        CONSTRUCTION_DICT = "Construction::Dict";
        /// A call of a module function.
        CALL_TARGET_DIRECT = "CallTarget::Direct";
        /// A call of a callable value, which is evaluated once before the
        /// operands.
        CALL_TARGET_VALUE = "CallTarget::Value";
        /// A call of a member of an interface.
        CALL_TARGET_CONTRACT = "CallTarget::Contract";
        /// `requires C else V`.
        ENTRY_GUARD = "entry guard";
        /// `ensures C else V`.
        EXIT_GUARD = "exit guard";
        /// A function whose body is a checked expression.
        BODY_EXPR = "FunctionBody::Expr";
        /// A function bound to a supported row of the `@compiler` registry.
        BODY_INTRINSIC = "FunctionBody::Intrinsic";
        /// A member bound to a supported row of the host registry.
        BODY_HOST = "FunctionBody::Host";
        /// An entry that takes grant leaves.
        ENTRY_WITH_PARAMETERS = "entry with parameters";
        /// A `match` of one arm whose pattern cannot fail (the checked IR form of
        /// an irrefutable destructuring `let`).
        MATCH_ONE_ARM = "one-arm irrefutable match";
        /// A construction of a type with an invariant: a wrapper, or a tuple
        /// or record whose `where` is bare. A bare `where` is proved by the
        /// checker and leaves no code; the operands are evaluated once, in
        /// written order, as for a type without one.
        INVARIANT = "construction with invariant";
        /// The construction of a tuple or a record that can hold a plan.
        PRODUCT_PLAN = "plan held in a product";
        /// The default selected by the callable held at an indirect call.
        VALUE_DEFAULT = "omitted default of a callable value";
        /// A widening to an interface value type of a value whose type is open
        /// in a type parameter of its activation: the descriptor it holds is
        /// instantiated over the descriptors of the activation.
        OPEN_WIDENING = "widening of an open held type";
        /// Building a plan by application.
        PROCEDURE_CALL = "procedure call";
        /// Executing a procedure.
        PROCEDURE_BODY = "procedure body";
        /// An entry parameter that is a structural record of grant shapes. The
        /// program starts in a function the lowering adds: it takes the leaves,
        /// builds each record from them, and calls the entry in tail position.
        ENTRY_RECORD = "entry parameter that is a record";
        /// A test that takes its `TestWorld`.
        TEST_WORLD = "test that takes its world";
        /// Packs a list of bytes into the library's byte buffer.
        BYTES_CONSTRUCTOR = "Bytes constructor";
        /// An `assert.equal` at an encodable type other than `Bool`, `U8`,
        /// `Str`, `Void`, an integer, a float, a list of those or an
        /// interface value type: its operands compare by their walks, which
        /// are equal exactly when their canonical encodings are. At a type
        /// open in the activation each operand is first widened to `Any`.
        OTHER_EQUALITY = "assert.equal of another type";
        /// Packs a list of characters into the library's string.
        STR_CONSTRUCTOR = "Str constructor";
    }
    REFUSED {
        /// A dict built from pairs, or looked a key up in, whose key's
        /// `Ordered.compare` is no static call of a module function without
        /// type arguments and cannot be selected at the key's descriptor
        /// either. Only constructed IR has one: a library without `Ordered`,
        /// or an implementation as in [`DYNAMIC_CONTRACT`].
        OTHER_DICT_KEY = "other dict key";
        /// A constant with a value that has no constant layout: an interface
        /// value, a function, a closure, or a value of a type whose invariant
        /// has a consequence. Only constructed IR has one: the checker folds
        /// literals, constructions, atoms, and constant module values alone.
        OTHER_LITERAL = "other literal";
        /// A literal or constant pattern whose leaves have no equality row: a
        /// float, `Void`, a dict, or a value [`OTHER_LITERAL`] names. Only
        /// constructed IR has one: the checker rejects each of them.
        OTHER_PATTERN = "other pattern";
        /// A contract call no descriptor can select a member for: a row of the
        /// interface has a binder that a bound fixes only inside a choice, or
        /// a call through an interface value names a member without a receiver
        /// slot. Only constructed IR has one: an `impl` declares no parameters
        /// of its own, so its key names every one.
        DYNAMIC_CONTRACT = "non-static contract call";
    }
}

/// The form or operation outside the native profile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The program reaches a form that is not lowered. The text names it: a
    /// name of [`form::REFUSED`].
    NotLowered(&'static str),
    /// The specific registry row refused before emission.
    UnsupportedIntrinsic(CompilerIntrinsic),
    /// A malformed host signature or a test-world member outside a test root.
    UnsupportedHost(HostBinding),
}

/// Why a checked program was not lowered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowerError {
    /// The refused form and the origin of its use.
    Refused(Refusal, SourceOrigin),
    /// The caller named another number of leaves than the entry takes.
    LeafCount {
        /// The grant leaves of the entry's parameters.
        parameters: usize,
        /// The names given.
        leaves: usize,
    },
    /// The name given at `position` is not the leaf the entry takes there: a
    /// leaf of a record parameter is named by the parameter and the checked
    /// names of its fields, in canonical field order, and every other leaf by
    /// its parameter alone.
    LeafName {
        /// The position of the name among those given.
        position: usize,
        /// The name given there.
        leaf: String,
    },
    /// The checked function needs more than [`vibra_exec::MAX_SLOTS`] slots.
    FrameTooLarge,
    /// A count or position cannot be represented by an execution IR index.
    IndexTooLarge,
    /// The program is not what the checker produces; the text names how.
    Malformed(&'static str),
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLowered(form) => write!(formatter, "not lowered: {form}"),
            Self::UnsupportedIntrinsic(row) => {
                write!(
                    formatter,
                    "not lowered: unsupported intrinsic {}",
                    row.symbol()
                )
            }
            Self::UnsupportedHost(row) => {
                write!(
                    formatter,
                    "not lowered: unsupported host operation {}",
                    row.symbol()
                )
            }
        }
    }
}

impl fmt::Display for LowerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(reason, _) => reason.fmt(formatter),
            Self::LeafCount { parameters, leaves } => write!(
                formatter,
                "the entry takes {parameters} grant leaves and {leaves} were named"
            ),
            Self::LeafName { position, leaf } => write!(
                formatter,
                "the grant leaf named at position {position}, `{leaf}`, is not the entry's leaf there"
            ),
            Self::FrameTooLarge => write!(
                formatter,
                "the execution frame exceeds {} slots",
                vibra_exec::MAX_SLOTS
            ),
            Self::IndexTooLarge => {
                formatter.write_str("index exceeds the execution IR range")
            }
            Self::Malformed(what) => {
                write!(formatter, "malformed checked program: {what}")
            }
        }
    }
}

impl std::error::Error for LowerError {}

/// Lowers `program`, whose entry takes no parameter, to execution IR.
///
/// # Errors
///
/// Those of [`lower_with_leaves`] for no leaf.
pub fn lower(program: &CheckedProgram) -> Result<Program, LowerError> {
    lower_with_leaves(program, &[])
}

/// Lowers `program`, the checked program of an expression root, to execution
/// IR whose type table also holds the checked result type of the root, and
/// answers the index of that type beside it. The functions, constants and
/// origins are those of [`lower`]: only the table differs, by that type.
///
/// The table is a function of the program. A type is interned with
/// [`TypeInterner`], which gives a component an index before the type that
/// holds it, and the types are interned in a fixed order: each type a
/// descriptor is written or instantiated from, the held type of a widening
/// to an interface value type among them, in the order the functions are
/// emitted, then the result type of the root. The result type is closed: it
/// mentions no type parameter.
///
/// # Errors
///
/// Those of [`lower`], and [`LowerError::Malformed`] for a root that is no
/// function with a result and for a result type that is not closed or that
/// the table cannot hold.
pub fn lower_root(program: &CheckedProgram) -> Result<(Program, TypeRef), LowerError> {
    let mut interner = TypeInterner::new();
    let lowered = lower_into(program, &[], || {}, &mut interner)?;
    let signature = program
        .module_set()
        .functions()
        .get(program.entry())
        .map(|function| function.signature.type_info());
    let result = match signature {
        Some(Type::Fn(signature)) => &signature.result,
        Some(Type::Proc(signature)) => &signature.result,
        _ => return Err(LowerError::Malformed("the root is no function")),
    };
    let index = interner.intern(result).map_err(|_| {
        LowerError::Malformed("the result type of the root is not held")
    })?;
    let (nodes, heads) = interner.finish();
    let lowered = lowered.with_types(nodes, heads);
    let closed = lowered.type_arities().get(index.index()) == Some(&0);
    if !closed {
        return Err(LowerError::Malformed(
            "the result type of the root is not closed",
        ));
    }
    Ok((lowered, index))
}

/// Lowers `program` to execution IR. `leaves` names each grant leaf of the
/// entry, in order, as the binding plan spells it: the leaves of each
/// parameter in parameter order, those of a record parameter in canonical
/// field order, depth first.
///
/// # Errors
///
/// A refusal, for the first form the walk of the module documentation meets
/// outside the slice: [`Refusal::UnsupportedIntrinsic`] and
/// [`Refusal::UnsupportedHost`] for a row of a registry, and
/// [`Refusal::NotLowered`] for every other form.
/// [`LowerError::LeafCount`] when `leaves` does not name each leaf,
/// [`LowerError::LeafName`] when a name is not that of the leaf at its
/// position, [`LowerError::FrameTooLarge`] or [`LowerError::IndexTooLarge`]
/// when a representation limit is reached, and [`LowerError::Malformed`]
/// if an invariant of checked IR is violated.
pub fn lower_with_leaves(
    program: &CheckedProgram,
    leaves: &[&str],
) -> Result<Program, LowerError> {
    lower_counted(program, leaves, || {})
}

fn lower_counted(
    program: &CheckedProgram,
    leaves: &[&str],
    allocated: impl FnMut(),
) -> Result<Program, LowerError> {
    let mut types = TypeInterner::new();
    let lowered = lower_into(program, leaves, allocated, &mut types)?;
    let (nodes, heads) = types.finish();
    Ok(lowered.with_types(nodes, heads))
}

/// [`lower_with_leaves`] without its type table: the types the functions
/// name are interned in `types`, in the order the functions are emitted.
fn lower_into(
    program: &CheckedProgram,
    leaves: &[&str],
    allocated: impl FnMut(),
    types: &mut TypeInterner,
) -> Result<Program, LowerError> {
    let bodies = bodies(program);
    preflight(program, &bodies, Roots::Entry)?;
    let (params, shapes) = entry_params(program, leaves)?;
    let mut lowered = emit::program(program, &bodies, allocated, types, false)?;
    if shapes
        .iter()
        .any(|shape| matches!(shape, layout::Grant::Record(_)))
    {
        let origin = &program
            .module_set()
            .functions()
            .get(program.entry())
            .ok_or(LowerError::Malformed("unknown entry"))?
            .origin;
        emit::record_entry(&mut lowered, &shapes, origin)?;
    }
    Ok(lowered.with_entry_params(params))
}

/// Lowers the test table `program`, whose roots are the tests of a workspace
/// in discovery order, to execution IR whose functions start with one for
/// each test, in that order: the function of the `n`-th test is `FuncId(n)`.
/// A test calls an assertion of the `@compiler` registry at the origin of its
/// call.
///
/// # Errors
///
/// A refusal, for the first form the walk meets outside the slice in any test
/// or what one reaches, as for [`lower`].
pub fn lower_tests(program: &CheckedProgram) -> Result<Program, LowerError> {
    let bodies = bodies(program);
    preflight(program, &bodies, Roots::Tests)?;
    let mut types = TypeInterner::new();
    let lowered = emit::program(program, &bodies, || {}, &mut types, true)?;
    let (nodes, heads) = types.finish();
    Ok(lowered.with_types(nodes, heads))
}

/// Whether `assert.equal` at `ty` is one of the comparisons the lowering
/// took first, before [`form::OTHER_EQUALITY`]: `Bool`, `Str`, `Void`, an
/// integer, a float, a list of those, or an interface value type. Every other
/// encodable type is lowered too, as that form.
#[must_use]
pub fn equality_observes(set: &CheckedModuleSet, ty: &Type) -> bool {
    layout::observed(set, ty)
}

/// What the roots of a program are to the walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Roots {
    /// The entry of a binary or of an expression, which takes the grant
    /// leaves of its caller.
    Entry,
    /// Tests, which take their `TestWorld` and nothing else.
    Tests,
}

/// The parameters of the entry: each grant leaf with the name `leaves` gives
/// it, and the grant shape of each parameter. A name is held to the checked
/// field names of its leaf; the checked program does not hold the names of
/// the parameters, so the first part of a name is held only to name one
/// parameter, the same for each leaf of it, and to differ from the others.
fn entry_params(
    program: &CheckedProgram,
    leaves: &[&str],
) -> Result<(Vec<EntryParam>, Vec<layout::Grant>), LowerError> {
    let set = program.module_set();
    let entry = set
        .functions()
        .get(program.entry())
        .ok_or(LowerError::Malformed("unknown entry"))?;
    let shapes = layout::entry_shapes(set, entry.signature.type_info()).ok_or(
        LowerError::Malformed("an entry parameter has no grant shape"),
    )?;
    let taken = shapes.iter().map(|shape| shape.leaves().len()).sum();
    if taken != leaves.len() {
        return Err(LowerError::LeafCount {
            parameters: taken,
            leaves: leaves.len(),
        });
    }
    let mut named = leaves.iter().enumerate();
    let mut params = Vec::with_capacity(taken);
    let mut parameters = BTreeSet::new();
    for shape in &shapes {
        let mut parameter = None;
        for (path, optional) in shape.paths().into_iter().zip(shape.leaves()) {
            let (position, leaf) = named
                .next()
                .ok_or(LowerError::Malformed("fewer names than leaves"))?;
            let mismatch = || LowerError::LeafName {
                position,
                leaf: (*leaf).to_owned(),
            };
            let mut parts = leaf.strip_prefix('@').ok_or_else(mismatch)?.split('.');
            let first = parts
                .next()
                .filter(|part| !part.is_empty())
                .ok_or_else(mismatch)?;
            let same = match parameter {
                Some(named) => named == first,
                None => {
                    parameter = Some(first);
                    parameters.insert(first)
                }
            };
            if !same || !parts.eq(path.iter().copied()) {
                return Err(mismatch());
            }
            params.push(EntryParam {
                leaf: (*leaf).to_owned(),
                optional,
            });
        }
    }
    Ok((params, shapes))
}
/// Registry operations that need calls in the execution graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expansion {
    /// Invoke the reducer once for each item.
    ListFold,
    /// Insert entries using the key's Ordered comparison.
    DictFromList,
}

/// The recipe used instead of an execution instruction, if any.
#[must_use]
pub const fn expansion(row: CompilerIntrinsic) -> Option<Expansion> {
    match row {
        CompilerIntrinsic::ListFold => Some(Expansion::ListFold),
        CompilerIntrinsic::DictFromList => Some(Expansion::DictFromList),
        _ => None,
    }
}

fn preflight(
    program: &CheckedProgram,
    bodies: &[Body],
    roots: Roots,
) -> Result<(), LowerError> {
    check_walk(Walk::new(program, bodies, roots))
}

fn check_walk(mut walk: Walk<'_>) -> Result<(), LowerError> {
    while let Some(item) = walk.next() {
        let reason = match item {
            Ok(name) if form::REFUSED.contains(&name) => Refusal::NotLowered(name),
            Ok(_) => continue,
            Err(reason) => reason,
        };
        let origin = walk
            .origin
            .ok_or(LowerError::Malformed("missing form origin"))?;
        return Err(LowerError::Refused(reason, origin.clone()));
    }
    Ok(())
}

/// What a program uses of the lists a form or a row is on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Uses {
    /// The names of [`form`].
    pub forms: BTreeSet<&'static str>,
    /// The rows of the `@compiler` registry, refused ones among them.
    pub intrinsics: BTreeSet<CompilerIntrinsic>,
}

/// Every form and every `@compiler` row the walk of the module documentation
/// meets in `program`. [`lower_with_leaves`] stops at the first refusal, which
/// hides what comes after it; this goes to the end.
#[must_use]
pub fn uses(program: &CheckedProgram) -> Uses {
    uses_of(program, Roots::Entry)
}

/// [`uses`] of the test table `program`, as [`lower_tests`] walks it, with
/// [`form::TEST_WORLD`] when a test takes its `TestWorld`.
#[must_use]
pub fn test_uses(program: &CheckedProgram) -> Uses {
    let mut uses = uses_of(program, Roots::Tests);
    let set = program.module_set();
    let takes_world = program.roots().iter().any(|root| {
        set.functions()
            .get(*root)
            .is_some_and(|function| takes_parameters(function.signature.type_info()))
    });
    if takes_world {
        uses.forms.insert(form::TEST_WORLD);
    }
    uses
}

/// Possible calls of `assert.equal` in the test table, in walk order.
/// A direct call names its operand type. A call through a matching function
/// value has no statically known target. If it reports an equality failure,
/// its wrapper has packed both operands with the captured descriptor.
#[must_use]
pub fn equality_types(program: &CheckedProgram) -> Vec<(SourceOrigin, Option<Type>)> {
    let bodies = bodies(program);
    let mut walk = Walk::new(program, &bodies, Roots::Tests);
    let mut types = Vec::new();
    while let Some(item) = walk.step() {
        if let Item::Equality(ty, origin) = item {
            types.push((origin.clone(), Some(ty.clone())));
        } else if let Item::IndirectEquality(origin) = item {
            types.push((origin.clone(), None));
        }
        walk.answer(item);
    }
    types
}

fn uses_of(program: &CheckedProgram, roots: Roots) -> Uses {
    let bodies = bodies(program);
    let mut walk = Walk::new(program, &bodies, roots);
    let mut uses = Uses::default();
    while let Some(item) = walk.step() {
        if let Item::Row(row, _) = item {
            uses.intrinsics.insert(row);
        }
        match walk.answer(item) {
            Some(Ok(name)) => {
                uses.forms.insert(name);
            }
            Some(Err(Refusal::NotLowered(name))) => {
                uses.forms.insert(name);
            }
            Some(Err(_)) | None => {}
        }
    }
    uses
}

/// What the walk has still to answer or to open, in order.
#[derive(Clone, Copy, Debug)]
enum Item<'p> {
    Form(&'static str),
    Row(CompilerIntrinsic, &'p [Type]),
    /// A host row and the type of the member bound to it.
    Host(HostBinding, &'p Type),
    /// The operand type of a call of `assert.equal`, and the origin of the
    /// call.
    Equality(&'p Type, &'p SourceOrigin),
    IndirectEquality(&'p SourceOrigin),
    Node(&'p Node),
}

/// The forms of a program, in the order of the module documentation.
#[derive(Debug)]
struct Walk<'p> {
    recipe: fn(CompilerIntrinsic) -> Option<Expansion>,
    set: &'p CheckedModuleSet,
    program: &'p CheckedProgram,
    roots: Roots,
    /// The bodies still to walk, first first: what the entry reaches.
    bodies: std::slice::Iter<'p, Body>,
    /// The items of the bodies walked so far, next last.
    items: Vec<Item<'p>>,
    origin: Option<&'p SourceOrigin>,
    /// A registry body has no source expression. Attribute its refusal to
    /// the first call that reached it, even when that body is walked later.
    calls: BTreeMap<usize, &'p SourceOrigin>,
    /// The types the lowering writes a descriptor of in the nodes opened so
    /// far, open ones among them.
    descriptors: Vec<Type>,
}

impl<'p> Walk<'p> {
    fn new(program: &'p CheckedProgram, bodies: &'p [Body], roots: Roots) -> Self {
        Self {
            set: program.module_set(),
            program,
            roots,
            recipe: expansion,
            bodies: bodies.iter(),
            origin: None,
            calls: BTreeMap::new(),
            items: Vec::new(),
            descriptors: Vec::new(),
        }
    }

    /// Puts `items` before everything the walk still holds.
    fn first(&mut self, items: Vec<Item<'p>>) {
        self.items.extend(items.into_iter().rev());
    }

    fn enter(&mut self, body: Body) {
        let mut items = Vec::new();
        match body {
            Body::Function(index) => {
                if let Some(function) = self.set.functions().get(index) {
                    self.origin = Some(
                        self.calls.get(&index).copied().unwrap_or(&function.origin),
                    );
                    // A test is no entry: it takes its world or nothing, and
                    // `lower_tests` decides which after the walk.
                    function_items(
                        self.set,
                        function,
                        self.roots == Roots::Entry && index == self.program.entry(),
                        &mut items,
                    );
                }
            }
            Body::Global(index) => {
                if let Some(global) = self.set.globals().get(index) {
                    items.push(Item::Node(&global.initializer));
                }
            }
            // A closure's nodes are walked where it is created.
            Body::Closure(_) => {}
        }
        self.first(items);
    }

    /// The next item the walk holds, entering the next body when it holds
    /// none.
    fn step(&mut self) -> Option<Item<'p>> {
        loop {
            match self.items.pop() {
                Some(item) => return Some(item),
                None => {
                    let body = *self.bodies.next()?;
                    self.enter(body);
                }
            }
        }
    }

    /// What `item` says: its form, or the refusal of its row. A row the
    /// execution IR has says nothing, and a node is opened.
    fn answer(&mut self, item: Item<'p>) -> Option<Result<&'static str, Refusal>> {
        match item {
            Item::Form(form) => Some(Ok(form)),
            Item::Row(row, types) => match (self.recipe)(row) {
                Some(Expansion::DictFromList) => {
                    let dict = self
                        .set
                        .library()
                        .declared(vibra_ir::Library::Dict, types.to_vec())
                        .ok()?;
                    self.key_items(&dict).map(Ok)
                }
                Some(Expansion::ListFold) => None,
                None => (!INTRINSIC_ROWS.contains(&row))
                    .then_some(Err(Refusal::UnsupportedIntrinsic(row))),
            },
            Item::Host(HostBinding::TestWorld(_), _) if self.roots == Roots::Tests => {
                None
            }
            Item::Host(row, member) => layout::host(self.set, row, member)
                .is_none()
                .then_some(Err(Refusal::UnsupportedHost(row))),
            Item::IndirectEquality(_) => None,
            Item::Equality(ty, _) => {
                (!layout::observed(self.set, ty)).then_some(Ok(form::OTHER_EQUALITY))
            }
            Item::Node(node) => {
                self.open(node);
                None
            }
        }
    }

    /// What the comparison of two keys of the dict type `dict` needs: nothing
    /// for a static one, the descriptor of the key for one a selection gives,
    /// and otherwise it is refused.
    fn key_items(&mut self, dict: &Type) -> Option<&'static str> {
        if layout::key_comparer(self.program, dict).is_some() {
            return None;
        }
        match layout::key_compare(self.set, dict) {
            Some(call) if select::selectable(self.set, &call) => {
                self.descriptors.push(call.receiver);
                None
            }
            _ => Some(form::OTHER_DICT_KEY),
        }
    }

    /// Replaces `node` by its forms and its operands.
    fn open(&mut self, node: &'p Node) {
        self.origin = Some(&node.origin);
        let mut items = Vec::new();
        let form = |name| Item::Form(name);
        match &node.expr {
            Expr::Literal(constant) => {
                items.push(form(form::LITERAL));
                if layout::constant_pieces(self.set, constant).is_none() {
                    items.push(form(form::OTHER_LITERAL));
                }
            }
            Expr::Intrinsic {
                intrinsic,
                type_arguments,
                arguments,
            } => {
                items.push(form(form::INTRINSIC));
                items.push(Item::Row(*intrinsic, type_arguments));
                items.extend(arguments.iter().map(Item::Node));
            }
            Expr::Sequence(statements) => {
                items.push(form(form::SEQUENCE));
                items.extend(statements.iter().map(Item::Node));
            }
            Expr::Variable { .. } => items.push(form(form::VARIABLE)),
            Expr::Global(_) => items.push(form(form::GLOBAL)),
            Expr::Function { type_arguments, .. } => {
                items.push(form(form::FUNCTION));
                self.descriptors.extend(type_arguments.iter().cloned());
            }
            Expr::Closure { closure, captures } => {
                items.push(form(form::CLOSURE));
                if matches!(closure.value_type, Type::Proc(_)) {
                    items.push(form(form::PROCEDURE_BODY));
                }
                items.extend(captures.iter().map(Item::Node));
                closure_items(closure, &mut items);
            }
            Expr::Captured { .. } => items.push(form(form::CAPTURED)),
            Expr::Let {
                slot: _,
                value,
                body,
            } => {
                items.push(form(form::LET));
                items.extend([Item::Node(value), Item::Node(body)]);
            }
            Expr::LetElse {
                pattern,
                value,
                fallback,
                body,
            } => {
                items.push(form(form::LET_ELSE));
                if !layout::supported_pattern(self.program, value, pattern) {
                    items.push(form(form::OTHER_PATTERN));
                }
                items.extend([
                    Item::Node(value),
                    Item::Node(fallback),
                    Item::Node(body),
                ]);
            }
            Expr::Match {
                subject,
                arms,
                value_type: _,
            } => {
                let kind = if is_one_arm_irrefutable(arms) {
                    form::MATCH_ONE_ARM
                } else {
                    form::MATCH
                };
                items.push(form(kind));
                // Every arm is looked at, a later one and one whose body no
                // value reaches included: one refusal for each arm whose
                // pattern does not lower.
                for arm in arms {
                    if !layout::supported_pattern(self.program, subject, &arm.pattern) {
                        items.push(form(form::OTHER_PATTERN));
                    }
                }
                items.push(Item::Node(subject));
                items.extend(arms.iter().map(|arm| Item::Node(&arm.body)));
            }
            Expr::If {
                condition,
                then_branch,
                else_branch,
            } => {
                items.push(form(form::IF));
                items.extend([Item::Node(condition), Item::Node(then_branch)]);
                items.extend(else_branch.as_deref().map(Item::Node));
            }
            Expr::Construct {
                value_type,
                construction,
            } => {
                construction_items(construction, &mut items);
                if matches!(construction, Construction::Wrapper(_))
                    && let Type::Declared(id, _) = value_type
                {
                    match self.set.library().library_of(id) {
                        Some(vibra_ir::Library::Str) => {
                            items.insert(0, form(form::STR_CONSTRUCTOR))
                        }
                        Some(vibra_ir::Library::Bytes) => {
                            items.insert(0, form(form::BYTES_CONSTRUCTOR))
                        }
                        _ => {}
                    }
                }
                let product = matches!(
                    construction,
                    Construction::Tuple(_) | Construction::Record(_)
                );
                let mut extra = Vec::new();
                if layout::definition(self.set, value_type)
                    .is_some_and(|d| d.invariant().is_some())
                {
                    // A bare `where` was discharged by the checker and leaves
                    // no code; a `where … else` runs its predicate once and
                    // returns the declared error when it fails. Wrappers and
                    // products alike.
                    extra.push(form::INVARIANT);
                    if let Some((_, error)) = layout::fallible(self.set, value_type)
                        && layout::constant_pieces(self.set, error).is_none()
                    {
                        extra.push(form::OTHER_LITERAL);
                    }
                }
                // Track plan-bearing products separately in the parity audit.
                if product && layout::holds_plan(self.set, value_type) {
                    extra.push(form::PRODUCT_PLAN);
                }
                // A predicate runs at the arguments of the type it guards.
                if extra.first() == Some(&form::INVARIANT)
                    && let Type::Declared(_, arguments) = value_type
                {
                    self.descriptors.extend(arguments.iter().cloned());
                }
                // A key with no static comparison is compared by the member a
                // selection at its descriptor gives: an atom, a tuple or a
                // record by its structural row.
                if matches!(construction, Construction::Dict(_)) {
                    extra.extend(self.key_items(value_type));
                }
                for (at, name) in extra.into_iter().enumerate() {
                    items.insert(2 + at, form(name));
                }
            }
            Expr::Field { record, field: _ } => {
                items.extend([form(form::FIELD), Item::Node(record)]);
            }
            Expr::Lookup { collection, key } => {
                items.push(form(form::LOOKUP));
                // Every checked collection has a type. A dict alone has a key
                // type of its own.
                if let Some(ty) = layout::type_of(self.set, collection)
                    && self
                        .set
                        .library()
                        .arguments_of(Library::Dict, &ty)
                        .is_some()
                {
                    items.extend(self.key_items(&ty).map(form));
                }
                items.extend([Item::Node(collection), Item::Node(key)]);
            }
            Expr::Call { target, arguments } => {
                self.descriptors
                    .extend(call_descriptors(self.program, target));
                call_items(
                    self,
                    form::CALL,
                    target,
                    defaulted(arguments),
                    &mut items,
                    &node.origin,
                );
                items.extend(arguments.positional.iter().map(Item::Node));
                items.extend(
                    arguments.labelled.iter().map(|(_, node)| Item::Node(node)),
                );
            }
            Expr::TailCall { target, arguments } => {
                self.descriptors
                    .extend(call_descriptors(self.program, target));
                call_items(
                    self,
                    form::TAIL_CALL,
                    target,
                    defaulted(arguments),
                    &mut items,
                    &node.origin,
                );
                items.extend(arguments.positional.iter().map(Item::Node));
                items.extend(
                    arguments.labelled.iter().map(|(_, node)| Item::Node(node)),
                );
            }
            Expr::Await { plan } => {
                items.extend([form(form::AWAIT), Item::Node(plan)]);
            }
            Expr::Return(value) => {
                items.extend([form(form::RETURN), Item::Node(value)]);
            }
            Expr::Try(value) => {
                items.extend([form(form::TRY), Item::Node(value)]);
            }
            Expr::WidenToInterface {
                value,
                value_type: _,
            } => {
                items.push(form(form::WIDEN_TO_INTERFACE));
                // The descriptor of an open held type is instantiated over
                // the descriptors the activation was passed.
                if let Some(held) = layout::type_of(self.set, value) {
                    if !held.is_closed() {
                        items.push(form(form::OPEN_WIDENING));
                    }
                    self.descriptors.push(held);
                }
                items.push(Item::Node(value));
            }
            Expr::WidenAtom(value) => {
                items.extend([form(form::WIDEN_ATOM), Item::Node(value)]);
            }
            Expr::Default(_) => items.push(form(form::DEFAULT)),
        }
        self.first(items);
    }
}

impl Iterator for Walk<'_> {
    type Item = Result<&'static str, Refusal>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let item = self.step()?;
            if let Some(answer) = self.answer(item) {
                return Some(answer);
            }
        }
    }
}

/// Whether `arms` is a single-arm `match` whose pattern cannot fail (no
/// literal or list sub-pattern; in checked IR a single-arm case pattern only
/// passes the checker when that case is guaranteed to match).
fn is_one_arm_irrefutable(arms: &[MatchArm]) -> bool {
    let [arm] = arms else {
        return false;
    };
    let mut pending = vec![&arm.pattern];
    while let Some(pattern) = pending.pop() {
        match pattern {
            Pattern::Discard | Pattern::Bind(_) => {}
            Pattern::Wrapper(inner) => pending.push(inner),
            Pattern::Tuple(elements) => pending.extend(elements),
            Pattern::Record(fields) | Pattern::Case { fields, .. } => {
                pending.extend(fields.iter().map(|(_, sub)| sub));
            }
            Pattern::Literal(_) | Pattern::List(_) => return false,
        }
    }
    true
}

/// Whether `arguments` leaves a label to the callee's default.
fn defaulted(arguments: &Arguments) -> bool {
    arguments
        .labelled
        .iter()
        .any(|(_, node)| matches!(node.expr, Expr::Default(_)))
}

/// Whether the callable type `ty` takes an operand.
fn takes_parameters(ty: &Type) -> bool {
    match ty {
        Type::Fn(callable) => {
            !callable.parameters.is_empty() || !callable.labels.is_empty()
        }
        Type::Proc(callable) => {
            !callable.parameters.is_empty() || !callable.labels.is_empty()
        }
        _ => false,
    }
}

/// The items of `function`, which is the entry when `entry` is set.
fn function_items<'p>(
    set: &CheckedModuleSet,
    function: &'p CheckedFunction,
    entry: bool,
    items: &mut Vec<Item<'p>>,
) {
    let CheckedFunction {
        name: _,
        signature,
        defaults,
        body,
        entry_guard,
        exit_guard,
        slot_count: _,
        origin: _,
        context: _,
    } = function;
    if entry && takes_parameters(signature.type_info()) {
        items.push(Item::Form(form::ENTRY_WITH_PARAMETERS));
        let shapes = layout::entry_shapes(set, signature.type_info());
        if shapes.is_some_and(|shapes| {
            shapes
                .iter()
                .any(|shape| matches!(shape, layout::Grant::Record(_)))
        }) {
            items.push(Item::Form(form::ENTRY_RECORD));
        }
    }
    if matches!(signature.type_info(), Type::Proc(_)) {
        items.push(Item::Form(form::PROCEDURE_BODY));
    }
    items.extend(defaults.iter().map(|(_, node)| Item::Node(node)));
    guard_items(entry_guard.as_ref(), exit_guard.as_ref(), items);
    match body {
        FunctionBody::Expr(node) => {
            items.extend([Item::Node(node), Item::Form(form::BODY_EXPR)]);
        }
        FunctionBody::Intrinsic {
            intrinsic,
            type_arguments,
        } => items.extend([
            Item::Form(form::BODY_INTRINSIC),
            Item::Row(*intrinsic, type_arguments),
        ]),
        FunctionBody::Host(row) => items.extend([
            Item::Form(form::BODY_HOST),
            Item::Host(*row, signature.type_info()),
        ]),
    }
}

/// The items of the guards of one callable: each guard's form, then its
/// predicate and its consequence.
fn guard_items<'p>(
    entry_guard: Option<&'p Guard>,
    exit_guard: Option<&'p ExitGuard>,
    items: &mut Vec<Item<'p>>,
) {
    let guards = entry_guard
        .map(|guard| (form::ENTRY_GUARD, guard))
        .into_iter()
        .chain(exit_guard.map(|exit| (form::EXIT_GUARD, &exit.guard)));
    for (name, guard) in guards {
        let Guard {
            predicate,
            consequence,
        } = guard;
        items.extend([
            Item::Form(name),
            Item::Node(predicate),
            Item::Node(consequence),
        ]);
    }
}

/// The items of a closure's own body: its defaults, its guards, its body.
fn closure_items<'p>(closure: &'p ClosureBody, items: &mut Vec<Item<'p>>) {
    let ClosureBody {
        value_type: _,
        slot_count: _,
        captures: _,
        defaults,
        body,
        entry_guard,
        exit_guard,
    } = closure;
    items.extend(defaults.iter().map(|(_, node)| Item::Node(node)));
    guard_items(entry_guard.as_ref(), exit_guard.as_ref(), items);
    items.push(Item::Node(body));
}

/// The items of a construction: the variant's form, the node's, the operands.
fn construction_items<'p>(construction: &'p Construction, items: &mut Vec<Item<'p>>) {
    let construct = Item::Form(form::CONSTRUCT);
    match construction {
        Construction::Tuple(operands) => {
            items.extend([Item::Form(form::CONSTRUCTION_TUPLE), construct]);
            items.extend(operands.iter().map(Item::Node));
        }
        Construction::Record(fields) => {
            items.extend([Item::Form(form::CONSTRUCTION_RECORD), construct]);
            items.extend(fields.iter().map(|(_, node)| Item::Node(node)));
        }
        Construction::Wrapper(operand) => {
            items.extend([
                Item::Form(form::CONSTRUCTION_WRAPPER),
                construct,
                Item::Node(operand),
            ]);
        }
        Construction::Case { case: _, fields } => {
            items.extend([Item::Form(form::CONSTRUCTION_CASE), construct]);
            items.extend(fields.iter().map(|(_, node)| Item::Node(node)));
        }
        Construction::List(operands) => {
            items.extend([Item::Form(form::CONSTRUCTION_LIST), construct]);
            items.extend(operands.iter().map(Item::Node));
        }
        Construction::Dict(entries) => {
            items.extend([Item::Form(form::CONSTRUCTION_DICT), construct]);
            for (key, value) in entries {
                items.extend([Item::Node(key), Item::Node(value)]);
            }
        }
    }
}

/// The types a call of `target` writes a descriptor of: the type arguments
/// of its callee, and for a selected call those of the receiver, the
/// interface's arguments and the member's own.
fn call_descriptors(program: &CheckedProgram, target: &CallTarget) -> Vec<Type> {
    let mut types = match target {
        CallTarget::Value(_) => return Vec::new(),
        _ => layout::type_arguments(program, target).unwrap_or_default(),
    };
    if let CallTarget::Contract(call) = target {
        types.push(call.receiver.clone());
        types.extend(call.arguments.iter().cloned());
        types.extend(call.member_arguments.iter().cloned());
    }
    types
}

/// The bodies the lowering walks and writes: those
/// [`CheckedProgram::reachable_admitting`] lists when it admits a member of
/// a declared implementation of `Equatable` or `Ordered` only if the
/// program can select that implementation.
///
/// A call that selects at run time enters a row only if a descriptor matches
/// its receiver key. Every descriptor a run holds is a type the lowering
/// writes, or one instantiated from such types over others, so each node of
/// it has the head of a node of a type the lowering writes: one a call, a
/// function value, a widening or an invariant of a body names, or the
/// receiver, an argument or a choice of a row a run can select, which an
/// entry or a selection of a choice writes. So a row can be selected only if
/// the head of its receiver is among those heads. Admitting a row can reach
/// more bodies and more rows, so the admitted rows are found as a least fixed
/// point.
pub(crate) fn bodies(program: &CheckedProgram) -> Vec<Body> {
    let set = program.module_set();
    let structural = [vibra_ir::Library::Equatable, vibra_ir::Library::Ordered]
        .into_iter()
        .filter_map(|library| set.library().get(library))
        .collect::<Vec<_>>();
    // The declared row of each member of the two interfaces, by function.
    let mut gated = BTreeMap::new();
    for (position, row) in set.implementations().iter().enumerate() {
        if structural.contains(&&row.contract().interface) {
            for (_, function) in row.members() {
                gated.insert(*function, position);
            }
        }
    }
    if gated.is_empty() {
        return program.reachable();
    }
    let mut selectable = BTreeSet::new();
    loop {
        let bodies = program.reachable_admitting(&|function| {
            gated
                .get(&function)
                .is_none_or(|row| selectable.contains(row))
        });
        let mut walk = Walk::new(program, &bodies, Roots::Entry);
        while let Some(item) = walk.step() {
            walk.answer(item);
        }
        let mut heads = Heads::default();
        for ty in &walk.descriptors {
            heads.add(ty);
        }
        // The rows a run can select, and the types their entries write.
        let mut rows = BTreeSet::new();
        loop {
            let mut grown = false;
            for (position, row) in set.implementations().iter().enumerate() {
                // A selection matches the receiver and the positional arguments.
                if !rows.contains(&position)
                    && heads.has(row.receiver())
                    && row.contract().arguments.iter().all(|ty| heads.has(ty))
                {
                    rows.insert(position);
                    let choices = row.choices().entries().iter().map(|(_, ty)| ty);
                    for ty in std::iter::once(row.receiver())
                        .chain(&row.contract().arguments)
                        .chain(choices)
                    {
                        heads.add(ty);
                    }
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
        let wanted = gated
            .values()
            .copied()
            .filter(|row| rows.contains(row))
            .collect::<BTreeSet<_>>();
        if wanted.is_subset(&selectable) {
            return bodies;
        }
        selectable.extend(wanted);
    }
}

/// The heads of the nodes of the types a program writes descriptors of: the
/// form of each node with its head row, or its component count or position.
#[derive(Default)]
struct Heads {
    types: TypeInterner,
    seen: std::collections::HashSet<(
        vibra_exec::TypeForm,
        Option<vibra_exec::TypeHead>,
        u32,
    )>,
    visited: BTreeSet<u32>,
}

impl Heads {
    fn head(
        &self,
        node: TypeRef,
    ) -> Option<(vibra_exec::TypeForm, Option<vibra_exec::TypeHead>, u32)> {
        let node = self.types.nodes().get(node.index())?;
        Some(if node.form.has_head_row() {
            let row = usize::try_from(node.head).ok()?;
            (node.form, Some(self.types.heads().get(row)?.clone()), 0)
        } else {
            (node.form, None, node.head)
        })
    }

    /// Adds the head of each node of `ty` but a binder. A type the table
    /// cannot hold is no descriptor a program writes.
    fn add(&mut self, ty: &Type) {
        let Ok(node) = self.types.intern(ty) else {
            return;
        };
        let mut pending = vec![node];
        while let Some(node) = pending.pop() {
            if !self.visited.insert(node.0) {
                continue;
            }
            if let Some(head) = self.head(node)
                && head.0 != vibra_exec::TypeForm::Param
            {
                self.seen.insert(head);
            }
            if let Some(found) = self.types.nodes().get(node.index()) {
                pending.extend(found.components.iter().copied());
            }
        }
    }

    /// Whether the head of `ty` is among those added.
    fn has(&mut self, ty: &Type) -> bool {
        let Ok(node) = self.types.intern(ty) else {
            return false;
        };
        // A binder of the key matches any type.
        self.head(node).is_some_and(|head| {
            head.0 == vibra_exec::TypeForm::Param || self.seen.contains(&head)
        })
    }
}

/// The items of a call's target: the target's form, the form of the call
/// itself, `call`, and the callee of a call of a value. `defaulted` says that
/// the call leaves a label to its default.
fn call_items<'p>(
    walk: &mut Walk<'p>,
    call: &'static str,
    target: &'p CallTarget,
    defaulted: bool,
    items: &mut Vec<Item<'p>>,
    origin: &'p SourceOrigin,
) {
    let program = walk.program;
    match target {
        CallTarget::Direct {
            function,
            type_arguments,
        } => {
            items.extend([Item::Form(form::CALL_TARGET_DIRECT), Item::Form(call)]);
            // An assertion is applied at the call, which compares at the type
            // the call names. At a type open in the activation each operand
            // is widened with the descriptor of that type first.
            if assertion(program.module_set(), *function)
                == Some(CompilerIntrinsic::AssertEqual)
                && let Some(ty) = type_arguments.first()
            {
                items.push(Item::Equality(ty, origin));
                if !ty.is_closed() {
                    items.extend([
                        Item::Form(form::WIDEN_TO_INTERFACE),
                        Item::Form(form::OPEN_WIDENING),
                    ]);
                    walk.descriptors.push(ty.clone());
                }
            }
        }
        CallTarget::Value(callee) => {
            items.extend([Item::Form(form::CALL_TARGET_VALUE), Item::Form(call)]);
            match layout::type_of(program.module_set(), callee) {
                Some(Type::Proc(_)) => items.push(Item::Form(form::PROCEDURE_CALL)),
                Some(Type::Fn(ref sig))
                    if sig.result == Type::Void
                        && sig.labels.is_empty()
                        && matches!(sig.parameters.as_slice(), [a, b] if a == b) =>
                {
                    items.push(Item::IndirectEquality(origin));
                }
                _ => {}
            }
            if defaulted {
                items.push(Item::Form(form::VALUE_DEFAULT));
            }
            items.push(Item::Node(callee));
        }
        CallTarget::Contract(_) => {
            items.extend([Item::Form(form::CALL_TARGET_CONTRACT), Item::Form(call)]);
        }
    }
    if !matches!(target, CallTarget::Value(_)) {
        match layout::callee(program, target) {
            Some((id, ty)) => {
                walk.calls.entry(id).or_insert(origin);
                if matches!(ty, Type::Proc(_)) {
                    items.push(Item::Form(form::PROCEDURE_CALL));
                }
            }
            // Selected labels and the body use the same implementation key.
            // The checked reachability walk includes every possible body.
            // A call of an interface nothing implements never runs: it lowers
            // to its operands and a trap.
            None if matches!(target, CallTarget::Contract(call)
                if select::selectable(program.module_set(), call)
                    || select::vacant(program.module_set(), call)) =>
            {
                if matches!(
                    layout::callee_type(program.module_set(), target),
                    Some(Type::Proc(_))
                ) {
                    items.push(Item::Form(form::PROCEDURE_CALL));
                }
            }
            // A member the descriptor of an interface value selects, or the
            // member its interface binds for a sealed grant.
            None if matches!(target, CallTarget::Contract(call)
                if select::held(program.module_set(), call)) =>
            {
                let set = program.module_set();
                if let CallTarget::Contract(call) = target {
                    if let Some(grant) = set.grant_contract_target(call) {
                        walk.calls.entry(grant).or_insert(origin);
                    }
                    if matches!(layout::callee_type(set, target), Some(Type::Proc(_))) {
                        items.push(Item::Form(form::PROCEDURE_CALL));
                    }
                }
            }
            None => items.push(Item::Form(form::DYNAMIC_CONTRACT)),
        }
    }
}

/// The assertion row the function `function` of `set` is bound to, if it is
/// bound to one.
fn assertion(set: &CheckedModuleSet, function: usize) -> Option<CompilerIntrinsic> {
    match set.functions().get(function).map(|function| &function.body) {
        Some(FunctionBody::Intrinsic { intrinsic, .. })
            if matches!(
                intrinsic,
                CompilerIntrinsic::AssertTrue
                    | CompilerIntrinsic::AssertFalse
                    | CompilerIntrinsic::AssertEqual
            ) =>
        {
            Some(*intrinsic)
        }
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::panic)]
fn reason(error: LowerError) -> Refusal {
    let LowerError::Refused(reason, _) = error else {
        panic!("{error}")
    };
    reason
}

// The hand-built IR the tests of `vibra-ir` build on, under the lints of
// that crate's test target. Declared at the crate root: a path under an
// inline module resolves through a directory named after the module.
#[cfg(test)]
#[allow(dead_code, clippy::expect_used, clippy::unwrap_used)]
#[path = "../../vibra-ir/tests/it/fixtures.rs"]
mod fixtures;

// Prepared targets, shared with the integration tests.
#[cfg(test)]
#[allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]
#[path = "../tests/support/targets.rs"]
mod targets;

#[cfg(test)]
#[test]
fn metadata_reaches_emission() {
    let target = targets::STAT.target();
    let mut count = 0;
    assert!(
        lower_counted(&target.program, &targets::leaves(&target), || count += 1)
            .is_ok()
    );
    assert!(count > 0);
}

#[cfg(test)]
#[test]
fn bytes_and_str_pack_before_emission() {
    let grants = "[@out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}]";
    let mut results = Vec::new();
    for (interface, payload) in [
        ("StdoutBytes", "Bytes([65u8])"),
        ("StdoutText", "Str(['a' '\u{e9}'])"),
        ("StdoutText", "\"é\""),
    ] {
        let target = targets::target(
            &targets::project(&format!("@std.io.{interface}"), grants),
            &format!("use @std.process.ExitCode enduse
                use @std.io.{interface} enduse
                proc main takes {{out: {interface}}} returns code: ExitCode performs {{{interface}}}
                  do let _ be await {interface}.write(out {payload}) endlet
                     return ExitCode(0u8)
                endproc"),
        );
        let mut count = 0;
        let result =
            lower_counted(&target.program, &targets::leaves(&target), || count += 1);
        results.push((count, result.err().map(reason)));
    }
    assert_eq!(results, [(2, None), (2, None), (2, None),]);
}

#[cfg(test)]
#[test]
fn packed_patterns_atom_and_tuple_keys_and_package_wrappers_lower() {
    for (body, refusal, units) in [
        ("let Str(xs) be \"abc\" endlet", None, 1),
        ("let Str(xs) be Str(['a']) endlet", None, 1),
        ("let Bytes(xs) be Bytes([]) endlet", None, 1),
        // Two atom keys are compared by the structural order of atoms.
        (
            "let d: Dict(Atom U8) be [@y = 1u8 @x = 2u8] endlet",
            None,
            2,
        ),
        (
            // The sole pair cannot invoke either comparator.
            "let d: Dict({I32 I32} U8) be [{1i32 2i32} = 1u8] endlet",
            None,
            1,
        ),
        (
            "let d: Dict(I32 U8) be [2i32 = 1u8 1i32 = 2u8] endlet",
            None,
            4,
        ),
        ("let Packet(xs) be Packet([65u8]) endlet", None, 1),
    ] {
        let target = targets::target(
            &targets::project("", "[=]"),
            &format!(
                "use @std.process.ExitCode enduse
             type Packet of List(U8) endtype
             proc main returns code: ExitCode do {body} return ExitCode(0u8) endproc"
            ),
        );
        let mut count = 0;
        let result = lower_counted(&target.program, &[], || count += 1);
        assert_eq!(count, units, "{body}");
        assert_eq!(
            result.err().map(reason),
            refusal.map(Refusal::NotLowered),
            "{body}"
        );
    }
}

#[cfg(test)]
#[test]
fn model_dispatch_depends_on_reachable_widening() {
    for extra in ["let _ be sample() endlet", ""] {
        let target = targets::imported_model(extra);
        let model = |id: usize| {
            target
                .program
                .module_set()
                .functions()
                .get(id)
                .is_some_and(|f| {
                    f.name.contains("app.models") && f.name.ends_with(".read")
                })
        };
        assert!(
            target
                .program
                .module_set()
                .flow()
                .functions
                .get(target.program.entry())
                .is_some_and(|facts| facts.calls.iter().any(|id| model(*id)))
        );
        assert_eq!(
            target
                .program
                .reachable()
                .iter()
                .any(|body| matches!(body, Body::Function(id) if model(*id))),
            !extra.is_empty()
        );
        let mut count = 0;
        let result =
            lower_counted(&target.program, &targets::leaves(&target), || count += 1);
        // The call lowers either way. Only where a model can reach the
        // receiver does it test which of the two the object is.
        assert!(result.is_ok(), "{result:?}");
        let Some(program) = result.ok() else { continue };
        let tests = program
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .flat_map(|block| &block.insts)
            .any(|inst| matches!(inst, vibra_exec::Inst::Sealed { .. }));
        assert_eq!(tests, !extra.is_empty(), "{program}");
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Arc;

    use vibra_ir::external::CompilerIntrinsic;
    use vibra_ir::external::host::HostOp;
    use vibra_ir::{
        Arguments, CallTarget, CheckedFunction, CheckedModuleSet, CheckedProgram,
        ClosureBody, Constant, Construction, Expr, FnType, FunctionBody, HostBinding,
        MatchArm, Pattern, Type, Value,
    };

    use super::{Item, Walk, form, function_items};

    use super::fixtures;
    use super::fixtures::{
        call, function, global, int, library_definitions, node, signature,
    };

    fn int_function(name: &str, body: vibra_ir::Node) -> vibra_ir::CheckedFunction {
        function(name, signature(Vec::new(), Type::I32), body, 0)
    }

    /// The lowering names a refused form only through `form`, so the list of
    /// names cannot drift from the places that return one.
    #[test]
    fn every_form_is_named_through_the_constants() {
        let source = include_str!("lib.rs");
        let code = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert!(!code.contains("NotLowered(\""), "a literal form name");
        assert!(!code.contains("Form(\""), "a literal form name");
        let mut seen = std::collections::BTreeSet::new();
        for name in form::SLICE.iter().chain(form::REFUSED) {
            assert!(seen.insert(*name), "{name} is listed twice");
        }
    }

    /// The walk follows what the entry reaches, in the order of the module
    /// documentation, and never looks at a body nothing reaches.
    #[test]
    fn the_walk_follows_the_reachable_bodies_in_order() {
        // 0: the entry, `second(third())` in a sequence after a read of the
        // module value; 1: `second`, a variable; 2: `third`, a literal;
        // 3: `unreachable`, a `match`.
        let entry = int_function(
            "main",
            node(Expr::Sequence(vec![
                node(Expr::Global(0)),
                call(1, vec![call(2, Vec::new())]),
            ])),
        );
        let second = function(
            "second",
            signature(vec![Type::I32], Type::I32),
            fixtures::variable(0, Type::I32),
            1,
        );
        let third = int_function("third", int(3));
        let unreachable = int_function(
            "unreachable",
            node(Expr::Match {
                subject: Box::new(int(0)),
                arms: vec![MatchArm {
                    pattern: Pattern::Discard,
                    body: int(1),
                }],
                value_type: Type::I32,
            }),
        );
        let set = CheckedModuleSet::try_new(vibra_ir::ModuleSetParts {
            library: fixtures::library_without(&[
                vibra_ir::Library::Iter,
                vibra_ir::Library::Equatable,
                vibra_ir::Library::Ordered,
                vibra_ir::Library::Encodable,
            ]),
            types: library_definitions(),
            globals: vec![global("value", Type::I32, int(7))],
            functions: vec![entry, second, third, unreachable],
            ..vibra_ir::ModuleSetParts::default()
        })
        .unwrap();
        let program = CheckedProgram::for_entry(set, 0).unwrap();
        let forms: Vec<&str> =
            Walk::new(&program, &program.reachable(), super::Roots::Entry)
                .collect::<Result<_, _>>()
                .unwrap();
        assert_eq!(
            forms,
            [
                // The entry: the sequence, the read, then the outer call with
                // its target first, and its argument.
                form::SEQUENCE,
                form::GLOBAL,
                form::CALL_TARGET_DIRECT,
                form::CALL,
                form::CALL_TARGET_DIRECT,
                form::CALL,
                form::BODY_EXPR,
                // The module value it reads, then the functions it enters, by
                // index.
                form::LITERAL,
                form::VARIABLE,
                form::BODY_EXPR,
                form::LITERAL,
                form::BODY_EXPR,
            ]
        );
        assert!(!forms.contains(&form::MATCH));
        assert!(!forms.contains(&form::MATCH_ONE_ARM));
    }

    /// The parameter and result types of `dict.fromList` from `Atom` to
    /// `U64`, a registered row outside the execution rows: `List({Atom U64})`
    /// and `Dict(Atom U64)`.
    fn unruled_types() -> (Type, Type) {
        let entry = Type::Tuple(vec![Type::Atom, Type::U64]);
        let dict = fixtures::library_type(
            vibra_ir::Library::Dict,
            vec![Type::Atom, Type::U64],
        );
        (Type::list(entry), dict)
    }

    /// The forms no program has first are met where the module documentation
    /// puts them: a construction and a call after what they hold, a capture
    /// inside its closure, a default among a call's arguments, and a body
    /// bound to a registry row as the form of its function.
    #[test]
    fn the_walk_meets_the_forms_that_are_never_first() {
        let stepping = Type::function(FnType {
            parameters: vec![Type::I32],
            labels: fixtures::named(vec![("step", Type::I32)]),
            result: Type::I32,
        });
        // `fn(I32 step: I32 = 5) -> I32` over one capture, which it returns.
        let closure = node(Expr::Closure {
            closure: Arc::new(ClosureBody {
                value_type: stepping,
                slot_count: 2,
                captures: vec![Type::I32],
                defaults: vec![("step".to_owned(), int(5))],
                body: node(Expr::Captured {
                    slot: 0,
                    value_type: Type::I32,
                }),
                entry_guard: None,
                exit_guard: None,
            }),
            captures: vec![int(9)],
        });
        let stepped = node(Expr::Call {
            target: CallTarget::Value(Box::new(closure)),
            arguments: Arguments {
                positional: vec![int(1)],
                labelled: vec![("step".to_owned(), node(Expr::Default(Type::I32)))],
            },
        });
        let (items, step) = unruled_types();
        let next = node(Expr::TailCall {
            target: CallTarget::Direct {
                function: 0,
                type_arguments: Vec::new(),
            },
            arguments: fixtures::positional(vec![node(Expr::Literal(
                Constant::new(items.clone(), Value::List(Vec::new())).unwrap(),
            ))]),
        });
        // 0: `next`, bound to the row `dict.fromList`; 1: the entry, which
        // builds a pair, calls the closure, and ends in a tail call of 0.
        let entry = function(
            "main",
            signature(Vec::new(), step.clone()),
            node(Expr::Let {
                slot: Some(0),
                value: Box::new(node(Expr::Construct {
                    value_type: Type::Tuple(vec![Type::I32, Type::I32]),
                    construction: Construction::Tuple(vec![int(1), int(2)]),
                })),
                body: Box::new(node(Expr::Let {
                    slot: None,
                    value: Box::new(stepped),
                    body: Box::new(next),
                })),
            }),
            1,
        );
        let set = CheckedModuleSet::try_new(vibra_ir::ModuleSetParts {
            library: fixtures::library_without(&[
                vibra_ir::Library::Iter,
                vibra_ir::Library::Equatable,
                vibra_ir::Library::Ordered,
                vibra_ir::Library::Encodable,
            ]),
            types: library_definitions(),
            functions: vec![
                CheckedFunction::external(
                    "next",
                    signature(vec![items], step),
                    CompilerIntrinsic::DictFromList,
                    vec![Type::Atom, Type::U64],
                    fixtures::origin(),
                ),
                entry,
            ],
            ..vibra_ir::ModuleSetParts::default()
        })
        .unwrap();
        let program = CheckedProgram::for_entry(set, 1).unwrap();
        let reached = program.reachable();
        let mut disabled = Walk::new(&program, &reached, super::Roots::Entry);
        disabled.recipe = |_| None;
        let mut walk = disabled.collect::<Vec<_>>();
        assert_eq!(
            walk.pop(),
            Some(Err(super::Refusal::UnsupportedIntrinsic(
                CompilerIntrinsic::DictFromList
            )))
        );
        let forms: Vec<&str> = walk.into_iter().map(Result::unwrap).collect();
        assert_eq!(
            forms,
            [
                form::LET,
                form::CONSTRUCTION_TUPLE,
                form::CONSTRUCT,
                form::LITERAL,
                form::LITERAL,
                form::LET,
                // The call of the closure: its target, the call, the label
                // it leaves to the value's default, then the closure with
                // its capture, its default, and its body.
                form::CALL_TARGET_VALUE,
                form::CALL,
                form::VALUE_DEFAULT,
                form::CLOSURE,
                form::LITERAL,
                form::LITERAL,
                form::CAPTURED,
                form::LITERAL,
                form::DEFAULT,
                form::CALL_TARGET_DIRECT,
                form::TAIL_CALL,
                // A string constant is a literal of the slice.
                form::LITERAL,
                form::BODY_EXPR,
                // The function the entry enters.
                form::BODY_INTRINSIC,
            ]
        );

        // A member bound to a row of the host registry names its form, then the
        // row. It is reached only through its interface, so it is read here as
        // the walk reads any function.
        let mut host = function("read", signature(Vec::new(), Type::Void), int(0), 0);
        host.body = FunctionBody::Host(HostBinding::Operation(HostOp::FsReadText));
        let mut items = Vec::new();
        function_items(program.module_set(), &host, false, &mut items);
        assert!(
            matches!(
                items.as_slice(),
                [
                    Item::Form(form::BODY_HOST),
                    Item::Host(HostBinding::Operation(HostOp::FsReadText), _)
                ]
            ),
            "{items:?}"
        );
    }

    /// The operands of a product are its cells one for one, whatever order
    /// they are written in: a field left out, a field written twice, a field
    /// the type does not have, and a component too few or too many are each
    /// no bijection, and nothing is emitted for them.
    #[test]
    fn the_operands_of_a_product_are_its_cells_one_for_one() {
        let set = CheckedModuleSet::try_new(vibra_ir::ModuleSetParts {
            library: fixtures::library_without(&[
                vibra_ir::Library::Iter,
                vibra_ir::Library::Equatable,
                vibra_ir::Library::Ordered,
                vibra_ir::Library::Encodable,
            ]),
            types: library_definitions(),
            ..vibra_ir::ModuleSetParts::default()
        })
        .unwrap();
        let cells = |ty: &Type, construction: &Construction| {
            let product = super::layout::product(&set, ty).unwrap();
            let operands = product.operands(construction)?;
            Some(operands.iter().map(|(cell, _)| *cell).collect::<Vec<_>>())
        };
        let record = |names: &[&str]| {
            Construction::Record(
                names
                    .iter()
                    .map(|name| ((*name).to_owned(), int(1)))
                    .collect(),
            )
        };
        let tuple = |count: usize| Construction::Tuple(vec![int(1); count]);

        let fields = Type::Record(fixtures::named(vec![
            ("b", Type::I32),
            ("a", Type::I32),
            ("c", Type::I32),
        ]));
        assert_eq!(
            cells(&fields, &record(&["a", "b", "c"])),
            Some(vec![0, 1, 2])
        );
        assert_eq!(
            cells(&fields, &record(&["c", "a", "b"])),
            Some(vec![2, 0, 1])
        );
        for names in [
            &["a", "b"][..],
            &["a", "b", "b"],
            &["a", "b", "c", "c"],
            &["a", "b", "d"],
            &[],
        ] {
            assert_eq!(cells(&fields, &record(names)), None, "{names:?}");
        }
        assert_eq!(cells(&fields, &tuple(3)), None);

        let components = Type::Tuple(vec![Type::I32; 3]);
        assert_eq!(cells(&components, &tuple(3)), Some(vec![0, 1, 2]));
        assert_eq!(cells(&components, &tuple(2)), None);
        assert_eq!(cells(&components, &tuple(4)), None);
        assert_eq!(cells(&components, &record(&["a", "b", "c"])), None);
        assert_eq!(cells(&Type::Tuple(Vec::new()), &tuple(0)), Some(Vec::new()));
        assert!(super::layout::product(&set, &Type::I32).is_none());
        assert!(super::layout::product(&set, &Type::list(Type::I32)).is_none());
    }

    #[test]
    fn unsupported_intrinsic_refused_before_emission() {
        // A registered row outside the execution rows; the signature is the
        // fixture's own.
        let row = CompilerIntrinsic::DictFromList;
        let (items, step) = unruled_types();
        let literal = || {
            node(Expr::Literal(
                Constant::new(items.clone(), Value::List(Vec::new())).unwrap(),
            ))
        };
        let entry = function(
            "main",
            signature(vec![], step.clone()),
            call(1, vec![literal()]),
            0,
        );
        let member = CheckedFunction::external(
            "next",
            signature(vec![items], step),
            row,
            vec![Type::Atom, Type::U64],
            fixtures::origin(),
        );
        let set = CheckedModuleSet::try_new(vibra_ir::ModuleSetParts {
            library: fixtures::library_without(&[
                vibra_ir::Library::Iter,
                vibra_ir::Library::Equatable,
                vibra_ir::Library::Ordered,
                vibra_ir::Library::Encodable,
            ]),
            types: library_definitions(),
            functions: vec![entry, member],
            ..vibra_ir::ModuleSetParts::default()
        })
        .unwrap();
        let program = CheckedProgram::for_entry(set, 0).unwrap();
        let reached = program.reachable();
        let mut disabled = Walk::new(&program, &reached, super::Roots::Entry);
        disabled.recipe = |_| None;
        let error = super::check_walk(disabled).unwrap_err();
        assert_eq!(
            error,
            super::LowerError::Refused(
                super::Refusal::UnsupportedIntrinsic(row),
                fixtures::origin()
            )
        );
        assert!(error.to_string().ends_with(&row.symbol()));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[test]
fn atk_native_refused_before_lowering() {
    use fixtures::{
        call, function, library_definitions, library_without, node, signature, void,
    };
    use vibra_ir::{Library, ModuleSetParts};
    let make = |name, body| function(name, signature(vec![], Type::Void), body, 0);
    // A constant pattern, which no executor tests before step 63.
    let third = node(Expr::Match {
        subject: Box::new(void()),
        arms: vec![
            MatchArm {
                pattern: Pattern::Literal(
                    vibra_ir::Constant::new(Type::Void, vibra_ir::Value::Void).unwrap(),
                ),
                body: void(),
            },
            MatchArm {
                pattern: Pattern::Discard,
                body: void(),
            },
        ],
        value_type: Type::Void,
    });
    let set = CheckedModuleSet::try_new(ModuleSetParts {
        library: library_without(&[
            Library::Iter,
            Library::Equatable,
            Library::Ordered,
            Library::Encodable,
        ]),
        types: library_definitions(),
        functions: vec![
            make("main", call(1, vec![])),
            make("middle", call(2, vec![])),
            make("last", third),
        ],
        ..ModuleSetParts::default()
    })
    .unwrap();
    let program = CheckedProgram::for_entry(set, 0).unwrap();
    assert_eq!(
        program.reachable(),
        [Body::Function(0), Body::Function(1), Body::Function(2)]
    );
    let mut count = 0;
    let result = lower_counted(&program, &[], || count += 1);
    assert_eq!(count, 0);
    assert_eq!(
        result.map_err(reason),
        Err(Refusal::NotLowered(form::OTHER_PATTERN))
    );
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[test]
fn a_plan_in_a_record_lowers_both_reachable_functions() {
    use fixtures::{call, function, library_definitions, node, signature, void};
    use vibra_ir::{
        IntentType, Library, ModuleSetParts, NamedTypes, ProcType, Row, SignatureRecord,
    };
    let work = SignatureRecord::new(
        Vec::new(),
        Type::Proc(Box::new(ProcType {
            parameters: Vec::new(),
            labels: NamedTypes::empty(),
            result: Type::Void,
            effects: Row::empty(),
        })),
    )
    .unwrap();
    let plan = Type::Intent(Box::new(IntentType {
        result: Type::Void,
        effects: Row::empty(),
    }));
    let record = node(Expr::Construct {
        value_type: Type::Record(fixtures::named(vec![("plan", plan)])),
        construction: Construction::Record(vec![(
            "plan".to_owned(),
            call(0, Vec::new()),
        )]),
    });
    for value in [record, call(0, Vec::new())] {
        let body = node(Expr::Let {
            slot: None,
            value: Box::new(value),
            body: Box::new(void()),
        });
        let set = CheckedModuleSet::try_new(ModuleSetParts {
            library: fixtures::library_without(&[
                Library::Iter,
                Library::Equatable,
                Library::Ordered,
                Library::Encodable,
            ]),
            types: library_definitions(),
            functions: vec![
                function("work", work.clone(), void(), 0),
                function("main", signature(Vec::new(), Type::Void), body, 0),
            ],
            ..ModuleSetParts::default()
        })
        .unwrap();
        let program = CheckedProgram::for_entry(set, 1).unwrap();
        let mut count = 0;
        let result = lower_counted(&program, &[], || count += 1);
        result.unwrap();
        assert_eq!(count, 2);
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
#[path = "../tests/support/fold.rs"]
mod fold_fixture;

#[test]
#[allow(clippy::unwrap_used)]
fn fold_recipe_controls_preflight_and_emits_a_resumable_loop() {
    use vibra_exec::{Callee, Inst, Terminator};
    let row = CompilerIntrinsic::ListFold;
    for registry in [false, true] {
        let program = fold_fixture::fold(&[2, 5], registry, false);
        let bodies = bodies(&program);
        let mut disabled = Walk::new(&program, &bodies, Roots::Entry);
        disabled.recipe = |r| {
            if r == CompilerIntrinsic::ListFold {
                None
            } else {
                expansion(r)
            }
        };
        assert!(
            matches!(check_walk(disabled), Err(LowerError::Refused(Refusal::UnsupportedIntrinsic(r), _)) if r == row)
        );
        assert!(uses(&program).intrinsics.contains(&row));
        let ir = lower(&program).unwrap();
        vibra_exec::verified(&ir).unwrap();
        assert!(ir.functions.iter().flat_map(|f| &f.blocks).flat_map(|b| &b.insts).all(|inst| !matches!(inst, Inst::Intrinsic {intrinsic, ..} if *intrinsic == row)));
        assert!(ir.functions.iter().any(|f| f.blocks.iter().enumerate().any(|(at, block)| {
            let Terminator::Call {callee: Callee::Indirect(_, _), resume, ..} = block.term else {return false;};
            matches!(f.blocks.get(resume.index()).map(|b| &b.term), Some(Terminator::Jump(target)) if target.index() < at)
        })));
    }
}
