//! The demo of v0.0.3 M1: two modules, the indirect tail call between them, a
//! stored plan awaited twice, a guard that gives its consequence, an optional
//! grant, and a file action under a scope policy.
//!
//! Its cases are one program in a world that grants the optional leaf and in
//! one that refuses it, and the variant whose loop ends on a typed division
//! error. The last read of the entry has the final bytes of the log in every
//! trace. These tests succeed the fixture and template tests of the first
//! native slice.

use std::convert::Infallible;

use vibra_host::trace::Phase;
use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
use vibra_lower::lower_with_leaves;
use vibra_nexus::Context;
use vibra_nexus::entry::Run;
use vibra_nexus_eval::Evaluator;

use super::*;

const GRANTED: &str = "V2-RUNTIME-demo-optional-granted";
const REFUSED: &str = "V2-RUNTIME-demo-optional-refused";
const DIVISION: &str = "V2-RUNTIME-demo-division";

const MAIN: &str = "src/app/main.vib";
const TICKS: &str = "src/app/ticks.vib";

/// The number of rounds, as the committed text writes it.
const ROUNDS: &str = "1000u64";

/// The text of `file` in the tree of `case`.
fn text(case: &Case, file: &str) -> String {
    let tree = case.tree_directory().expect("a tree").expect("a tree");
    std::fs::read_to_string(tree.join(file)).expect("a file of the demo")
}

/// The module `main` of the demo with its one count set to `rounds`.
fn with_rounds(main: &str, rounds: u32) -> String {
    assert_eq!(main.matches(ROUNDS).count(), 1, "the count is one constant");
    main.replace(ROUNDS, &format!("{rounds}u64"))
}

/// The bytes of every file of the tree of `case`, by path.
fn files(case: &Case) -> BTreeMap<String, Vec<u8>> {
    snapshot_tree(&case.tree_directory().expect("a tree").expect("a tree"))
}

/// The two worlds run one program: the world alone decides what differs.
#[test]
fn the_two_worlds_of_the_demo_run_one_program() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let [granted, refused] = [GRANTED, REFUSED].map(|id| corpus_case(&corpus, id));
    let tree = files(granted);
    assert_eq!(tree.len(), 3, "a project and two modules");
    assert_eq!(tree, files(refused));
}

/// The variant is the demo but for the test that ends its loop: a checked
/// remainder whose zero divisor is a value and no trap. It observes the same.
#[test]
fn the_typed_division_variant_differs_only_in_the_test_of_its_loop() {
    const COMPARES: &str = "    if Equatable.equal(remaining 0u64) then
      return \"done\\n\"
    else
      return round.run(round U64.sub(remaining 1u64))
    endif
";
    const DIVIDES: &str = "    match U64.remChecked(1000000u64 remaining)
      case Result.err(error: ArithmeticError.divisionByZero())
        return \"done\\n\"
      case _
        return round.run(round U64.sub(remaining 1u64))
    endmatch
";
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let [demo, variant] = [GRANTED, DIVISION].map(|id| corpus_case(&corpus, id));
    for file in ["project.vibon", MAIN] {
        assert_eq!(text(demo, file), text(variant, file), "{file}");
    }
    let (compares, divides) = (text(demo, TICKS), text(variant, TICKS));
    assert_eq!(compares.matches(COMPARES).count(), 1);
    assert_eq!(
        divides.replace("use @std.core.ArithmeticError enduse\n\n", ""),
        compares.replace(COMPARES, DIVIDES)
    );
    let [demo, variant] = [demo, variant].map(|case| {
        let mut run =
            decode_target_run(None, expected_target_run(case).as_bytes()).unwrap();
        run.audit_trace.revision = String::new();
        format!("{run:?}")
    });
    assert_eq!(demo, variant);
}

