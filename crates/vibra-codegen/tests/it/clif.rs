//! The shape of the generated Cranelift IR, read from `Function::display()`
//! before object emission. Nothing runs: these are properties of the text.

use std::collections::BTreeMap;
use std::path::Path;

use vibra_codegen::emit_with_listing;
use vibra_exec::{Callee, Function, Inst, Terminator, verified};
use vibra_ir::Trap;
use vibra_nexus_bridge::trap_of_number;

use crate::programs;
use crate::{TARGETS, inputs};

/// The routine an instruction is, in the order the stepper's `Context` call
/// for it is made. Written out here, not derived from the generator. A kind
/// the generator does not emit has no routine here.
pub fn inst_routine(inst: &Inst) -> &'static str {
    match inst {
        Inst::Scalar { .. } => "nexus_scalar",
        Inst::Constant { .. } => "nexus_constant",
        Inst::Copy { .. } => "nexus_copy",
        Inst::Move { .. } => "nexus_move",
        Inst::Drop { .. } => "nexus_drop",
        Inst::Op { .. } => "nexus_op",
        Inst::Build { .. } => "nexus_build",
        Inst::Cell { .. } => "nexus_cell",
        Inst::Variant { .. } => "nexus_variant",
        Inst::Function { .. } => "nexus_function",
        other => panic!("{} has no routine written out", other.kind().name()),
    }
}

/// The routine a terminator calls; none for a `Jump`.
pub fn terminator_routine(term: &Terminator) -> Option<&'static str> {
    Some(match term {
        Terminator::Jump(_) => return None,
        Terminator::Branch { .. } => "nexus_branch",
        Terminator::Switch { .. } => "nexus_switch",
        Terminator::Call {
            callee: Callee::Direct(_),
            ..
        } => "nexus_call",
        Terminator::Call {
            callee: Callee::Indirect(_),
            ..
        } => "nexus_call_value",
        Terminator::TailCall {
            callee: Callee::Direct(_),
            ..
        } => "nexus_tail_call",
        Terminator::TailCall {
            callee: Callee::Indirect(_),
            ..
        } => "nexus_tail_call_value",
        Terminator::Global { .. } => "nexus_global",
        Terminator::Return { .. } => "nexus_ret",
        Terminator::Trap { .. } => "nexus_trap",
        other => panic!("{} has no routine written out", other.kind().name()),
    })
}

/// The routines a step function calls, in the order of its layout: the trap
/// of an unknown block first, then each block's instructions and terminator
/// in block order.
fn expected_calls(function: &Function) -> Vec<&'static str> {
    let mut calls = vec!["nexus_trap"];
    for block in &function.blocks {
        calls.extend(block.insts.iter().map(inst_routine));
        calls.extend(terminator_routine(&block.term));
    }
    calls
}

/// The `fnN = ... u0:ID ...` declarations of the header of a function.
fn declarations(
    text: &str,
    routines: &BTreeMap<u32, &'static str>,
) -> BTreeMap<String, &'static str> {
    let mut named = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        let Some((reference, rest)) = line.split_once(" = ") else {
            continue;
        };
        if !reference.starts_with("fn") {
            continue;
        }
        let id = rest
            .split_whitespace()
            .find_map(|word| word.strip_prefix("u0:"))
            .and_then(|id| id.parse::<u32>().ok())
            .unwrap_or_else(|| panic!("no external name in `{line}`"));
        let routine = routines
            .get(&id)
            .unwrap_or_else(|| panic!("`{line}` calls no routine of the listing"));
        named.insert(reference.to_owned(), *routine);
    }
    named
}

/// The routine each `call fnN(...)` of the text calls, in textual order.
fn calls_in_order(
    text: &str,
    named: &BTreeMap<String, &'static str>,
) -> Vec<&'static str> {
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (_, call) = line
                .split_once(" = call ")
                .or_else(|| line.strip_prefix("call ").map(|rest| ("", rest)))?;
            let callee = call.split('(').next()?;
            Some(
                *named
                    .get(callee)
                    .unwrap_or_else(|| panic!("`{line}` is no routine call")),
            )
        })
        .collect()
}

