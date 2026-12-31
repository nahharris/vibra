//! The corpus runner through its binary, and its comparison through test
//! handlers.

use std::path::Path;
use std::process::{Command, Output};

use crate::support::{committed_corpus, reader_case, rules, scratch_directory, write};

use vibra_conformance::{
    Case, CaseObservation, CaseStatus, ConformanceProfile, ConformanceRunner, Corpus,
    HandlerError, ProfileDispatcher, ProfileHandler, Verdict, corpus_root,
    standard_dispatcher,
};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, DocumentRevision, Fix};

fn conformance(arguments: &[&std::ffi::OsStr]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(arguments)
        .output()
        .expect("the runner starts")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A corpus of one valid reader case, with the rule index beside it.
fn one_reader_case(manifest_extra: &str) -> std::path::PathBuf {
    let id = "V2-SRC-READER-x";
    let base = scratch_directory("runner");
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    write(
        &base,
        &format!("cases/SRC-READER/{id}/case.toml"),
        &format!("{}{manifest_extra}", reader_case(id, id)),
    );
    write(&base, &format!("cases/SRC-READER/{id}/input.vibon"), "{}");
    base.join("cases")
}

#[test]
fn the_binary_takes_only_root_and_rejects_an_unknown_option() {
    let output = conformance(&["--unknown-option".as_ref(), "value".as_ref()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("unknown option `--unknown-option`"),
        "{stderr}"
    );
    let output = conformance(&["positional".as_ref()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("--root"));
}

/// The one case of `root` made an `edit` case of `toolingV2`, the profile of
/// its operation, with a tree whose project does not decode and one `format`
/// operation. The standard `edit` handler refutes it: the workspace has no
/// snapshot.
fn as_edit_case(root: &Path) {
    let directory = root.join("SRC-READER/V2-SRC-READER-x");
    let manifest = directory.join("case.toml");
    let text = std::fs::read_to_string(&manifest).expect("the manifest");
    let text = text
        .replace("profile = \"readerV2\"", "profile = \"toolingV2\"")
        .replace("operation = \"reader\"", "operation = \"edit\"")
        .replace(
            "data = [\"input.vibon\"]",
            "tree = \"workspace\"\nproject = \"workspace/project.vibon\"\n\
             operations = \"ops.vibon\"",
        );
    std::fs::write(&manifest, text).expect("rewrite");
    write(&directory, "workspace/project.vibon", "{}");
    write(
        &directory,
        "ops.vibon",
        "[{kind = @format path = \"src/app/main.vib\"}]",
    );
}

/// 07 "Case operations and inputs": "A handler that does not exist is
/// unavailable", and an unavailable case fails the run. Every operation has
/// a standard handler and none answers unavailable, so the case is run by a
/// dispatcher with no handler.
#[test]
fn a_case_with_no_handler_is_unavailable_and_fails_the_run() {
    let root = one_reader_case("");
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let report = ConformanceRunner::new(ProfileDispatcher::new())
        .without_cache()
        .run(&corpus);
    assert!(
        matches!(&report.cases()[0].status, CaseStatus::Unavailable { reason }
            if reason.contains("no handler runs operation `reader`")),
        "{:?}",
        report.cases()[0].status
    );
    assert!(!report.is_success());
    let counts = report.profile_counts();
    assert_eq!(
        counts[0].1.to_string(),
        "0 passed, 0 failed, 0 unknown, 1 unavailable"
    );
}

/// Copies the files of the directory `from` to `to`.
fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create a directory");
    for entry in std::fs::read_dir(from).expect("a readable directory") {
        let entry = entry.expect("a readable entry");
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copy_directory(&from, &to);
        } else {
            std::fs::copy(from, to).expect("copy a file");
        }
    }
}

/// A corpus of copies of the `RUNTIME` cases `ids`, in which the world of `bad`
/// is the document `world`.
fn runtime_cases(ids: &[&str], bad: &str, world: &str) -> Corpus {
    let base = scratch_directory("worlds");
    let rows: Vec<(&str, &str)> = ids.iter().map(|id| (*id, "active")).collect();
    write(&base, "rules.tsv", &rules(&rows));
    let cases = base.join("cases/RUNTIME");
    for id in ids {
        copy_directory(&corpus_root().join("RUNTIME").join(id), &cases.join(id));
    }
    let document = cases.join(bad).join("world.vibon");
    assert!(document.is_file(), "`{bad}` names a world");
    std::fs::write(document, world).expect("replace the world");
    Corpus::discover(base.join("cases")).expect("the corpus loads")
}

/// 07 "Case operations and inputs": "A malformed world fails only its case,
/// once". The cases beside it pass: one with a world, one that has no `hostWorld`
/// and runs in the default world, and one of `workspaceTest`.
#[test]
fn a_malformed_world_fails_its_case_and_no_other() {
    let (good, bad) = (
        "V2-RUNTIME-slice-file-missing",
        "V2-RUNTIME-slice-guard-refuses",
    );
    let (default, test) = (
        "V2-RUNTIME-run-hello",
        "V2-RUNTIME-trace-test-world-no-event",
    );
    let corpus = runtime_cases(
        &[good, bad, default, test],
        bad,
        "{format = @hostWorld.v2 stdin = 7u8}\n",
    );
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    assert_eq!(report.cases().len(), 4);
    for case in report.cases() {
        assert_eq!(
            matches!(&case.status, CaseStatus::Failed { reason }
                if reason.contains("`world.vibon` is not a host world")),
            case.case_id == bad,
            "{case:?}"
        );
        assert_eq!(
            case.status == CaseStatus::Passed,
            case.case_id != bad,
            "{case:?}"
        );
    }
    assert_eq!(report.total().failed, 1);
}

/// Each fault of a world is reported once, at the world's document: three
/// faults give three diagnostics, and the failure of the case names the document
/// and holds each of the three once.
#[test]
fn each_fault_of_a_malformed_world_is_reported_once_at_its_document() {
    let world =
        "{format = @hostWorld.v2 stdin = 7u8 random = {seed = \"x\"} network = []}\n";
    let diagnostics =
        vibra_workspace::decode_world(Some("world.vibon"), world.as_bytes())
            .expect_err("no world");
    let found: Vec<(&str, usize)> = diagnostics
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic.source_id(), Some("world.vibon"));
            (
                diagnostic.code().as_atom(),
                diagnostic.primary_span().start(),
            )
        })
        .collect();
    let at = |text: &str| world.find(text).expect("the text is in the world");
    assert_eq!(
        found,
        [
            ("@data.invalidShape", at("7u8")),
            ("@data.invalidShape", at("\"x\"")),
            ("@data.invalidShape", at("network")),
        ]
    );

    let bad = "V2-RUNTIME-slice-file-missing";
    let corpus = runtime_cases(&[bad], bad, world);
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let CaseStatus::Failed { reason } = &report.cases()[0].status else {
        panic!("{:?}", report.cases()[0].status);
    };
    assert_eq!(reason.matches("`world.vibon`").count(), 1, "{reason}");
    for diagnostic in &diagnostics {
        let fault = format!("{} {}", diagnostic.code().as_atom(), diagnostic.message());
        assert_eq!(reason.matches(&fault).count(), 1, "{fault}: {reason}");
    }
}

