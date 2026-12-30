//! Tuples and records: `docs/spec/06-runtime.md`, "Evaluation" (operands in
//! written order, bound to their slots afterwards) and "Value arena" (the
//! tuple and the record are kinds of their own), and
//! `docs/spec/02-type-system.md`, "Structural types" and "Declared types".
//!
//! A tuple is stored by index, a structural record in the canonical order of
//! its names, and a declared record in the order of its declaration. The
//! trees here are written by hand from that rule, and never taken from a run.

use std::cell::RefCell;

use vibra_exec::{Inst, ObjectKind, Program, verified};
use vibra_ir::arena::tree::Node;
use vibra_ir::arena::{class, kind};
use vibra_lower::{form, lower};
use vibra_nexus::tree::{NODE_LIMIT, walk};
use vibra_nexus::{Code, Context, Outcome, Step, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Expectations,
    eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, eval},
};

use crate::support::{LIMIT, Refusing, checked};

/// What a tree holds, written as the value it is: a small scalar, text, or an
/// object of a kind with its cells in storage order.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Held {
    Scalar(u64),
    Text(&'static str),
    Object(u8, Vec<Held>),
}

use Held::{Object, Scalar, Text};

fn tuple(cells: Vec<Held>) -> Held {
    Object(kind::TUPLE, cells)
}

fn record(cells: Vec<Held>) -> Held {
    Object(kind::RECORD, cells)
}

/// The steps of a program, with the name of each function of `app.core` it
/// enters, in the order it enters them.
struct Probe<'a> {
    program: &'a Program,
    code: Evaluator<'a>,
    entered: RefCell<Vec<String>>,
}

impl Code for Probe<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.resume().unwrap() == 0 {
            let name = &self.program.functions[ctx.function().unwrap() as usize].name;
            if let Some(name) = name.strip_prefix("app.core.") {
                self.entered.borrow_mut().push(name.to_owned());
            }
        }
        self.code.step(ctx)
    }
}

/// What the result of `program` holds and the functions it entered, the same
/// at both quotas, with nothing left live once the result is dropped.
fn stepped(program: &Program) -> (Held, Vec<String>) {
    let mut runs = Vec::new();
    for quota in [1, UNBOUNDED] {
        let probe = Probe {
            program,
            code: Evaluator::from_verified(verified(program).unwrap()).unwrap(),
            entered: RefCell::default(),
        };
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, probe.code.globals(), &mut host);
        probe.code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &probe, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}\n{program}"),
            }
        }
        let result = ctx.result();
        let tree = walk(ctx.store(), result, NODE_LIMIT).unwrap();
        ctx.store().drop_cell(result).unwrap();
        assert_eq!(ctx.live_size(), 0, "{program}");
        let held = |place: usize| -> Held {
            fn at(nodes: &[Node], place: usize) -> Held {
                match &nodes[place] {
                    Node::Scalar { class, bits } => {
                        assert_eq!(*class, class::I32);
                        Scalar(*bits)
                    }
                    Node::Text { kind, text } => {
                        assert_eq!(*kind, kind::STR);
                        Text(Box::leak(text.clone().into_boxed_str()))
                    }
                    Node::Object {
                        kind,
                        variant,
                        cells,
                    } => {
                        assert_eq!(*variant, 0);
                        Object(
                            *kind,
                            cells.clone().map(|cell| at(nodes, cell)).collect(),
                        )
                    }
                    other => panic!("{other:?}"),
                }
            }
            at(tree.nodes(), place)
        };
        runs.push((held(0), probe.entered.into_inner()));
    }
    let second = runs.pop().unwrap();
    let first = runs.pop().unwrap();
    assert_eq!(first, second, "the quota changes nothing");
    first
}

