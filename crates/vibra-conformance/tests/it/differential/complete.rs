//! The complete run of the corpus for one target (`--target`), and what fails
//! it: a host that is not the target's, a missing runner, a cell, a document of
//! one executor, and two quotas that disagree.

use super::*;

const ID: &str = "V2-RUNTIME-slice-reads-twice";

/// The supported targets, each with the column of its cells.
const TARGETS: [(&str, Column); 3] = [
    ("x86_64-pc-windows-msvc", Column::Windows),
    ("x86_64-unknown-linux-gnu", Column::Linux),
    ("aarch64-apple-darwin", Column::Macos),
];

/// Runs the runner on `cases` for the target `triple`: its status, standard
/// output and standard error.
fn qualify(cases: &Path, triple: &str) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), cases.as_os_str()])
        .args(["--target", triple])
        .output()
        .expect("runner executes");
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    (
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    )
}

/// The reports of a run in which every executor matched all of `rows` rows and
/// yielded.
fn agreeing(rows: usize) -> Vec<ExecutorReport> {
    let counts = ExecutorCounts {
        matched: rows,
        ..ExecutorCounts::default()
    };
    Executor::ALL
        .iter()
        .map(|&executor| ExecutorReport {
            executor,
            status: ExecutorStatus::Available(counts),
            failures: Vec::new(),
            yielded: (executor != Executor::Interpreter).then_some(1),
        })
        .collect()
}

/// The run of this host qualifies its own target. The same run for each other
/// target fails by the name of that target, as a job on the wrong runner does.
/// With the cell of this host pending it fails by target and case, although the
/// case matched, and an altered expectation fails by them too.
#[test]
fn a_run_qualifies_the_target_of_this_host_alone() {
    let host = match native_target() {
        Ok(target) => target.triple(),
        Err(reason) => {
            return not_run("a_run_qualifies_the_target_of_this_host_alone", reason);
        }
    };
    let cases = corpus_with_cells("qualified", ID, "matched", "matched");
    let (status, stdout, stderr) = qualify(&cases, host);
    assert_eq!(status, Some(0), "{stdout}{stderr}");
    for line in [
        "native: 1 matched, 0 pending, 0 unavailable, 0 failed",
        "quotas of native: agree in every match, 1 yielded at one",
        "quotas of stepper: agree in every match, 1 yielded at one",
    ] {
        assert!(stdout.lines().any(|found| found == line), "{stdout}");
    }
    let tools = format!("target {host}: ");
    assert!(stdout.lines().any(|line| line.starts_with(&tools)));

    for (triple, _) in TARGETS.into_iter().filter(|(triple, _)| *triple != host) {
        let (status, _, stderr) = qualify(&cases, triple);
        assert_eq!(status, Some(1), "{stderr}");
        let named = format!("target `{triple}`: this host links for `{host}`");
        assert!(stderr.contains(&named), "{stderr}");
    }

    let pending = corpus_with_cells("unqualified", ID, "matched", "pending v0.0.3-m2");
    let (status, stdout, _) = qualify(&pending, host);
    assert_eq!(status, Some(1), "{stdout}");
    let named = format!("TARGET FAIL target `{host}`: {ID}: the cell ");
    assert!(stdout.contains(&named), "{stdout}");
    assert_eq!(runner(&pending).0, Some(0), "no target is asked for");

    let path = cases.join("RUNTIME").join(ID).join("target-run.vibon");
    let text = std::fs::read_to_string(&path).expect("the expectation reads");
    let altered = text.replacen("value: \"hello\"", "value: \"goodbye\"", 1);
    assert_ne!(altered, text);
    std::fs::write(&path, altered).expect("the copy is written");
    let (status, stdout, _) = qualify(&cases, host);
    assert_eq!(status, Some(1), "{stdout}");
    let named = format!("TARGET FAIL target `{host}`: {ID}: executor `native`");
    assert!(stdout.contains(&named), "{stdout}");
    std::fs::write(&path, text).expect("the copy is restored");
    let (status, stdout, stderr) = qualify(&cases, host);
    assert_eq!(status, Some(0), "restored: {stdout}{stderr}");
}

