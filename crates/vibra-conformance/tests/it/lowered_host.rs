//! Host reads lowered from checked sources against the reference
//! interpreter: each target runs through the one launch sequence, under one
//! world, on both executors and at both scheduler quotas.

// The targets, shared with the tests of `vibra-lower`.
#[allow(dead_code)]
#[path = "../../../vibra-lower/tests/support/targets.rs"]
mod targets;

use targets::{directories, leaves, project, target, with_cases};
use vibra_exec::{Program, verified};
use vibra_host::launch::CommandResult;
use vibra_host::world::WorldDriver;
use vibra_interp::MemoryBudget;
use vibra_lower::lower_with_leaves;
use vibra_nexus::UNBOUNDED;
use vibra_nexus_eval::Evaluator;
use vibra_workspace::run::{PreparedTarget, RunOutcome};
use vibra_workspace::{HostWorld, decode_world};

const EFFECTS: &str = "@std.env.EnvReadArgs @std.fs.DirReadText";

const USES: &str = "
use @std.env.EnvReadArgs enduse
use @std.fs.DirReadText enduse
use @std.fs.FsError enduse
use @std.fs.RelativePath enduse
use @std.process.ExitCode enduse
";

/// Awaits one plan of a read through the required leaf twice, then reads
/// through the optional leaf.
const READS: &str = "
proc main
  takes {args: EnvReadArgs notes: DirReadText extra: Option(DirReadText)}
  returns code: ExitCode
  performs {DirReadText}
  do
    let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
    let plan be DirReadText.read(notes at) endlet
    let Result.ok(value: _) be await plan else return ExitCode(1u8) endlet
    let Result.ok(value: _) be await plan else return ExitCode(2u8) endlet
    let Option.some(value: held) be extra else return ExitCode(3u8) endlet
    let Result.err(error: FsError.notFound()) be await DirReadText.read(held at) else
      return ExitCode(0u8)
    endlet
    return ExitCode(4u8)
endproc";

/// A world with the directories and the files given, whose program arguments
/// are `/notes` and `/extra`.
fn world(directories: &[&str], files: &[&str]) -> HostWorld {
    let directories = directories
        .iter()
        .map(|path| format!("{path:?}"))
        .collect::<Vec<_>>()
        .join(" ");
    let files = files
        .iter()
        .map(|path| format!("{path:?}: \"text of {path}\""))
        .collect::<Vec<_>>()
        .join(" ");
    let files = if files.is_empty() {
        String::new()
    } else {
        format!("files: [{files}]")
    };
    let text = format!(
        "{{format: @hostWorld.v2 directories: [{directories}] {files} \
         args: [\"/notes\" \"/extra\"]}}"
    );
    decode_world(Some("world.vibon"), text.as_bytes())
        .unwrap_or_else(|diagnostics| panic!("{text}\n{diagnostics:?}"))
}

fn output(driver: &WorldDriver) -> (Vec<u8>, Vec<u8>) {
    let output = driver.output();
    (output.stdout.to_vec(), output.stderr.to_vec())
}

/// Runs `target` in a fresh copy of `world` on the interpreter, and its
/// lowered `program` on the stepper at both quotas. Answers the one outcome.
fn agrees(target: &PreparedTarget, program: &Program, world: &HostWorld) -> RunOutcome {
    let reference = target.run_with(
        &mut WorldDriver::new(world),
        &mut target.interpreter(MemoryBudget::DEFAULT),
        output,
    );
    let code = Evaluator::from_verified(verified(program).unwrap()).unwrap();
    let params = code.entry_params();
    for quota in [1, UNBOUNDED] {
        let stepped = target.run_with(
            &mut WorldDriver::new(world),
            &mut code.entry(&params, quota, MemoryBudget::DEFAULT.bytes),
            output,
        );
        assert_eq!(stepped.document(), reference.document(), "quota {quota}");
    }
    reference
}

fn lowered(target: &PreparedTarget) -> Program {
    lower_with_leaves(&target.program, &leaves(target))
        .unwrap_or_else(|error| panic!("{error}"))
}

/// How many completed reads of a file the document of `outcome` holds.
fn reads(outcome: &RunOutcome) -> usize {
    outcome.document().matches("op: \"fs.readText\"").count()
}

#[test]
fn an_unused_model_leaves_grant_dispatch_static() {
    let target = targets::imported_model("");
    let program = lowered(&target);
    assert!(
        program
            .functions
            .iter()
            .all(|f| !f.name.contains("app.models"))
    );
    let outcome = agrees(&target, &program, &world(&["/notes"], &["/notes/a.txt"]));
    assert_eq!(outcome.application_code, Some(0));
    assert_eq!(reads(&outcome), 1);
}

#[test]
fn a_read_end_to_end() {
    let both = ["/notes", "/extra"];
    let files = ["/notes/a.txt", "/extra/a.txt"];
    for (limits, directories_held, files, code, expected_reads) in [
        ("", &both[..], &files[..], Some(0), 3),
        // A missing file is the typed error of the read of it.
        ("", &both, &files[..1], Some(4), 3),
        ("", &both, &files[1..], Some(1), 1),
        // A refused optional leaf is absent, and a refused required one
        // stops startup.
        ("", &both[..1], &files[..1], Some(3), 2),
        ("", &both[1..], &files[1..], None, 0),
        // Each await of the plan is one invocation of the grant. The second
        // cannot reserve one, so nothing is dispatched and no event is kept.
        ("limits: {invocations: 1u64}", &both, &files, Some(2), 1),
    ] {
        let target = target(
            &project(EFFECTS, &directories(&["notes", "extra"], limits)),
            &format!("{USES}{READS}"),
        );
        let outcome =
            agrees(&target, &lowered(&target), &world(directories_held, files));
        assert_eq!(outcome.application_code, code, "{}", outcome.document());
        assert_eq!(reads(&outcome), expected_reads, "{}", outcome.document());
        if code.is_none() {
            assert_eq!(outcome.result, CommandResult::OperationalFailure);
        }
    }
}

/// The program tells three replies apart by pattern. It answers the same
/// codes when the cases of `FsError` stand in another order than the
/// registry's.
#[test]
fn a_reply_matches_the_patterns_of_the_checked_error_type() {
    for (name, code) in [("a.txt", 0), ("missing.txt", 1), ("a.bin", 2)] {
        let mut target = target(
            &project(EFFECTS, &directories(&["notes"], "")),
            &format!(
                "{USES}
                proc main takes {{args: EnvReadArgs notes: DirReadText}}
                  returns code: ExitCode performs {{DirReadText}}
                  do
                    let Result.ok(value: at) be RelativePath([\"{name}\"]) endlet
                    let got be await DirReadText.read(notes at) endlet
                    let Result.err(error: FsError.denied()) be got else
                      let Result.err(error: FsError.notFound()) be got else
                        return ExitCode(0u8)
                      endlet
                      return ExitCode(1u8)
                    endlet
                    return ExitCode(2u8)
                  endproc"
            ),
        );
        let world = world(&["/notes"], &["/notes/a.txt", "/notes/a.bin"]);
        let declared = lowered(&target);
        let outcome = agrees(&target, &declared, &world);
        assert_eq!(outcome.application_code, Some(code), "{name}");

        target.program = with_cases(&target.program, "std.fs.FsError", |cases| {
            cases.reverse();
        })
        .unwrap();
        let reversed = lowered(&target);
        assert_ne!(reversed, declared);
        let outcome = agrees(&target, &reversed, &world);
        assert_eq!(outcome.application_code, Some(code), "{name}");
    }
}