/// Lowers `source`, whose entry `sample` returns a `result` built by
/// `expression`, and holds the run to `expected`. The interpreter evaluates
/// the same entry to a value, so the source means something.
#[track_caller]
fn holds(
    declarations: &str,
    result: &str,
    expression: &str,
    expected: &Held,
) -> Program {
    let source = format!(
        "{declarations}\nfn sample returns r: {result} do return {expression} endfn"
    );
    let (capture, checked) = checked(&source);
    let outcome = eval(
        &capture,
        &EvalRequest {
            subject: "@app.core.sample",
            arguments: &[],
            expectations: &Expectations::default(),
        },
        EVAL_LIMITS,
    )
    .outcome;
    assert!(
        matches!(outcome, EvalOutcome::Value { .. }),
        "{source}\n{outcome:?}"
    );
    let program = lower(&checked).unwrap_or_else(|error| panic!("{source}\n{error}"));
    assert_eq!(&stepped(&program).0, expected, "{source}");
    program
}

/// The kinds the builds of `program` name, in the order of its instructions.
fn builds(program: &Program) -> Vec<(ObjectKind, usize)> {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Build { kind, cells, .. } => Some((*kind, cells.len())),
            _ => None,
        })
        .collect()
}

/// `{}` is an object of the tuple kind with no cell, and `void` is the scalar
/// zero: two values of two types, which no executor may confuse.
#[test]
fn the_empty_tuple_is_no_void() {
    let empty = holds("", "{}", "{}", &tuple(Vec::new()));
    assert_eq!(builds(&empty), [(ObjectKind::Tuple, 0)]);
    let void = holds("", "Void", "void", &Scalar(0));
    assert_eq!(builds(&void), []);
    // Held in a tuple, each keeps what it is.
    holds(
        "",
        "{{} Void}",
        "{{} void}",
        &tuple(vec![tuple(Vec::new()), Scalar(0)]),
    );
}

/// A tuple keeps its components by index, structural or declared.
#[test]
fn a_tuple_is_stored_by_index() {
    let pair = tuple(vec![Scalar(1), Text("x")]);
    holds("", "{U8 Str}", "{1u8 \"x\"}", &pair);
    let declared = holds(
        "type Pair of {U8 Str} endtype",
        "Pair",
        "Pair(1u8 \"x\")",
        &pair,
    );
    assert_eq!(builds(&declared), [(ObjectKind::Tuple, 2)]);
}

/// A structural record is its field set: however its fields are written, its
/// cells are in the canonical order of the names. A declared record keeps the
/// order of its declaration, however its labels are written, so a record
/// declared against the canonical order differs from its structural
/// counterpart in the store and in nothing a program reads.
#[test]
fn a_record_is_stored_by_its_type_and_not_as_written() {
    let canonical = record(vec![Scalar(1), Text("x")]);
    for written in ["{a = 1u8 b = \"x\"}", "{b = \"x\" a = 1u8}"] {
        for result in ["{a: U8 b: Str}", "{b: Str a: U8}"] {
            holds("", result, written, &canonical);
        }
    }
    for written in ["Forward(a: 1u8 b: \"x\")", "Forward(b: \"x\" a: 1u8)"] {
        let program = holds(
            "type Forward of {a: U8 b: Str} endtype",
            "Forward",
            written,
            &canonical,
        );
        assert_eq!(builds(&program), [(ObjectKind::Record, 2)]);
    }
    let declared = record(vec![Text("x"), Scalar(1)]);
    for written in ["Reverse(a: 1u8 b: \"x\")", "Reverse(b: \"x\" a: 1u8)"] {
        holds(
            "type Reverse of {b: Str a: U8} endtype",
            "Reverse",
            written,
            &declared,
        );
    }
}

/// A generic record takes the cells of its declaration at any closed type.
#[test]
fn a_generic_record_is_stored_as_declared() {
    holds(
        "type Box(T) of {item: T} endtype",
        "Box(U8)",
        "Box(item: 9u8)",
        &record(vec![Scalar(9)]),
    );
    holds(
        "type Two(A B) of {second: B first: A} endtype",
        "Two(U8 Str)",
        "Two(first: 1u8 second: \"s\")",
        &record(vec![Text("s"), Scalar(1)]),
    );
}

