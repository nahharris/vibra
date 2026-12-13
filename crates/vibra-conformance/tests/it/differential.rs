//! Differential execution harness, parity inventory, and runner executor
//! reporting tests.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use vibra_conformance::differential::{
    Executor, ExecutorStatus, Observed, Quota, compare, compare_for, executor_reports,
    observe,
};
use vibra_conformance::parity::{
    self, Cell, CompletenessGap, Inventory, PARITY_HEADER, is_executable_case,
    parity_path,
};
use vibra_conformance::runner::same_observation;
use vibra_conformance::{
    Case, CaseObservation, CaseStatus, ConformanceOperation, ConformanceProfile,
    ConformanceRunner, Corpus, HandlerError, ProfileDispatcher, ProfileHandler,
    Verdict, corpus_root, standard_dispatcher,
};

use crate::support::{rules, scratch_directory, workspace_root, write};

/// `ATK-parity-inventory-complete`: `conformance/native-parity.tsv` lists
/// every executable case of the corpus once, with its owner, and rejects
/// missing rows, extra rows for gone cases, non-executable cases whose check
/// does not accept, duplicates, unknown cells, and `pending` without an owner.
#[test]
fn atk_parity_inventory_complete() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let path = parity_path();
    let inventory = parity::read(&path).expect("parity inventory reads");
    let gaps = inventory.completeness_gaps(&corpus);
    assert!(
        gaps.is_empty(),
        "checked-in parity inventory has {} gaps:\n{}",
        gaps.len(),
        gaps.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );

    let raw = std::fs::read_to_string(&path).expect("parity inventory text");
    let lines: Vec<&str> = raw.lines().collect();
    assert_eq!(lines[0], PARITY_HEADER);
    assert!(lines.len() > 1, "inventory is non-empty");

    // Positive: a run case with verdict `unknown` whose check accepts is
    // executable and required in the inventory.
    let nonzero_id = "V2-RUNTIME-run-nonzero";
    let nonzero_case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == nonzero_id)
        .expect("corpus has V2-RUNTIME-run-nonzero");
    assert_eq!(
        nonzero_case.manifest().operation,
        ConformanceOperation::WorkspaceRun
    );
    assert_eq!(
        nonzero_case.manifest().expectations.verdict,
        Verdict::Unknown
    );
    assert!(
        is_executable_case(nonzero_case),
        "{nonzero_id} is executable because its check accepts"
    );
    assert!(
        inventory.get(nonzero_id).is_some(),
        "{nonzero_id} is listed in native-parity.tsv"
    );
    let without_nonzero: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|line| line.split('\t').next() != Some(nonzero_id))
        .collect();
    let parsed = Inventory::parse(&without_nonzero.join("\n"))
        .expect("inventory without nonzero parses");
    let gaps = parsed.completeness_gaps(&corpus);
    assert_eq!(
        gaps,
        vec![CompletenessGap::MissingExecutable {
            case_id: nonzero_id.to_owned(),
        }]
    );

    // Negative: one row removed -> reported by its case.
    let removed_case = lines[1].split('\t').next().expect("case id");
    let mut without_one = Vec::with_capacity(lines.len() - 1);
    without_one.push(lines[0]);
    without_one.extend_from_slice(&lines[2..]);
    let parsed = Inventory::parse(&without_one.join("\n"))
        .expect("inventory without one parses");
    let gaps = parsed.completeness_gaps(&corpus);
    assert_eq!(
        gaps,
        vec![CompletenessGap::MissingExecutable {
            case_id: removed_case.to_owned(),
        }]
    );

    // Negative: one row added for a case that is gone -> reported by its case.
    let gone_case = "V2-RUNTIME-gone-case-not-in-corpus";
    let with_gone = format!(
        "{raw}{gone_case}\tpending v0.0.3-m1\tpending v0.0.3-m1\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
    );
    let parsed = Inventory::parse(&with_gone).expect("inventory with gone parses");
    let gaps = parsed.completeness_gaps(&corpus);
    assert_eq!(
        gaps,
        vec![CompletenessGap::UnknownCase {
            case_id: gone_case.to_owned(),
        }]
    );

    // Negative: a case whose check does not accept listed -> reported by its
    // case (both static error and unselected target).
    for (non_exec_id, expected_verdict) in [
        ("V2-RUNTIME-run-static-error", Verdict::Refuted),
        ("V2-RUNTIME-run-target-selection", Verdict::Unknown),
    ] {
        let non_exec_case = corpus
            .cases()
            .iter()
            .find(|case| case.manifest().id == non_exec_id)
            .expect("corpus has non-executable workspaceRun case");
        assert_eq!(
            non_exec_case.manifest().expectations.verdict,
            expected_verdict
        );
        assert!(
            !is_executable_case(non_exec_case),
            "{non_exec_id} is not executable"
        );
        let with_non_exec = format!(
            "{raw}{non_exec_id}\tpending v0.0.3-m1\tpending v0.0.3-m1\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
        );
        let parsed = Inventory::parse(&with_non_exec)
            .expect("inventory with non-executable case parses");
        let gaps = parsed.completeness_gaps(&corpus);
        assert_eq!(
            gaps,
            vec![CompletenessGap::NonExecutableCase {
                case_id: non_exec_id.to_owned(),
                operation: ConformanceOperation::WorkspaceRun,
                verdict: expected_verdict,
            }]
        );
    }

    // Reader rejections: duplicate case, unknown cell, pending without owner.
    let duplicate = format!("{PARITY_HEADER}\n{}\n{}\n", lines[1], lines[1]);
    let err = Inventory::parse(&duplicate).expect_err("duplicate case rejected");
    assert!(
        err.to_string().contains("duplicate case"),
        "unexpected error: {err}"
    );

    let unknown_cell = format!(
        "{PARITY_HEADER}\n{removed_case}\tskipped\tpending v0.0.3-m1\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
    );
    let err = Inventory::parse(&unknown_cell).expect_err("unknown cell rejected");
    assert!(
        err.to_string().contains("unknown cell"),
        "unexpected error: {err}"
    );

    for bad_pending in ["pending", "pending ", "pending a b"] {
        let missing_owner = format!(
            "{PARITY_HEADER}\n{removed_case}\t{bad_pending}\tpending v0.0.3-m1\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
        );
        let err = Inventory::parse(&missing_owner)
            .expect_err("pending without single owner rejected");
        assert!(
            err.to_string().contains("pending"),
            "unexpected error for `{bad_pending}`: {err}"
        );
    }

    let valid_matched = format!(
        "{PARITY_HEADER}\n{removed_case}\tmatched\tmatched\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
    );
    let parsed = Inventory::parse(&valid_matched).expect("matched cells parse");
    let row = parsed.get(removed_case).expect("row present");
    assert_eq!(row.stepper, Cell::Matched);
    assert_eq!(row.windows, Cell::Matched);
    assert_eq!(
        row.linux,
        Cell::Pending {
            owner: "v0.0.3-m2".to_owned()
        }
    );
}

