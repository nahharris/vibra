//! Hand-built checked programs: for each name of the form partition a program can
//! reach first, one whose first form is that one.

use std::sync::Arc;

use vibra_ir::external::{CompilerIntrinsic, IntegerOp, IntegerType};
use vibra_ir::{
    Arguments, BodyContext, CallTarget, CheckedFunction, CheckedModuleSet,
    CheckedProgram, ClosureBody, Constant, Construction, ContractCall, ExitGuard, Expr,
    FnType, Guard, Implementation, ImplementationRecord, InterfaceDefinition,
    InterfaceKey, InterfaceMember, Library, MatchArm, ModuleSetParts, NamedTypes, Node,
    Pattern, ProcType, Row, SignatureRecord, Type, TypeId, Value,
};
use vibra_lower::form;

use crate::fixtures::{
    bool_type, call, fn_type, function, global, id, int, library_definitions,
    library_type, library_without, meters, named, node, option, origin, path,
    positional, signature, variable, void,
};

/// An operation interface of the tests.
const GRANT: &str = "test.lower.Grant";

/// The library declarations: the ten roles but `@equatable`, `@ordered`,
/// and `@encodable`, the library types, and `Iter`.
pub(crate) fn parts() -> ModuleSetParts {
    ModuleSetParts {
        library: library_without(&[
            Library::Equatable,
            Library::Ordered,
            Library::Encodable,
        ]),
        types: library_definitions(),
        interfaces: vec![iter_interface()],
        ..ModuleSetParts::default()
    }
}

/// The program of `parts` and `entry`, which becomes its last function and
/// its entry.
pub(crate) fn program(
    mut parts: ModuleSetParts,
    entry: CheckedFunction,
) -> CheckedProgram {
    let index = parts.functions.len();
    parts.functions.push(entry);
    let set = CheckedModuleSet::try_new(parts).expect("a valid module set");
    CheckedProgram::for_entry(set, index).expect("a valid entry")
}

/// `fn main() -> result`, with `body`.
pub(crate) fn main_function(
    result: Type,
    body: Node,
    slot_count: usize,
) -> CheckedFunction {
    function("main", signature(Vec::new(), result), body, slot_count)
}

/// The program whose entry returns `result` by `body` alone.
fn of(result: Type, body: Node) -> CheckedProgram {
    program(parts(), main_function(result, body, 0))
}

fn literal(value_type: Type, value: Value) -> Node {
    node(Expr::Literal(Constant::new(value_type, value).unwrap()))
}

/// `true`.
fn truth() -> Node {
    literal(
        bool_type(),
        Value::Variant {
            case: "true".to_owned(),
            fields: Vec::new(),
        },
    )
}

/// `[1i32]`.
fn list() -> Node {
    literal(Type::list(Type::I32), Value::List(vec![Value::I32(1)]))
}

/// `some(value)`, as a value.
fn some(value: Value) -> Value {
    Value::Variant {
        case: "some".to_owned(),
        fields: vec![("value".to_owned(), value)],
    }
}

fn construct(value_type: Type, construction: Construction) -> Node {
    node(Expr::Construct {
        value_type,
        construction,
    })
}

/// `fn one() -> I32`, whose body is a literal.
fn one() -> CheckedFunction {
    function("one", signature(Vec::new(), Type::I32), int(1), 0)
}

/// [`parts`] with `function` as function `0`.
fn with_function(function: CheckedFunction) -> ModuleSetParts {
    let mut parts = parts();
    parts.functions.push(function);
    parts
}

fn iter_id() -> TypeId {
    id(path(Library::Iter))
}

/// `Iter`, with its associated type `Item` and its member
/// `next: Fn({Self} Option({Item Self}))`.
fn iter_interface() -> InterfaceDefinition {
    let next = SignatureRecord::interface_member(
        Vec::new(),
        Some(0),
        Type::function(FnType::new(
            vec![Type::SelfType],
            option(Type::Tuple(vec![
                Type::Associated("Item".to_owned()),
                Type::SelfType,
            ])),
        )),
        vec!["Item".to_owned()],
    )
    .unwrap();
    InterfaceDefinition::new(
        iter_id(),
        Vec::new(),
        vec!["Item".to_owned()],
        vec![InterfaceMember {
            name: "next".to_owned(),
            signature: next,
            default: None,
        }],
    )
    .unwrap()
}

