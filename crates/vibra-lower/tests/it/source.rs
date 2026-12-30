//! Differential checks over the same in-memory project and source bytes.

use vibra_exec::{Program, Terminator, verified};
use vibra_ir::{Type, Value, arena::kind, value_document};
use vibra_lower::{form, lower};
use vibra_nexus::entry::Rooted;
use vibra_nexus::{Cell, Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Expectations,
    eval::{EVAL_LIMITS, EvalOutcome, EvalRequest, eval},
};

use crate::support::{LIMIT, Refusing, checked};

/// Inspect the actual cells, including the layout of every returned object.
pub(super) fn compare(ctx: &mut Context<'_>, expected: &Value) {
    let mut pending = vec![(ctx.result(), expected)];
    while let Some((cell, value)) = pending.pop() {
        match value {
            Value::U8(n) => assert_eq!(cell, Cell::i32(u32::from(*n))),
            Value::U16(n) => assert_eq!(cell, Cell::i32(u32::from(*n))),
            Value::U32(n) => assert_eq!(cell, Cell::i32(*n)),
            Value::I8(n) => assert_eq!(cell, Cell::i32(i32::from(*n).cast_unsigned())),
            Value::I16(n) => assert_eq!(cell, Cell::i32(i32::from(*n).cast_unsigned())),
            Value::I32(n) => assert_eq!(cell, Cell::i32(n.cast_unsigned())),
            Value::I64(n) => assert_eq!(cell, Cell::i64(n.cast_unsigned())),
            Value::U64(n) => assert_eq!(cell, Cell::i64(*n)),
            // A float is the bits of its width in the cell of its class; a NaN
            // is compared as its observer sees it, the one canonical NaN.
            Value::F32(bits) => assert_eq!(
                vibra_nexus::float::canonical(cell),
                vibra_nexus::float::canonical(Cell {
                    class: vibra_ir::arena::class::F32,
                    bits: u64::from(*bits),
                })
            ),
            Value::F64(bits) => assert_eq!(
                vibra_nexus::float::canonical(cell),
                vibra_nexus::float::canonical(Cell {
                    class: vibra_ir::arena::class::F64,
                    bits: *bits,
                })
            ),
            Value::Void => assert_eq!(cell, Cell::i32(0)),
            Value::Char(character) => {
                assert_eq!(cell, Cell::i32(u32::from(*character)))
            }
            Value::Atom(text) => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::ATOM);
                assert_eq!(&ctx.store().text(object).unwrap(), text);
            }
            Value::Str(text) => {
                assert_eq!(&ctx.store().text(cell.as_ref().unwrap()).unwrap(), text)
            }
            Value::Variant { case, .. } if case == "true" || case == "false" => {
                assert_eq!(cell, Cell::i32(u32::from(case == "true")))
            }
            Value::Wrapper(inner) => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::WRAPPER);
                pending.push((ctx.store().cell(object, 0).unwrap(), inner));
            }
            Value::Interface { held, .. } => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::INTERFACE);
                assert_eq!(ctx.store().len(object).unwrap(), 2);
                assert!(ctx.store().cell(object, 1).unwrap().as_type().is_some());
                pending.push((ctx.store().cell(object, 0).unwrap(), held));
            }
            Value::List(items) => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::LIST);
                assert_eq!(ctx.store().len(object).unwrap() as usize, items.len());
                for (i, item) in items.iter().enumerate() {
                    pending.push((ctx.store().cell(object, i as u32).unwrap(), item));
                }
            }
            Value::Tuple(items) => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::TUPLE);
                assert_eq!(ctx.store().len(object).unwrap() as usize, items.len());
                for (i, item) in items.iter().enumerate() {
                    pending.push((ctx.store().cell(object, i as u32).unwrap(), item));
                }
            }
            // A dict is the list of its entries in key order.
            Value::Dict(entries) => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::LIST);
                assert_eq!(ctx.store().len(object).unwrap() as usize, entries.len());
                for (i, (key, value)) in entries.iter().enumerate() {
                    let entry = ctx.store().cell(object, i as u32).unwrap();
                    let entry = entry.as_ref().unwrap();
                    assert_eq!(ctx.store().kind(entry).unwrap(), kind::TUPLE);
                    pending.push((ctx.store().cell(entry, 0).unwrap(), key));
                    pending.push((ctx.store().cell(entry, 1).unwrap(), value));
                }
            }
            Value::Variant { case, fields } => {
                let object = cell.as_ref().unwrap();
                assert_eq!(ctx.store().kind(object).unwrap(), kind::VARIANT);
                let index = match case.as_str() {
                    "none" | "ok" | "less" => 0,
                    "some" | "err" | "equal" => 1,
                    "greater" => 2,
                    "invalidPath" => 4,
                    _ => panic!("{case}"),
                };
                assert_eq!(ctx.store().variant(object).unwrap(), index);
                assert_eq!(ctx.store().len(object).unwrap() as usize, fields.len());
                for (i, (_, field)) in fields.iter().enumerate() {
                    pending.push((ctx.store().cell(object, i as u32).unwrap(), field));
                }
            }
            _ => panic!("no comparison for {value:?}"),
        }
    }
}

pub(super) fn agrees(source: &str, expected: Value) -> Program {
    let (capture, checked) = checked(source);
    let program = lower(&checked).unwrap_or_else(|error| panic!("{source}\n{error}"));
    let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
    let set = checked.module_set();
    let Type::Fn(sig) = set.functions()[checked.entry()].signature.type_info() else {
        panic!()
    };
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
    let EvalOutcome::Value { value, .. } = outcome else {
        panic!("{source}\n{outcome:?}")
    };
    assert_eq!(
        value,
        value_document(&expected, &sig.result, set.types()).unwrap(),
        "{source}"
    );
    for quota in [1, UNBOUNDED] {
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
        code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{source}\n{other:?}"),
            }
        }
        compare(&mut ctx, &expected);
        let result = ctx.result();
        ctx.store().drop_cell(result).unwrap();
        // All a run leaves live is the type nodes its context interned.
        assert_eq!(ctx.live_size(), ctx.stats().type_bytes, "{source}");
    }
    let count = program
        .functions
        .iter()
        .flat_map(|f| &f.blocks)
        .map(|b| b.insts.len() + 1)
        .sum::<usize>();
    assert_eq!(count, program.origins.len());
    let module = capture.snapshot().unwrap().modules().next().unwrap();
    for origin in &program.origins {
        let text = if origin.source_id() == module.source_id() {
            source
        } else {
            vibra_workspace::library_source(origin.source_id()).unwrap()
        };
        assert!(!origin.span().text(text).unwrap().is_empty());
    }
    program
}