/// Sample `@targetRun.v2`-shaped document with two host events and a failure
/// record, used by the comparison and first-difference tests.
const SAMPLE_TARGET_RUN: &str = "\
{
  format: @targetRun.v2
  result: @command.ok
  applicationCode: 0u8
  stdout: {kind: @bytes values: []}
  stderr: {kind: @bytes values: []}
  startup: [{binding: @args status: @released} {binding: @notes status: @released}]
  auditTrace: {
    format: @auditTrace.v2
    revision: \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"
    target: @app
    drivers: [{provider: @hostWorld.v2 version: \"0.0.2\"}]
    policies: [\"a\": {kind: @fs} \"b\": {kind: @env}]
    redaction: @none
    events: [
      {kind: @host invocation: 1u64 op: \"env.readArgs\"}
      {kind: @host invocation: 2u64 op: \"fs.readText\"}
      {kind: @startup binding: @notes status: @refused failure: {code: @grant.requiredUnavailable message: \"expected text\"}}
    ]
  }
}
";

/// `ATK-differential-first-difference`: changing an event's `op`, removing a
/// field, swapping two events, adding an extra event, changing a scalar, or
/// changing a failure's `code` each reports the executor, the quota, and the
/// exact path of the first difference.
#[test]
fn atk_differential_first_difference() {
    // 1. One event's `op` changed.
    let op_changed =
        SAMPLE_TARGET_RUN.replacen("op: \"fs.readText\"", "op: \"fs.writeText\"", 1);
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &op_changed,
    )
    .expect("valid VIBON")
    .expect("op change differs");
    assert_eq!(mismatch.executor, Executor::Stepper);
    assert_eq!(mismatch.quota, Quota::One);
    assert_eq!(mismatch.difference.path, "auditTrace.events[1].op");
    assert_eq!(
        mismatch.difference.expected.as_deref(),
        Some("\"fs.readText\"")
    );
    assert_eq!(
        mismatch.difference.observed.as_deref(),
        Some("\"fs.writeText\"")
    );
    let rendered = mismatch.to_string();
    assert!(
        rendered.contains("stepper")
            && rendered.contains("one")
            && rendered.contains("auditTrace.events[1].op"),
        "{rendered}"
    );

    // 2. One field removed.
    let field_removed = SAMPLE_TARGET_RUN.replacen("  applicationCode: 0u8\n", "", 1);
    let mismatch = compare_for(
        Executor::Native,
        Quota::Unbounded,
        SAMPLE_TARGET_RUN,
        &field_removed,
    )
    .expect("valid VIBON")
    .expect("missing field differs");
    assert_eq!(mismatch.executor, Executor::Native);
    assert_eq!(mismatch.quota, Quota::Unbounded);
    assert_eq!(mismatch.difference.path, "applicationCode");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("0u8"));
    assert_eq!(mismatch.difference.observed, None);
    let rendered = mismatch.to_string();
    assert!(
        rendered.contains("native")
            && rendered.contains("unbounded")
            && rendered.contains("applicationCode"),
        "{rendered}"
    );

    // 3. Two events swapped.
    let events_swapped = SAMPLE_TARGET_RUN.replacen(
        "      {kind: @host invocation: 1u64 op: \"env.readArgs\"}\n      {kind: @host invocation: 2u64 op: \"fs.readText\"}",
        "      {kind: @host invocation: 2u64 op: \"fs.readText\"}\n      {kind: @host invocation: 1u64 op: \"env.readArgs\"}",
        1,
    );
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::Unbounded,
        SAMPLE_TARGET_RUN,
        &events_swapped,
    )
    .expect("valid VIBON")
    .expect("swapped events differ");
    assert_eq!(mismatch.executor, Executor::Stepper);
    assert_eq!(mismatch.quota, Quota::Unbounded);
    assert_eq!(mismatch.difference.path, "auditTrace.events[0].invocation");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("1u64"));
    assert_eq!(mismatch.difference.observed.as_deref(), Some("2u64"));

    // 4. An extra event.
    let extra_event = SAMPLE_TARGET_RUN.replacen(
        "    ]\n  }\n}",
        "      {kind: @host invocation: 3u64 op: \"fs.readText\"}\n    ]\n  }\n}",
        1,
    );
    let mismatch = compare_for(
        Executor::Native,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &extra_event,
    )
    .expect("valid VIBON")
    .expect("extra event differs");
    assert_eq!(mismatch.difference.path, "auditTrace.events[3]");
    assert_eq!(mismatch.difference.expected, None);
    assert!(
        mismatch
            .difference
            .observed
            .as_deref()
            .is_some_and(|text| text.contains("invocation: 3u64")),
        "{:?}",
        mismatch.difference
    );

    // 5. A differing scalar.
    let scalar_changed = SAMPLE_TARGET_RUN.replacen(
        "result: @command.ok",
        "result: @command.programFailed",
        1,
    );
    let mismatch = compare_for(
        Executor::Interpreter,
        Quota::Unbounded,
        SAMPLE_TARGET_RUN,
        &scalar_changed,
    )
    .expect("valid VIBON")
    .expect("scalar differs");
    assert_eq!(mismatch.difference.path, "result");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("@command.ok"));
    assert_eq!(
        mismatch.difference.observed.as_deref(),
        Some("@command.programFailed")
    );

    // 6. A failure with another `code`.
    let code_changed = SAMPLE_TARGET_RUN.replacen(
        "code: @grant.requiredUnavailable",
        "code: @grant.acquisitionFailed",
        1,
    );
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &code_changed,
    )
    .expect("valid VIBON")
    .expect("failure code differs");
    assert_eq!(
        mismatch.difference.path,
        "auditTrace.events[2].failure.code"
    );
    assert_eq!(
        mismatch.difference.expected.as_deref(),
        Some("@grant.requiredUnavailable")
    );
    assert_eq!(
        mismatch.difference.observed.as_deref(),
        Some("@grant.acquisitionFailed")
    );
}