/// What an event of the entry is: its ordinal, its parent, and its operation.
type Performed = (u64, Option<u64>, &'static str);

fn performed(events: &[Event]) -> Vec<Performed> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Host(host) if host.phase == Phase::Entry => {
                Some((host.invocation, host.parent, host.op.symbol()))
            }
            _ => None,
        })
        .collect()
}

/// `docs/spec/06-runtime.md`, "Cold plans and invocation identity", and
/// `docs/spec/04-programs-and-packages.md`, "Startup order", on every executor
/// at both quotas.
///
/// The three startup reads are invocations 1 to 3 and the entry is 4. The plan
/// the guard refuses is 5 and has no event. The stored plan is 6 and then 9,
/// each the parent of its own read and write. The refused leaf changes its own
/// startup event and policy, and takes the one write made through it away.
#[test]
fn the_demo_matches_in_both_worlds_on_every_executor() {
    let common = [
        (7, Some(6), "fs.readText"),
        (8, Some(6), "fs.writeText"),
        (10, Some(9), "fs.readText"),
        (11, Some(9), "fs.writeText"),
        (12, Some(4), "fs.readText"),
    ];
    let mirrored = (13, Some(4), "fs.writeText");
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = native_target()
        .map_err(|reason| {
            not_run("the_demo_matches_in_both_worlds_on_every_executor", reason);
        })
        .is_ok();
    let mut traces = Vec::new();
    for (id, granted) in [(GRANTED, true), (REFUSED, false), (DIVISION, true)] {
        let case = corpus_case(&corpus, id);
        let expected =
            decode_target_run(None, expected_target_run(case).as_bytes()).unwrap();
        let events = expected.audit_trace.events;
        let mut wanted = common.to_vec();
        wanted.extend(granted.then_some(mirrored));
        assert_eq!(performed(&events), wanted, "{id}");
        traces.push(events);
        for &executor in Executor::ALL {
            if executor == Executor::Native && !native {
                continue;
            }
            let answer = judge(case, executor, |case, executor, quota| {
                Shared.observe(case, executor, quota)
            });
            assert_eq!(answer, Judged::Matched, "{id} on {executor}");
        }
    }
    // Startup is four leaves and three reads, and the optional leaf is last.
    const MIRROR: usize = 6;
    let [granted, refused, _] = traces.as_slice() else {
        panic!("three cases")
    };
    assert_eq!(granted.len(), refused.len() + 1);
    let differing: Vec<usize> = granted
        .iter()
        .zip(refused)
        .enumerate()
        .filter(|(_, (left, right))| left != right)
        .map(|(index, _)| index)
        .collect();
    assert_eq!(differing, [MIRROR]);
}

/// The entry of the stepper that keeps the peak of its activations.
struct Peaked<'p> {
    run: Run<'p>,
    peak: Option<(usize, u64)>,
}

impl Entry for Peaked<'_> {
    type Other = Infallible;

    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other> {
        let globals = usize::try_from(self.run.globals).expect("a count");
        let mut ctx = Context::new(self.run.limit, globals, host);
        let entered = self.run.enter_in_at(&mut ctx, bindings, first_invocation);
        self.peak = Some((ctx.stats().max_depth, ctx.stats().tail_transfers));
        Ok(entered)
    }
}

/// The most activations the stepper holds in a run of `target` that returns 0,
/// and the tail transfers it makes.
fn stepped(target: &PreparedTarget, world: &HostWorld, quota: Quota) -> (usize, u64) {
    let leaves: Vec<&str> = target
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect();
    let program = lower_with_leaves(&target.program, &leaves).expect("it lowers");
    let code = Evaluator::from_verified(vibra_exec::verified(&program).unwrap())
        .expect("the stepper has every kind of it");
    let params = code.entry_params();
    let checkpoints = if quota == Quota::One {
        1
    } else {
        vibra_nexus::UNBOUNDED
    };
    let mut entry = Peaked {
        run: code.entry(&params, checkpoints, MemoryBudget::DEFAULT.bytes),
        peak: None,
    };
    let outcome = target.run_with(&mut WorldDriver::new(world), &mut entry, streams);
    let run = decode_target_run(None, outcome.document().as_bytes()).unwrap();
    assert_eq!(run.application_code, Some(0));
    entry.peak.expect("the entry ran")
}