/// `docs/spec/06-runtime.md`, "Floating-point operations", lowered from
/// source and run on the stepper at a quota of one and unbounded, each held to
/// the interpreter and to the value written here. A literal is the bits of the
/// checked constant, so a negative zero keeps its sign and a value that is not
/// a binary fraction keeps the rounding of its width. Arithmetic is IEEE at
/// the width of its type, division by zero is a value, `equal` is IEEE
/// equality and `compareTotal` the total order over canonical values.
#[test]
fn floats_at_their_exceptional_values_through_every_row() {
    let ordering = |case: &str| Value::Variant {
        case: case.into(),
        fields: vec![],
    };
    let f32 = |value: f32| Value::F32(value.to_bits());
    let f64 = |value: f64| Value::F64(value.to_bits());
    let cases: Vec<(&str, &str, Value)> = vec![
        // Literals: the bits of the checked constant.
        ("F32", "0.1f32", f32(0.1)),
        ("F64", "0.1f64", f64(0.1)),
        ("F32", "-0.0f32", Value::F32(1 << 31)),
        ("F64", "-0.0f64", Value::F64(1 << 63)),
        ("F64", "1e300f64", f64(1e300)),
        ("F32", "3.4028235e38f32", f32(f32::MAX)),
        ("F64", "5e-324f64", Value::F64(1)),
        // Arithmetic at the width of the type: a tie in `F32`, exact in `F64`.
        ("F32", "F32.add(16777216.0f32 1.0f32)", f32(16_777_216.0)),
        ("F64", "F64.add(16777216.0f64 1.0f64)", f64(16_777_217.0)),
        ("F32", "F32.div(1.0f32 3.0f32)", Value::F32(0x3EAA_AAAB)),
        (
            "F64",
            "F64.div(1.0f64 3.0f64)",
            Value::F64(0x3FD5_5555_5555_5555),
        ),
        ("F64", "F64.sub(1.0f64 0.25f64)", f64(0.75)),
        ("F32", "F32.mul(1.5f32 -2.0f32)", f32(-3.0)),
        (
            "F64",
            "F64.add(0.1f64 0.2f64)",
            f64(0.300_000_000_000_000_04),
        ),
        // Overflow is an infinity, and division by zero a value.
        ("F32", "F32.mul(3.4028235e38f32 2.0f32)", f32(f32::INFINITY)),
        ("F64", "F64.div(1.0f64 0.0f64)", f64(f64::INFINITY)),
        ("F64", "F64.div(-1.0f64 0.0f64)", f64(f64::NEG_INFINITY)),
        ("F64", "F64.div(1.0f64 -0.0f64)", f64(f64::NEG_INFINITY)),
        ("F64", "F64.div(0.0f64 0.0f64)", f64(f64::NAN)),
        ("F32", "F32.div(0.0f32 0.0f32)", f32(f32::NAN)),
        (
            "F32",
            "F32.sub(F32.div(1.0f32 0.0f32) F32.div(1.0f32 0.0f32))",
            f32(f32::NAN),
        ),
        // Negation flips the sign of a zero, and a negated NaN is the NaN.
        ("F32", "F32.neg(0.0f32)", Value::F32(1 << 31)),
        ("F64", "F64.neg(-0.0f64)", Value::F64(0)),
        ("F64", "F64.neg(F64.div(0.0f64 0.0f64))", f64(f64::NAN)),
        // IEEE equality.
        ("Bool", "F64.equal(0.0f64 -0.0f64)", Value::bool(true)),
        ("Bool", "F32.equal(1.5f32 1.5f32)", Value::bool(true)),
        ("Bool", "F32.equal(0.1f32 0.2f32)", Value::bool(false)),
        (
            "Bool",
            "F64.equal(F64.div(0.0f64 0.0f64) F64.div(0.0f64 0.0f64))",
            Value::bool(false),
        ),
        (
            "Bool",
            "F32.equal(F32.div(0.0f32 0.0f32) 0.0f32)",
            Value::bool(false),
        ),
        // The total order.
        (
            "Ordering",
            "F64.compareTotal(-0.0f64 0.0f64)",
            ordering("less"),
        ),
        (
            "Ordering",
            "F32.compareTotal(0.0f32 -0.0f32)",
            ordering("greater"),
        ),
        (
            "Ordering",
            "F32.compareTotal(1.5f32 1.5f32)",
            ordering("equal"),
        ),
        (
            "Ordering",
            "F64.compareTotal(-1.0f64 1.0f64)",
            ordering("less"),
        ),
        (
            "Ordering",
            "F64.compareTotal(F64.div(0.0f64 0.0f64) F64.neg(F64.div(0.0f64 0.0f64)))",
            ordering("equal"),
        ),
        (
            "Ordering",
            "F64.compareTotal(F64.div(1.0f64 0.0f64) F64.neg(F64.div(0.0f64 0.0f64)))",
            ordering("less"),
        ),
        (
            "Ordering",
            "F32.compareTotal(F32.neg(F32.div(0.0f32 0.0f32)) F32.div(-1.0f32 0.0f32))",
            ordering("greater"),
        ),
        // Through an aggregate.
        (
            "List(F64)",
            "[F64.neg(0.0f64) F64.div(1.0f64 0.0f64) F64.div(0.0f64 0.0f64) 2.5f64]",
            Value::List(vec![
                Value::F64(1 << 63),
                f64(f64::INFINITY),
                f64(f64::NAN),
                f64(2.5),
            ]),
        ),
    ];
    for (ty, expr, expected) in cases {
        agrees(
            &format!("fn sample returns r: {ty} do return {expr} endfn"),
            expected,
        );
    }
}

/// `toStr` and `parse` of a number and the two character rows lower and run
/// (06 "Integer operations", "Floating-point operations" and "Character,
/// sequence and dictionary operations"), and so does a `Char` literal.
#[test]
fn the_text_and_character_rows_lower_and_run() {
    agrees(
        "fn sample returns r: Str do let text: Str be (From.convert 1.5f64) endlet return text endfn",
        Value::Str("1.5".to_owned()),
    );
    agrees(
        "fn sample returns r: Str do let text: Str be (From.convert -128i8) endlet return text endfn",
        Value::Str("-128".to_owned()),
    );
    agrees(
        "fn sample returns r: Char do return 'a' endfn",
        Value::Char('a'),
    );
    agrees(
        "fn sample returns r: U32 do return (Char.toU32 '\\u{10FFFF}') endfn",
        Value::U32(0x10_FFFF),
    );
}