/// Restores write permissions on a scratch tree before removing it on drop.
struct ReadOnlyGuard(PathBuf);

impl Drop for ReadOnlyGuard {
    fn drop(&mut self) {
        set_readonly_recursive(&self.0, false);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("create dir");
    for entry in std::fs::read_dir(from).expect("read dir") {
        let entry = entry.expect("entry");
        let dst = to.join(entry.file_name());
        if entry.file_type().expect("type").is_dir() {
            copy_dir(&entry.path(), &dst);
        } else {
            std::fs::copy(entry.path(), dst).expect("copy file");
        }
    }
}

fn set_readonly_recursive(root: &Path, readonly: bool) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            set_readonly_recursive(&path, readonly);
        } else if let Ok(metadata) = std::fs::metadata(&path) {
            let mut perms = metadata.permissions();
            perms.set_readonly(readonly);
            let _ = std::fs::set_permissions(&path, perms);
        }
    }
}

fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("read dir") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let rel = path
                    .strip_prefix(root)
                    .expect("under root")
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(rel, std::fs::read(&path).expect("read bytes"));
            }
        }
    }
    files
}

/// `ATK-differential-no-regeneration`: running the differential driver over a
/// read-only copy of corpus cases succeeds without modifying any byte, and a
/// scan of `differential.rs` and `parity.rs` finds no file-writing operation.
#[test]
fn atk_differential_no_regeneration() {
    let base = scratch_directory("ro-corpus");
    let _guard = ReadOnlyGuard(base.clone());

    let selected = [
        ("RUNTIME", "V2-RUNTIME-run-reads-note"),
        ("RUNTIME", "V2-RUNTIME-run-required-refused"),
        ("RUNTIME", "V2-RUNTIME-run-hello"),
    ];
    let rule_rows: Vec<(&str, &str)> =
        selected.iter().map(|(_, id)| (*id, "active")).collect();
    write(&base, "rules.tsv", &rules(&rule_rows));
    for (prefix, id) in selected {
        let src = corpus_root().join(prefix).join(id);
        let dst = base.join("cases").join(prefix).join(id);
        copy_dir(&src, &dst);
    }

    let before = snapshot_tree(&base);
    set_readonly_recursive(&base, true);

    let corpus = Corpus::discover(base.join("cases")).expect("read-only corpus loads");
    assert_eq!(corpus.len(), selected.len());
    for case in corpus.cases() {
        let expected_path = case
            .manifest()
            .expectations
            .target_run
            .as_deref()
            .expect("targetRun expectation");
        let expected = case.read_file(expected_path).expect("read expectation");
        for &executor in Executor::ALL {
            for &quota in executor.quotas() {
                let observed = observe(case, executor, quota).expect("observe runs");
                match executor {
                    Executor::Interpreter => {
                        let Observed::Document(document) = observed else {
                            panic!("expected document, got {observed:?}");
                        };
                        assert_eq!(
                            compare(&expected, &document).expect("compare succeeds"),
                            None,
                            "case `{}` disagreed on read-only corpus",
                            case.manifest().id
                        );
                    }
                    Executor::Stepper | Executor::Native => {
                        assert!(
                            matches!(observed, Observed::Missing(ref reason) if !reason.is_empty()),
                            "expected Missing, got {observed:?}"
                        );
                    }
                }
            }
        }
    }

    let after = snapshot_tree(&base);
    assert_eq!(before, after, "read-only corpus was modified");

    // Static scan of `differential.rs` and `parity.rs` for any file write.
    let forbidden = [
        "fs::write",
        "File::create",
        "OpenOptions",
        "create_dir",
        "remove_file",
        "remove_dir",
        "fs::rename",
        "fs::copy",
        "hard_link",
        "set_permissions",
        "write_all",
        "write_fmt",
        ".write(",
    ];
    for relative in [
        "crates/vibra-conformance/src/differential.rs",
        "crates/vibra-conformance/src/parity.rs",
    ] {
        let source = std::fs::read_to_string(workspace_root().join(relative))
            .expect("source reads");
        for (index, line) in source.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for needle in forbidden {
                assert!(
                    !code.contains(needle),
                    "{relative} line {} contains file-write token `{needle}`: {line}",
                    index + 1
                );
            }
        }
    }
}