/// What the comparison with a linked executable leaves out is said where its
/// result is read: one line, after the count lines of the run.
#[test]
fn the_runner_says_what_is_not_compared_on_native() {
    let output = conformance(&["--root".as_ref(), one_reader_case("").as_os_str()]);
    assert_eq!(output.status.code(), Some(0));
    let stdout = text(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let note = lines.last().copied().unwrap_or("");
    assert!(
        lines.iter().any(|line| line.starts_with("native: ")),
        "{stdout}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("conformance total: ")),
        "{stdout}"
    );
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("cache ") || line == &"cache: disabled"),
        "{stdout}"
    );
    assert_eq!(
        note,
        "not compared on native for a workspaceRun case: the diagnostics of a run, \
         each with its code, level, source and span"
    );
}

#[test]
fn an_empty_corpus_fails_the_run() {
    let root = scratch_directory("empty-run");
    let output = conformance(&["--root".as_ref(), root.as_os_str()]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = text(&output.stderr);
    assert!(stderr.contains("corpus is empty"), "{stderr}");
}

#[test]
fn the_standard_dispatcher_runs_each_case_by_its_operation() {
    let root =
        one_reader_case("tree = \"tree.vibon\"\nformatted = \"formatted.vibon\"\n");
    write(
        &root,
        "SRC-READER/V2-SRC-READER-x/tree.vibon",
        "{\n  root = {kind = @data children = [{kind = @tuple children = [\
         {kind = @punctuation text = \"{\"} {kind = @punctuation text = \"}\"}]}]}\n  \
         format = @tree.v2\n}\n",
    );
    write(&root, "SRC-READER/V2-SRC-READER-x/formatted.vibon", "{}\n");
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    assert_eq!(report.cases()[0].status, CaseStatus::Passed);
    assert_eq!(
        report.cases()[0].provided_profile,
        Some(ConformanceProfile::ReaderV2)
    );
    as_edit_case(&root);
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    assert!(
        matches!(report.cases()[0].status, CaseStatus::Failed { .. }),
        "{:?}",
        report.cases()[0].status
    );
    assert_eq!(
        report.cases()[0].provided_profile,
        Some(ConformanceProfile::ToolingV2)
    );
    assert!(!report.is_success());
}

#[test]
fn a_tree_snapshot_is_compared_as_a_decoded_value() {
    let root = one_reader_case("tree = \"tree.vibon\"\n");
    write(
        &root,
        "SRC-READER/V2-SRC-READER-x/tree.vibon",
        "// written by hand\n{root = [\"a\" = 1u8 \"b\" = 2u8] format = @tree.v2}\n",
    );
    let mut observation = CaseObservation::new(Verdict::Accepted);
    observation.tree =
        Some("{format = @tree.v2 root = [\"b\" = 2u8 \"a\" = 1u8]}".to_owned());
    assert_eq!(
        status_under(&root, ConformanceProfile::ReaderV2, observation.clone()),
        CaseStatus::Passed,
        "fields and entries in another order and another layout are one value"
    );
    observation.tree =
        Some("{format = @tree.v2 root = [\"b\" = 2u16 \"a\" = 1u8]}".to_owned());
    let status = status_under(&root, ConformanceProfile::ReaderV2, observation.clone());
    assert!(
        matches!(&status, CaseStatus::Failed { reason } if reason.contains("tree snapshot mismatch")),
        "{status:?}"
    );
    observation.tree = Some("{format = @tree.v2".to_owned());
    let status = status_under(&root, ConformanceProfile::ReaderV2, observation);
    assert!(
        matches!(&status, CaseStatus::Failed { reason } if reason.contains("not a valid VIBON document")),
        "{status:?}"
    );
}

/// A handler that returns a fixed observation for every case it is asked
/// about, whatever its operation.
struct Fixed(CaseObservation);

impl ProfileHandler for Fixed {
    fn can_run(&self, _case: &Case) -> bool {
        true
    }

    fn run(&self, _case: &Case) -> Result<CaseObservation, HandlerError> {
        Ok(self.0.clone())
    }
}

/// The status of the one case of `root` under a handler that observes
/// `observation`.
fn status_under(
    root: &Path,
    profile: ConformanceProfile,
    observation: CaseObservation,
) -> CaseStatus {
    let corpus = Corpus::discover(root).expect("the corpus loads");
    let dispatcher = ProfileDispatcher::new().with_handler(profile, Fixed(observation));
    let report = ConformanceRunner::new(dispatcher)
        .without_cache()
        .run(&corpus);
    report.cases()[0].status.clone()
}

#[test]
fn a_warm_reader_cache_still_observes_the_installed_build_command() {
    // Enable caching only in two child runners over this disposable corpus.
    // The CI corpus itself always runs with caches disabled.
    let root = one_reader_case("");
    let id = "V2-TOOL-build-unsupported-triple";
    write(
        root.parent().unwrap(),
        "rules.tsv",
        &rules(&[("V2-SRC-READER-x", "active"), (id, "active")]),
    );
    copy_directory(
        &corpus_root().join("TOOL").join(id),
        &root.join("TOOL").join(id),
    );
    let run = || {
        let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
            .env_remove(vibra_conformance::cache::NO_CACHE_ENV)
            .arg("--root")
            .arg(&root)
            .output()
            .expect("the runner starts");
        let stdout = text(&output.stdout);
        assert!(
            output.status.success(),
            "{stdout}\n{}",
            text(&output.stderr)
        );
        assert!(stdout.contains(&format!("PASS {id}")), "{stdout}");
        stdout
    };
    run();
    let warm = run();
    // Exactly the reader is replayed. Even a refused build bypasses lookup.
    assert!(
        warm.lines()
            .any(|line| line == "cache runner: 1 hits, 0 misses"),
        "{warm}"
    );
}

#[test]
fn public_build_cases_never_replay_or_join_the_execution_inventory() {
    use vibra_conformance::{ConformanceOperation, cache, parity};

    let corpus = committed_corpus();
    let mut results = [0; 3];
    for case in corpus.cases() {
        if case.manifest().operation != ConformanceOperation::WorkspaceBuild {
            continue;
        }
        assert!(!parity::is_executable_case(case));
        assert!(cache::lookup_runner(case).is_none());
        let expected = &case.manifest().expectations;
        match expected.verdict {
            Verdict::Accepted => results[0] += 1,
            Verdict::Refuted => results[1] += 1,
            Verdict::Unknown => results[2] += 1,
            Verdict::Unsupported => panic!("public builds must be observed"),
        }
    }
    assert_eq!(results, [3, 7, 1]);
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-TOOL-build-unsupported-triple")
        .unwrap();
    let mut observed = CaseObservation::new(Verdict::Unknown);
    observed.build = Some(vibra_conformance::BuildFacts {
        command_result: "@command.operationalFailure".into(),
        target: None,
        semantic_identity: None,
    });
    let driver = Diagnostic::new(
        DiagnosticCode::ToolUnsupportedTarget,
        ByteSpan::empty_at(0),
        "unsupported platform",
    );
    observed.diagnostics.push(driver.clone());
    let run = |observation| {
        let dispatcher = ProfileDispatcher::new()
            .with_handler(ConformanceProfile::NativeV1, Fixed(observation));
        ConformanceRunner::new(dispatcher).run_case(case).status
    };
    assert_eq!(run(observed.clone()), CaseStatus::Passed);
    assert!(cache::lookup_runner(case).is_none());
    let mut wrong = observed.clone();
    wrong.build.as_mut().unwrap().command_result = "@command.diagnostics".into();
    assert!(matches!(run(wrong), CaseStatus::Failed { .. }));
    observed.diagnostics = vec![driver.with_source_id("src/app/main.vib")];
    assert!(matches!(run(observed), CaseStatus::Failed { .. }));
}

#[test]
fn a_matching_observation_passes_and_counts_as_passed() {
    let root = one_reader_case("");
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let dispatcher = ProfileDispatcher::new().with_handler(
        ConformanceProfile::StaticV2,
        Fixed(CaseObservation::new(Verdict::Accepted)),
    );
    let report = ConformanceRunner::new(dispatcher)
        .without_cache()
        .run(&corpus);
    assert_eq!(report.cases()[0].status, CaseStatus::Passed);
    assert_eq!(
        report.cases()[0].provided_profile,
        Some(ConformanceProfile::StaticV2),
        "a broader profile runs a narrower case"
    );
    assert!(report.is_success());
    let counts = report.profile_counts();
    assert_eq!(counts.len(), 1);
    assert_eq!(counts[0].0, ConformanceProfile::ReaderV2);
    assert_eq!(
        counts[0].1.to_string(),
        "1 passed, 0 failed, 0 unknown, 0 unavailable"
    );
}

#[test]
fn a_narrower_profile_does_not_run_a_broader_case() {
    // A `readerV2` handler that claims every case is not given a
    // `toolingV2` one.
    let root = one_reader_case("");
    as_edit_case(&root);
    let status = status_under(
        &root,
        ConformanceProfile::ReaderV2,
        CaseObservation::new(Verdict::Accepted),
    );
    assert!(
        matches!(status, CaseStatus::Unavailable { .. }),
        "{status:?}"
    );
}

#[test]
fn a_mismatched_verdict_fails() {
    let root = one_reader_case("");
    let status = status_under(
        &root,
        ConformanceProfile::ReaderV2,
        CaseObservation::new(Verdict::Refuted),
    );
    let CaseStatus::Failed { reason } = status else {
        panic!("{status:?}");
    };
    assert!(reason.contains("verdict mismatch"), "{reason}");
}

#[test]
fn an_unknown_observation_is_counted_unknown_not_passed() {
    let root = one_reader_case("");
    let status = status_under(
        &root,
        ConformanceProfile::ReaderV2,
        CaseObservation::new(Verdict::Unknown),
    );
    assert!(matches!(status, CaseStatus::Unknown { .. }), "{status:?}");
}

#[test]
fn a_diagnostic_span_mismatch_fails_and_reports_both_spans() {
    let root = one_reader_case(
        "\n[[expect.diagnostics]]\ncode = \"@syntax.invalidForm\"\nlevel = \"@error\"\n\
         span = { start = 3, end = 5 }\n",
    );
    let mut observation = CaseObservation::new(Verdict::Accepted);
    observation.diagnostics.push(Diagnostic::new(
        DiagnosticCode::SyntaxInvalidForm,
        ByteSpan::new(3, 4),
        "not admitted",
    ));
    let status = status_under(&root, ConformanceProfile::ReaderV2, observation);
    let CaseStatus::Failed { reason } = status else {
        panic!("{status:?}");
    };
    assert!(
        reason.contains("3..5") && reason.contains("3..4"),
        "{reason}"
    );
}

#[test]
fn a_stated_empty_fix_list_fails_when_a_fix_is_offered() {
    let root = one_reader_case(
        "\n[[expect.diagnostics]]\ncode = \"@syntax.invalidForm\"\nlevel = \"@error\"\n\
         span = { start = 3, end = 5 }\nfixes = []\n",
    );
    let diagnostic = Diagnostic::new(
        DiagnosticCode::SyntaxInvalidForm,
        ByteSpan::new(3, 5),
        "not admitted",
    );
    let mut observation = CaseObservation::new(Verdict::Accepted);
    observation.diagnostics.push(diagnostic.clone());
    assert_eq!(
        status_under(&root, ConformanceProfile::ReaderV2, observation),
        CaseStatus::Passed
    );
    let mut observation = CaseObservation::new(Verdict::Accepted);
    observation.diagnostics.push(
        diagnostic.with_fix(Fix::safe("rewrite the form", DocumentRevision::new("r1"))),
    );
    let status = status_under(&root, ConformanceProfile::ReaderV2, observation);
    let CaseStatus::Failed { reason } = status else {
        panic!("{status:?}");
    };
    assert!(reason.contains("fix count mismatch"), "{reason}");
}

#[test]
fn a_missing_or_different_snapshot_fails() {
    let root = one_reader_case("formatted = \"formatted.vibon\"\n");
    write(&root, "SRC-READER/V2-SRC-READER-x/formatted.vibon", "{}\n");
    let missing = status_under(
        &root,
        ConformanceProfile::ReaderV2,
        CaseObservation::new(Verdict::Accepted),
    );
    assert!(
        matches!(&missing, CaseStatus::Failed { reason } if reason.contains("no formatted observation")),
        "{missing:?}"
    );
    let mut observation = CaseObservation::new(Verdict::Accepted);
    observation.formatted = Some("{ }\n".to_owned());
    let different =
        status_under(&root, ConformanceProfile::ReaderV2, observation.clone());
    assert!(
        matches!(&different, CaseStatus::Failed { reason } if reason.contains("formatted snapshot mismatch")),
        "{different:?}"
    );
    observation.formatted = Some("{}\n".to_owned());
    assert_eq!(
        status_under(&root, ConformanceProfile::ReaderV2, observation),
        CaseStatus::Passed
    );
}

#[test]
fn two_closest_handlers_are_a_failure_not_a_choice() {
    let root = one_reader_case("");
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let dispatcher = ProfileDispatcher::new()
        .with_handler(
            ConformanceProfile::ReaderV2,
            Fixed(CaseObservation::new(Verdict::Accepted)),
        )
        .with_handler(
            ConformanceProfile::ReaderV2,
            Fixed(CaseObservation::new(Verdict::Accepted)),
        );
    let report = ConformanceRunner::new(dispatcher)
        .without_cache()
        .run(&corpus);
    assert!(
        matches!(&report.cases()[0].status, CaseStatus::Failed { reason } if reason.contains("several handlers")),
        "{:?}",
        report.cases()[0].status
    );
}