/// The same of a process of `executable`, from the line of its counters.
fn linked(executable: &Path, world: &[u8], quota: Quota) -> (usize, u64) {
    let seen = run_native(executable, world, quota, DEFAULT_DEADLINE).unwrap();
    let run = decode_target_run(None, seen.document.unwrap().as_bytes()).unwrap();
    assert_eq!(run.application_code, Some(0));
    let stderr = seen.process.unwrap().stderr;
    let counter = |name: &str| -> u64 {
        let (_, rest) = stderr.split_once(name).expect("a counter");
        let digits = rest.trim_start().split(',').next().unwrap();
        digits.parse().expect("a number")
    };
    let peak = usize::try_from(counter("peak frames")).unwrap();
    (peak, counter("tail transfers"))
}

/// The committed demo is its template at 1,000 rounds, and the peak of its
/// activations is the one of a tenth and of ten times as many: each round is
/// one indirect tail call into `main` and one tail call back.
#[test]
fn the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames() {
    let cases = corpus_of("demo-rounds", GRANTED, "matched");
    let path = cases.join("RUNTIME").join(GRANTED).join("tree").join(MAIN);
    let committed = std::fs::read_to_string(&path).expect("the module reads");
    assert_eq!(with_rounds(&committed, 1_000), committed);
    let toolchain = match native_target() {
        Ok(target) => Some((
            target.triple().to_owned(),
            LinkTools::from_machine().expect("the tools"),
        )),
        Err(reason) => {
            not_run(
                "the_demo_is_its_template_at_a_thousand_rounds_of_flat_frames",
                reason,
            );
            None
        }
    };
    let native = Native::new("demo-rounds-native");
    let mut peaks: BTreeMap<&str, Vec<(usize, u64)>> = BTreeMap::new();
    for rounds in [100, 1_000, 10_000] {
        std::fs::write(&path, with_rounds(&committed, rounds)).expect("it writes");
        let corpus = Corpus::discover(&cases).expect("the copy loads");
        let case = corpus_case(&corpus, GRANTED);
        let target = prepared(case);
        let executable = toolchain.as_ref().map(|(triple, toolchain)| {
            let directory = native.directory.join(rounds.to_string());
            let options = vibra_build::BuildOptions {
                triple: triple.clone(),
                toolchain: toolchain.clone(),
                archive: archive(ArchiveProfile::Harness).expect("the archive"),
                profile: ArchiveProfile::Harness,
                work_dir: directory.join("work"),
                output: directory.join("program.exe"),
            };
            vibra_build::build_target(&target, &options)
                .expect("the demo links")
                .executable
        });
        let world_bytes = case.read_bytes("world.vibon").expect("the world reads");
        for &quota in Quota::ALL {
            let run = stepped(&target, &world(case), quota);
            peaks.entry("stepper").or_default().push(run);
            if let Some(executable) = &executable {
                let run = linked(executable, &world_bytes, quota);
                peaks.entry("native").or_default().push(run);
            }
        }
    }
    for (executor, runs) in &peaks {
        uncaptured(&format!("demo rounds: {executor}: {runs:?}"));
        let [few, few_one, demo, demo_one, many, many_one] = runs.as_slice() else {
            panic!("three counts at two quotas")
        };
        assert_eq!(
            [few, demo, many],
            [few_one, demo_one, many_one],
            "{executor}"
        );
        assert_eq!([few.0, many.0], [demo.0; 2], "{executor}: the peak");
        let per_round = (demo.1 - few.1) / 900;
        assert!(per_round >= 2, "{executor}: {runs:?}");
        assert_eq!(many.1 - demo.1, per_round * 9_000, "{executor}");
    }
}