/// The interpreter column: every `workspaceRun` case of the corpus runs
/// through `observe` and `compare` and agrees with its expectation,
/// `V2-RUNTIME-run-required-refused` among them (whose expectation holds a
/// failure `message` no executor writes).
#[test]
fn the_interpreter_column_agrees_on_every_workspace_run_case() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let run_cases: Vec<&Case> = corpus
        .cases()
        .iter()
        .filter(|case| case.manifest().operation == ConformanceOperation::WorkspaceRun)
        .collect();
    assert!(!run_cases.is_empty(), "corpus has workspaceRun cases");
    assert!(
        run_cases
            .iter()
            .any(|case| case.manifest().id == "V2-RUNTIME-run-required-refused"),
        "V2-RUNTIME-run-required-refused is in the corpus"
    );

    for case in run_cases {
        let expected_path = case
            .manifest()
            .expectations
            .target_run
            .as_deref()
            .expect("workspaceRun declares targetRun expectation");
        let expected = case.read_file(expected_path).expect("read expectation");
        let Observed::Document(observed) =
            observe(case, Executor::Interpreter, Quota::Unbounded)
                .expect("interpreter observes workspaceRun")
        else {
            panic!(
                "expected Document for workspaceRun case `{}`",
                case.manifest().id
            );
        };
        let difference =
            compare(&expected, &observed).expect("documents are valid VIBON");
        assert_eq!(
            difference,
            None,
            "workspaceRun case `{}` disagreed on interpreter: {difference:?}",
            case.manifest().id
        );
    }
}