/// `docs/spec/06-runtime.md`, "Integer operations", at the limits of every
/// width, lowered from source and run on the stepper at a quota of one and
/// unbounded, each held to the interpreter and to the value written here: a
/// literal at each minimum and maximum, the plain operations clamped, zero and
/// every value shifted past the width, the signed minimum negated, equality,
/// and the three orderings.
#[test]
fn integers_at_their_limits_through_every_row() {
    let ordering = |case: &str| Value::Variant {
        case: case.into(),
        fields: vec![],
    };
    let mut cases: Vec<(String, String, Value)> = vec![
        ("I8".into(), "-128i8".into(), Value::I8(i8::MIN)),
        ("I8".into(), "127i8".into(), Value::I8(i8::MAX)),
        ("I16".into(), "-32768i16".into(), Value::I16(i16::MIN)),
        ("I32".into(), "-2147483648i32".into(), Value::I32(i32::MIN)),
        (
            "I64".into(),
            "-9223372036854775808i64".into(),
            Value::I64(i64::MIN),
        ),
        (
            "I64".into(),
            "9223372036854775807i64".into(),
            Value::I64(i64::MAX),
        ),
        ("U16".into(), "65535u16".into(), Value::U16(u16::MAX)),
        ("U32".into(), "4294967295u32".into(), Value::U32(u32::MAX)),
        (
            "U64".into(),
            "18446744073709551615u64".into(),
            Value::U64(u64::MAX),
        ),
        ("U64".into(), "0u64".into(), Value::U64(0)),
    ];
    // Each type: its spelling, suffix, minimum and maximum.
    let types: [(&str, &str, i128, i128); 8] = [
        ("I8", "i8", i8::MIN.into(), i8::MAX.into()),
        ("I16", "i16", i16::MIN.into(), i16::MAX.into()),
        ("I32", "i32", i32::MIN.into(), i32::MAX.into()),
        ("I64", "i64", i64::MIN.into(), i64::MAX.into()),
        ("U8", "u8", 0, u8::MAX.into()),
        ("U16", "u16", 0, u16::MAX.into()),
        ("U32", "u32", 0, u32::MAX.into()),
        ("U64", "u64", 0, u64::MAX.into()),
    ];
    for (ty, suffix, low, high) in types {
        let value = |n: i128| -> Value {
            match ty {
                "I8" => Value::I8(i8::try_from(n).unwrap()),
                "I16" => Value::I16(i16::try_from(n).unwrap()),
                "I32" => Value::I32(i32::try_from(n).unwrap()),
                "I64" => Value::I64(i64::try_from(n).unwrap()),
                "U8" => Value::U8(u8::try_from(n).unwrap()),
                "U16" => Value::U16(u16::try_from(n).unwrap()),
                "U32" => Value::U32(u32::try_from(n).unwrap()),
                _ => Value::U64(u64::try_from(n).unwrap()),
            }
        };
        let lit = |n: i128| format!("{n}{suffix}");
        let width = if suffix.ends_with("64") {
            64
        } else {
            suffix[1..].parse::<u32>().unwrap()
        };
        let mut push = |expr: String, expected: Value| {
            cases.push((ty.to_owned(), expr, expected));
        };
        push(format!("{ty}.add({} {})", lit(high), lit(1)), value(high));
        push(format!("{ty}.sub({} {})", lit(low), lit(1)), value(low));
        push(
            format!("{ty}.mul({} {})", lit(high), lit(high)),
            value(high),
        );
        push(format!("{ty}.add({} {})", lit(2), lit(3)), value(5));
        for amount in [width, 4_294_967_295] {
            push(format!("{ty}.shiftLeft({} {amount}u32)", lit(0)), value(0));
            push(format!("{ty}.shiftRight({} {amount}u32)", lit(0)), value(0));
            push(
                format!("{ty}.shiftLeft({} {amount}u32)", lit(1)),
                value(high),
            );
            push(
                format!("{ty}.shiftRight({} {amount}u32)", lit(high)),
                value(0),
            );
        }
        push(format!("{ty}.shiftLeft({} 1u32)", lit(3)), value(6));
        push(format!("{ty}.shiftRight({} 1u32)", lit(7)), value(3));
        if low < 0 {
            push(format!("{ty}.neg({})", lit(low)), value(high));
            push(format!("{ty}.neg({})", lit(high)), value(-high));
            push(
                format!("{ty}.shiftRight({} {width}u32)", lit(low)),
                value(-1),
            );
            push(
                format!("{ty}.shiftLeft({} {width}u32)", lit(-1)),
                value(low),
            );
        }
        push(
            format!("Equatable.equal({} {})", lit(high), lit(high)),
            Value::bool(true),
        );
        push(
            format!("Equatable.equal({} {})", lit(low), lit(high)),
            Value::bool(false),
        );
        for (left, right, case) in [
            (low, high, "less"),
            (high, high, "equal"),
            (high, low, "greater"),
        ] {
            push(
                format!("Ordered.compare({} {})", lit(left), lit(right)),
                ordering(case),
            );
        }
    }
    // Keep one scalar entry per result type. Give each remaining expression
    // its own scalar return too, but check and lower one project per batch.
    // The interpreter and both stepper quotas observe every result in order.
    let mut batches = std::collections::BTreeMap::<_, Vec<_>>::new();
    for (ty, expr, expected) in cases {
        let result = match &expected {
            Value::Variant { case, .. } if case == "true" || case == "false" => {
                "Bool".into()
            }
            Value::Variant { .. } => "Ordering".into(),
            _ => ty,
        };
        batches.entry(result).or_default().push((expr, expected));
    }
    for (ty, mut rows) in batches {
        use std::fmt::Write;

        let (expr, expected) = rows.remove(0);
        agrees(
            &format!("fn sample returns r: {ty} do return {expr} endfn"),
            expected,
        );
        let mut source = String::new();
        let mut calls = Vec::new();
        let mut values = Vec::new();
        for (i, (expr, expected)) in rows.into_iter().enumerate() {
            writeln!(source, "fn row{i} returns r: {ty} do return {expr} endfn")
                .unwrap();
            calls.push(format!("row{i}()"));
            values.push(expected);
        }
        write!(
            source,
            "fn sample returns r: (List {ty}) do return [{}] endfn",
            calls.join(" ")
        )
        .unwrap();
        agrees(&source, Value::List(values));
    }
}

