//! The shape of the generated Cranelift IR, read from `Function::display()`
//! before object emission. Nothing runs: these are properties of the text.

use std::collections::BTreeMap;
use std::path::Path;

use vibra_codegen::emit_with_listing;
use vibra_exec::{Callee, Function, Inst, ObjectKind, Terminator, verified};
use vibra_ir::Trap;
use vibra_ir::external::CompilerIntrinsic;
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
        Inst::Reduce => "nexus_reduce",
        Inst::Copy { .. } => "nexus_copy",
        Inst::Move { .. } => "nexus_move",
        Inst::Drop { .. } => "nexus_drop",
        Inst::Op { .. } => "nexus_op",
        Inst::Intrinsic { .. } => "nexus_intrinsic",
        Inst::Build { .. } => "nexus_build",
        Inst::Cell { .. } => "nexus_cell",
        Inst::Variant { .. } => "nexus_variant",
        Inst::Function { .. } => "nexus_function",
        Inst::Plan { .. } => "nexus_plan",
        Inst::Type { .. } => "nexus_type",
        Inst::Instantiate { .. } => "nexus_instantiate",
        Inst::Select { .. } => "nexus_select",
        Inst::Sealed { .. } => "nexus_sealed",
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
            callee: Callee::Indirect(_, _),
            ..
        } => "nexus_call_value",
        Terminator::TailCall {
            callee: Callee::Direct(_),
            ..
        } => "nexus_tail_call",
        Terminator::TailCall {
            callee: Callee::Indirect(_, _),
            ..
        } => "nexus_tail_call_value",
        Terminator::Call {
            callee: Callee::Plan { .. },
            ..
        } => "nexus_await",
        Terminator::TailCall {
            callee: Callee::Plan { .. },
            ..
        } => "nexus_tail_await",
        Terminator::TestWorld { .. } => "nexus_world",
        Terminator::Host { .. } => "nexus_host",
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

/// One call of `nexus_intrinsic`: the row's number, the operand list its
/// pointer addresses, the count, and the destination.
type RowCall = (i32, Vec<u32>, i32, i32);

/// What each call of `nexus_intrinsic` in the text passes after the context.
/// `lists` is the operand list each global value of the function addresses.
fn intrinsic_calls(
    text: &str,
    routines: &BTreeMap<u32, &'static str>,
    lists: &BTreeMap<u32, Vec<u32>>,
) -> Vec<RowCall> {
    let named = declarations(text, routines);
    let constants = constants(text);
    // The global value each `symbol_value` reads the address of.
    let addresses: BTreeMap<&str, u32> = text
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            let (value, global) = line.split_once(" = symbol_value.i64 gv")?;
            Some((value, global.trim().parse().ok()?))
        })
        .collect();
    let constant = |value: &str, line: &str| {
        *constants
            .get(value)
            .unwrap_or_else(|| panic!("`{value}` is no constant: {line}"))
    };
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (_, call) = line.split_once(" = call ")?;
            let (callee, rest) = call.split_once('(')?;
            if named.get(callee) != Some(&"nexus_intrinsic") {
                return None;
            }
            let (arguments, _) = rest.split_once(')')?;
            let passed: Vec<&str> = arguments.split(", ").collect();
            let [_ctx, row, operands, count, dst, origin] = passed.as_slice() else {
                panic!("`{line}` does not pass a row, a list, a count, a slot and an origin");
            };
            // The origin is a constant ordinal, 0 for a row that has none.
            constant(origin, line);
            let global = addresses
                .get(operands)
                .unwrap_or_else(|| panic!("`{operands}` is no address: {line}"));
            let list = lists
                .get(global)
                .unwrap_or_else(|| panic!("`gv{global}` is no operand list: {line}"));
            Some((
                constant(row, line),
                list.clone(),
                constant(count, line),
                constant(dst, line),
            ))
        })
        .collect()
}