/// The 32-bit constants of the text, by the value each defines.
fn constants(text: &str) -> BTreeMap<&str, i32> {
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (value, number) = line.split_once(" = iconst.i32 ")?;
            Some((value, number.trim().parse().ok()?))
        })
        .collect()
}

/// What each call of `nexus_trap` in the text passes after the context: the
/// trap's number, then the origin.
fn trap_calls(text: &str, routines: &BTreeMap<u32, &'static str>) -> Vec<(i32, i32)> {
    let named = declarations(text, routines);
    let constants = constants(text);
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (_, call) = line.split_once(" = call ")?;
            let (callee, rest) = call.split_once('(')?;
            if named.get(callee) != Some(&"nexus_trap") {
                return None;
            }
            // The printer may follow the call with a comment.
            let (arguments, _) = rest.split_once(')')?;
            let passed: Vec<i32> = arguments
                .split(", ")
                .skip(1)
                .map(|value| {
                    *constants
                        .get(value)
                        .unwrap_or_else(|| panic!("`{value}` is no constant: {line}"))
                })
                .collect();
            match passed.as_slice() {
                [number, origin] => Some((*number, *origin)),
                _ => panic!("`{line}` does not pass a number and an origin"),
            }
        })
        .collect()
}

/// The text of each CLIF block of a function.
fn clif_blocks(text: &str) -> Vec<Vec<&str>> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in text.lines().map(str::trim) {
        if line.starts_with("block") && line.ends_with(':') {
            blocks.push(Vec::new());
        } else if let Some(open) = blocks.last_mut()
            && !line.is_empty()
            && line != "}"
        {
            open.push(line);
        }
    }
    blocks
}

fn check_function(
    label: &str,
    function: &Function,
    text: &str,
    routines: &BTreeMap<u32, &'static str>,
) {
    let named = declarations(text, routines);
    assert_eq!(
        calls_in_order(text, &named),
        expected_calls(function),
        "{label}: the routines are called in the order the stepper executes them"
    );
    assert_eq!(
        text.matches("br_table").count(),
        1,
        "{label}: exactly one switch on `resume`"
    );
    for forbidden in [
        "call_indirect",
        "load",
        "store",
        "stack_addr",
        "return_call",
    ] {
        assert!(
            !text.lines().any(|line| line
                .split_whitespace()
                .any(|word| word.starts_with(forbidden))),
            "{label}: `{forbidden}` in the generated function:\n{text}"
        );
    }
    // Every routine call is followed by a status check: the CLIF block that
    // holds a call holds exactly one, and ends in a branch on, or a return of,
    // what it answered.
    for body in clif_blocks(text) {
        let calls = body.iter().filter(|line| line.contains("call fn")).count();
        assert!(calls <= 1, "{label}: two calls in one block: {body:?}");
        if calls == 1 {
            let last = body.last().expect("a terminator");
            assert!(
                last.starts_with("brif ") || last.starts_with("return "),
                "{label}: a call is not followed by a status check: {body:?}"
            );
            let call = body
                .iter()
                .find(|line| line.contains("call fn"))
                .expect("call");
            let result = call.split(" = ").next().expect("a result").trim();
            let used = body
                .iter()
                .skip_while(|line| !line.contains("call fn"))
                .skip(1)
                .any(|line| {
                    line.split(|c: char| !c.is_alphanumeric())
                        .any(|word| word == result)
                })
                || last
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == result);
            assert!(
                used,
                "{label}: the status `{result}` is never inspected: {body:?}"
            );
        }
    }
}

#[test]
fn the_generated_ir_matches_the_fixture_shape() {
    let programs = [
        ("demo", programs::demo(1000, false)),
        ("demo-trap", programs::demo(2, true)),
        ("deep", programs::deep(10)),
        ("module-value", programs::module_value()),
        ("everything", programs::everything()),
    ];
    for (name, program) in &programs {
        let proof = verified(program).expect("verified");
        for target in TARGETS {
            let (_, listing) =
                emit_with_listing(proof, &target, &inputs(program)).expect("listing");
            assert_eq!(listing.functions.len(), program.functions.len());
            for (index, (function, text)) in
                program.functions.iter().zip(&listing.functions).enumerate()
            {
                let label = format!(
                    "{name} function {index} ({}) for {}",
                    function.name,
                    target.triple()
                );
                check_function(&label, function, text, &listing.routines);
            }
        }
    }
}