#[test]
fn divergence_only_continuing_arms_supply_a_value() {
    let program = agrees(
        "fn spin returns r: Never do return (spin) endfn
         fn sample returns r: U8 ensures false else 9u8 do
           let x be if false then (spin) else 3u8 endif endlet
           return x
         endfn",
        Value::U8(9),
    );
    let blocks = &program.functions[0].blocks;
    let resume = blocks
        .iter()
        .find_map(|b| match b.term {
            Terminator::Call { resume, .. } => Some(resume),
            _ => None,
        })
        .expect("non-tail spin");

    let impossible = &blocks[resume.index()];
    assert!(impossible.insts.is_empty());
    assert!(matches!(impossible.term, Terminator::Trap { .. }));
    let spin = program
        .functions
        .iter()
        .find(|f| f.name.ends_with(".spin"))
        .unwrap();
    assert_eq!(spin.blocks.len(), 1);
    assert!(matches!(spin.blocks[0].term, Terminator::TailCall { .. }));
}

#[test]
fn divergence_omits_the_guard_when_no_arm_returns_a_candidate() {
    let (_, checked) = checked(
        "fn spin returns r: Never do return (spin) endfn
         fn sample returns r: U8 ensures false else 9u8 do
           if true then (spin) else (spin) endif
         endfn",
    );
    let program = lower(&checked).unwrap();
    verified(&program).unwrap();
    let blocks = &program.functions[0].blocks;
    assert_eq!(
        blocks
            .iter()
            .filter(|b| matches!(b.term, Terminator::Call { .. }))
            .count(),
        2
    );
    assert!(
        !blocks
            .iter()
            .any(|b| matches!(b.term, Terminator::Return { .. } | Terminator::Jump(_)))
    );
}

#[test]
fn divergence_skips_the_never_arm_when_projecting_a_pattern() {
    agrees(
        "fn spin returns r: Never do return (spin) endfn
         fn sample returns r: U8 do
           let (Option.some value = x) be if false then (spin) else (Option.some value = 8u8) endif
           else return 0u8 endlet
           return x
         endfn",
        Value::U8(8),
    );
}

#[test]
fn divergence_preflight_visits_a_cold_callee() {
    let source = "fn spin returns r: Never do
           $REFUSED
           return (spin)
         endfn
         fn sample returns r: U8 do if true then return 2u8 else (spin) endif endfn";
    assert_eq!(super::refusal_in(source), form::OTHER_LITERAL);
}

#[test]
fn propagation_rejects_unknown_tags_and_missing_payloads() {
    use vibra_exec::{Inst, ObjectKind};
    use vibra_nexus::entry::{Root, Rooted};
    for (ty, constructor, malformed) in [
        ("Option(U8)", "Option.none()", 2),
        ("Option(U8)", "Option.none()", 1),
        ("Result(U8 U8)", "Result.err(error: 7u8)", 1),
    ] {
        let source = format!(
            "fn sample returns r: {ty} do let x: {ty} be {constructor} endlet
             let _ be try x endlet return x endfn"
        );
        let (_, checked) = checked(&source);
        let mut program = lower(&checked).unwrap();
        let build = program.functions[0]
            .blocks
            .iter_mut()
            .flat_map(|b| &mut b.insts)
            .find(|i| {
                matches!(
                    i,
                    Inst::Build {
                        kind: ObjectKind::Enum,
                        ..
                    }
                )
            })
            .unwrap();
        let Inst::Build { variant, cells, .. } = build else {
            unreachable!()
        };
        *variant = malformed;
        // A missing error must not leave its former input live. Preserve
        // instruction ordinals while removing the scalar producer too.
        if let Some(slot) = cells.pop() {
            let producer = program.functions[0].blocks[0]
                .insts
                .iter_mut()
                .find(|i| matches!(i, Inst::Scalar { dst, .. } if *dst == slot))
                .unwrap();
            *producer = Inst::Drop { slot };
        }
        let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
        for quota in [1, UNBOUNDED] {
            let mut host = Refusing;
            let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
            let root = Root {
                code: &code,
                function: 0,
                slots: program.functions[0].slots,
                quota,
                globals: 0,
                origins: &program.origins,
                types: vibra_nexus::TypeTable::empty(),
                implementations: vibra_nexus::Implementations::empty(),
            };
            assert!(matches!(
                root.enter_in(&mut ctx),
                Rooted::Trap {
                    trap: vibra_ir::Trap::InvalidCheckedProgram,
                    ..
                }
            ));
            assert_eq!(ctx.live_size(), 0);
        }
    }
}

#[test]
fn propagation_inspects_a_final_call_and_unwraps_pattern_subjects() {
    let source = "
        fn nested returns r: (Option (Option U8)) do
          return (Option.some value = (Option.some value = 8u8))
        endfn
        fn sample returns r: (Option U8) do
          let (Option.some value = _) be try (nested) else return (Option.none) endlet
          return try (nested)
        endfn";
    agrees(
        source,
        Value::Variant {
            case: "some".into(),
            fields: vec![("value".into(), Value::U8(8))],
        },
    );
}