/// The number `nexus_intrinsic` takes for `row`: its position in the bridge's
/// list.
fn row_number(row: CompilerIntrinsic) -> i32 {
    let position = vibra_nexus_bridge::INTRINSICS
        .iter()
        .position(|listed| *listed == row)
        .expect("a row the bridge runs");
    i32::try_from(position).expect("a small list")
}

/// An intrinsic instruction is one call of `nexus_intrinsic`, wherever it is
/// in its block: it passes the number of its row, its operand slots in order
/// as a list in read-only data with their count, and its destination.
#[test]
fn an_intrinsic_is_one_call_with_its_row_and_its_slots() {
    let (valid_names, u8_equal) = (
        row_number(programs::VALID_NAMES),
        row_number(programs::U8_EQUAL),
    );
    // `fs.validNames` is the first row of the bridge's list and `u8.equal`
    // the second.
    assert_eq!((valid_names, u8_equal), (0, 1));
    let program = programs::compiler_rows();
    let proof = verified(&program).expect("verified");
    for target in TARGETS {
        let (object, listing) =
            emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
        assert_eq!(listing.lists.len(), program.functions.len());
        let main = intrinsic_calls(
            &listing.functions[0],
            &listing.routines,
            &listing.lists[0],
        );
        // Block 1: alone between two calls. Block 2: first. Block 3: last.
        assert_eq!(
            main,
            [
                (u8_equal, vec![0, 1], 2, 3),
                (u8_equal, vec![1, 0], 2, 5),
                (valid_names, vec![7], 1, 9),
            ],
            "{}",
            target.triple()
        );
        let unit = intrinsic_calls(
            &listing.functions[1],
            &listing.routines,
            &listing.lists[1],
        );
        assert_eq!(unit, [], "{}", target.triple());

        // The lists are read-only data of the object, one for each distinct
        // list in the order of first use: the operands of the three rows,
        // with the cell of the `Build` between the second and the third.
        let file = crate::image::parse(object.as_bytes());
        let image = crate::image::Image::new(&file);
        for (index, slots) in [&[0_u32, 1][..], &[1, 0], &[6], &[7]].iter().enumerate()
        {
            let name = format!("vibra_list_{index}");
            let place = crate::image::symbol_place(&file, &name).expect("a list");
            let bytes: Vec<u8> =
                slots.iter().flat_map(|slot| slot.to_le_bytes()).collect();
            assert_eq!(image.bytes(place, bytes.len()), bytes, "{name}");
        }
        assert_eq!(crate::image::symbol_place(&file, "vibra_list_4"), None);
    }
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

/// What each call of `nexus_plan` in the text passes after the context: the
/// destination, the function, the capture slots its pointer addresses (none
/// for a null pointer), and the count.
fn plan_calls(
    text: &str,
    routines: &BTreeMap<u32, &'static str>,
    lists: &BTreeMap<u32, Vec<u32>>,
) -> Vec<(i32, i32, Vec<u32>, i32)> {
    let named = declarations(text, routines);
    let constants = constants(text);
    // What defines each pointer: the address of a global value, or null.
    let pointers: BTreeMap<&str, Vec<u32>> = text
        .lines()
        .map(str::trim)
        .filter_map(|line| {
            let (value, definition) = line.split_once(" = ")?;
            if definition == "iconst.i64 0" {
                return Some((value, Vec::new()));
            }
            let global = definition.strip_prefix("symbol_value.i64 gv")?;
            Some((value, lists[&global.trim().parse().ok()?].clone()))
        })
        .collect();
    text.lines()
        .map(str::trim)
        .filter_map(|line| {
            let (_, call) = line.split_once(" = call ")?;
            let (callee, rest) = call.split_once('(')?;
            if named.get(callee) != Some(&"nexus_plan") {
                return None;
            }
            let (arguments, _) = rest.split_once(')')?;
            let passed: Vec<&str> = arguments.split(", ").collect();
            let [_ctx, dst, function, captures, count] = passed.as_slice() else {
                panic!("`{line}` does not pass a slot, a function, and a list");
            };
            Some((
                constants[dst],
                constants[function],
                pointers[captures].clone(),
                constants[count],
            ))
        })
        .collect()
}

/// The plan instruction is one call of `nexus_plan`: its destination, its
/// function, and its capture slots in order as a list in read-only data with
/// their count, or a null pointer and zero for a plan of no capture.
#[test]
fn a_plan_is_one_call_with_its_function_and_its_captures() {
    let program = programs::plans();
    let proof = verified(&program).expect("verified");
    for target in TARGETS {
        let (_, listing) =
            emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
        let of = |index: usize| {
            plan_calls(
                &listing.functions[index],
                &listing.routines,
                &listing.lists[index],
            )
        };
        assert_eq!(
            of(0),
            [
                (2, 1, vec![0, 1], 2),
                (3, 4, Vec::new(), 0),
                (3, 2, vec![2], 1),
                (3, 4, Vec::new(), 0),
            ],
            "{}",
            target.triple()
        );
        for index in 1..program.functions.len() {
            assert_eq!(of(index), [], "{}", target.triple());
        }
    }
}

/// No step function probes the stack (`enable_probestack = false`), so its
/// native frame must be smaller than the smallest guard page, 4 KiB. It holds
/// the context, the saved registers and the arguments of one routine call,
/// however many slots and instructions the function has.
#[test]
fn the_native_frame_of_a_step_is_smaller_than_a_guard_page() {
    let cells = (0..1_000).collect::<Vec<_>>();
    let mut insts = cells
        .iter()
        .map(|slot| programs::scalar(*slot, u64::from(*slot)))
        .collect::<Vec<_>>();
    insts.push(programs::build(1_000, ObjectKind::List, 0, &cells));
    let body = vec![programs::block(insts, programs::ret(1_000))];
    let wide = programs::function("wide", 0, false, 1_001, body);
    let mut programs = programs::all();
    programs.push(("wide", programs::program(vec![wide])));
    for target in TARGETS {
        let mut most = 0;
        for (name, program) in &programs {
            let proof = verified(program).expect("verified");
            let (_, listing) =
                emit_with_listing(proof, &target, &inputs(program)).expect("listing");
            assert_eq!(listing.frames.len(), program.functions.len(), "{name}");
            most = most.max(listing.frames.into_iter().max().unwrap_or(0));
        }
        assert!(most <= 256, "{}: {most} bytes", target.triple());
    }
}

/// What each `await` of `function` passes after the context, in block order:
/// the plan's slot and the origin, then the slot of the result and the resume
/// block of one that is not in tail position.
fn awaits(function: &Function) -> Vec<(&'static str, Vec<u32>)> {
    function
        .blocks
        .iter()
        .filter_map(|block| {
            let passed = match &block.term {
                Terminator::Call {
                    callee: Callee::Plan { plan, origin },
                    dst,
                    resume,
                    ..
                } => vec![plan.0, origin.0, dst.0, resume.0],
                Terminator::TailCall {
                    callee: Callee::Plan { plan, origin },
                    ..
                } => vec![plan.0, origin.0],
                _ => return None,
            };
            Some((terminator_routine(&block.term)?, passed))
        })
        .collect()
}

/// 06 Native execution: "A step runs from its saved resume block to the next
/// checkpoint and leaves all resumable state in the context." An `await` ends
/// the step: its routine takes the resume block, which it saves in the frame,
/// and the next line of the step function returns what the routine answered.
/// No instruction is between the two, and none of the block follows them.
#[test]
fn an_await_is_followed_by_the_return_to_the_dispatcher() {
    let program = programs::plans();
    let proof = verified(&program).expect("verified");
    let mut seen = [0_usize; 2];
    for target in TARGETS {
        let (_, listing) =
            emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
        for (function, text) in program.functions.iter().zip(&listing.functions) {
            let named = declarations(text, &listing.routines);
            let constants = constants(text);
            let mut found = Vec::new();
            for body in clif_blocks(text) {
                for (at, line) in body.iter().enumerate() {
                    let Some((status, call)) = line.split_once(" = call ") else {
                        continue;
                    };
                    let (callee, rest) = call.split_once('(').expect("a call");
                    let routine = named[callee];
                    if !matches!(routine, "nexus_await" | "nexus_tail_await") {
                        continue;
                    }
                    assert_eq!(
                        body[at + 1..],
                        [format!("return {status}").as_str()],
                        "{}: {body:?}",
                        function.name
                    );
                    let (arguments, _) = rest.split_once(')').expect("arguments");
                    let passed = arguments
                        .split(", ")
                        .skip(1)
                        .map(|value| u32::try_from(constants[value]).expect("small"))
                        .collect::<Vec<_>>();
                    found.push((routine, passed));
                }
            }
            assert_eq!(found, awaits(function), "{}", function.name);
            for (routine, _) in found {
                seen[usize::from(routine == "nexus_tail_await")] += 1;
            }
        }
    }
    // Three of the entry's are not in tail position; its last one is, and so
    // is the one of the plan that holds a plan. Each for every target.
    assert_eq!(seen, [3, 2].map(|count| count * TARGETS.len()));
}

#[test]
fn the_generated_ir_matches_the_fixture_shape() {
    let programs = [
        ("demo", programs::demo(1000, false)),
        ("demo-trap", programs::demo(2, true)),
        ("deep", programs::deep(10)),
        ("module-value", programs::module_value()),
        ("everything", programs::everything()),
        ("compiler-rows", programs::compiler_rows()),
        ("entry-required", programs::entry_required()),
        ("entry-optional", programs::entry_optional()),
        ("entry-two", programs::entry_two()),
        ("plans", programs::plans()),
        ("host-transfers", programs::host_transfers()),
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

/// 06 Native execution: "Generated code names slots and calls runtime
/// routines." A parameter of the entry is a slot: the step function of an
/// entry with two parameters calls the routines of its instructions and no
/// other, its row of the descriptor declares the frame that holds the two
/// slots, and the object is the same whatever the leaves are.
#[test]
fn the_emitted_entry_holds_its_parameters_as_slots_and_calls_no_routine_for_them() {
    use std::mem::{offset_of, size_of};

    use vibra_exec::InstKind;
    use vibra_nexus_bridge::{PROGRAM_SYMBOL, VibraFunction, VibraProgram};

    use crate::image::{self, Image};

    let program = programs::entry_two();
    assert!(program.kinds().contains(&InstKind::EntryParams));
    assert_eq!(program.entry_params.len(), 2);
    let entry = &program.functions[0];
    assert_eq!((entry.params, entry.slots), (2, 4));
    let proof = verified(&program).expect("verified");
    // The same program with other leaves, and other variants of the `Option`.
    let renamed = programs::entry_of_two_leaves("@other", ("@elsewhere", 0, 1));
    assert_ne!(renamed.entry_params, program.entry_params);
    let renamed_proof = verified(&renamed).expect("verified");
    for target in TARGETS {
        let (object, listing) =
            emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
        assert_eq!(listing.functions.len(), 1);
        let text = &listing.functions[0];
        let named = declarations(text, &listing.routines);
        // The trap of an unknown block, then the entry's one block: the two
        // releases, the scalar, the build, and the return.
        assert_eq!(
            calls_in_order(text, &named),
            [
                "nexus_trap",
                "nexus_drop",
                "nexus_drop",
                "nexus_scalar",
                "nexus_build",
                "nexus_ret",
            ],
            "{}",
            target.triple()
        );
        check_function("the entry", entry, text, &listing.routines);

        // The entry's row of the descriptor: the frame of four slots, of
        // which the first two are the parameters.
        let file = image::parse(object.as_bytes());
        let image = Image::new(&file);
        let base = image::symbol_place(&file, PROGRAM_SYMBOL).expect("the descriptor");
        let at = |offset: usize| (base.0, base.1 + u64::try_from(offset).unwrap());
        assert_eq!(image.u32(at(offset_of!(VibraProgram, entry))), 0);
        let (functions, count) = image.table(at(offset_of!(VibraProgram, functions)));
        assert_eq!(count, 1);
        let row = functions.expect("a function table");
        let field = |offset: usize| (row.0, row.1 + u64::try_from(offset).unwrap());
        assert_eq!(size_of::<VibraFunction>(), 24);
        assert_eq!(image.u32(field(offset_of!(VibraFunction, slots))), 4);
        assert_eq!(image.u32(field(offset_of!(VibraFunction, params))), 2);

        // Nothing of a leaf is in the code: no name, and no byte that depends
        // on one. The descriptor is where a leaf is named.
        let code = image::code(&file);
        assert!(!code.is_empty());
        for leaf in ["@dir", "@log"] {
            let holds = |bytes: &[u8]| {
                bytes
                    .windows(leaf.len())
                    .any(|window| window == leaf.as_bytes())
            };
            for (bytes, _) in &code {
                assert!(!holds(bytes), "the code names `{leaf}`");
            }
            assert!(holds(object.as_bytes()), "the descriptor lacks `{leaf}`");
        }
        let (other, other_listing) =
            emit_with_listing(renamed_proof, &target, &inputs(&renamed))
                .expect("listing");
        assert_eq!(other_listing, listing, "{}", target.triple());
        assert_eq!(
            image::code(&image::parse(other.as_bytes())),
            code,
            "{}",
            target.triple()
        );
        assert_ne!(other, object, "{}", target.triple());
    }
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

/// A call site of `nexus_trap` in the generator's source: the generator names
/// a routine through `routine!`, under the kind of the arm.
const TRAP_SITE: &str = "routine!(Trap, \"nexus_trap\")";

/// The number of a trap is written in the bridge and nowhere in the
/// generator: each call of `nexus_trap` the generator emits takes its number
/// from the bridge's `trap_number`, and the generator's source neither
/// defines a number nor names one of the bridge's two.
#[test]
fn the_generator_holds_no_trap_number() {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut emitted = 0;
    let mut tabled = 0;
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
            if !line.contains(TRAP_SITE) {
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
        let sites = code.iter().filter(|line| line.contains(TRAP_SITE)).count();
        assert_eq!(uses, sites, "{}", path.display());
        // And the routine is named nowhere else, but in the table of the
        // routines of each kind.
        let named = code
            .iter()
            .filter(|line| line.contains("\"nexus_trap\""))
            .count();
        let listed = code
            .iter()
            .filter(|line| line.contains("(InstKind::Trap, &[\"nexus_trap\"]),"))
            .count();
        assert_eq!(named, sites + listed, "{}", path.display());
        tabled += listed;
    }
    // The trap of an unknown block and the trap a program names.
    assert_eq!(emitted, 2);
    assert_eq!(tabled, 1, "the table lists the routine once");
    assert!(imported, "`trap_number` is the bridge's");
}

/// One call of `nexus_host` after the context: the operation's number, the
/// grant, the operand slots and their count, the words of the reply shape, the
/// destination, and the resume block.
type HostCall = (i32, i32, Vec<u32>, i32, Vec<u32>, i32, i32);

/// 06 Native execution: "A step runs from its saved resume block to the next
/// checkpoint and leaves all resumable state in the context." A host transfer
/// ends the step. Its one call takes the resume block, which the routine
/// saves, and the next line of the step function returns what the routine
/// answered: no instruction is between the two, none of the block follows
/// them, and the step function stores nothing.
#[test]
fn a_host_transfer_is_one_call_followed_by_the_return_to_the_dispatcher() {
    let program = programs::host_transfers();
    let proof = verified(&program).expect("verified");
    // The shape of an operation on files whose cases are counted down, the one
    // whose cases are counted up, and those of the other two operations.
    let down = vec![11, 1, 0, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
    let up = vec![11, 0, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10];
    let env = vec![6, 0, 1, 0, 1, 2, 3, 4, 5];
    let random = vec![5, 1, 0, 4, 3, 2, 1, 0];
    // `fs.readText` is operation 7 of the bridge's list, `fs.writeText` 10,
    // `env.readArgs` 12, and `random.generateBytes` 13.
    let expected: [Vec<HostCall>; 2] = [
        vec![
            (7, 0, vec![1], 1, down.clone(), 3, 1),
            (10, 0, vec![1, 2], 2, down.clone(), 4, 2),
            (7, 0, vec![1], 1, up.clone(), 3, 3),
            (12, 0, Vec::new(), 0, env.clone(), 5, 4),
        ],
        vec![(13, 0, vec![1], 1, random.clone(), 2, 1)],
    ];
    for target in TARGETS {
        let (object, listing) =
            emit_with_listing(proof, &target, &inputs(&program)).expect("listing");
        for (index, text) in listing.functions.iter().enumerate() {
            let named = declarations(text, &listing.routines);
            let constants = constants(text);
            let pointers: BTreeMap<&str, Vec<u32>> = text
                .lines()
                .map(str::trim)
                .filter_map(|line| {
                    let (value, definition) = line.split_once(" = ")?;
                    if definition == "iconst.i64 0" {
                        return Some((value, Vec::new()));
                    }
                    let global = definition.strip_prefix("symbol_value.i64 gv")?;
                    let global = global.trim().parse().ok()?;
                    Some((value, listing.lists[index][&global].clone()))
                })
                .collect();
            let mut found: Vec<HostCall> = Vec::new();
            for body in clif_blocks(text) {
                for (at, line) in body.iter().enumerate() {
                    let Some((status, call)) = line.split_once(" = call ") else {
                        continue;
                    };
                    let (callee, rest) = call.split_once('(').expect("a call");
                    if named[callee] != "nexus_host" {
                        continue;
                    }
                    assert_eq!(
                        body[at + 1..],
                        [format!("return {status}").as_str()],
                        "{}: {body:?}",
                        program.functions[index].name
                    );
                    let (arguments, _) = rest.split_once(')').expect("arguments");
                    let passed: Vec<&str> = arguments.split(", ").collect();
                    let [_ctx, op, grant, args, count, shape, dst, resume] =
                        passed.as_slice()
                    else {
                        panic!("`{line}` does not pass the seven arguments");
                    };
                    found.push((
                        constants[op],
                        constants[grant],
                        pointers[args].clone(),
                        constants[count],
                        pointers[shape].clone(),
                        constants[dst],
                        constants[resume],
                    ));
                }
            }
            assert_eq!(found, expected[index], "{}", target.triple());
        }

        // The shapes are read-only data of the object, once each, in the order
        // the program first names them.
        let file = crate::image::parse(object.as_bytes());
        let image = crate::image::Image::new(&file);
        for (index, words) in [&down, &up, &env, &random].into_iter().enumerate() {
            let name = format!("vibra_shape_{index}");
            let place = crate::image::symbol_place(&file, &name).expect("a shape");
            let bytes: Vec<u8> =
                words.iter().flat_map(|word| word.to_le_bytes()).collect();
            assert_eq!(image.bytes(place, bytes.len()), bytes, "{name}");
            assert_eq!(place.1 % 4, 0, "{name} is aligned as its words are");
        }
        assert_eq!(crate::image::symbol_place(&file, "vibra_shape_4"), None);
    }
}