/// Products nest in each other and in the aggregates the slice already had,
/// each with its own kind and its own order.
#[test]
fn products_nest() {
    holds(
        "type Named of {name: Str at: {U8 U8}} endtype",
        "{Named {z: Bool a: {}} List({U8 Str})}",
        "{Named(at: {3u8 4u8} name: \"n\") {z: Bool.true() a: {}} [{1u8 \"a\"} {2u8 \"b\"}]}",
        &tuple(vec![
            record(vec![Text("n"), tuple(vec![Scalar(3), Scalar(4)])]),
            record(vec![tuple(Vec::new()), Scalar(1)]),
            Object(
                kind::LIST,
                vec![
                    tuple(vec![Scalar(1), Text("a")]),
                    tuple(vec![Scalar(2), Text("b")]),
                ],
            ),
        ]),
    );
    // A product as the payload of a case and as the representation of a
    // wrapper.
    holds(
        "type Held of {U8 Str} endtype\ntype Wrapped of Held endtype",
        "Wrapped",
        "Wrapped(Held(5u8 \"w\"))",
        &Object(kind::WRAPPER, vec![tuple(vec![Scalar(5), Text("w")])]),
    );
}

/// A binding read twice fills two cells, each with a reference of its own.
#[test]
fn a_binding_read_twice_fills_two_cells() {
    holds(
        "fn twice takes {x: Str} returns r: {a: Str b: {Str Str}} do return {b = {x x} a = x} endfn",
        "{a: Str b: {Str Str}}",
        "twice(\"s\")",
        &record(vec![Text("s"), tuple(vec![Text("s"), Text("s")])]),
    );
}

/// The effects here are the entries of functions, which the probe records.
const TRACED: &str = "fn one returns r: U8 do return 1u8 endfn
    fn two returns r: U8 do return 2u8 endfn
    fn three returns r: U8 do return 3u8 endfn";

/// A dict literal evaluates the key and then the value of each pair, in
/// written order, before it orders anything (06 "Evaluation"). It holds one
/// entry per key in key order, and a later pair with an equal key keeps the
/// earlier key and the later value (02 "Dict keys, equality, and order").
/// The dict is held as the list of its `{key value}` entries. Each run leaves
/// nothing live once the result is dropped, so the displaced value of a
/// repeated key is released, at both quotas.
#[test]
fn a_dict_runs_its_pairs_in_written_order_and_keeps_the_later_value() {
    let list = |cells: Vec<Held>| Object(kind::LIST, cells);
    let program = holds(
        TRACED,
        "Dict(U8 U8)",
        "[three(): one() one(): two() three(): three()]",
        &list(vec![
            tuple(vec![Scalar(1), Scalar(2)]),
            tuple(vec![Scalar(3), Scalar(3)]),
        ]),
    );
    let mut entered = stepped(&program).1;
    assert_eq!(entered.remove(0), "sample");
    assert_eq!(entered.join(" "), "three one one two three three");
    // The displaced value is an object of its own, and the empty dict is the
    // empty list of entries.
    holds(
        TRACED,
        "Dict(U8 List(U8))",
        "[2u8: [one()] 1u8: [two()] 2u8: [three() three()]]",
        &list(vec![
            tuple(vec![Scalar(1), list(vec![Scalar(2)])]),
            tuple(vec![Scalar(2), list(vec![Scalar(3), Scalar(3)])]),
        ]),
    );
    holds("", "Dict(U8 U8)", "[=]", &list(Vec::new()));
}