/// `Iter(Item: I32)`, the interface value type.
fn iter_of_i32() -> Type {
    Type::Interface(iter_id(), Vec::new(), named(vec![("Item", Type::I32)]))
}

/// `Option({I32 List(I32)})`, what `Iter.next` of a `List(I32)` returns.
fn next_result() -> Type {
    option(Type::Tuple(vec![Type::I32, Type::list(Type::I32)]))
}

/// [`parts`] with `impl Iter for List(I32)`, whose `next` is function `0`,
/// bound to the row `list.next`.
fn with_list_iter() -> ModuleSetParts {
    let mut parts = with_function(CheckedFunction::external(
        "next",
        signature(vec![Type::list(Type::I32)], next_result()),
        CompilerIntrinsic::ListNext,
        vec![Type::I32],
        origin(),
    ));
    parts.implementations.push(
        Implementation::new(
            ImplementationRecord::new(
                Vec::new(),
                InterfaceKey::new(iter_id(), Vec::new()),
                Type::list(Type::I32),
                named(vec![("Item", Type::I32)]),
            )
            .unwrap(),
            vec![("next".to_owned(), 0)],
        )
        .unwrap(),
    );
    parts
}

/// [`parts`] with `proc plan() -> result`, whose body is `body`, as function
/// `0`.
fn with_plan(result: Type, body: Node) -> ModuleSetParts {
    let signature = SignatureRecord::new(
        Vec::new(),
        Type::Proc(Box::new(ProcType {
            parameters: Vec::new(),
            labels: NamedTypes::empty(),
            result,
            effects: Row::empty(),
        })),
    )
    .unwrap();
    with_function(function("plan", signature, body, 0))
}

/// [`parts`] with a procedure that returns `void` as function `0`.
pub(crate) fn with_procedure() -> ModuleSetParts {
    with_plan(Type::Void, void())
}

/// An operation interface at [`GRANT`] with one abstract member
/// `p: Proc({Self} Void {Grant})`.
fn grant_interface() -> InterfaceDefinition {
    let row = Row::new([id(GRANT).entity().clone()]).unwrap();
    let member = SignatureRecord::interface_member(
        Vec::new(),
        Some(0),
        Type::Proc(Box::new(ProcType {
            parameters: vec![Type::SelfType],
            labels: NamedTypes::empty(),
            result: Type::Void,
            effects: row,
        })),
        Vec::new(),
    )
    .unwrap();
    InterfaceDefinition::new(
        id(GRANT),
        Vec::new(),
        Vec::new(),
        vec![InterfaceMember {
            name: "p".to_owned(),
            signature: member,
            default: None,
        }],
    )
    .unwrap()
}

/// `fn main() -> I32` with the guards given, whose body is a literal. The
/// candidate of an exit guard is slot `0`.
fn guarded(entry_guard: Option<Guard>, exit_guard: Option<Guard>) -> CheckedProgram {
    let mut entry = main_function(Type::I32, int(1), 1);
    entry.entry_guard = entry_guard;
    entry.exit_guard = exit_guard.map(|guard| ExitGuard {
        candidate: 0,
        guard,
    });
    program(parts(), entry)
}

/// `C else 0`, with `C` the literal `true`.
fn guard() -> Guard {
    Guard {
        predicate: truth(),
        consequence: int(0),
    }
}

/// A call of `target` with no argument.
fn call_of(target: CallTarget) -> Node {
    node(Expr::Call {
        target,
        arguments: Arguments::default(),
    })
}

