//! The same scoped read on checked IR and on hand-built execution IR.

#[path = "../../../vibra-nexus-eval/tests/support/host.rs"]
mod host;

use std::path::Path;
use std::sync::Arc;

use host::{LIMIT, Observed, Scenario, wrong_type};
use vibra_diagnostics::ByteSpan;
use vibra_interp::{EntryArgument, MemoryBudget, RuntimeError, run_entry};
use vibra_ir::authority::Entered;
use vibra_ir::{CheckedProgram, SourceOrigin, Trap, Value};
use vibra_nexus::UNBOUNDED;
use vibra_workspace::{
    Discovery, Expectations, Mode, RealTree, SourceSnapshot, run::prepare_target,
};

/// Check a probe returning the complete Result in the slice's project.
/// Only the in-memory module changes. The launch supplies its bound reader.
fn checked(name: &'static str) -> (CheckedProgram, Scenario) {
    const MODULE: &str = "src/app/main.vib";
    const AWAIT: &str = "await DirReadText.read(notes at)";
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree");
    let captured = SourceSnapshot::capture(
        &RealTree::new(),
        &root,
        Discovery::Exact,
        Mode::Shared,
    );
    if let Some(hold) = captured.hold {
        hold.release();
    }
    let source = format!(
        r#"use @std.fs.FsError enduse

{}

proc probe
  takes {{notes: DirReadText}}
  returns text: Result(Str FsError)
  performs {{DirReadText}}
  do
    let Result.ok(value = at) be RelativePath(["{name}"]) endlet
    return {AWAIT}
endproc
"#,
        include_str!(
            "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree/src/app/main.vib"
        )
    );
    let snapshot = captured
        .snapshot
        .unwrap()
        .with_module_bytes(MODULE, source.as_bytes())
        .unwrap();
    let prepared = prepare_target(&snapshot, None, &Expectations::default()).unwrap();
    let set = prepared.program.module_set();
    let probe = set
        .functions()
        .iter()
        .position(|f| f.name.ends_with(".probe"))
        .unwrap();
    let program = CheckedProgram::for_entry(Arc::clone(set), probe).unwrap();
    let start = source.rfind(AWAIT).unwrap();
    let origin = SourceOrigin::new(MODULE, ByteSpan::new(start, start + AWAIT.len()));
    (program, Scenario::new(name, origin))
}

fn reference(program: &CheckedProgram, case: &Scenario) -> (Observed, Option<Value>) {
    assert_eq!(MemoryBudget::DEFAULT.bytes, LIMIT);
    let mut value = None;
    let observed = case.launch(|token, first, host| {
        match run_entry(
            program,
            vec![EntryArgument::Grant(token)],
            first,
            host,
            MemoryBudget::DEFAULT,
        ) {
            Ok(execution) => {
                // The probe returns a Result. Report its whole value separately
                // from the launch's indication that the entry completed.
                value = Some(execution.value.value().clone());
                Entered::Returned(0)
            }
            Err(RuntimeError::Trap {
                trap,
                origin,
                message,
            }) => Entered::Trap {
                trap,
                origin,
                message,
            },
            Err(other) => panic!("unexpected ending {other:?}"),
        }
    });
    (observed, value)
}

#[test]
fn the_stepper_agrees_with_the_interpreter() {
    for (name, code, reads) in
        [("a.txt", 0, 1), ("missing.txt", 10, 1), ("a.bin", 3, 0)]
    {
        let (program, case) = checked(name);
        let (expected, value) = reference(&program, &case);
        assert!(value.is_some(), "{:?}", expected.ending);
        assert_eq!(expected.reads(), reads);
        for quota in [1, UNBOUNDED] {
            let (ran, reply) = case.step(quota, LIMIT, false);
            assert_eq!(ran.ending, Entered::Returned(code));
            assert_eq!(reply, value, "{name} at {quota}");
            assert_eq!(ran.trace, expected.trace, "{name} at {quota}");
            assert_eq!(
                (ran.dispatch.op, ran.dispatch.invocation),
                (expected.dispatch.op, expected.dispatch.invocation)
            );
        }
    }
}

fn assert_defect(program: &CheckedProgram, case: &Scenario) {
    let (expected, value) = reference(program, case);
    assert_eq!(value, None);
    assert_eq!(expected.reads(), 0);
    let check = |ending: &Entered| match ending {
        Entered::Trap { trap, origin, .. } => {
            assert_eq!(*trap, Trap::InvalidHostValue);
            assert_eq!(origin.as_ref(), Some(&case.origin));
        }
        other => panic!("expected a boundary defect, got {other:?}"),
    };
    check(&expected.ending);
    for quota in [1, UNBOUNDED] {
        let (ran, reply) = case.step(quota, LIMIT, false);
        check(&ran.ending);
        assert_eq!(reply, None);
        assert_eq!(ran.trace, expected.trace);
    }
}

#[test]
fn a_list_in_place_of_text_traps_at_the_same_await() {
    let (program, mut case) = checked("a.txt");
    case.answer = wrong_type;
    assert_defect(&program, &case);
}

#[test]
fn atk_native_grant_stale_matches_the_interpreter_for_the_same_token() {
    let (program, mut case) = checked("a.txt");
    let (previous, _) = case.step(1, LIMIT, false);
    assert_eq!(previous.ending, Entered::Returned(0));
    case.stale = Some(previous.token);
    assert_defect(&program, &case);
}