/// A host of a supported platform must have its target, whatever the build
/// says: without one the run fails and names it. Another host may have none.
#[test]
fn a_supported_host_without_its_target_is_named() {
    let hosts = [
        ("windows", "x86_64"),
        ("linux", "x86_64"),
        ("macos", "aarch64"),
    ];
    let reason = "no native target on this platform";
    for ((system, architecture), (triple, column)) in hosts.into_iter().zip(TARGETS) {
        let required = required_target(system, architecture);
        assert_eq!(required, Some(triple));
        assert_eq!(Column::of_target(triple), Some(column));
        let failure = missing_target(required, reason).expect("a failure");
        assert!(failure.contains(triple) && failure.contains(reason));
        assert_eq!(hosted_target(triple, Ok(triple)), Ok(column));
        let failure = hosted_target(triple, Err(reason)).expect_err("no target");
        assert_eq!(failure, format!("target `{triple}`: {reason}"));
    }
    for (system, architecture) in [("macos", "x86_64"), ("linux", "aarch64")] {
        let required = required_target(system, architecture);
        assert_eq!(required, None);
        assert_eq!(missing_target(required, reason), None);
    }
    let failure = hosted_target("riscv64gc-unknown-linux-gnu", Ok(TARGETS[1].0));
    assert!(failure.expect_err("no such target").contains("riscv64gc"));

    let mut reports = agreeing(1);
    reports[2].status = ExecutorStatus::Missing {
        reason: reason.to_owned(),
    };
    let row = inventory_of(ID, "matched", Some((Column::Linux, "matched")));
    let inventory = Inventory::parse(&row).expect("the row parses");
    assert_eq!(
        unqualified(TARGETS[1].0, Column::Linux, &inventory, &reports),
        [format!(
            "target `{}`: executor `native` is missing: {reason}",
            TARGETS[1].0
        )]
    );
}

/// The committed inventory has no cell pending for any target. With one cell of
/// one target made pending, that target alone is unqualified, by the case, and
/// the restored inventory has no fault. A row that no executor matched, and a
/// run in which nothing yielded, are faults too.
#[test]
fn a_pending_cell_of_any_target_is_named_by_target_and_case() {
    let text = std::fs::read_to_string(parity_path()).expect("the inventory reads");
    let committed = Inventory::parse(&text).expect("the inventory parses");
    let reports = agreeing(committed.len());
    let faults = |inventory: &Inventory, reports: &[ExecutorReport]| {
        TARGETS.map(|(triple, column)| unqualified(triple, column, inventory, reports))
    };
    let none = [const { Vec::<String>::new() }; 3];
    assert_eq!(faults(&committed, &reports), none);

    for (index, (triple, column)) in TARGETS.into_iter().enumerate() {
        let cell = format!("pending {}", pending_owner(ID, column));
        let copy = with_cell(&text, ID, column, &cell);
        let copy = Inventory::parse(&copy).expect("the copy parses");
        let mut expected = none.clone();
        expected[index] = vec![format!(
            "target `{triple}`: {ID}: the cell `{column}` is `{cell}`"
        )];
        assert_eq!(faults(&copy, &reports), expected);
    }

    let triple = TARGETS[0].0;
    let rows = committed.len();
    let mut short = agreeing(rows);
    short[2] = agreeing(rows - 1).remove(2);
    assert_eq!(
        unqualified(triple, Column::Windows, &committed, &short),
        [format!(
            "target `{triple}`: executor `native` matched {} of {rows} rows",
            rows - 1
        )]
    );
    for yielded in [None, Some(0)] {
        let mut still = agreeing(rows);
        still[1].yielded = yielded;
        assert_eq!(
            unqualified(triple, Column::Windows, &committed, &still),
            [format!(
                "target `{triple}`: executor `stepper` yielded in no case"
            )]
        );
    }
}