/// The operands of a product are evaluated once each, in written order, and
/// bound to their cells afterwards: neither the canonical order of a
/// structural record nor the declared order of a declared one reorders them.
#[test]
fn operands_run_in_written_order_and_land_in_their_cells() {
    let order =
        |declarations: &str, result: &str, expression: &str, expected: &Held| {
            let program = holds(
                &format!("{TRACED}\n{declarations}"),
                result,
                expression,
                expected,
            );
            let mut entered = stepped(&program).1;
            assert_eq!(entered.remove(0), "sample");
            entered.join(" ")
        };
    let ascending = record(vec![Scalar(1), Scalar(2), Scalar(3)]);
    let fields = "{a: U8 b: U8 c: U8}";
    for (written, entered) in [
        ("{a: one() b: two() c: three()}", "one two three"),
        ("{c: three() a: one() b: two()}", "three one two"),
        ("{b: two() c: three() a: one()}", "two three one"),
    ] {
        assert_eq!(order("", fields, written, &ascending), entered, "{written}");
    }
    // Declared against the canonical order, and written against both.
    let declared = "type Down of {c: U8 b: U8 a: U8} endtype";
    let descending = record(vec![Scalar(3), Scalar(2), Scalar(1)]);
    for (written, entered) in [
        ("Down(a: one() b: two() c: three())", "one two three"),
        ("Down(b: two() a: one() c: three())", "two one three"),
        ("Down(c: three() b: two() a: one())", "three two one"),
    ] {
        assert_eq!(
            order(declared, "Down", written, &descending),
            entered,
            "{written}"
        );
    }
    assert_eq!(
        order(
            "",
            "{U8 U8 U8}",
            "{three() one() two()}",
            &tuple(vec![Scalar(3), Scalar(1), Scalar(2)])
        ),
        "three one two"
    );
    // The operands of a nested product run where the product is written.
    assert_eq!(
        order(
            "",
            "{a: U8 b: {U8 U8}}",
            "{b = {three() two()} a = one()}",
            &record(vec![Scalar(1), tuple(vec![Scalar(3), Scalar(2)])])
        ),
        "three two one"
    );
}