#[test]
fn the_demo_main_is_the_fixture_main() {
    // The hand-written fixture of the bridge (`tests/it/fixture.rs`,
    // `demo_main`) runs these routines in this order for `main` of the demo:
    // block 0 builds the function value, writes the rounds, calls through the
    // value; block 1 drops it and jumps; the last block returns. The generated
    // function does the same.
    let program = programs::demo(1000, false);
    let proof = verified(&program).expect("verified");
    let (_, listing) =
        emit_with_listing(proof, &TARGETS[0], &inputs(&program)).expect("listing");
    let main = &listing.functions[0];
    let named = declarations(main, &listing.routines);
    assert_eq!(
        calls_in_order(main, &named),
        [
            "nexus_trap",
            "nexus_function",
            "nexus_scalar",
            "nexus_call_value",
            "nexus_drop",
            "nexus_ret",
        ]
    );
}

#[test]
fn a_trap_keeps_its_number() {
    // The trap the bridge reads back from the number a call passes.
    let read = |passed: i32| u32::try_from(passed).ok().and_then(trap_of_number);
    for trap in Trap::ALL {
        let program = programs::trapping(trap);
        let proof = verified(&program).expect("verified");
        for target in TARGETS {
            let (_, listing) =
                emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
            // The trap of an unknown block, a defect of the toolchain with no
            // origin, then the program's, at its origin.
            let calls = trap_calls(&listing.functions[0], &listing.routines);
            assert_eq!(calls.len(), 2, "{trap:?}: {calls:?}");
            let (passed, origin) = calls[0];
            assert_eq!(
                (read(passed), origin),
                (Some(Trap::InvalidCheckedProgram), 0),
                "{trap:?}"
            );
            let (passed, origin) = calls[1];
            assert_eq!((read(passed), origin), (Some(trap), 1), "{trap:?}");
        }
    }
}

/// The number of a trap is written in the bridge and nowhere in the
/// generator: each call of `nexus_trap` the generator emits takes its number
/// from the bridge's `trap_number`, and the generator's source neither
/// defines a number nor names one of the bridge's two.
#[test]
fn the_generator_holds_no_trap_number() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut emitted = 0;
    let mut imported = false;
    for entry in std::fs::read_dir(&directory).expect("the generator's sources") {
        let path = entry.expect("a source").path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).expect("readable source");
        // The lines that are code, each without its trailing comment.
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .map(|line| line.split("//").next().unwrap_or(line).trim())
            .collect::<Vec<_>>();
        for (index, line) in code.iter().enumerate() {
            let place = format!("{}: `{line}`", path.display());
            for forbidden in ["TRAP_INVALID", "fn trap_number", "trap_of_number"] {
                assert!(!line.contains(forbidden), "{place} names `{forbidden}`");
            }
            imported |= line.contains("trap_number,");
            if !line.contains("\"nexus_trap\"") {
                continue;
            }
            // The call passes the context, the number, and the origin, and
            // the number is what the bridge's function answered.
            emitted += 1;
            assert!(line.contains("&[ctx, code, origin]"), "{place}");
            let before = &code[index.saturating_sub(3)..index];
            assert!(
                before
                    .iter()
                    .any(|line| line.starts_with("let code = trap_number(")),
                "{place} does not take its number from `trap_number`: {before:?}"
            );
        }
        let uses = code
            .iter()
            .filter(|line| line.contains("trap_number("))
            .count();
        let sites = code
            .iter()
            .filter(|line| line.contains("\"nexus_trap\""))
            .count();
        assert_eq!(uses, sites, "{}", path.display());
    }
    // The trap of an unknown block and the trap a program names.
    assert_eq!(emitted, 2);
    assert!(imported, "`trap_number` is the bridge's");
}