/// The document of native code alone is corrupted, at a quota of one. The run
/// names the target, the case, the executor, the quota and the event, and
/// blames no other executor. What the stepper wrote, given for both, is the
/// control.
#[test]
fn a_corrupt_document_of_one_target_is_named_by_target_and_case() {
    let cases = corpus_in(
        "corrupt-document",
        ID,
        &inventory_of(ID, "matched", on_host("matched")),
    );
    let corpus = Corpus::discover(&cases).expect("the copy loads");
    let inventory = parity::read(cases.parent().unwrap().join("native-parity.tsv"))
        .expect("the inventory reads");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let (Some(column), Some(triple)) = (
        Column::host(),
        required_target(std::env::consts::OS, std::env::consts::ARCH),
    ) else {
        return;
    };
    let faults = |corrupt: bool| {
        let mut reports = executor_reports_with(
            &corpus,
            &report,
            &inventory,
            |_| None,
            |case, executor, quota| {
                let answer = observe(case, Executor::Stepper, quota)?;
                let Observed::Observation(mut run) = answer else {
                    panic!("{ID}: {answer:?}");
                };
                if corrupt && executor == Executor::Native && quota == Quota::One {
                    let document = run.document.as_deref().expect("a document");
                    run.document = Some(without_last_event(document));
                }
                Ok(Observed::Observation(run))
            },
        );
        for report in &mut reports {
            report.yielded = Some(1);
        }
        unqualified(triple, column, &inventory, &reports)
    };
    assert_eq!(faults(false), [""; 0]);
    let named = faults(true);
    let start = format!("target `{triple}`: {ID}: executor `native` (quota `one`): ");
    assert!(named[0].starts_with(&start), "{named:?}");
    assert!(named[0].contains("auditTrace.events["), "{named:?}");
    assert!(named.iter().all(|fault| !fault.contains("stepper")));
}

/// A run at a quota of one that submitted an operation twice has the document
/// the case expects, so [`judge`] matches it. The complete run compares the two
/// quotas as well, and fails it by case, executor and quota.
#[test]
fn two_quotas_that_disagree_fail_a_matched_case() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, ID);
    let twice = |case: &Case, executor: Executor, quota: Quota| {
        let answer = observe(case, executor, quota)?;
        let Observed::Observation(mut run) = answer else {
            panic!("{ID}: {answer:?}");
        };
        if quota == Quota::One {
            let dispatches = run.dispatches.as_mut().expect("the dispatches");
            dispatches.push(*dispatches.last().expect("a dispatch"));
        }
        Ok(Observed::Observation(run))
    };
    let stepper = Executor::Stepper;
    assert_eq!(judge(case, stepper, twice), Judged::Matched);
    let (Judged::Failed(failure), false) = judge_quotas(case, stepper, twice) else {
        panic!("a disagreement passed");
    };
    assert_eq!((failure.case_id.as_str(), failure.quota), (ID, Quota::One));
    assert_eq!(failure.difference.expect("a path").path, "dispatches[2]");
    assert_eq!(
        judge_quotas(case, stepper, observe),
        (Judged::Matched, true)
    );
}

/// What is wrong with the runners of the workflow `text`: a target that no job,
/// or more than one, runs the corpus for, and an image without a version. A
/// comment and the name of a cache are not read.
fn runner_faults(text: &str) -> Vec<String> {
    let words: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter(|line| !line.contains("shared-key:"))
        .flat_map(|line| {
            line.split(|found: char| {
                !found.is_ascii_alphanumeric() && !"-_.".contains(found)
            })
        })
        .collect();
    let mut faults = Vec::new();
    for (triple, _) in TARGETS {
        let jobs = words.iter().filter(|word| **word == triple).count();
        if jobs != 1 {
            faults.push(format!("target `{triple}`: {jobs} jobs run the corpus"));
        }
    }
    for word in words {
        if ["ubuntu-", "windows-", "macos-"]
            .iter()
            .any(|system| word.starts_with(system))
            && !word.contains(|found: char| found.is_ascii_digit())
        {
            faults.push(format!("image `{word}`: no version"));
        }
    }
    faults
}

/// The workflow runs the corpus once for each target, on images named by
/// version. Without the line of a target the check names it.
#[test]
fn each_target_has_one_runner_of_a_stated_version() {
    let path = workspace_root().join(".github/workflows/ci.yml");
    let text = std::fs::read_to_string(path).expect("the workflow reads");
    assert_eq!(runner_faults(&text), [""; 0]);
    for (triple, _) in TARGETS {
        let dropped: Vec<&str> =
            text.lines().filter(|line| !line.contains(triple)).collect();
        assert_eq!(
            runner_faults(&dropped.join("\n")),
            [format!("target `{triple}`: 0 jobs run the corpus")]
        );
    }
    let moving = format!("{text}\n    runs-on: macos-latest\n");
    assert_eq!(runner_faults(&moving), ["image `macos-latest`: no version"]);
}