/// One program for each name a program can reach first, whose first form is
/// that one.
pub(crate) fn first_forms() -> Vec<(&'static str, CheckedProgram)> {
    let no_arguments = || fn_type(Vec::new(), Type::I32);
    let record = || Type::Record(named(vec![("a", Type::I32)]));
    let a_record = || {
        construct(
            record(),
            Construction::Record(vec![("a".to_owned(), int(1))]),
        )
    };
    let bound = |entry: CheckedFunction| program(parts(), entry);
    vec![
        (form::LITERAL, of(Type::I32, int(1))),
        (
            form::INTRINSIC,
            of(
                bool_type(),
                node(Expr::Intrinsic {
                    intrinsic: CompilerIntrinsic::Integer(
                        IntegerType::I32,
                        IntegerOp::Equal,
                    ),
                    type_arguments: Vec::new(),
                    arguments: vec![int(0), int(0)],
                }),
            ),
        ),
        (
            form::SEQUENCE,
            of(Type::I32, node(Expr::Sequence(vec![int(1), int(2)]))),
        ),
        (form::GLOBAL, {
            let mut parts = parts();
            parts.globals.push(global("value", Type::I32, int(7)));
            program(parts, main_function(Type::I32, node(Expr::Global(0)), 0))
        }),
        (
            form::FUNCTION,
            program(
                with_function(one()),
                main_function(
                    no_arguments(),
                    node(Expr::Function {
                        function: 0,
                        type_arguments: Vec::new(),
                    }),
                    0,
                ),
            ),
        ),
        (
            form::CLOSURE,
            of(
                no_arguments(),
                node(Expr::Closure {
                    closure: Arc::new(ClosureBody {
                        value_type: no_arguments(),
                        slot_count: 0,
                        captures: Vec::new(),
                        defaults: Vec::new(),
                        body: int(1),
                        entry_guard: None,
                        exit_guard: None,
                    }),
                    captures: Vec::new(),
                }),
            ),
        ),
        (
            form::LET,
            bound(main_function(
                Type::I32,
                node(Expr::Let {
                    slot: Some(0),
                    value: Box::new(int(1)),
                    body: Box::new(variable(0, Type::I32)),
                }),
                1,
            )),
        ),
        (
            form::LET_ELSE,
            bound(main_function(
                Type::I32,
                node(Expr::LetElse {
                    pattern: Pattern::Bind(0),
                    value: Box::new(int(1)),
                    fallback: Box::new(node(Expr::Return(Box::new(int(0))))),
                    body: Box::new(variable(0, Type::I32)),
                }),
                1,
            )),
        ),
        (
            form::MATCH,
            of(
                Type::I32,
                node(Expr::Match {
                    subject: Box::new(int(0)),
                    arms: vec![
                        MatchArm {
                            pattern: Pattern::Literal(
                                Constant::new(Type::I32, Value::I32(0)).unwrap(),
                            ),
                            body: int(1),
                        },
                        MatchArm {
                            pattern: Pattern::Discard,
                            body: int(2),
                        },
                    ],
                    value_type: Type::I32,
                }),
            ),
        ),
        (
            form::IF,
            of(
                Type::I32,
                node(Expr::If {
                    condition: Box::new(truth()),
                    then_branch: Box::new(int(1)),
                    else_branch: Some(Box::new(int(2))),
                }),
            ),
        ),
        (form::FIELD, {
            let read = node(Expr::Field {
                record: Box::new(a_record()),
                field: "a".to_owned(),
            });
            of(Type::I32, read)
        }),
        (
            form::LOOKUP,
            of(
                option(Type::I32),
                node(Expr::Lookup {
                    collection: Box::new(list()),
                    key: Box::new(literal(Type::U64, Value::U64(0))),
                }),
            ),
        ),
        (form::AWAIT, {
            let mut entry = main_function(
                Type::I32,
                node(Expr::Await {
                    plan: Box::new(call(0, Vec::new())),
                }),
                0,
            );
            entry.context = BodyContext::Procedure(Row::empty());
            program(with_plan(Type::I32, int(1)), entry)
        }),
        (
            form::RETURN,
            of(Type::I32, node(Expr::Return(Box::new(int(1))))),
        ),
        (
            form::TRY,
            of(
                option(Type::I32),
                node(Expr::Try(Box::new(literal(
                    option(option(Type::I32)),
                    some(some(Value::I32(1))),
                )))),
            ),
        ),
        (
            form::WIDEN_TO_INTERFACE,
            program(
                with_list_iter(),
                main_function(
                    iter_of_i32(),
                    node(Expr::WidenToInterface {
                        value: Box::new(list()),
                        value_type: iter_of_i32(),
                    }),
                    0,
                ),
            ),
        ),
        (
            form::WIDEN_ATOM,
            of(
                Type::Atom,
                node(Expr::WidenAtom(Box::new(literal(
                    Type::AtomSingleton("a".to_owned()),
                    Value::Atom("a".to_owned()),
                )))),
            ),
        ),
        (
            form::CONSTRUCTION_TUPLE,
            of(
                Type::Tuple(vec![Type::I32, Type::I32]),
                construct(
                    Type::Tuple(vec![Type::I32, Type::I32]),
                    Construction::Tuple(vec![int(1), int(2)]),
                ),
            ),
        ),
        (form::CONSTRUCTION_RECORD, of(record(), a_record())),
        (form::CONSTRUCTION_WRAPPER, {
            let meters_type = Type::Declared(id("example.units.Meters"), Vec::new());
            let mut parts = parts();
            parts.types.push(meters());
            program(
                parts,
                main_function(
                    meters_type.clone(),
                    construct(
                        meters_type,
                        Construction::Wrapper(Box::new(literal(
                            Type::F64,
                            Value::F64(1.5f64.to_bits()),
                        ))),
                    ),
                    0,
                ),
            )
        }),
        (
            form::CONSTRUCTION_CASE,
            of(
                option(Type::I32),
                construct(
                    option(Type::I32),
                    Construction::Case {
                        case: "some".to_owned(),
                        fields: vec![("value".to_owned(), int(1))],
                    },
                ),
            ),
        ),
        (
            form::CONSTRUCTION_LIST,
            of(
                Type::list(Type::I32),
                construct(Type::list(Type::I32), Construction::List(vec![int(1)])),
            ),
        ),
        (form::CONSTRUCTION_DICT, {
            let dict = library_type(Library::Dict, vec![Type::Atom, Type::I32]);
            of(
                dict.clone(),
                construct(dict, Construction::Dict(Vec::new())),
            )
        }),
        (
            form::CALL_TARGET_DIRECT,
            program(
                with_function(one()),
                main_function(Type::I32, call(0, Vec::new()), 0),
            ),
        ),
        (
            form::CALL_TARGET_VALUE,
            program(
                with_function(one()),
                main_function(
                    Type::I32,
                    call_of(CallTarget::Value(Box::new(node(Expr::Function {
                        function: 0,
                        type_arguments: Vec::new(),
                    })))),
                    0,
                ),
            ),
        ),
        (
            form::CALL_TARGET_CONTRACT,
            program(
                with_list_iter(),
                main_function(
                    next_result(),
                    node(Expr::Call {
                        target: CallTarget::Contract(Box::new(ContractCall {
                            interface: iter_id(),
                            member: "next".to_owned(),
                            receiver: Type::list(Type::I32),
                            arguments: Vec::new(),
                            choices: named(vec![("Item", Type::I32)]),
                            member_arguments: Vec::new(),
                        })),
                        arguments: positional(vec![list()]),
                    }),
                    0,
                ),
            ),
        ),
        (form::ENTRY_GUARD, guarded(Some(guard()), None)),
        (form::EXIT_GUARD, guarded(None, Some(guard()))),
        (form::ENTRY_WITH_PARAMETERS, {
            let grant = Type::Interface(id(GRANT), Vec::new(), NamedTypes::empty());
            let mut parts = parts();
            parts.interfaces.push(grant_interface());
            program(
                parts,
                function("main", signature(vec![grant], Type::Void), void(), 1),
            )
        }),
        (
            form::MATCH_ONE_ARM,
            of(
                Type::I32,
                node(Expr::Match {
                    subject: Box::new(int(0)),
                    arms: vec![MatchArm {
                        pattern: Pattern::Discard,
                        body: int(1),
                    }],
                    value_type: Type::I32,
                }),
            ),
        ),
    ]
}