/// Fixed handler that returns a chosen `targetRun` document for testing the
/// runner's `targetRun` arm beside `differential::compare`.
struct FixedTargetRun(String);

impl ProfileHandler for FixedTargetRun {
    fn can_run(&self, _case: &Case) -> bool {
        true
    }

    fn run(&self, _case: &Case) -> Result<CaseObservation, HandlerError> {
        let mut observation = CaseObservation::new(Verdict::Accepted);
        observation.target_run = Some(self.0.clone());
        Ok(observation)
    }
}

/// One comparison: on equal documents, reordered layouts, failure records
/// differing only in `message`, and every negative position (differing
/// scalar, missing field, extra field, extra event, swapped events, failure
/// with another `code`, dict difference), `runner::same_observation`, the
/// runner's `targetRun` arm, and `differential::compare` answer alike.
#[test]
fn one_comparison_agrees_between_runner_and_differential_compare() {
    let reordered_layout = "\
// different layout, field order, and dict entry order
{
  auditTrace: {
    events: [
      {op: \"env.readArgs\" kind: @host invocation: 1u64}
      {op: \"fs.readText\" invocation: 2u64 kind: @host}
      {failure: {message: \"expected text\" code: @grant.requiredUnavailable} status: @refused binding: @notes kind: @startup}
    ]
    redaction: @none
    policies: [\"b\": {kind: @env} \"a\": {kind: @fs}]
    drivers: [{version: \"0.0.2\" provider: @hostWorld.v2}]
    target: @app
    revision: \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"
    format: @auditTrace.v2
  }
  startup: [{status: @released binding: @args} {status: @released binding: @notes}]
  stderr: {values: [] kind: @bytes}
  stdout: {values: [] kind: @bytes}
  applicationCode: 0u8
  result: @command.ok
  format: @targetRun.v2
}
";
    let different_failure_message = SAMPLE_TARGET_RUN.replacen(
        "message: \"expected text\"",
        "message: \"a completely different human message\"",
        1,
    );
    let differing_scalar =
        SAMPLE_TARGET_RUN.replacen("applicationCode: 0u8", "applicationCode: 7u8", 1);
    let missing_field = SAMPLE_TARGET_RUN.replacen("  applicationCode: 0u8\n", "", 1);
    let extra_field = SAMPLE_TARGET_RUN.replacen(
        "  applicationCode: 0u8\n",
        "  applicationCode: 0u8\n  extraField: true\n",
        1,
    );
    let extra_event = SAMPLE_TARGET_RUN.replacen(
        "    ]\n  }\n}",
        "      {kind: @host invocation: 3u64 op: \"fs.readText\"}\n    ]\n  }\n}",
        1,
    );
    let swapped_events = SAMPLE_TARGET_RUN.replacen(
        "      {kind: @host invocation: 1u64 op: \"env.readArgs\"}\n      {kind: @host invocation: 2u64 op: \"fs.readText\"}",
        "      {kind: @host invocation: 2u64 op: \"fs.readText\"}\n      {kind: @host invocation: 1u64 op: \"env.readArgs\"}",
        1,
    );
    let failure_other_code = SAMPLE_TARGET_RUN.replacen(
        "code: @grant.requiredUnavailable",
        "code: @grant.acquisitionFailed",
        1,
    );
    let dict_differs =
        SAMPLE_TARGET_RUN.replacen("\"b\": {kind: @env}", "\"b\": {kind: @clock}", 1);

    let pairs: &[(&str, &str, bool)] = &[
        ("equal documents", SAMPLE_TARGET_RUN, true),
        ("two layouts of one value", reordered_layout, true),
        (
            "two failures differing only in message",
            &different_failure_message,
            true,
        ),
        ("differing scalar", &differing_scalar, false),
        ("missing field", &missing_field, false),
        ("extra field", &extra_field, false),
        ("extra event", &extra_event, false),
        ("different order of events", &swapped_events, false),
        ("failure with another code", &failure_other_code, false),
        ("dict entry differs", &dict_differs, false),
    ];

    // Build a one-case synthetic corpus with SAMPLE_TARGET_RUN as its
    // `targetRun` snapshot so we exercise the runner's `targetRun` arm too.
    let base = scratch_directory("one-comparison");
    let id = "V2-RUNTIME-one-comparison";
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    write(
        &base,
        &format!("cases/RUNTIME/{id}/case.toml"),
        &format!(
            "id = \"{id}\"\n\
             rule = \"{id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"workspaceRun\"\n\
             description = \"one comparison\"\n\
             \n\
             [inputs]\n\
             tree = \"tree\"\n\
             project = \"tree/project.vibon\"\n\
             \n\
             [expect]\n\
             verdict = \"accepted\"\n\
             targetRun = \"target-run.vibon\"\n"
        ),
    );
    write(
        &base,
        &format!("cases/RUNTIME/{id}/tree/project.vibon"),
        "{}",
    );
    write(
        &base,
        &format!("cases/RUNTIME/{id}/target-run.vibon"),
        SAMPLE_TARGET_RUN,
    );
    let corpus = Corpus::discover(base.join("cases")).expect("synthetic corpus loads");

    for &(label, observed, should_match) in pairs {
        let same = same_observation(None, SAMPLE_TARGET_RUN.as_bytes(), observed)
            .expect("same_observation parses");
        let diff = compare(SAMPLE_TARGET_RUN, observed).expect("compare parses");
        let dispatcher = ProfileDispatcher::new().with_handler(
            ConformanceProfile::InterpreterV2,
            FixedTargetRun(observed.to_owned()),
        );
        let report = ConformanceRunner::new(dispatcher).run(&corpus);
        let runner_passed = report.cases()[0].status == CaseStatus::Passed;

        assert_eq!(same, should_match, "{label}: same_observation");
        assert_eq!(diff.is_none(), same, "{label}: compare vs same_observation");
        assert_eq!(
            runner_passed, same,
            "{label}: runner arm vs same_observation"
        );
    }
}

/// `Executor::quotas` over `Executor::ALL`: one entry for the interpreter,
/// two (`Quota::ALL`) for the stepper and native.
#[test]
fn the_interpreter_is_run_once() {
    assert_eq!(
        Executor::ALL,
        &[Executor::Interpreter, Executor::Stepper, Executor::Native]
    );
    assert_eq!(Quota::ALL, &[Quota::Unbounded, Quota::One]);

    for &executor in Executor::ALL {
        match executor {
            Executor::Interpreter => {
                assert_eq!(executor.quotas(), &[Quota::Unbounded]);
            }
            Executor::Stepper | Executor::Native => {
                assert_eq!(executor.quotas(), Quota::ALL);
                assert_eq!(executor.quotas().len(), 2);
            }
        }
    }
}

/// Builds a tiny synthetic corpus with one accepted `workspaceRun` case (copied
/// from `V2-RUNTIME-run-hello`) and a matching `native-parity.tsv`.
fn small_executable_corpus(label: &str) -> PathBuf {
    let base = scratch_directory(label);
    let id = "V2-RUNTIME-run-hello";
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    write(
        &base,
        "native-parity.tsv",
        &format!(
            "{PARITY_HEADER}\n{id}\tpending v0.0.3-m1\tpending v0.0.3-m1\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
        ),
    );
    copy_dir(
        &corpus_root().join("RUNTIME").join(id),
        &base.join("cases/RUNTIME").join(id),
    );
    base.join("cases")
}

/// A missing executor is reported `Missing` with a reason by `observe`, and
/// the runner prints `stepper: missing` and `native: missing` with their
/// reasons while leaving exit status 0.
#[test]
fn a_missing_executor_is_reported() {
    let cases_root = small_executable_corpus("missing-executor");
    let corpus = Corpus::discover(&cases_root).expect("corpus loads");
    let case = &corpus.cases()[0];
    assert!(is_executable_case(case));

    for executor in [Executor::Stepper, Executor::Native] {
        for &quota in executor.quotas() {
            let observed = observe(case, executor, quota).expect("observe returns");
            assert!(
                matches!(observed, Observed::Missing(ref reason) if !reason.is_empty()),
                "expected Missing with reason for {executor} at {quota}, got {observed:?}"
            );
        }
    }

    let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), cases_root.as_os_str()])
        .output()
        .expect("runner executes");
    assert_eq!(
        output.status.code(),
        Some(0),
        "missing executors leave status 0; stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("stepper: missing ("), "{stdout}");
    assert!(stdout.contains("native: missing ("), "{stdout}");
}

/// The lists are the code's own: the runner's executor lines correspond one
/// to one with `Executor::ALL`, in the exact order of `Executor::ALL`.
#[test]
fn the_runner_executor_lines_follow_executor_all() {
    let cases_root = small_executable_corpus("executor-lines");
    let corpus = Corpus::discover(&cases_root).expect("corpus loads");
    let inventory =
        parity::read(cases_root.parent().unwrap().join("native-parity.tsv"))
            .expect("inventory loads");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let summaries = executor_reports(&corpus, &report, &inventory);

    let reported_executors: Vec<Executor> =
        summaries.iter().map(|entry| entry.executor).collect();
    assert_eq!(reported_executors.as_slice(), Executor::ALL);
    assert!(matches!(
        summaries[0].status,
        ExecutorStatus::Available(counts) if counts.matched == 1 && counts.failed == 0
    ));
    assert!(matches!(
        summaries[1].status,
        ExecutorStatus::Missing { .. }
    ));
    assert!(matches!(
        summaries[2].status,
        ExecutorStatus::Missing { .. }
    ));

    // Check the binary's printed lines in order against `Executor::ALL`.
    let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), cases_root.as_os_str()])
        .output()
        .expect("runner executes");
    assert_eq!(output.status.code(), Some(0));
    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let last_profile = lines
        .iter()
        .rposition(|line| line.contains(" conformance: "))
        .expect("profile summary line");
    let total_line = lines
        .iter()
        .position(|line| line.starts_with("conformance total: "))
        .expect("total summary line");
    let executor_lines = &lines[last_profile + 1..total_line];
    assert_eq!(
        executor_lines.len(),
        Executor::ALL.len(),
        "expected one line per Executor::ALL element, got {executor_lines:?}"
    );
    for (line, &executor) in executor_lines.iter().zip(Executor::ALL) {
        let prefix = format!("{executor}: ");
        assert!(
            line.starts_with(&prefix),
            "expected line starting with `{prefix}`, got `{line}`"
        );
    }
}
