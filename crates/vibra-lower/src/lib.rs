//! Lowers a checked program to the execution IR of `vibra-exec`.
//!
//! No form of the checked IR is lowered: [`lower`] walks the program and
//! answers [`LowerError::NotLowered`] with the name of the first form it
//! meets, and never a partial program. The names are the closed list
//! [`form::ALL`]: one for each variant of `vibra_ir::Expr`,
//! `vibra_ir::Construction`, `vibra_ir::CallTarget`, and
//! `vibra_ir::FunctionBody`, and one each for an entry guard, an exit guard,
//! and an entry that takes parameters.
//!
//! # The order of the walk
//!
//! The walk is fixed, so the form a program is refused for is a function of
//! the program alone:
//!
//! - **Bodies.** The entry function first; then each function, module value,
//!   and closure a walked body reaches, in the order the bodies were walked
//!   and, within one body, module values before functions before callable
//!   values, each by ascending index. What a body reaches is what the checked
//!   IR records of it (`vibra_ir::Facts`): the module values it reads, the
//!   functions it enters, and the callables it creates as values. A body that
//!   nothing walked reaches is never looked at.
//! - **A function.** That the entry takes parameters; the defaults of its
//!   labelled parameters; its entry guard, then the guard's predicate and
//!   consequence; its exit guard, likewise; then its body.
//! - **A body.** A row of a registry is its own form. A source body is walked
//!   node by node, and names its own form after them.
//! - **A node.** The variant a construction or a call target holds, then the
//!   node's own variant, then its operands in the order the checked IR
//!   declares them. A closure's captures come before the closure's own
//!   defaults, guards, and body.
//!
//! Nothing here recurses on the nesting of a body: the nodes still to walk
//! are a stack of the walk, and the bodies still to walk are a queue.

use std::collections::{BTreeSet, VecDeque};
use std::fmt;

use vibra_exec::Program;
use vibra_ir::{
    CallTarget, Callable, CheckedFunction, CheckedModuleSet, CheckedProgram,
    ClosureBody, Construction, ExitGuard, Expr, Facts, FunctionBody, Guard, Node, Type,
};