#[test]
fn atom_constants_keep_the_checked_value_part() {
    for (literal, expected) in [
        (r#"@a."\u{41}""#, r#"a."A""#),
        (r#"@a."A""#, r#"a."A""#),
        (r#"@a."B""#, r#"a."B""#),
    ] {
        let source = format!(
            "fn sample returns r: Atom do let x be {literal} endlet return x endfn"
        );
        let code = agrees(&source, Value::Atom(expected.into()));
        assert_eq!(
            code.constants,
            [vibra_exec::Constant::Atom(expected.into())]
        );
    }
}

#[test]
fn values_alone_and_nested() {
    for (ty, expr, expected) in [
        ("Bool", "Bool.true()", Value::bool(true)),
        ("Bool", "Bool.false()", Value::bool(false)),
        ("U8", "255u8", Value::U8(255)),
        ("Void", "void", Value::Void),
        ("Str", "\"héllo\"", Value::Str("héllo".into())),
        (
            "ExitCode",
            "ExitCode(37u8)",
            Value::Wrapper(Box::new(Value::U8(37))),
        ),
        (
            "Option(U8)",
            "Option.some(value: 7u8)",
            Value::Variant {
                case: "some".into(),
                fields: vec![("value".into(), Value::U8(7))],
            },
        ),
        (
            "Option(U8)",
            "Option.none()",
            Value::Variant {
                case: "none".into(),
                fields: vec![],
            },
        ),
        (
            "List(Str)",
            "[\"a\" \"b\"]",
            Value::List(vec![Value::Str("a".into()), Value::Str("b".into())]),
        ),
    ] {
        let imports = if ty == "ExitCode" {
            "use @std.process.ExitCode"
        } else {
            ""
        };
        let source =
            format!("{imports}\nfn sample returns r: {ty} do return {expr} endfn");
        agrees(&source, expected.clone());
        let source = format!("{imports}\nfn hold takes {{x: {ty}}} returns r: (List {ty}) do return [x x] endfn
            fn sample returns r: (List {ty}) do let x: {ty} be {expr} endlet return (hold x) endfn");
        agrees(&source, Value::List(vec![expected.clone(), expected]));
        let negative = source.replace(
            "do return [x x]",
            "do if Bool.false() then $REFUSED endif return [x x]",
        );
        assert_eq!(super::refusal_in(&negative), form::OTHER_LITERAL);
    }
}

#[test]
fn an_if_checks_both_edges_but_runs_only_one() {
    agrees(
        "fn sample returns r: Str do
        if false then return \"wrong\" endif
        return if true then do let x be \"yes\" endlet x enddo else \"no\" endif endfn",
        Value::Str("yes".into()),
    );
    agrees(
        "fn sample returns r: U8 do
        if false then return 1u8 else return 2u8 endif endfn",
        Value::U8(2),
    );
    let source = "fn sample returns r: U8 do return if true then 1u8 else
        do $REFUSED 3u8 enddo endif endfn";
    assert_eq!(super::refusal_in(source), form::OTHER_LITERAL);
}

#[test]
fn tail_transfer_has_constant_space() {
    let (_, checked) = checked(
        "fn spin takes {x: U8} returns r: U8 do return (spin x) endfn
        fn sample returns r: U8 do return (spin 1u8) endfn",
    );
    let program = lower(&checked).unwrap();
    for function in &program.functions {
        assert!(matches!(
            function.blocks[0].term,
            Terminator::TailCall { .. }
        ));
    }
    let code = Evaluator::new(&program).unwrap();
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    code.start(&mut ctx).unwrap();
    assert_eq!(run(&mut ctx, &code, 1), Outcome::Yielded);
    let live = ctx.live_size();
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    code.start(&mut ctx).unwrap();
    assert_eq!(run(&mut ctx, &code, 100_000), Outcome::Yielded);
    assert_eq!(ctx.depth(), 1);
    assert_eq!(ctx.stats().max_depth, 1);
    assert_eq!(ctx.stats().tail_transfers, 100_000);
    assert!(
        program.functions[ctx.function().unwrap() as usize]
            .name
            .ends_with(".spin")
    );
    assert_eq!(ctx.live_size(), live);
}

#[test]
fn a_packed_wrapper_pattern_in_a_callee_unpacks_the_text() {
    agrees(
        "fn select takes {x: Str} returns r: U8 do return match x case (Str []) 0u8 case (Str ['a' _]) 1u8 case _ 2u8 endmatch endfn
        fn sample returns r: U8 do return (U8.add (select \"ab\") (U8.add (select \"\") (select \"b\"))) endfn",
        Value::U8(3),
    );
}

const CORE: &str = "
interface Read
  fn get takes {x: Self} returns result: U8 endfn
endinterface
type Box of U8
  impl Read
    fn get takes {x: Self} returns result: U8 do
      let (Box n) be x endlet
      return n
    endfn
  endimpl
endtype
type Tag case one {item: U8} endtype
fn id takes {n: U8} returns r: U8 do return n endfn
fn maybe takes {n: U8} returns r: (Option U8) do return (Option.some value = n) endfn
fn absent returns r: (Option U8) do return (Option.none) endfn
fn leaf returns r: U8 do return 19u8 endfn";

fn both(source: &str, expected: Value) -> Program {
    let positive = format!("{CORE}\n{source}");
    let program = agrees(&positive, expected);
    let negative = positive.replacen(
        "return 19u8",
        "return if true then 19u8 else do $REFUSED 21u8 enddo endif",
        1,
    );
    assert_eq!(
        super::refusal_in(&negative),
        form::OTHER_LITERAL,
        "{negative}"
    );
    program
}

/// Each pair is its own checked program, with its own negative twin.
#[test]
fn forms_in_each_position() {
    let positions = [
        "$",
        "do void $ enddo",
        "do let localN be $ endlet localN enddo",
        "do let _ be $ endlet 19u8 enddo",
        "do let Box(wrappedN) be Box($) endlet wrappedN enddo",
        "do let Tag.one(item: taggedN) be Tag.one(item: $) endlet taggedN enddo",
        "do let Option.some(value: foundN) be maybe($) else return [] endlet foundN enddo",
        "do let _ be [$] endlet 19u8 enddo",
        "id($)",
        "Read.get(Box($))",
        "match Box($) case Box(boundN) boundN endmatch",
    ];
    for outer in positions {
        let argument = outer.replace('N', "Outer").replace('$', "answer");
        both(
            &format!(
                "let answer: U8 be (leaf) endlet
                fn sample returns r: (List U8) do return [{argument}] endfn"
            ),
            Value::List(vec![Value::U8(19)]),
        );
        for inner in positions {
            let expr = inner.replace('N', "Inner").replace('$', "leaf()");
            let argument = outer.replace('N', "Outer").replace('$', &expr);
            both(
                &format!("fn sample returns r: (List U8) do return [{argument}] endfn"),
                Value::List(vec![Value::U8(19)]),
            );
        }
    }
}

#[test]
fn call_positions_and_fallback() {
    for (body, forms, expected) in [
        ("return id(leaf())", "CT", 19),
        ("let n be id(leaf()) endlet return n", "CC", 19),
        (
            "let Option.some(value: n) be maybe(leaf()) else return 3u8 endlet return n",
            "CC",
            19,
        ),
        (
            "let Option.some(value: n) be absent() else return id(leaf()) endlet return n",
            "CCT",
            19,
        ),
        ("return Read.get(Box(leaf()))", "CT", 19),
        (
            "return match Box(leaf()) case Box(n) id(n) endmatch",
            "CT",
            19,
        ),
        (
            "let Option.some(value: _) be absent() else return leaf() endlet return 0u8",
            "CT",
            19,
        ),
    ] {
        let program = both(
            &format!("fn sample returns r: U8 do {body} endfn"),
            Value::U8(expected),
        );
        let transfers = program.functions[0]
            .blocks
            .iter()
            .filter_map(|b| match b.term {
                Terminator::Call { .. } => Some('C'),
                Terminator::TailCall { .. } => Some('T'),
                _ => None,
            })
            .collect::<String>();
        assert_eq!(transfers, forms, "{body}");
    }
}

#[test]
fn a_nested_variant_literal_keeps_its_discriminants() {
    use crate::fixtures::{node, option};
    use crate::programs::{main_function, parts, program};
    use vibra_ir::{Constant, Expr};
    let ty = option(Type::list(option(Type::U8)));
    let expected = Value::Variant {
        case: "some".into(),
        fields: vec![(
            "value".into(),
            Value::List(vec![Value::Variant {
                case: "none".into(),
                fields: vec![],
            }]),
        )],
    };
    let body = node(Expr::Literal(
        Constant::new(ty.clone(), expected.clone()).unwrap(),
    ));
    let output = lower(&program(parts(), main_function(ty, body, 0))).unwrap();
    let code = Evaluator::new(&output).unwrap();
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, 0, &mut host);
    code.start(&mut ctx).unwrap();
    assert_eq!(run(&mut ctx, &code, UNBOUNDED), Outcome::Completed);
    compare(&mut ctx, &expected);
    let result = ctx.result();
    ctx.store().drop_cell(result).unwrap();
    assert_eq!(ctx.live_size(), 0);
}

#[test]
fn checked_boolean_literals_and_prelude_values() {
    use crate::{
        fixtures::{bool_type, node},
        programs::{main_function, parts, program},
    };
    use vibra_ir::{Constant, Expr};
    for b in [false, true] {
        let literal = node(Expr::Literal(
            Constant::new(bool_type(), Value::bool(b)).unwrap(),
        ));
        let input = program(parts(), main_function(bool_type(), literal, 0));
        let output = lower(&input).unwrap();
        let code = Evaluator::new(&output).unwrap();
        for quota in [1, UNBOUNDED] {
            let mut host = Refusing;
            let mut ctx = Context::new(LIMIT, 0, &mut host);
            code.start(&mut ctx).unwrap();
            assert_eq!(run(&mut ctx, &code, quota), Outcome::Completed);
            compare(&mut ctx, &Value::bool(b));
        }
        agrees(
            &format!("fn sample returns r: Bool do return {b} endfn"),
            Value::bool(b),
        );
    }
    agrees(
        "fn sample returns r: (List Bool) do return [true false] endfn",
        Value::List(vec![Value::bool(true), Value::bool(false)]),
    );
}

#[test]
fn two_reads_enter_one_initializer() {
    use vibra_nexus::{Code, Step};
    struct Count<'a> {
        code: Evaluator<'a>,
        initializer: u32,
        entries: std::cell::Cell<u32>,
    }
    impl Code for Count<'_> {
        fn step(&self, ctx: &mut Context<'_>) -> Step {
            if ctx.function().unwrap() == self.initializer && ctx.resume().unwrap() == 0
            {
                self.entries.set(self.entries.get() + 1);
            }
            self.code.step(ctx)
        }
    }
    let program = both(
        "let unused: U8 be 0u8 endlet
        let answer: U8 be (leaf) endlet
        fn sample returns r: (List U8) do return [answer answer] endfn",
        Value::List(vec![Value::U8(19), Value::U8(19)]),
    );
    let [initializer] = program.globals.as_slice() else {
        panic!()
    };
    assert!(
        program.functions[initializer.index()]
            .name
            .ends_with(".answer")
    );
    for quota in [1, UNBOUNDED] {
        let code = Count {
            code: Evaluator::new(&program).unwrap(),
            initializer: initializer.0,
            entries: std::cell::Cell::new(0),
        };
        let mut host = Refusing;
        let mut ctx = Context::new(LIMIT, code.code.globals(), &mut host);
        code.code.start(&mut ctx).unwrap();
        loop {
            match run(&mut ctx, &code, quota) {
                Outcome::Completed => break,
                Outcome::Yielded => {}
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(code.entries.get(), 1);
    }
}

#[test]
fn case_and_label_order_and_checked_origins() {
    use vibra_exec::{Inst, ObjectKind};
    let source = "
type Choice case zero case pair {z: U8 a: U8} endtype
fn pick labelled {z: U8 be 0u8 a: U8 be 0u8} returns r: U8 do return z endfn
fn sample returns r: U8 do
    let (Choice.pair a = first z = last) be (Choice.pair a = 7u8 z = (leaf)) else return 0u8 endlet
    return (pick z = last a = first)
endfn";
    let program = both(source, Value::U8(19));
    let entry = &program.functions[0];
    assert!(matches!(
        entry.blocks[0].insts.as_slice(),
        [
            Inst::Reduce,
            Inst::Reduce,
            Inst::Reduce,
            Inst::Scalar { bits: 7, .. },
            Inst::Reduce
        ]
    ));
    assert!(matches!(entry.blocks[0].term, Terminator::Call { .. }));
    assert!(matches!(
        entry.blocks[1].insts[0],
        Inst::Build {
            kind: ObjectKind::Enum,
            variant: 1,
            ..
        }
    ));
    let full = format!("{CORE}\n{source}");
    let (_, input) = checked(&full);
    let vibra_ir::FunctionBody::Expr(root) =
        &input.module_set().functions()[input.entry()].body
    else {
        panic!()
    };
    let vibra_ir::Expr::LetElse { value: subject, .. } = &root.expr else {
        panic!()
    };
    let vibra_ir::Expr::Construct {
        construction: vibra_ir::Construction::Case { fields, .. },
        ..
    } = &subject.expr
    else {
        panic!()
    };
    assert_eq!(program.origins[0], root.origin);
    assert_eq!(program.origins[1], subject.origin);
    assert_eq!(program.origins[2], fields[0].1.origin);
    assert_eq!(program.origins[3], fields[0].1.origin);
    assert_eq!(program.origins[4], fields[1].1.origin);
    assert_eq!(program.origins[5], fields[1].1.origin);
    assert_eq!(program.origins[6], subject.origin);
    assert_eq!(program.origins[7], root.origin);
}

#[test]
fn nested_case_tests_share_a_fallback() {
    for (expr, expected) in [
        ("Option.none()", 3),
        ("Option.some(value: Option.none())", 3),
        ("Option.some(value: Option.some(value: 29u8))", 29),
    ] {
        agrees(&format!("fn get returns r: (Option (Option U8)) do return {expr} endfn
            fn sample returns r: U8 do
                let (Option.some value = (Option.some value = n)) be (get) else return 3u8 endlet
                return n endfn"), Value::U8(expected));
    }
}

#[test]
fn static_contract_reaches_only_u8_equality() {
    use vibra_ir::Body;
    let (_, program) =
        checked("fn sample returns r: Bool do return (Equatable.equal 0u8 0u8) endfn");
    let functions = program.module_set().functions();
    let index = |name| functions.iter().position(|f| f.name == name).unwrap();
    let reached = program.reachable();
    assert!(!reached.contains(&Body::Function(index("std.bool.Bool.Equatable.equal"))));
    assert_eq!(
        reached,
        [
            Body::Function(program.entry()),
            Body::Function(index("std.builtin.U8.Equatable.equal"))
        ]
    );
    for (right, expected) in [(0, true), (1, false)] {
        let lowered = agrees(
            &format!(
                "fn sample returns r: Bool do return (Equatable.equal 0u8 {right}u8) endfn"
            ),
            Value::bool(expected),
        );
        let [_, member] = lowered.functions.as_slice() else {
            panic!()
        };
        let [
            vibra_exec::Inst::Intrinsic {
                intrinsic, origin, ..
            },
        ] = member.blocks[0].insts.as_slice()
        else {
            panic!("{lowered}")
        };
        assert_eq!(intrinsic.symbol(), "u8.equal");
        assert_eq!(
            lowered.origin(*origin),
            Some(
                &program.module_set().functions()
                    [index("std.builtin.U8.Equatable.equal")]
                .origin
            )
        );
    }
}

#[test]
fn dynamic_contract_reaches_implementations_and_default() {
    use vibra_ir::Body;
    let declarations = "
        interface Read
          fn get takes {x: Self} returns r: U8 endfn
          fn extra takes {x: Self} returns r: U8 do return 0u8 endfn
        endinterface
        type Box of U8 impl Read
          fn get takes {x: Self} returns r: U8 do return 1u8 endfn
        endimpl endtype
        type Other of U8 impl Read
          fn get takes {x: Self} returns r: U8 do return 2u8 endfn
        endimpl endtype";
    for header in [
        "fn readValue(T) takes {x: T} returns r: U8 given {T: Read}",
        "fn readValue takes {x: Read} returns r: U8",
    ] {
        let (_, program) = checked(&format!(
            "{declarations}
            {header} do let _ be Read.extra(x) endlet return Read.get(x) endfn
            fn sample returns r: U8 do return readValue(Box(1u8)) endfn"
        ));
        let reached = program.reachable();
        let set = program.module_set();
        let read = set
            .interfaces()
            .values()
            .find(|i| i.id().path() == "app.core.Read")
            .unwrap();
        let targets = set
            .implementations()
            .iter()
            .filter(|i| i.contract().interface == *read.id())
            .filter_map(|i| i.member("get"))
            .chain(read.member("extra").unwrap().default)
            .collect::<Vec<_>>();
        assert_eq!(targets.len(), 3);
        for target in targets {
            assert!(reached.contains(&Body::Function(target)), "{header}");
        }
    }
    let source = format!(
        "{declarations}
        fn sample returns r: U8 do return (Read.extra (Box 1u8)) endfn"
    );
    let program = agrees(&source, Value::U8(0));
    assert_eq!(program.functions.len(), 2);
}

#[test]
fn reductions_follow_only_the_selected_checked_nodes() {
    use vibra_ir::authority::GrantToken;
    for (source, count) in [
        // Return, If, condition, selected literal.
        (
            "fn sample returns r: U8 do return if (Bool.true) then 1u8 else 2u8 endif endfn",
            4,
        ),
        // Two reads of the same global enter its initializer only once.
        (
            "fn sample returns r: U8 do return if true then if true then 1u8 else 2u8 endif else 3u8 endif endfn",
            7,
        ),
        // Return, call, callee Return and Variable. The literal default is installed.
        (
            "fn pick labelled {n: U8 be 7u8} returns r: U8 do return n endfn
          fn sample returns r: U8 do return (pick) endfn",
            4,
        ),
        // The explicit operand costs one more.
        (
            "fn pick labelled {n: U8 be 7u8} returns r: U8 do return n endfn
          fn sample returns r: U8 do return (pick n = 3u8) endfn",
            5,
        ),
        // Let, literal, Return, WidenAtom and the variable it widens.
        (
            "fn sample returns r: Atom do let x be @a endlet return x endfn",
            5,
        ),
    ] {
        let program = lower(&checked(source).1).unwrap();
        let code = Evaluator::from_verified(verified(&program).unwrap()).unwrap();
        for quota in [1, UNBOUNDED] {
            let mut host = Refusing;
            let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
            ctx.bind_world(GrantToken::new(1, 1, 0));
            let Rooted::Returned(value) = code.root(quota).unwrap().enter_in(&mut ctx)
            else {
                panic!("{source}")
            };
            ctx.store().drop_cell(value).unwrap();
            assert_eq!(
                ctx.remaining_reductions(),
                Some(vibra_workspace::WORK_BUDGET - count),
                "{source}\n{program}"
            );
        }
    }
}

#[test]
fn omitted_and_supplied_labelled_defaults() {
    agrees(
        "fn pick labelled {n: U8 be 7u8} returns r: U8 do return n endfn
         fn sample returns r: U8 do return (pick) endfn",
        Value::U8(7),
    );
    agrees(
        "fn pick labelled {n: U8 be 7u8} returns r: U8 do return n endfn
         fn sample returns r: U8 do return (pick n = 3u8) endfn",
        Value::U8(3),
    );
    agrees(
        "fn pad takes {s: U8} labelled {width: U8 be 4u8} returns r: U8 do return width endfn
         fn sample returns r: U8 do return (pad width = 2u8 1u8) endfn",
        Value::U8(2),
    );
}

#[test]
fn omitted_defaults_fill_in_canonical_label_order() {
    use vibra_exec::Inst;
    let source = "
fn pick labelled {z: U8 be 1u8 a: U8 be 2u8} returns r: U8 do return a endfn
fn sample returns r: U8 do return (pick) endfn";
    let program = agrees(source, Value::U8(2));
    let scalars: Vec<u64> = program.functions[0]
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Scalar { bits, .. } => Some(*bits),
            _ => None,
        })
        .collect();
    assert_eq!(scalars, [2, 1]);
}

#[test]
fn a_supplied_label_does_not_emit_its_default() {
    use vibra_exec::Inst;
    let source = "
fn pick labelled {n: U8 be 7u8} returns r: U8 do return n endfn
fn sample returns r: U8 do return (pick n = 3u8) endfn";
    let program = agrees(source, Value::U8(3));
    let scalars: Vec<u64> = program.functions[0]
        .blocks
        .iter()
        .flat_map(|block| &block.insts)
        .filter_map(|inst| match inst {
            Inst::Scalar { bits, .. } => Some(*bits),
            _ => None,
        })
        .collect();
    assert_eq!(scalars, [3]);
}

#[test]
fn a_supplied_label_skips_a_default_that_reads_a_module_value() {
    agrees(
        "let held: U8 be 9u8 endlet
         fn pick labelled {n: U8 be held} returns r: U8 do return n endfn
         fn sample returns r: U8 do return (pick n = 3u8) endfn",
        Value::U8(3),
    );
    agrees(
        "let held: U8 be 9u8 endlet
         fn pick labelled {n: U8 be held} returns r: U8 do return n endfn
         fn sample returns r: U8 do return (pick) endfn",
        Value::U8(9),
    );
}

#[test]
fn exhausting_memory_while_materializing_a_default_releases_staged_values() {
    let (_, checked) = checked(
        "fn pick labelled {s: Str be \"hello\"} returns r: Str do return s endfn
         fn sample returns r: Str do return (pick) endfn",
    );
    let program = lower(&checked).unwrap();
    let code = Evaluator::new(&program).unwrap();
    let mut host = Refusing;
    let mut exhausted = false;
    for limit in (1..4096).rev() {
        let mut ctx = Context::new(limit, code.globals(), &mut host);
        let Some(root) = code.root(UNBOUNDED) else {
            panic!("the entry takes no parameter");
        };
        match root.enter_in(&mut ctx) {
            Rooted::Returned(cell) => {
                ctx.store().drop_cell(cell).unwrap();
            }
            Rooted::MemoryExhausted => {
                exhausted = true;
                assert_eq!(ctx.retained(), Ok(ctx.live_size()));
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert!(exhausted, "no budget exhausted the default");
}

#[test]
fn an_omitted_list_default_is_the_checked_constant() {
    agrees(
        "fn pick labelled {xs: (List U8) be []} returns r: (List U8) do return xs endfn
         fn sample returns r: (List U8) do return (pick) endfn",
        Value::List(Vec::new()),
    );
}

#[test]
fn empty_dictionary_default_is_an_empty_collection() {
    agrees(
        "fn pick labelled {xs: (Dict U8 U8) be [=]} returns r: U8 do return 1u8 endfn
         fn sample returns r: U8 do return (pick) endfn",
        Value::U8(1),
    );
}

#[test]
fn an_omitted_default_of_a_refused_shape_is_refused() {
    let source = "fn pick labelled {xs: Refused be (Refused 1u8 2u8)} returns r: U8 do return 1u8 endfn
         fn sample returns r: U8 do return (pick) endfn";
    assert_eq!(super::refusal_in(source), form::OTHER_LITERAL);
}

#[test]
fn refuses_unsupported_subforms() {
    let source = "fn sample returns r: U8 do $REFUSED return 4u8 endfn";
    let refused = super::refusal_in(&format!("{CORE}\n{source}"));
    assert_eq!(refused, form::OTHER_LITERAL, "{source}");
    // An `Ordered` call an atom can reach selects the atom's structural row.
    agrees(
        &format!(
            "{CORE}\nfn generic(T) takes {{x: T}} returns r: Ordering given {{T: Ordered}} do return (Ordered.compare x x) endfn
            fn sample returns r: Ordering do return (generic @a) endfn"
        ),
        Value::Variant {
            case: "equal".into(),
            fields: Vec::new(),
        },
    );
    // A `Char` consequence of an invariant is a constant of the slice now.
    agrees(
        &format!(
            "{CORE}\ntype Good of U8 where lambda takes {{n: U8}} returns b: Bool do return (Bool.true) endlambda else 'a' endtype
          fn sample returns r: (Result Good Char) do return (Good 1u8) endfn"
        ),
        Value::Variant {
            case: "ok".to_owned(),
            fields: vec![("value".to_owned(), Value::Wrapper(Box::new(Value::U8(1))))],
        },
    );
}

/// A widening of a value whose type is closed is the operand, then the
/// descriptor of the operand's checked type, then the build of the two
/// (`docs/spec/02-type-system.md`, "Interface values"): the value holds what
/// it was given and the type table holds the held type.
#[test]
fn a_widening_of_a_closed_type_is_the_operand_its_descriptor_and_the_build() {
    use vibra_exec::{Inst, ObjectKind};
    let program = agrees(
        "fn sample returns r: Any do return 200u8 endfn",
        Value::Interface {
            held_type: Type::U8,
            held: Box::new(Value::U8(200)),
        },
    );
    let insts = &program.functions[0].blocks[0].insts;
    let [
        ..,
        Inst::Type {
            dst: descriptor,
            ty,
        },
        Inst::Build {
            kind,
            variant,
            cells,
            ..
        },
    ] = insts.as_slice()
    else {
        panic!("{insts:?}")
    };
    assert_eq!((*kind, *variant), (ObjectKind::Interface, 0));
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[1], *descriptor);
    // The operand was evaluated before its descriptor was written.
    assert!(insts.len() >= 3, "{insts:?}");
    assert!(ty.index() < program.types.len());
}

/// A widening of a value whose type is open in a type parameter of its
/// activation holds the type the activation was passed: the descriptor is a
/// copy of the activation's own, or the open type instantiated over it
/// (guide 24, the first acceptance line).
#[test]
fn a_widening_of_an_open_held_type_holds_the_instantiated_type() {
    use vibra_exec::{Inst, ObjectKind, Slot};
    let held = |held_type: Type, held: Value| Value::Interface {
        held_type,
        held: Box::new(held),
    };
    let program = agrees(
        "fn wrap(T) takes {x: T} returns r: Any do return x endfn
         fn sample returns r: (List Any) do return [(wrap 1u8) (wrap void)] endfn",
        Value::List(vec![
            held(Type::U8, Value::U8(1)),
            held(Type::Void, Value::Void),
        ]),
    );
    let wrap = program
        .functions
        .iter()
        .find(|function| function.name.ends_with(".wrap"))
        .unwrap();
    assert_eq!(wrap.params, 2, "{program}");
    let insts = &wrap.blocks[0].insts;
    let [
        ..,
        Inst::Copy {
            dst: descriptor,
            src: Slot(0),
        },
        Inst::Build { kind, cells, .. },
    ] = insts.as_slice()
    else {
        panic!("{insts:?}")
    };
    assert_eq!(*kind, ObjectKind::Interface);
    assert_eq!(cells[1], *descriptor);

    // A type built around the argument is interned when the program does
    // not hold it, and the value names it.
    agrees(
        "fn pack(T) takes {x: T} returns r: Any do return [x] endfn
         fn sample returns r: (List Any) do return [(pack 1u8) (pack 2u8)] endfn",
        Value::List(vec![
            held(
                Type::List(Box::new(Type::U8)),
                Value::List(vec![Value::U8(1)]),
            ),
            held(
                Type::List(Box::new(Type::U8)),
                Value::List(vec![Value::U8(2)]),
            ),
        ]),
    );
}