/// An operand that leaves the activation ends the evaluation there: the
/// operands after it never run, no product is built, and what the operands
/// before it made is released. The same operand that does not leave fills its
/// cell.
#[test]
fn an_operand_that_returns_ends_the_product_early() {
    let source = |absent: &str| {
        format!(
            "{TRACED}
            fn text returns r: Str do return \"held\" endfn
            fn absent returns r: (Option U8) do return {absent} endfn
            fn sample returns r: {{a: Str b: U8 c: U8 d: U8}} do
              return {{a = (text) c = (three)
                b = block let (Option.some value = found) be (absent) else
                     return {{a = \"left\" b = 9u8 c = 9u8 d = 9u8}}
                   endlet found endblock
                d = (two)}}
            endfn"
        )
    };
    let program = lower(&checked(&source("Option.none()")).1).unwrap();
    let (result, entered) = stepped(&program);
    let nines = vec![Text("left"), Scalar(9), Scalar(9), Scalar(9)];
    assert_eq!(result, record(nines));
    assert_eq!(entered, ["sample", "text", "three", "absent"]);

    let program = lower(&checked(&source("Option.some(value: 7u8)")).1).unwrap();
    let (result, entered) = stepped(&program);
    let filled = vec![Text("held"), Scalar(7), Scalar(3), Scalar(2)];
    assert_eq!(result, record(filled));
    assert_eq!(entered, ["sample", "text", "three", "absent", "two"]);
}

/// Both exits release retained cells. The argument calls and predicate
/// each run once, including under quota one.
#[test]
fn fallible_invariants_run_once_in_written_order() {
    let source = "type Range of {z: Str a: Bool} where valid else 7u8 endtype
        fn valid takes {r: {a: Bool z: Str}} returns b: Bool do
          let {a = flag} be r endlet return flag endfn
        fn yes returns b: Bool do return (Bool.true) endfn
        fn no returns b: Bool do return (Bool.false) endfn
        fn text returns s: Str do return \"held\" endfn
        fn sample returns r: U8 do
          let _ be (Range a = (yes) z = (text)) endlet
          let _ be (Range z = (text) a = (no)) endlet
          return 1u8 endfn";
    let program = lower(&checked(source).1).unwrap();
    let (result, calls) = stepped(&program);
    assert_eq!(result, Scalar(1));
    assert_eq!(
        calls,
        ["sample", "yes", "text", "valid", "text", "no", "valid"]
    );
}

/// A product whose type states an invariant with a consequence lowers,
/// record or tuple: the predicate runs and its true edge builds the value.
/// The same type without the invariant lowers to the same result.
#[test]
fn a_product_with_a_fallible_invariant_lowers() {
    let predicates = "fn small takes {raw: {low: U8 high: U8}} returns ok: Bool do return (Bool.true) endfn
        fn both takes {raw: {U8 U8}} returns ok: Bool do return (Bool.true) endfn";
    for (declaration, construction) in [
        (
            "type Range of {low: U8 high: U8} where small else 7u8 endtype",
            "let _ be Range(low: 1u8 high: 2u8) endlet",
        ),
        (
            "type Pair of {U8 U8} where both else 7u8 endtype",
            "let _ be Pair(1u8 2u8) endlet",
        ),
    ] {
        let source = |declaration: &str| {
            format!(
                "{predicates}\n{declaration}
                fn sample returns r: U8 do {construction} return 1u8 endfn"
            )
        };
        let fallible = lower(&checked(&source(declaration)).1).unwrap();
        assert_eq!(stepped(&fallible).0, Scalar(1), "{declaration}");
        let (plain, _) = declaration.split_once(" where").unwrap();
        let lowered = lower(&checked(&source(&format!("{plain} endtype"))).1).unwrap();
        assert_eq!(stepped(&lowered).0, Scalar(1));
    }
    assert!(form::SLICE.contains(&form::INVARIANT));
    assert!(form::SLICE.contains(&form::CONSTRUCTION_TUPLE));
    assert!(form::SLICE.contains(&form::CONSTRUCTION_RECORD));
}

/// A checked constant of a product type is built as its construction would
/// build it, whatever it nests of the slice, and one that holds a constant
/// outside the slice keeps the refusal of that constant.
#[test]
fn a_constant_product_is_built_in_storage_order() {
    use vibra_ir::{Constant, Expr, Library, Type, Value};

    use crate::fixtures::{library_type, named, node};
    use crate::programs::{main_function, parts, program};

    let text = || library_type(Library::Str, Vec::new());
    let of = |ty: Type, value: Value| {
        let constant = Constant::new(ty.clone(), value).unwrap();
        program(parts(), main_function(ty, node(Expr::Literal(constant)), 0))
    };
    let string = |text: &str| Value::Str(text.to_owned());
    // Written against the canonical order of the names, which the value of a
    // record does not keep.
    let fields = Type::Record(named(vec![
        ("b", Type::Tuple(vec![Type::U8, text()])),
        ("a", Type::Tuple(Vec::new())),
        (
            "c",
            Type::list(Type::Record(named(vec![("only", Type::U8)]))),
        ),
    ]));
    let value = Value::Record(vec![
        (
            "c".to_owned(),
            Value::List(vec![Value::Record(vec![("only".to_owned(), Value::U8(4))])]),
        ),
        (
            "b".to_owned(),
            Value::Tuple(vec![Value::U8(2), string("two")]),
        ),
        ("a".to_owned(), Value::Tuple(Vec::new())),
    ]);
    let lowered = lower(&of(fields, value)).unwrap();
    assert_eq!(
        stepped(&lowered).0,
        record(vec![
            tuple(Vec::new()),
            tuple(vec![Scalar(2), Text("two")]),
            Object(kind::LIST, vec![record(vec![Scalar(4)])]),
        ])
    );
    let empty = lower(&of(Type::Tuple(Vec::new()), Value::Tuple(Vec::new()))).unwrap();
    assert_eq!(stepped(&empty).0, tuple(Vec::new()));
    assert_eq!(builds(&empty), [(ObjectKind::Tuple, 0)]);

    // A `Char` is the scalar cell of its value, alone or held.
    let held = lower(&of(
        Type::Tuple(vec![Type::U8, Type::Char]),
        Value::Tuple(vec![Value::U8(1), Value::Char('a')]),
    ))
    .unwrap();
    assert_eq!(
        stepped(&held).0,
        tuple(vec![Scalar(1), Scalar(u64::from('a'))])
    );
}

/// The lowered program of `sample` in `source`, what its run holds and the
/// functions of `app.core` it entered, in order.
fn entered(source: &str) -> (Program, Held, Vec<String>) {
    let program =
        lower(&checked(source).1).unwrap_or_else(|error| panic!("{source}\n{error}"));
    let (held, entered) = stepped(&program);
    (program, held, entered)
}

/// The instructions and terminators of `program`, without the origins, which
/// name the source bytes of each node.
fn code(program: &Program) -> String {
    let mut program = program.clone();
    program.origins.clear();
    program.to_string()
}

/// A bare `where` is discharged by the checker (`docs/spec/02-type-system.md`,
/// "Bare guards": "A discharged guard leaves no code"), so a construction of a
/// wrapper, a declared tuple or a declared record under one lowers to the code
/// of the same type without it: no call of the predicate, no branch, no trap,
/// and the predicate is not in the program. Each operand is evaluated once, in
/// written order ("Type invariants": "constructor arguments are evaluated once
/// in written order"), and the record keeps the order of its declaration.
#[test]
fn a_proved_invariant_leaves_no_predicate_and_one_evaluation_of_each_operand() {
    let calls = "fn one returns r: U8 do return 1u8 endfn
        fn two returns r: U8 do return 2u8 endfn";
    let named = "fn ordered takes {r: {high: U8 low: U8}} returns ok: Bool do
          return (Ordered.lessOrEqual r.low r.high)
        endfn
        fn small takes {n: U8} returns ok: Bool do return (Ordered.less n 9u8) endfn";
    let always =
        "where fn takes {p: {U8 U8}} returns ok: Bool do return (Bool.true) endfn";
    let anywhere = "where fn takes {r: {high: U8 low: U8}} returns ok: Bool do return (Bool.true) endfn";
    let pair = tuple(vec![Scalar(2), Scalar(1)]);
    // Declared against the canonical order of its names.
    let range = record(vec![Scalar(2), Scalar(1)]);
    for (declaration, invariant, result, expression, expected, run) in [
        (
            "type Small of U8 _ endtype",
            "where small",
            "Small",
            "Small(2u8)",
            Object(kind::WRAPPER, vec![Scalar(2)]),
            vec!["sample"],
        ),
        (
            "type Range of {high: U8 low: U8} _ endtype",
            "where ordered",
            "Range",
            "Range(low: 1u8 high: 2u8)",
            range.clone(),
            vec!["sample"],
        ),
        (
            "type Pair of {U8 U8} _ endtype",
            always,
            "Pair",
            "Pair(two() one())",
            pair,
            vec!["sample", "two", "one"],
        ),
        (
            "type Range of {high: U8 low: U8} _ endtype",
            anywhere,
            "Range",
            "Range(low: one() high: two())",
            range,
            vec!["sample", "one", "two"],
        ),
    ] {
        let source = |declaration: String| {
            format!(
                "{calls}\n{named}\n{declaration}
                fn sample returns r: {result} do return {expression} endfn"
            )
        };
        let proved = source(declaration.replace('_', invariant));
        let plain = source(declaration.replace('_', ""));
        let (bare, held, functions) = entered(&proved);
        assert_eq!(held, expected, "{proved}");
        assert_eq!(functions, run, "{proved}");
        assert!(
            !bare
                .functions
                .iter()
                .any(|f| f.name.contains("ordered") || f.name.contains("small")),
            "{bare}"
        );
        let (unchecked, ..) = entered(&plain);
        assert_eq!(code(&bare), code(&unchecked), "{proved}");
    }
}

/// The checker proves the construction or refuses the program: a bare `where`
/// it cannot establish is `@contract.unproved` and never reaches the lowering,
/// and one it refutes is `@contract.refuted`. Its proved twin lowers with no
/// check, as above.
#[test]
fn an_unproved_or_refuted_invariant_is_no_program_to_lower() {
    use crate::support::refused_by_checker;

    let declarations = "type Range of {high: U8 low: U8} where ordered endtype
        fn ordered takes {r: {high: U8 low: U8}} returns ok: Bool do
          return (Ordered.lessOrEqual r.low r.high)
        endfn";
    let unproved = format!(
        "{declarations}
        fn make takes {{low: U8 high: U8}} returns r: Range do
          return (Range low = low high = high)
        endfn
        fn sample returns r: Range do return (make 1u8 2u8) endfn"
    );
    assert!(refused_by_checker(&unproved).contains("ContractUnproved"));
    let refuted = format!(
        "{declarations}
        fn sample returns r: Range do return (Range low = 2u8 high = 1u8) endfn"
    );
    assert!(refused_by_checker(&refuted).contains("ContractRefuted"));
    let proved = format!(
        "{declarations}
        fn sample returns r: Range do return (Range low = 1u8 high = 2u8) endfn"
    );
    let (program, held, _) = entered(&proved);
    assert_eq!(held, record(vec![Scalar(2), Scalar(1)]));
    assert_eq!(builds(&program), [(ObjectKind::Record, 2)]);
}

/// A constant of a product type whose `where` is bare has a layout: the
/// consequence of a wrapper's `where … else` may be one, and it is built in
/// the order of its declaration where the predicate fails.
#[test]
fn a_constant_of_a_product_with_a_bare_invariant_is_built() {
    let declarations = "type Problem of {code: U8 at: U8} where lambda takes {p: {at: U8 code: U8}} returns ok: Bool do return (Bool.true) endlambda endtype
        type Good of U8 where accepted else (Problem at = 3u8 code = 7u8) endtype
        fn accepted takes {n: U8} returns ok: Bool do return (Equatable.equal n 1u8) endfn";
    let source = format!(
        "{declarations}
        fn sample returns r: Problem do
          match (Good 2u8)
            case (Result.ok value = _) return (Problem at = 0u8 code = 0u8)
            case (Result.err error = e) return e
          endmatch
        endfn"
    );
    let (_, held, _) = entered(&source);
    assert_eq!(held, record(vec![Scalar(7), Scalar(3)]));
}

#[test]
fn product_branch_proofs_leave_only_the_written_test() {
    let source = "type Range of {low: U8 high: U8} where ordered endtype
        fn ordered takes {r: {high: U8 low: U8}} returns ok: Bool do
          return (Ordered.lessOrEqual r.low r.high)
        endfn
        fn make takes {lo: U8 hi: U8} returns r: Range do
          if (ordered {high = hi low = lo}) do
            return (Range low = lo high = hi)
          else
            return (Range low = 0u8 high = 0u8)
          endif
        endfn
        fn sample returns r: Range do return (make 1u8 2u8) endfn";
    for condition in [
        "ordered({high: hi low: lo})",
        "ordered({low: lo high: hi})",
        "Ordered.lessOrEqual(lo hi)",
    ] {
        let guarded = source.replace("ordered({high: hi low: lo})", condition);
        checked(&guarded);
        // The default member itself still needs non-static contract calls.
        // Exercise native lowering with the equivalent primitive comparison.
        if condition.starts_with("Ordered.") {
            continue;
        }
        let guarded = guarded.replace(
            "return Ordered.lessOrEqual(r.low r.high)",
            "match Ordered.compare(r.low r.high)
               case Ordering.greater() return Bool.false()
               case _ return Bool.true()
             endmatch",
        );
        let (program, held, calls) = entered(&guarded);
        assert_eq!(held, record(vec![Scalar(1), Scalar(2)]));
        let (plain, _, written) = entered(&guarded.replace("where ordered", ""));
        assert_eq!(calls, written);
        assert_eq!(code(&program), code(&plain));
    }
    let swapped = source.replace("low: lo high: hi", "low: hi high: lo");
    assert!(crate::support::refused_by_checker(&swapped).contains("ContractUnproved"));
}

/// Extracting and passing the original record carries its evidence. Only
/// new candidates enter valid, even with a yield after every block.
#[test]
fn ingress_rechecks_only_fresh_candidates() {
    let source = "type Item of {data: U8 active: Bool} where valid else 9u8 endtype
        fn valid takes {raw: {active: Bool data: U8}} returns ok: Bool do
          return raw.active endfn
        fn copy takes {item: Item} returns r: Item do return item endfn
        fn sample returns r: U8 do
          match (Item data = 4u8 active = (Bool.true))
            case (Result.ok value = original)
              let (Item data = part active = flag) be (copy original) endlet
              let _ be (Item data = part active = flag) endlet
              let _ be (Item data = part active = (Bool.false)) endlet
              return part
            case (Result.err error = e) return e
          endmatch endfn";
    let program = lower(&checked(source).1).unwrap();
    let (result, calls) = stepped(&program);
    assert_eq!(result, Scalar(4));
    assert_eq!(calls, ["sample", "valid", "copy", "valid", "valid"]);
}