/// Defines the names of [`form`] and the list of all of them together, so the
/// list cannot omit one.
macro_rules! forms {
    ($($(#[$meta:meta])* $name:ident = $text:literal;)*) => {
        /// The names of the forms [`lower`] refuses, as [`LowerError::NotLowered`]
        /// carries them. The lowering names a form only through these
        /// constants, so [`form::ALL`] is every name it can return, and a
        /// consumer that maps a name to the work that will lower it can be
        /// checked against the list.
        ///
        /// A variant of the checked IR is named by its path, such as
        /// `Expr::Literal`. The list is in the order the checked IR declares
        /// what it names.
        pub mod form {
            $($(#[$meta])* pub const $name: &str = $text;)*

            /// Every name of this module, in declaration order.
            pub const ALL: &[&str] = &[$($name),*];
        }
    };
}

forms! {
    /// A constant.
    LITERAL = "Expr::Literal";
    /// An application of a `@compiler` row.
    INTRINSIC = "Expr::Intrinsic";
    /// Statements run first to last.
    SEQUENCE = "Expr::Sequence";
    /// A read of a slot of the activation.
    VARIABLE = "Expr::Variable";
    /// A read of a module value.
    GLOBAL = "Expr::Global";
    /// A module function as a value.
    FUNCTION = "Expr::Function";
    /// An anonymous callable and the values it captures.
    CLOSURE = "Expr::Closure";
    /// A read of the environment of the closure being run.
    CAPTURED = "Expr::Captured";
    /// A `let`.
    LET = "Expr::Let";
    /// A refutable `let … else`.
    LET_ELSE = "Expr::LetElse";
    /// A `match`.
    MATCH = "Expr::Match";
    /// An `if`.
    IF = "Expr::If";
    /// A construction.
    CONSTRUCT = "Expr::Construct";
    /// A field read of a record.
    FIELD = "Expr::Field";
    /// A lookup by application.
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
    /// A value widened to an interface value type.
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
    /// The construction of a dict.
    CONSTRUCTION_DICT = "Construction::Dict";
    /// A call of a module function.
    CALL_TARGET_DIRECT = "CallTarget::Direct";
    /// A call of a callable value.
    CALL_TARGET_VALUE = "CallTarget::Value";
    /// A call of a member of an interface.
    CALL_TARGET_CONTRACT = "CallTarget::Contract";
    /// `requires C else V`.
    ENTRY_GUARD = "entry guard";
    /// `ensures C else V`.
    EXIT_GUARD = "exit guard";
    /// A function whose body is a checked expression.
    BODY_EXPR = "FunctionBody::Expr";
    /// A function bound to a row of the `@compiler` registry.
    BODY_INTRINSIC = "FunctionBody::Intrinsic";
    /// A member bound to a row of the host registry.
    BODY_HOST = "FunctionBody::Host";
    /// An entry that takes a parameter.
    ENTRY_WITH_PARAMETERS = "entry with parameters";
}

/// Why a checked program was not lowered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LowerError {
    /// The program reaches a form that is not lowered. The text names it: a
    /// name of [`form::ALL`].
    NotLowered(&'static str),
    /// The program is not what the checker produces; the text names how.
    Malformed(&'static str),
}

impl fmt::Display for LowerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotLowered(form) => write!(formatter, "not lowered: {form}"),
            Self::Malformed(what) => {
                write!(formatter, "malformed checked program: {what}")
            }
        }
    }
}

impl std::error::Error for LowerError {}

/// Lowers `program` to execution IR.
///
/// # Errors
///
/// [`LowerError::NotLowered`] with the first form the walk of the module
/// documentation meets. Every function has a form, so that is every program.
pub fn lower(program: &CheckedProgram) -> Result<Program, LowerError> {
    match Walk::new(program).next() {
        Some(form) => Err(LowerError::NotLowered(form)),
        None => Err(LowerError::Malformed("the entry is no function of the set")),
    }
}

/// A body the walk follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Function(usize),
    Global(usize),
    /// A closure, by its number in the module set's flow. Its nodes are
    /// walked where it is created; this follows what its body reaches.
    Closure(usize),
}

/// What the walk has still to answer or to open, in order.
#[derive(Clone, Copy, Debug)]
enum Item<'p> {
    Form(&'static str),
    Node(&'p Node),
}

/// The forms of a program, in the order of the module documentation.
#[derive(Debug)]
struct Walk<'p> {
    set: &'p CheckedModuleSet,
    entry: usize,
    /// The bodies still to walk, first first.
    owners: VecDeque<Owner>,
    walked: BTreeSet<Owner>,
    /// The items of the bodies walked so far, next last.
    items: Vec<Item<'p>>,
}

impl<'p> Walk<'p> {
    fn new(program: &'p CheckedProgram) -> Self {
        Self {
            set: program.module_set(),
            entry: program.entry(),
            owners: VecDeque::from([Owner::Function(program.entry())]),
            walked: BTreeSet::new(),
            items: Vec::new(),
        }
    }

    /// Puts `items` before everything the walk still holds.
    fn first(&mut self, items: Vec<Item<'p>>) {
        self.items.extend(items.into_iter().rev());
    }

    fn enter(&mut self, owner: Owner) {
        let flow = self.set.flow();
        let mut items = Vec::new();
        let facts = match owner {
            Owner::Function(index) => {
                if let Some(function) = self.set.functions().get(index) {
                    function_items(function, index == self.entry, &mut items);
                }
                flow.functions.get(index)
            }
            Owner::Global(index) => {
                if let Some(global) = self.set.globals().get(index) {
                    items.push(Item::Node(&global.initializer));
                }
                flow.globals.get(index)
            }
            Owner::Closure(index) => flow.closures.get(index).map(|(_, facts)| facts),
        };
        if let Some(facts) = facts {
            self.reach(facts);
        }
        self.first(items);
    }

    /// Queues the bodies `facts` names.
    fn reach(&mut self, facts: &Facts) {
        let Facts {
            reads,
            calls,
            values,
            indirect: _,
            awaited: _,
        } = facts;
        self.owners
            .extend(reads.iter().map(|index| Owner::Global(*index)));
        self.owners
            .extend(calls.iter().map(|index| Owner::Function(*index)));
        let created: BTreeSet<Owner> = values
            .iter()
            .map(|(callable, _)| match callable {
                Callable::Function(index) => Owner::Function(*index),
                Callable::Closure(index) => Owner::Closure(*index),
            })
            .collect();
        self.owners.extend(created);
    }

    /// Replaces `node` by its forms and its operands.
    fn open(&mut self, node: &'p Node) {
        let mut items = Vec::new();
        let form = |name| Item::Form(name);
        match &node.expr {
            Expr::Literal(_) => items.push(form(form::LITERAL)),
            Expr::Intrinsic {
                intrinsic: _,
                type_arguments: _,
                arguments,
            } => {
                items.push(form(form::INTRINSIC));
                items.extend(arguments.iter().map(Item::Node));
            }
            Expr::Sequence(statements) => {
                items.push(form(form::SEQUENCE));
                items.extend(statements.iter().map(Item::Node));
            }
            Expr::Variable { .. } => items.push(form(form::VARIABLE)),
            Expr::Global(_) => items.push(form(form::GLOBAL)),
            Expr::Function { .. } => items.push(form(form::FUNCTION)),
            Expr::Closure { closure, captures } => {
                items.push(form(form::CLOSURE));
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
                pattern: _,
                value,
                fallback,
                body,
            } => {
                items.push(form(form::LET_ELSE));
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
                items.push(form(form::MATCH));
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
                value_type: _,
                construction,
            } => construction_items(construction, &mut items),
            Expr::Field { record, field: _ } => {
                items.extend([form(form::FIELD), Item::Node(record)]);
            }
            Expr::Lookup { collection, key } => {
                items.push(form(form::LOOKUP));
                items.extend([Item::Node(collection), Item::Node(key)]);
            }
            Expr::Call { target, arguments } => {
                call_items(form::CALL, target, &mut items);
                items.extend(arguments.positional.iter().map(Item::Node));
                items.extend(
                    arguments.labelled.iter().map(|(_, node)| Item::Node(node)),
                );
            }
            Expr::TailCall { target, arguments } => {
                call_items(form::TAIL_CALL, target, &mut items);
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
                items.extend([form(form::WIDEN_TO_INTERFACE), Item::Node(value)]);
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
    type Item = &'static str;

    fn next(&mut self) -> Option<&'static str> {
        loop {
            match self.items.pop() {
                Some(Item::Form(form)) => return Some(form),
                Some(Item::Node(node)) => self.open(node),
                None => {
                    let owner = self.owners.pop_front()?;
                    if self.walked.insert(owner) {
                        self.enter(owner);
                    }
                }
            }
        }
    }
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
    }
    items.extend(defaults.iter().map(|(_, node)| Item::Node(node)));
    guard_items(entry_guard.as_ref(), exit_guard.as_ref(), items);
    match body {
        FunctionBody::Expr(node) => {
            items.extend([Item::Node(node), Item::Form(form::BODY_EXPR)]);
        }
        FunctionBody::Intrinsic {
            intrinsic: _,
            type_arguments: _,
        } => items.push(Item::Form(form::BODY_INTRINSIC)),
        FunctionBody::Host(_) => items.push(Item::Form(form::BODY_HOST)),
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

/// The items of a call's target: the target's form, the form of the call
/// itself, `call`, and the callee of a call of a value.
fn call_items<'p>(
    call: &'static str,
    target: &'p CallTarget,
    items: &mut Vec<Item<'p>>,
) {
    match target {
        CallTarget::Direct {
            function: _,
            type_arguments: _,
        } => items.extend([Item::Form(form::CALL_TARGET_DIRECT), Item::Form(call)]),
        CallTarget::Value(callee) => items.extend([
            Item::Form(form::CALL_TARGET_VALUE),
            Item::Form(call),
            Item::Node(callee),
        ]),
        CallTarget::Contract(_) => {
            items.extend([Item::Form(form::CALL_TARGET_CONTRACT), Item::Form(call)]);
        }
    }
}

// The hand-built IR the tests of `vibra-ir` build on, under the lints of
// that crate's test target. Declared at the crate root: a path under an
// inline module resolves through a directory named after the module.
#[cfg(test)]
#[allow(dead_code, clippy::expect_used, clippy::unwrap_used)]
#[path = "../../vibra-ir/tests/it/fixtures.rs"]
mod fixtures;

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
        for name in form::ALL {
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
        let forms: Vec<&str> = Walk::new(&program).collect();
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
        let items = Type::list(Type::I32);
        let length = node(Expr::TailCall {
            target: CallTarget::Direct {
                function: 0,
                type_arguments: Vec::new(),
            },
            arguments: fixtures::positional(vec![node(Expr::Literal(
                Constant::new(items.clone(), Value::List(vec![Value::I32(1)])).unwrap(),
            ))]),
        });
        // 0: `length`, bound to the row `list.length`; 1: the entry, which
        // builds a pair, calls the closure, and ends in a tail call of 0.
        let entry = function(
            "main",
            signature(Vec::new(), Type::U64),
            node(Expr::Let {
                slot: Some(0),
                value: Box::new(node(Expr::Construct {
                    value_type: Type::Tuple(vec![Type::I32, Type::I32]),
                    construction: Construction::Tuple(vec![int(1), int(2)]),
                })),
                body: Box::new(node(Expr::Let {
                    slot: None,
                    value: Box::new(stepped),
                    body: Box::new(length),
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
                    "length",
                    signature(vec![items], Type::U64),
                    CompilerIntrinsic::ListLength,
                    vec![Type::I32],
                    fixtures::origin(),
                ),
                entry,
            ],
            ..vibra_ir::ModuleSetParts::default()
        })
        .unwrap();
        let program = CheckedProgram::for_entry(set, 1).unwrap();
        let forms: Vec<&str> = Walk::new(&program).collect();
        assert_eq!(
            forms,
            [
                form::LET,
                form::CONSTRUCTION_TUPLE,
                form::CONSTRUCT,
                form::LITERAL,
                form::LITERAL,
                form::LET,
                // The call of the closure: its target, the call, then the
                // closure with its capture, its default, and its body.
                form::CALL_TARGET_VALUE,
                form::CALL,
                form::CLOSURE,
                form::LITERAL,
                form::LITERAL,
                form::CAPTURED,
                form::LITERAL,
                form::DEFAULT,
                form::CALL_TARGET_DIRECT,
                form::TAIL_CALL,
                form::LITERAL,
                form::BODY_EXPR,
                // The function the entry enters.
                form::BODY_INTRINSIC,
            ]
        );

        // A member bound to a row of the host registry is its own form. It
        // is reached only through its interface, so it is read here as the
        // walk reads any function.
        let mut host = function("read", signature(Vec::new(), Type::Void), int(0), 0);
        host.body = FunctionBody::Host(HostBinding::Operation(HostOp::FsReadText));
        let mut items = Vec::new();
        function_items(&host, false, &mut items);
        assert!(
            matches!(items.as_slice(), [Item::Form(form::BODY_HOST)]),
            "{items:?}"
        );
    }
}
