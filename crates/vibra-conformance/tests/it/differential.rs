//! Differential execution harness, parity inventory, and runner executor
//! reporting tests.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use vibra_build::{ArchiveProfile, LinkTools, archive, native_target};
use vibra_conformance::differential::{
    self, Executables, Executor, ExecutorCounts, ExecutorFailure, ExecutorReport,
    ExecutorStatus, Judged, Observation, Observed, Quota, compare, compare_for,
    compare_observation, compare_quotas, ending, executor_reports_with, judge,
    run_native, run_stepper,
};
use vibra_conformance::parallel;
use vibra_conformance::parity::{
    self, Cell, Column, CompletenessGap, ExecutableIndex, Inventory, PARITY_HEADER,
    SLICE_CASE_PREFIX, is_executable_case, parity_path, pending_owner,
};
use vibra_conformance::process::DEFAULT_DEADLINE;
use vibra_conformance::runner::same_observation;
use vibra_conformance::{
    Case, CaseObservation, CaseStatus, ConformanceOperation, ConformanceProfile,
    ConformanceRunner, Corpus, HandlerError, ProfileDispatcher, ProfileHandler,
    RunReport, Verdict, corpus_root, standard_dispatcher,
};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::driver::{
    Acquire, Action, Completion, Driver, DriverIdentity, Gate, Resolved, ResourceId,
};
use vibra_host::exit::{RuntimeEnding, StatusTarget};
use vibra_host::launch::{
    CommandResult, DecodedOrigin, DecodedTrap, Dispatch, decode_target_run,
};
use vibra_host::recipe::Provider;
use vibra_host::trace::{self, Event};
use vibra_host::world::WorldDriver;
use vibra_interp::MemoryBudget;
use vibra_ir::authority::{HostOk, HostReply};
use vibra_lower::form;
use vibra_workspace::run::{PreparedTarget, RunOutcome, prepare_target};
use vibra_workspace::{
    Discovery, Expectations, HostWorld, Mode, RealTree, SourceSnapshot, decode_world,
};

use crate::support::{
    NOT_OBSERVED, UNAVAILABLE_ROOT, no_link_tools, quoted, rules, scratch_directory,
    script, shared_executables, unavailable_root, workspace_root, write,
};

mod demo;
mod submission;

/// What a test that needs an executable writes on a platform without one.
pub(crate) fn not_run(what: &str, reason: &str) {
    uncaptured(&format!("{what}: NOT RUN: {reason}"));
}

/// Writes `line` to the standard error of the process, past the capture of the
/// test harness: a captured line of a test that passes is seen by nobody.
fn uncaptured(line: &str) {
    let _ = writeln!(std::io::stderr().lock(), "{line}");
}

/// The executables of one test, in a directory of its own that is removed with
/// this value.
struct Native {
    executables: Executables,
    directory: PathBuf,
}

impl Native {
    fn new(label: &str) -> Self {
        let directory = scratch_directory(label);
        Self {
            executables: Executables::new(directory.clone()).without_cache(),
            directory,
        }
    }

    fn observe(
        &self,
        case: &Case,
        executor: Executor,
        quota: Quota,
    ) -> Result<Observed, HandlerError> {
        differential::observe(case, executor, quota, &self.executables)
    }

    /// What native code observes of a case it runs.
    fn ran(&self, case: &Case, quota: Quota) -> Observation {
        match self.observe(case, Executor::Native, quota) {
            Ok(Observed::Observation(observation)) => *observation,
            other => panic!("{} at {quota}: {other:?}", case.manifest().id),
        }
    }
}

impl Drop for Native {
    fn drop(&mut self) {
        let removed = std::fs::remove_dir_all(&self.directory);
        if !std::thread::panicking() {
            removed.expect("the executables of the test are removed");
        }
    }
}

/// The executables of the process ([`shared_executables`]), for a test that
/// only observes cases of the committed corpus.
struct Shared;

impl Shared {
    fn observe(
        &self,
        case: &Case,
        executor: Executor,
        quota: Quota,
    ) -> Result<Observed, HandlerError> {
        differential::observe(case, executor, quota, shared_executables())
    }

    /// What native code observes of a case it runs.
    fn ran(&self, case: &Case, quota: Quota) -> Observation {
        match self.observe(case, Executor::Native, quota) {
            Ok(Observed::Observation(observation)) => *observation,
            other => panic!("{} at {quota}: {other:?}", case.manifest().id),
        }
    }
}

/// [`differential::observe`] for an executor that runs in this process, which
/// builds nothing.
fn observe(
    case: &Case,
    executor: Executor,
    quota: Quota,
) -> Result<Observed, HandlerError> {
    assert_ne!(executor, Executor::Native, "native code needs a directory");
    let none = Executables::new(PathBuf::new());
    differential::observe(case, executor, quota, &none)
}

/// [`differential::executor_reports`], building in a directory of its own.
fn executor_reports(
    corpus: &Corpus,
    report: &RunReport,
    inventory: &Inventory,
) -> Vec<ExecutorReport> {
    let native = Native::new("reports");
    differential::executor_reports(corpus, report, inventory, &native.executables)
}

/// `ATK-parity-inventory-complete`: `conformance/native-parity.tsv` lists
/// every executable case of the corpus once, with its owner, and rejects
/// missing rows, extra rows for gone cases, non-executable cases whose check
/// does not accept, duplicates, unknown cells, and `pending` without an owner.
#[test]
fn atk_parity_inventory_complete() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let index = ExecutableIndex::from_corpus(&corpus);
    let path = parity_path();
    let inventory = parity::read(&path).expect("parity inventory reads");
    let gaps = inventory.completeness_gaps_with(&index);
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
    let gaps = parsed.completeness_gaps_with(&index);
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
    let gaps = parsed.completeness_gaps_with(&index);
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
    let gaps = parsed.completeness_gaps_with(&index);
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
        let gaps = parsed.completeness_gaps_with(&index);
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

    // N-04: the nine M4 slice cases match on the stepper and on Windows, and
    // are owned by `v0.0.3-m2` where Linux or macOS is pending, bound to
    // `pending_owner`.
    let slice_rows: Vec<_> = inventory
        .rows()
        .filter(|row| row.case.starts_with("V2-RUNTIME-slice-"))
        .collect();
    assert_eq!(
        slice_rows.len(),
        9,
        "nine M4 slice rows in native-parity.tsv"
    );
    for row in slice_rows {
        assert_eq!(row.stepper, Cell::Matched, "{}", row.case);
        assert_eq!(row.windows, Cell::Matched, "{}", row.case);
        for column in [Column::Linux, Column::Macos] {
            assert_eq!(pending_owner(&row.case, column), "v0.0.3-m2");
            if let Some(owner) = row.cell(column).owner() {
                assert_eq!(owner, "v0.0.3-m2", "{}: {column} owner", row.case);
            }
        }
        assert_eq!(pending_owner(&row.case, Column::Stepper), "v0.0.2-m4");
        assert_eq!(pending_owner(&row.case, Column::Windows), "v0.0.2-m4");
    }

    // Negative: a slice case left pending on the stepper under `v0.0.3-m1` is
    // reported as `CompletenessGap::WrongOwner`.
    let wrong_owner_text = raw.replacen(
        "V2-RUNTIME-slice-reads-twice\tmatched",
        "V2-RUNTIME-slice-reads-twice\tpending v0.0.3-m1",
        1,
    );
    assert_ne!(wrong_owner_text, raw);
    let parsed = Inventory::parse(&wrong_owner_text).expect("parses");
    assert_eq!(
        parsed.completeness_gaps_with(&index),
        vec![CompletenessGap::WrongOwner {
            case_id: "V2-RUNTIME-slice-reads-twice".to_owned(),
            column: Column::Stepper,
            expected: "v0.0.2-m4",
            actual: "v0.0.3-m1".to_owned(),
        }]
    );
}

/// A-19: `is_executable_case` is decided from the check, never from the
/// expected result or snapshot.
#[test]
fn executable_case_membership_is_independent_of_expected_result() {
    let base = scratch_directory("a19-check-independence");
    let run_id = "V2-RUNTIME-slice-reads-twice";
    let test_id = "V2-PROJECT-test-world-operations-charged";
    let bad_interp_id = "V2-RUNTIME-a19-bad-interpret";
    write(
        &base,
        "rules.tsv",
        &rules(&[
            (run_id, "active"),
            (test_id, "active"),
            (bad_interp_id, "active"),
        ]),
    );

    // Copy `V2-RUNTIME-slice-reads-twice` and change ONLY its expected
    // `result` from `@command.ok` to `@command.diagnostics` while keeping the
    // checked source unchanged.
    let run_dst = base.join("cases/RUNTIME").join(run_id);
    copy_dir(&corpus_root().join("RUNTIME").join(run_id), &run_dst);
    let target_run_path = run_dst.join("target-run.vibon");
    let target_run =
        std::fs::read_to_string(&target_run_path).expect("target-run reads");
    let altered =
        target_run.replacen("result: @command.ok", "result: @command.diagnostics", 1);
    assert_ne!(altered, target_run);
    std::fs::write(&target_run_path, altered).expect("write altered target-run");

    // Copy a workspaceTest case and add a stale `testRun` declaring
    // `@command.diagnostics` while keeping the checked source unchanged.
    let test_dst = base.join("cases/PROJECT").join(test_id);
    copy_dir(&corpus_root().join("PROJECT").join(test_id), &test_dst);
    let test_toml_path = test_dst.join("case.toml");
    let test_toml = std::fs::read_to_string(&test_toml_path).expect("case.toml reads");
    let altered_toml =
        test_toml.replacen("[expect]\n", "[expect]\ntestRun = \"stale.vibon\"\n", 1);
    assert_ne!(altered_toml, test_toml);
    std::fs::write(&test_toml_path, altered_toml).expect("write altered case.toml");
    std::fs::write(
        test_dst.join("stale.vibon"),
        "{format: @testRun.v2 result: @command.diagnostics tests: []}",
    )
    .expect("write stale testRun");

    // An `interpret` case whose source fails typechecking must NOT be
    // executable even if its manifest declares `expect.result`.
    write(
        &base,
        &format!("cases/RUNTIME/{bad_interp_id}/case.toml"),
        &format!(
            "id = \"{bad_interp_id}\"\n\
             rule = \"{bad_interp_id}\"\n\
             profile = \"interpreterV2\"\n\
             operation = \"interpret\"\n\
             description = \"rejected source with stale result expectation\"\n\
             \n\
             [inputs]\n\
             source = \"main.vib\"\n\
             entry = '@app.main.main'\n\
             \n\
             [expect]\n\
             verdict = \"accepted\"\n\
             result = \"result.vibon\"\n"
        ),
    );
    write(
        &base,
        &format!("cases/RUNTIME/{bad_interp_id}/main.vib"),
        "fn main returns I32 do return \"not an integer\" endfn\n",
    );
    write(
        &base,
        &format!("cases/RUNTIME/{bad_interp_id}/result.vibon"),
        "{format: @value.v2 value: 0i32}\n",
    );

    let corpus = Corpus::discover(base.join("cases")).expect("scratch corpus loads");
    for case in corpus.cases() {
        let id = case.manifest().id.as_str();
        if id == bad_interp_id {
            assert!(
                !is_executable_case(case),
                "rejected interpret case `{id}` must not be executable even with expect.result"
            );
        } else {
            assert!(
                is_executable_case(case),
                "case `{id}` has an accepted program and must remain executable \
                 regardless of its expected snapshot"
            );
        }
    }
}

/// Schema-valid `@targetRun.v2` document with two host events (`env.readArgs`
/// and `fs.readText`) and a `@startup` failure record, used by the comparison
/// and first-difference tests.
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
    revision: \"sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73\"
    target: @app
    drivers: [{provider: @hostWorld.v2 version: \"0.0.2\"}]
    policies: [
      \"sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f\": {format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: \".txt\"}}}
    ]
    redaction: @none
    events: [
      {kind: @startup binding: @args provider: @host.env.args status: @acquired grant: {issuedBy: {kind: @binding leaf: @args} policy: \"\" rights: [{path: @std.env.EnvReadArgs seed: \"sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225\"}] root: 1u64}}
      {kind: @host invocation: 1u64 phase: @startup op: \"env.readArgs\" driver: {provider: @hostWorld.v2 version: \"0.0.2\"} grant: {issuedBy: {kind: @binding leaf: @args} policy: \"\" rights: [{path: @std.env.EnvReadArgs seed: \"sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225\"}] root: 1u64} args: [] result: {kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: \"sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761\" arguments: [{kind: @list arguments: [{kind: @declared path: @std.str.Str seed: \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments: []}]} {kind: @declared path: @std.env.EnvError seed: \"sha256:084f02af7bed4bd7416097401e712b15c2a20f8b881e306a6ca34fb7ce5b233a\" arguments: []}]} variant: @ok payload: {value: {kind: @list values: [\"/notes\"]}}}}
      {kind: @host invocation: 4u64 parent: 3u64 phase: @entry op: \"fs.readText\" driver: {provider: @hostWorld.v2 version: \"0.0.2\"} origin: {sourceId: \"src/app/main.vib\" start: 837u64 end: 869u64} grant: {issuedBy: {kind: @binding leaf: @notes} policy: \"sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f\" rights: [{path: @std.fs.DirReadText seed: \"sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1\"}] root: 2u64} args: [{kind: @wrapper typeInfo: {kind: @declared path: @std.fs.RelativePath seed: \"sha256:bbbe2bb2ef56a95ab0c02d2ae05ee06e2d32c6aed9156b63cfc8eca39071b734\" arguments: []} value: {kind: @list values: [\"a.txt\"]}}] result: {kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: \"sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761\" arguments: [{kind: @declared path: @std.str.Str seed: \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments: []} {kind: @declared path: @std.fs.FsError seed: \"sha256:3e8b6b5b4fbe27aed319b3a7f6a80a87a36fc79b644bc3c2f737c21e5f5bda41\" arguments: []}]} variant: @ok payload: {value: \"hello\"}}}
      {kind: @startup binding: @notes provider: @host.fs.directory status: @refused failure: {code: @grant.requiredUnavailable message: \"expected text\"}}
    ]
  }
}
";

const SAMPLE_READ_EVENT: &str = "{kind: @host invocation: 4u64 parent: 3u64 phase: @entry op: \"fs.readText\" driver: {provider: @hostWorld.v2 version: \"0.0.2\"} origin: {sourceId: \"src/app/main.vib\" start: 837u64 end: 869u64} grant: {issuedBy: {kind: @binding leaf: @notes} policy: \"sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f\" rights: [{path: @std.fs.DirReadText seed: \"sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1\"}] root: 2u64} args: [{kind: @wrapper typeInfo: {kind: @declared path: @std.fs.RelativePath seed: \"sha256:bbbe2bb2ef56a95ab0c02d2ae05ee06e2d32c6aed9156b63cfc8eca39071b734\" arguments: []} value: {kind: @list values: [\"a.txt\"]}}] result: {kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: \"sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761\" arguments: [{kind: @declared path: @std.str.Str seed: \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments: []} {kind: @declared path: @std.fs.FsError seed: \"sha256:3e8b6b5b4fbe27aed319b3a7f6a80a87a36fc79b644bc3c2f737c21e5f5bda41\" arguments: []}]} variant: @ok payload: {value: \"hello\"}}}";

const SAMPLE_STDOUT_EVENT: &str = "{kind: @host invocation: 4u64 parent: 3u64 phase: @entry op: \"io.stdoutText\" driver: {provider: @hostWorld.v2 version: \"0.0.2\"} origin: {sourceId: \"src/app/main.vib\" start: 837u64 end: 869u64} grant: {issuedBy: {kind: @binding leaf: @out} policy: \"\" rights: [{path: @std.io.StdoutText seed: \"sha256:fe4d0fcafb6fef90ff00bf30700b9d76346269c0f4a5d1c919bda5399decda11\"}] root: 3u64} args: [\"hello\"] result: {kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: \"sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761\" arguments: [@void {kind: @declared path: @std.io.IoError seed: \"sha256:689c34661aa1cd1407260035a1176aa73fe1b050e15c0a0c58bcc84a14cdd79c\" arguments: []}]} variant: @ok payload: {value: void}}}";

const SAMPLE_ARGS_EVENT: &str = "{kind: @host invocation: 1u64 phase: @startup op: \"env.readArgs\" driver: {provider: @hostWorld.v2 version: \"0.0.2\"} grant: {issuedBy: {kind: @binding leaf: @args} policy: \"\" rights: [{path: @std.env.EnvReadArgs seed: \"sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225\"}] root: 1u64} args: [] result: {kind: @enum typeInfo: {kind: @declared path: @std.result.Result seed: \"sha256:b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761\" arguments: [{kind: @list arguments: [{kind: @declared path: @std.str.Str seed: \"sha256:29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a\" arguments: []}]} {kind: @declared path: @std.env.EnvError seed: \"sha256:084f02af7bed4bd7416097401e712b15c2a20f8b881e306a6ca34fb7ce5b233a\" arguments: []}]} variant: @ok payload: {value: {kind: @list values: [\"/notes\"]}}}}";

/// `ATK-differential-first-difference`: changing an event's `op`, removing a
/// field, swapping two events, adding an extra event, changing a scalar, or
/// changing a failure's outcome/code each reports the executor, the quota, and
/// the exact path of the first difference.
#[test]
fn atk_differential_first_difference() {
    // 1. One event's `op` changed (same invocation/parent/phase).
    let op_changed =
        SAMPLE_TARGET_RUN.replacen(SAMPLE_READ_EVENT, SAMPLE_STDOUT_EVENT, 1);
    assert_ne!(op_changed, SAMPLE_TARGET_RUN);
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &op_changed,
    )
    .expect("valid @targetRun.v2")
    .expect("op change differs");
    assert_eq!(mismatch.executor, Executor::Stepper);
    assert_eq!(mismatch.quota, Quota::One);
    assert_eq!(mismatch.difference.path, "auditTrace.events[2].op");
    assert_eq!(
        mismatch.difference.expected.as_deref(),
        Some("\"fs.readText\"")
    );
    assert_eq!(
        mismatch.difference.observed.as_deref(),
        Some("\"io.stdoutText\"")
    );
    let rendered = mismatch.to_string();
    assert!(
        rendered.contains("stepper")
            && rendered.contains("one")
            && rendered.contains("auditTrace.events[2].op"),
        "{rendered}"
    );

    // 2. One optional field removed.
    let field_removed = SAMPLE_TARGET_RUN.replacen("  applicationCode: 0u8\n", "", 1);
    let mismatch = compare_for(
        Executor::Native,
        Quota::Unbounded,
        SAMPLE_TARGET_RUN,
        &field_removed,
    )
    .expect("valid @targetRun.v2")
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
        &format!("      {SAMPLE_ARGS_EVENT}\n      {SAMPLE_READ_EVENT}"),
        &format!("      {SAMPLE_READ_EVENT}\n      {SAMPLE_ARGS_EVENT}"),
        1,
    );
    assert_ne!(events_swapped, SAMPLE_TARGET_RUN);
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::Unbounded,
        SAMPLE_TARGET_RUN,
        &events_swapped,
    )
    .expect("valid @targetRun.v2")
    .expect("swapped events differ");
    assert_eq!(mismatch.executor, Executor::Stepper);
    assert_eq!(mismatch.quota, Quota::Unbounded);
    assert_eq!(mismatch.difference.path, "auditTrace.events[1].invocation");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("1u64"));
    assert_eq!(mismatch.difference.observed.as_deref(), Some("4u64"));

    // 4. An extra event.
    let extra_event = SAMPLE_TARGET_RUN.replacen(
        "    ]\n  }\n}",
        &format!("      {SAMPLE_STDOUT_EVENT}\n    ]\n  }}\n}}"),
        1,
    );
    let mismatch = compare_for(
        Executor::Native,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &extra_event,
    )
    .expect("valid @targetRun.v2")
    .expect("extra event differs");
    assert_eq!(mismatch.difference.path, "auditTrace.events[4]");
    assert_eq!(mismatch.difference.expected, None);
    assert!(
        mismatch
            .difference
            .observed
            .as_deref()
            .is_some_and(|text| text.contains("io.stdoutText")),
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
    .expect("valid @targetRun.v2")
    .expect("scalar differs");
    assert_eq!(mismatch.difference.path, "result");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("@command.ok"));
    assert_eq!(
        mismatch.difference.observed.as_deref(),
        Some("@command.programFailed")
    );

    // 6. A startup failure with another outcome/code.
    let code_changed = SAMPLE_TARGET_RUN.replacen(
        "status: @refused failure: {code: @grant.requiredUnavailable",
        "status: @failed failure: {code: @grant.acquisitionFailed",
        1,
    );
    assert_ne!(code_changed, SAMPLE_TARGET_RUN);
    let mismatch = compare_for(
        Executor::Stepper,
        Quota::One,
        SAMPLE_TARGET_RUN,
        &code_changed,
    )
    .expect("valid @targetRun.v2")
    .expect("failure outcome differs");
    assert_eq!(mismatch.difference.path, "auditTrace.events[3].status");
    assert_eq!(mismatch.difference.expected.as_deref(), Some("@refused"));
    assert_eq!(mismatch.difference.observed.as_deref(), Some("@failed"));
}

/// A-03: `@targetRun.v2` observations are decoded and validated under the
/// schema before comparison: unsuffixed integers of the exact schema width
/// compare equal to their suffixed forms, a non-string startup failure message
/// or wrong integer suffix is rejected as invalid, and only the text of a
/// valid startup failure is ignored.
#[test]
fn observation_comparison_decodes_under_target_run_schema() {
    let reads_twice = std::fs::read_to_string(
        corpus_root().join("RUNTIME/V2-RUNTIME-slice-reads-twice/target-run.vibon"),
    )
    .expect("reads-twice expectation reads");

    // Unsuffixed integers of the schema width decode to the same value.
    let unsuffixed_invocation =
        reads_twice.replacen("invocation: 1u64", "invocation: 1", 1);
    assert_ne!(unsuffixed_invocation, reads_twice);
    assert_eq!(
        same_observation(None, reads_twice.as_bytes(), &unsuffixed_invocation),
        Ok(true),
        "invocation: 1 and invocation: 1u64 are the same decoded U64"
    );
    assert_eq!(
        compare(&reads_twice, &unsuffixed_invocation),
        Ok(None),
        "compare must agree that invocation: 1 equals invocation: 1u64"
    );

    let unsuffixed_root = reads_twice.replacen("root: 1u64", "root: 1", 1);
    assert_ne!(unsuffixed_root, reads_twice);
    assert_eq!(
        same_observation(None, reads_twice.as_bytes(), &unsuffixed_root),
        Ok(true),
        "root: 1 and root: 1u64 are the same decoded U64"
    );
    assert_eq!(compare(&reads_twice, &unsuffixed_root), Ok(None));

    let unsuffixed_code =
        reads_twice.replacen("applicationCode: 0u8", "applicationCode: 0", 1);
    assert_ne!(unsuffixed_code, reads_twice);
    assert_eq!(
        same_observation(None, reads_twice.as_bytes(), &unsuffixed_code),
        Ok(true),
        "applicationCode: 0 and applicationCode: 0u8 are the same decoded U8"
    );
    assert_eq!(compare(&reads_twice, &unsuffixed_code), Ok(None));

    // Wrong integer suffix is rejected under the schema.
    let wrong_suffix = reads_twice.replacen("invocation: 1u64", "invocation: 1i64", 1);
    assert!(
        same_observation(None, reads_twice.as_bytes(), &wrong_suffix).is_err(),
        "wrong integer suffix 1i64 must be rejected"
    );
    assert!(compare(&reads_twice, &wrong_suffix).is_err());

    // Required-refused: a valid startup failure with a different string
    // message compares equal, while a non-string `message` (`7u8`) is rejected.
    let required_refused = std::fs::read_to_string(
        corpus_root()
            .join("RUNTIME/V2-RUNTIME-slice-required-refused/target-run.vibon"),
    )
    .expect("required-refused expectation reads");
    let other_message = required_refused.replacen(
        "message: \"the world holds no directory /missing\"",
        "message: \"another human text\"",
        1,
    );
    assert_ne!(other_message, required_refused);
    assert_eq!(
        same_observation(None, required_refused.as_bytes(), &other_message),
        Ok(true)
    );
    assert_eq!(compare(&required_refused, &other_message), Ok(None));

    let non_string_message = required_refused.replacen(
        "message: \"the world holds no directory /missing\"",
        "message: 7u8",
        1,
    );
    assert_ne!(non_string_message, required_refused);
    assert!(
        same_observation(None, required_refused.as_bytes(), &non_string_message)
            .is_err(),
        "non-string startup failure message `7u8` must be rejected"
    );
    assert!(
        compare(&required_refused, &non_string_message).is_err(),
        "compare must reject non-string startup failure message `7u8`"
    );
}

/// Restores write permissions on a scratch tree before removing it on drop.
struct ReadOnlyGuard(PathBuf);

impl Drop for ReadOnlyGuard {
    fn drop(&mut self) {
        let _ = set_readonly_recursive(&self.0, false);
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The directories below `root`, `root` first and each before what it holds,
/// and the files, each list in the order of the walk. `enter` is called on each
/// directory before it is listed.
fn tree_with(
    root: &Path,
    mut enter: impl FnMut(&Path) -> Result<(), String>,
) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let mut directories = vec![root.to_path_buf()];
    let mut files = Vec::new();
    let mut next = 0;
    while let Some(directory) = directories.get(next).cloned() {
        next += 1;
        enter(&directory)?;
        let entries = std::fs::read_dir(&directory)
            .map_err(|err| format!("read_dir {}: {err}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|err| {
                format!("dir entry under {}: {err}", directory.display())
            })?;
            let path = entry.path();
            if path.is_dir() {
                directories.push(path);
            } else {
                files.push(path);
            }
        }
    }
    Ok((directories, files))
}

/// [`tree_with`], entering each directory as it is.
fn tree(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    tree_with(root, |_| Ok(())).expect("the tree reads")
}

/// A copy of the tree `from` at `to`, its files copied in parallel.
fn copy_dir(from: &Path, to: &Path) {
    let (directories, files) = tree(from);
    for directory in &directories {
        let relative = directory.strip_prefix(from).expect("under the root");
        std::fs::create_dir_all(to.join(relative)).expect("create dir");
    }
    parallel::in_order(&files, |file| {
        let relative = file.strip_prefix(from).expect("under the root");
        std::fs::copy(file, to.join(relative)).expect("copy file");
    });
}

/// Recursively sets or clears the read-only permission bit on every file (and,
/// on Unix, every directory) under `root`, failing on any I/O or permission
/// error and verifying the resulting state of each file. The files are set in
/// parallel; on Unix a directory is made writable before it is listed, and
/// read-only after everything below it.
fn set_readonly_recursive(root: &Path, readonly: bool) -> Result<usize, String> {
    if !root.exists() {
        return Err(format!("path does not exist: {}", root.display()));
    }
    #[cfg(unix)]
    let set_directory = |directory: &Path| -> Result<(), String> {
        let mut perms = std::fs::metadata(directory)
            .map_err(|err| format!("metadata {}: {err}", directory.display()))?
            .permissions();
        if readonly {
            perms.set_readonly(true);
        } else {
            let mode = std::os::unix::fs::PermissionsExt::mode(&perms) | 0o700;
            std::os::unix::fs::PermissionsExt::set_mode(&mut perms, mode);
        }
        std::fs::set_permissions(directory, perms)
            .map_err(|err| format!("set_permissions {}: {err}", directory.display()))
    };
    let (directories, files) = tree_with(root, |directory| {
        #[cfg(unix)]
        if !readonly {
            return set_directory(directory);
        }
        let _ = directory;
        Ok(())
    })?;

    let set = |path: &PathBuf| -> Result<(), String> {
        let metadata = std::fs::metadata(path)
            .map_err(|err| format!("metadata {}: {err}", path.display()))?;
        let mut perms = metadata.permissions();
        perms.set_readonly(readonly);
        std::fs::set_permissions(path, perms)
            .map_err(|err| format!("set_permissions {}: {err}", path.display()))?;
        let verified = std::fs::metadata(path)
            .map_err(|err| format!("verify metadata {}: {err}", path.display()))?
            .permissions()
            .readonly();
        if verified != readonly {
            return Err(format!(
                "permission change did not take effect on {}: expected readonly={readonly}, got {verified}",
                path.display()
            ));
        }
        Ok(())
    };
    for result in parallel::in_order(&files, set) {
        result?;
    }

    #[cfg(unix)]
    if readonly {
        for directory in directories.iter().rev() {
            set_directory(directory)?;
        }
    }
    #[cfg(not(unix))]
    let _ = directories;

    Ok(files.len())
}
/// Every file below `root` by its path relative to `root`, with its bytes,
/// read in parallel.
fn snapshot_tree(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let (_, files) = tree(root);
    let contents =
        parallel::in_order(&files, |path| std::fs::read(path).expect("read bytes"));
    files
        .iter()
        .map(|path| {
            path.strip_prefix(root)
                .expect("under root")
                .to_string_lossy()
                .replace('\\', "/")
        })
        .zip(contents)
        .collect()
}

/// `ATK-differential-no-regeneration`: running the parity inventory check and
/// the differential driver, on the interpreter and on the stepper, and on
/// native code for one case of each operation, over a complete read-only copy
/// of the corpus
/// (covering `interpret`, `workspaceRun`, and `workspaceTest`) succeeds
/// without adding, removing, or modifying any byte, permission failures are
/// never ignored, and a static scan of `differential.rs`, `parity.rs`, and
/// `observation.rs` finds no file-writing operation.
#[test]
fn atk_differential_no_regeneration() {
    let base = scratch_directory("ro-corpus");
    let _guard = ReadOnlyGuard(base.clone());

    // Permission/IO errors are reported rather than ignored.
    assert!(
        set_readonly_recursive(&base.join("does-not-exist"), true).is_err(),
        "set_readonly_recursive must fail on a missing path"
    );

    let conformance_root = workspace_root().join("conformance");
    std::fs::copy(conformance_root.join("rules.tsv"), base.join("rules.tsv"))
        .expect("copy rules.tsv");
    std::fs::copy(
        conformance_root.join("native-parity.tsv"),
        base.join("native-parity.tsv"),
    )
    .expect("copy native-parity.tsv");
    copy_dir(&corpus_root(), &base.join("cases"));

    let before = snapshot_tree(&base);
    assert!(!before.is_empty(), "copied corpus is non-empty");
    let locked_files =
        set_readonly_recursive(&base, true).expect("mark copied corpus read-only");
    assert_eq!(
        locked_files,
        before.len(),
        "every copied file was marked read-only"
    );

    let original_corpus =
        Corpus::discover(corpus_root()).expect("original corpus loads");
    let corpus = Corpus::discover(base.join("cases")).expect("read-only corpus loads");
    assert_eq!(
        corpus.len(),
        original_corpus.len(),
        "read-only copy holds the complete corpus"
    );

    let inventory = parity::read(base.join("native-parity.tsv"))
        .expect("read-only inventory loads");
    let index = ExecutableIndex::from_corpus(&corpus);
    let gaps = inventory.completeness_gaps_with(&index);
    assert!(
        gaps.is_empty(),
        "parity inventory on read-only copy has gaps: {gaps:?}"
    );

    // Run every executable case across all three eligible operation shapes
    // (`interpret`, `workspaceRun`, `workspaceTest`) in parallel.
    let executable_cases: Vec<&Case> = index.executable_cases().collect();
    assert_eq!(
        executable_cases.len(),
        inventory.len(),
        "every executable case is run on the read-only copy"
    );

    let mut by_op: BTreeMap<ConformanceOperation, usize> = BTreeMap::new();
    for case in &executable_cases {
        *by_op.entry(case.manifest().operation).or_default() += 1;
    }
    for operation in [
        ConformanceOperation::Interpret,
        ConformanceOperation::WorkspaceRun,
        ConformanceOperation::WorkspaceTest,
    ] {
        assert!(
            by_op.get(&operation).copied().unwrap_or(0) > 0,
            "read-only differential run must cover `{operation}`"
        );
    }

    let errors: Vec<String> = parallel::in_order(&executable_cases, |&case| {
        let id = &case.manifest().id;
        let mut errors = Vec::new();
        if let Judged::Failed(failure) = judge(case, Executor::Stepper, observe) {
            errors.push(failure.to_string());
        }
        match observe(case, Executor::Interpreter, Quota::Unbounded) {
            Ok(Observed::Observation(observation)) => {
                match compare_observation(
                    case,
                    Executor::Interpreter,
                    Quota::Unbounded,
                    &observation,
                ) {
                    Ok(None) => {}
                    Ok(Some(mismatch)) => errors.push(format!("{id}: {mismatch}")),
                    Err(err) => errors.push(format!("{id}: compare error: {err}")),
                }
            }
            other => errors.push(format!("{id}: unexpected observe: {other:?}")),
        }
        errors
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(
        errors.is_empty(),
        "read-only differential run had {} failures:\n{}",
        errors.len(),
        errors.join("\n")
    );

    // Native code on one case of every operation shape. The one it runs is
    // built outside the copy.
    let native = Native::new("ro-corpus-native");
    for operation in [
        ConformanceOperation::Interpret,
        ConformanceOperation::WorkspaceRun,
        ConformanceOperation::WorkspaceTest,
    ] {
        let probe = executable_cases
            .iter()
            .copied()
            .find(|case| {
                let id = case.manifest().id.as_str();
                case.manifest().operation == operation
                    && match operation {
                        ConformanceOperation::WorkspaceRun => {
                            id == "V2-RUNTIME-slice-reads-twice"
                        }
                        ConformanceOperation::Interpret => {
                            id == "V2-TYPE-INFER-literal-suffix"
                        }
                        _ => id == "V2-PROJECT-test-order",
                    }
            })
            .expect("probe case for operation");
        for &quota in Executor::Native.quotas() {
            let observed = native
                .observe(probe, Executor::Native, quota)
                .expect("observe runs");
            let expected = match (native_target(), operation) {
                (Err(reason), _) => Observed::Missing(reason.to_owned()),
                (Ok(_), _) => {
                    assert!(observed.document().is_some(), "{observed:?}");
                    continue;
                }
            };
            assert_eq!(observed, expected, "{operation} at {quota}");
        }
    }

    let after = snapshot_tree(&base);
    assert_eq!(
        before.len(),
        after.len(),
        "read-only corpus file count changed"
    );
    assert_eq!(before, after, "read-only corpus was modified");

    // Static scan of `differential.rs`, `parity.rs`, and `observation.rs` for
    // any file write.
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
        "crates/vibra-conformance/src/observation.rs",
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
        let Observed::Observation(observation) =
            observe(case, Executor::Interpreter, Quota::Unbounded)
                .expect("interpreter observes workspaceRun")
        else {
            panic!(
                "expected Observation for workspaceRun case `{}`",
                case.manifest().id
            );
        };
        let observed = observation
            .document
            .as_deref()
            .expect("workspaceRun produced targetRun document");
        let difference =
            compare(&expected, observed).expect("documents are valid VIBON");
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
    let reordered_layout = format!(
        "\
// different layout, field order, and unsuffixed integers
{{
  auditTrace: {{
    events: [
      {{status: @acquired provider: @host.env.args binding: @args kind: @startup grant: {{root: 1 rights: [{{seed: \"sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225\" path: @std.env.EnvReadArgs}}] policy: \"\" issuedBy: {{leaf: @args kind: @binding}}}}}}
      {SAMPLE_ARGS_EVENT}
      {SAMPLE_READ_EVENT}
      {{failure: {{message: \"expected text\" code: @grant.requiredUnavailable}} status: @refused provider: @host.fs.directory binding: @notes kind: @startup}}
    ]
    redaction: @none
    policies: [
      \"sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f\": {{expression: {{names: {{value: \".txt\" kind: @suffix}} actions: [@read] depth: @tree prefix: [] root: @notes kind: @fileRule}} family: @filesystem format: @scopePolicy.v1}}
    ]
    drivers: [{{version: \"0.0.2\" provider: @hostWorld.v2}}]
    target: @app
    revision: \"sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73\"
    format: @auditTrace.v2
  }}
  startup: [{{status: @released binding: @args}} {{status: @released binding: @notes}}]
  stderr: {{values: [] kind: @bytes}}
  stdout: {{values: [] kind: @bytes}}
  applicationCode: 0
  result: @command.ok
  format: @targetRun.v2
}}
"
    );
    let different_failure_message = SAMPLE_TARGET_RUN.replacen(
        "message: \"expected text\"",
        "message: \"a completely different human message\"",
        1,
    );
    let differing_scalar =
        SAMPLE_TARGET_RUN.replacen("applicationCode: 0u8", "applicationCode: 7u8", 1);
    let missing_field = SAMPLE_TARGET_RUN.replacen("  applicationCode: 0u8\n", "", 1);
    let extra_optional_field = SAMPLE_TARGET_RUN.replacen(
        "  applicationCode: 0u8\n",
        "  applicationCode: 0u8\n  trap: {trapCode: @runtime.invalidHostValue}\n",
        1,
    );
    let extra_event = SAMPLE_TARGET_RUN.replacen(
        "    ]\n  }\n}",
        &format!("      {SAMPLE_STDOUT_EVENT}\n    ]\n  }}\n}}"),
        1,
    );
    let swapped_events = SAMPLE_TARGET_RUN.replacen(
        &format!("      {SAMPLE_ARGS_EVENT}\n      {SAMPLE_READ_EVENT}"),
        &format!("      {SAMPLE_READ_EVENT}\n      {SAMPLE_ARGS_EVENT}"),
        1,
    );
    let failure_other_code = SAMPLE_TARGET_RUN.replacen(
        "status: @refused failure: {code: @grant.requiredUnavailable",
        "status: @failed failure: {code: @grant.acquisitionFailed",
        1,
    );
    let stdout_differs = SAMPLE_TARGET_RUN.replacen(
        "stdout: {kind: @bytes values: []}",
        "stdout: {kind: @bytes values: [104u8]}",
        1,
    );

    let pairs: &[(&str, &str, bool)] = &[
        ("equal documents", SAMPLE_TARGET_RUN, true),
        (
            "two layouts and unsuffixed integers of one value",
            &reordered_layout,
            true,
        ),
        (
            "two failures differing only in message",
            &different_failure_message,
            true,
        ),
        ("differing scalar", &differing_scalar, false),
        ("missing optional field", &missing_field, false),
        ("extra optional field", &extra_optional_field, false),
        ("extra event", &extra_event, false),
        ("different order of events", &swapped_events, false),
        (
            "failure with another status and code",
            &failure_other_code,
            false,
        ),
        ("stdout bytes differ", &stdout_differs, false),
    ];

    // Schema-invalid documents must be rejected by all three paths.
    let unknown_field = SAMPLE_TARGET_RUN.replacen(
        "  applicationCode: 0u8\n",
        "  applicationCode: 0u8\n  extraField: true\n",
        1,
    );
    let non_string_failure_message =
        SAMPLE_TARGET_RUN.replacen("message: \"expected text\"", "message: 7u8", 1);
    let invalid_pairs: &[(&str, &str)] = &[
        ("unknown closed-record field", &unknown_field),
        (
            "non-string startup failure message",
            &non_string_failure_message,
        ),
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
            .unwrap_or_else(|err| panic!("{label}: same_observation failed: {err}"));
        let diff = compare(SAMPLE_TARGET_RUN, observed)
            .unwrap_or_else(|err| panic!("{label}: compare failed: {err}"));
        let dispatcher = ProfileDispatcher::new().with_handler(
            ConformanceProfile::InterpreterV2,
            FixedTargetRun(observed.to_owned()),
        );
        let report = ConformanceRunner::new(dispatcher)
            .without_cache()
            .run(&corpus);
        let runner_passed = report.cases()[0].status == CaseStatus::Passed;

        assert_eq!(same, should_match, "{label}: same_observation");
        assert_eq!(diff.is_none(), same, "{label}: compare vs same_observation");
        assert_eq!(
            runner_passed, same,
            "{label}: runner arm vs same_observation"
        );
    }

    for &(label, invalid) in invalid_pairs {
        assert!(
            same_observation(None, SAMPLE_TARGET_RUN.as_bytes(), invalid).is_err(),
            "{label}: same_observation must reject invalid schema"
        );
        assert!(
            compare(SAMPLE_TARGET_RUN, invalid).is_err(),
            "{label}: compare must reject invalid schema"
        );
        let dispatcher = ProfileDispatcher::new().with_handler(
            ConformanceProfile::InterpreterV2,
            FixedTargetRun(invalid.to_owned()),
        );
        let report = ConformanceRunner::new(dispatcher)
            .without_cache()
            .run(&corpus);
        assert!(
            matches!(report.cases()[0].status, CaseStatus::Failed { .. }),
            "{label}: runner arm must fail on invalid schema: {:?}",
            report.cases()[0].status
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

/// A parity inventory of the case `id` alone: its cell of the stepper, and a
/// cell of native code in the column it is given with. Every other cell is
/// pending with its owner.
fn inventory_of(id: &str, stepper: &str, native: Option<(Column, &str)>) -> String {
    let cells: Vec<String> = Column::ALL
        .iter()
        .map(|&column| match native {
            _ if column == Column::Stepper => stepper.to_owned(),
            Some((chosen, cell)) if chosen == column => cell.to_owned(),
            _ => format!("pending {}", pending_owner(id, column)),
        })
        .collect();
    format!("{PARITY_HEADER}\n{id}\t{}\n", cells.join("\t"))
}

/// `cell` in the column of this host, the one the runner holds native code to.
fn on_host(cell: &str) -> Option<(Column, &str)> {
    Column::host().map(|column| (column, cell))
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
        &inventory_of(id, "matched", on_host("matched")),
    );
    copy_dir(
        &corpus_root().join("RUNTIME").join(id),
        &base.join("cases/RUNTIME").join(id),
    );
    base.join("cases")
}

/// A missing executor is reported `Missing` with a reason by `observe`, and
/// the runner prints `native: missing` with its reason while leaving exit
/// status 0. That is native code on a platform without a native target; where
/// there is one, the runner prints its counts. The stepper exists on every
/// platform and prints its counts.
#[test]
fn a_missing_executor_is_reported() {
    let cases_root = small_executable_corpus("missing-executor");
    let corpus = Corpus::discover(&cases_root).expect("corpus loads");
    let case = &corpus.cases()[0];
    assert!(is_executable_case(case));

    let native = Native::new("missing-executor-native");
    for &quota in Executor::Native.quotas() {
        let observed = native
            .observe(case, Executor::Native, quota)
            .expect("observe returns");
        match native_target() {
            Ok(_) => assert!(observed.document().is_some(), "{quota}: {observed:?}"),
            Err(reason) => {
                assert_eq!(observed, Observed::Missing(reason.to_owned()), "{quota}");
            }
        }
    }

    // The report of an executor that answers so, on every platform.
    let inventory =
        parity::read(cases_root.parent().unwrap().join("native-parity.tsv"))
            .expect("inventory loads");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let summaries = executor_reports_with(
        &corpus,
        &report,
        &inventory,
        |_| Some("no such executor"),
        |_, executor, _| panic!("the missing {executor} is observed"),
    );
    assert_eq!(
        summaries[2].to_string(),
        "native: missing (no such executor)"
    );
    assert!(!summaries[2].has_failures());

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
    assert!(
        stdout.contains("stepper: 1 matched, 0 pending, 0 unavailable, 0 failed"),
        "{stdout}"
    );
    let native = match native_target() {
        Ok(_) => "native: 1 matched, 0 pending, 0 unavailable, 0 failed".to_owned(),
        Err(reason) => format!("native: missing ({reason})"),
    };
    assert!(stdout.lines().any(|line| line == native), "{stdout}");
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
        ExecutorStatus::Available(counts) if counts.matched == 1 && counts.failed == 0
    ));
    let native = match native_target() {
        Ok(_) => ExecutorStatus::Available(ExecutorCounts {
            matched: 1,
            ..ExecutorCounts::default()
        }),
        Err(reason) => ExecutorStatus::Missing {
            reason: reason.to_owned(),
        },
    };
    assert_eq!(summaries[2].status, native);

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

/// A-04: executable cases whose expectations declare a host event or
/// diagnostics without a snapshot document (`V2-RUNTIME-memory-exhausted` and
/// `V2-PROJECT-test-world-operations-charged`) are observed cleanly by
/// `observe` and compared against every declared expectation.
#[test]
fn observe_handles_executable_cases_without_document() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    for id in [
        "V2-RUNTIME-memory-exhausted",
        "V2-PROJECT-test-world-operations-charged",
    ] {
        let case = corpus
            .cases()
            .iter()
            .find(|case| case.manifest().id == id)
            .unwrap_or_else(|| panic!("corpus has `{id}`"));
        assert!(is_executable_case(case), "`{id}` is executable");
        let Observed::Observation(observation) =
            observe(case, Executor::Interpreter, Quota::Unbounded).unwrap_or_else(
                |err| panic!("`{id}` must observe without error: {err}"),
            )
        else {
            panic!("`{id}` must produce Observed::Observation on the interpreter");
        };
        assert_eq!(
            compare_observation(
                case,
                Executor::Interpreter,
                Quota::Unbounded,
                &observation,
            )
            .expect("comparison succeeds"),
            None,
            "`{id}` must match every declared expectation"
        );

        // Negative: a wrong verdict is reported at `verdict`.
        let mut wrong_verdict = (*observation).clone();
        wrong_verdict.verdict = Verdict::Accepted;
        let mismatch = compare_observation(
            case,
            Executor::Interpreter,
            Quota::Unbounded,
            &wrong_verdict,
        )
        .expect("comparison succeeds")
        .expect("verdict mismatch reported");
        assert_eq!(mismatch.difference.path, "verdict");

        // Negative: dropping diagnostics is reported at `diagnostics.len`.
        let mut no_diags = (*observation).clone();
        no_diags.diagnostics = Some(Vec::new());
        let mismatch = compare_observation(
            case,
            Executor::Interpreter,
            Quota::Unbounded,
            &no_diags,
        )
        .expect("comparison succeeds")
        .expect("diagnostic count mismatch reported");
        assert_eq!(mismatch.difference.path, "diagnostics.len");
        if case.manifest().operation == ConformanceOperation::WorkspaceTest {
            for executor in [Executor::Stepper, Executor::Native] {
                no_diags.diagnostics = None;
                assert!(
                    compare_observation(case, executor, Quota::Unbounded, &no_diags)
                        .is_err()
                );
                no_diags.diagnostics = Some(Vec::new());
                let mismatch =
                    compare_observation(case, executor, Quota::Unbounded, &no_diags)
                        .unwrap()
                        .unwrap();
                assert_eq!(mismatch.difference.path, "diagnostics.len");
            }
        }
    }

    // Negative on V2-RUNTIME-memory-exhausted: dropping `host_event` is
    // reported at `hostEvent`.
    let exhausted = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-RUNTIME-memory-exhausted")
        .expect("corpus has V2-RUNTIME-memory-exhausted");
    let Observed::Observation(mut obs) =
        observe(exhausted, Executor::Interpreter, Quota::Unbounded).expect("observes")
    else {
        panic!("expected observation");
    };
    obs.host_event = None;
    let mismatch =
        compare_observation(exhausted, Executor::Interpreter, Quota::Unbounded, &obs)
            .expect("comparison succeeds")
            .expect("hostEvent mismatch reported");
    assert_eq!(mismatch.difference.path, "hostEvent");
}

/// A-05: the conformance runner binary and `executor_reports_with` propagate
/// the case identity, executor, quota, and first differing path on a mismatch,
/// as well as observation errors.
#[test]
fn runner_command_reports_mismatch_path_and_observation_error() {
    // 1. Document mismatch via the `vibra-conformance` CLI binary.
    let base = scratch_directory("a05-mismatch");
    let id = "V2-RUNTIME-slice-reads-twice";
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    write(
        &base,
        "native-parity.tsv",
        &inventory_of(id, "pending v0.0.2-m4", None),
    );
    let dst = base.join("cases/RUNTIME").join(id);
    copy_dir(&corpus_root().join("RUNTIME").join(id), &dst);
    let expected_path = dst.join("target-run.vibon");
    let original = std::fs::read_to_string(&expected_path).expect("target-run reads");
    let changed = original.replacen("value: \"hello\"", "value: \"goodbye\"", 1);
    assert_ne!(changed, original);
    std::fs::write(&expected_path, changed).expect("write mutated target-run");

    let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), base.join("cases").as_os_str()])
        .output()
        .expect("runner executes");
    assert_ne!(
        output.status.code(),
        Some(0),
        "mismatch must fail the runner"
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("DIFF FAIL")
            && stdout.contains(id)
            && stdout.contains("interpreter")
            && stdout.contains("unbounded")
            && stdout.contains("auditTrace.events[3].result.payload.value"),
        "runner output must name case, executor, quota, and first difference:\n{stdout}"
    );

    // 2. Observation error via the `vibra-conformance` CLI binary (corrupted
    // `world.vibon` causes a handler observation failure).
    let err_base = scratch_directory("a05-obs-error");
    write(&err_base, "rules.tsv", &rules(&[(id, "active")]));
    write(
        &err_base,
        "native-parity.tsv",
        &inventory_of(id, "pending v0.0.2-m4", None),
    );
    let err_dst = err_base.join("cases/RUNTIME").join(id);
    copy_dir(&corpus_root().join("RUNTIME").join(id), &err_dst);
    std::fs::write(err_dst.join("world.vibon"), "not valid vibon {{{")
        .expect("corrupt world.vibon");

    let err_output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), err_base.join("cases").as_os_str()])
        .output()
        .expect("runner executes");
    assert_ne!(
        err_output.status.code(),
        Some(0),
        "observation error must fail the runner"
    );
    let err_stdout = String::from_utf8_lossy(&err_output.stdout);
    assert!(
        err_stdout.contains("DIFF FAIL")
            && err_stdout.contains(id)
            && err_stdout.contains("interpreter")
            && err_stdout.contains("unbounded")
            && err_stdout.contains("handler failed"),
        "runner output must report observation error with case, executor, and quota:\n{err_stdout}"
    );

    // 3. Non-interpreter executor mismatch (at `Quota::One`) and observation
    // error propagate case, executor, quota, and first difference through
    // `ExecutorReport::failures`.
    let clean_base = scratch_directory("a05-stepper-report");
    write(&clean_base, "rules.tsv", &rules(&[(id, "active")]));
    copy_dir(
        &corpus_root().join("RUNTIME").join(id),
        &clean_base.join("cases/RUNTIME").join(id),
    );
    let corpus = Corpus::discover(clean_base.join("cases")).expect("corpus loads");
    let run_report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let matched_inventory = Inventory::parse(&format!(
        "{PARITY_HEADER}\n{id}\tmatched\tpending v0.0.2-m4\tpending v0.0.3-m2\tpending v0.0.3-m2\n"
    ))
    .expect("inventory parses");

    let native_not_available =
        |executor| (executor == Executor::Native).then_some("not available");

    // 3a. Stepper matches at Unbounded but disagrees at Quota::One.
    let bad_doc = original.replacen("applicationCode: 0u8", "applicationCode: 9u8", 1);
    let summaries = executor_reports_with(
        &corpus,
        &run_report,
        &matched_inventory,
        native_not_available,
        |_, exec, q| match exec {
            Executor::Stepper => Ok(Observed::Observation(Box::new(Observation {
                verdict: Verdict::Accepted,
                host_event: None,
                diagnostics: Some(Vec::new()),
                document: Some(match q {
                    Quota::Unbounded => original.clone(),
                    Quota::One => bad_doc.clone(),
                }),
                dispatches: None,
                turns: None,
                process: None,
            }))),
            Executor::Native => unreachable!("a missing executor is not observed"),
            Executor::Interpreter => unreachable!("interpreter uses RunReport"),
        },
    );
    let stepper = &summaries[1];
    assert!(stepper.has_failures());
    assert_eq!(stepper.failures.len(), 1);
    let failure = &stepper.failures[0];
    assert_eq!(failure.case_id, id);
    assert_eq!(failure.executor, Executor::Stepper);
    assert_eq!(failure.quota, Quota::One);
    assert_eq!(
        failure.difference.as_ref().map(|d| d.path.as_str()),
        Some("applicationCode")
    );
    let rendered = failure.to_string();
    assert!(
        rendered.contains(id)
            && rendered.contains("stepper")
            && rendered.contains("one")
            && rendered.contains("applicationCode"),
        "{rendered}"
    );

    // 3b. Stepper returns a `HandlerError` observation failure.
    let err_summaries = executor_reports_with(
        &corpus,
        &run_report,
        &matched_inventory,
        native_not_available,
        |_, exec, _| match exec {
            Executor::Stepper => Err(HandlerError::new("synthetic stepper error")),
            Executor::Native => unreachable!("a missing executor is not observed"),
            Executor::Interpreter => unreachable!("interpreter uses RunReport"),
        },
    );
    let stepper_err = &err_summaries[1];
    assert!(stepper_err.has_failures());
    assert_eq!(stepper_err.failures.len(), 1);
    let obs_failure = &stepper_err.failures[0];
    assert_eq!(obs_failure.case_id, id);
    assert_eq!(obs_failure.executor, Executor::Stepper);
    assert_eq!(obs_failure.difference, None);
    assert!(
        obs_failure.reason.contains("synthetic stepper error"),
        "{}",
        obs_failure.reason
    );
}

// --- The stepper -----------------------------------------------------------

fn corpus_case<'c>(corpus: &'c Corpus, id: &str) -> &'c Case {
    corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == id)
        .unwrap_or_else(|| panic!("corpus has `{id}`"))
}

/// The nine cases of the slice.
fn slice_cases(corpus: &Corpus) -> Vec<&Case> {
    let cases: Vec<&Case> = corpus
        .cases()
        .iter()
        .filter(|case| case.manifest().id.starts_with(SLICE_CASE_PREFIX))
        .collect();
    assert_eq!(cases.len(), 9);
    cases
}

/// The tree of a `workspaceRun` case, captured.
fn snapshot(case: &Case) -> SourceSnapshot {
    let tree = case.tree_directory().expect("a tree").expect("a tree");
    let captured = SourceSnapshot::capture(
        &RealTree::new(),
        &tree,
        Discovery::Exact,
        Mode::Shared,
    );
    if let Some(hold) = captured.hold {
        hold.release();
    }
    captured.snapshot.expect("the tree captures")
}

/// The one target of `snapshot`, checked and prepared.
fn target_of(snapshot: &SourceSnapshot) -> PreparedTarget {
    prepare_target(snapshot, None, &Expectations::default())
        .unwrap_or_else(|ended| panic!("{:?}", ended.diagnostics))
}

/// The target of a `workspaceRun` case, checked and prepared.
fn prepared(case: &Case) -> PreparedTarget {
    target_of(&snapshot(case))
}

/// The world a `workspaceRun` case declares.
fn world(case: &Case) -> HostWorld {
    let path = case.manifest().inputs.host_world.as_deref();
    let path = path.expect("the case declares a world");
    decode_world(Some(path), &case.read_bytes(path).expect("the world reads"))
        .expect("the world decodes")
}

fn streams(driver: &WorldDriver) -> (Vec<u8>, Vec<u8>) {
    let output = driver.output();
    (output.stdout.to_vec(), output.stderr.to_vec())
}

fn observed_on_stepper(case: &Case, quota: Quota) -> Observation {
    match observe(case, Executor::Stepper, quota).expect("the stepper observes") {
        Observed::Observation(observation) => *observation,
        other => panic!("{}: {other:?}", case.manifest().id),
    }
}

fn expected_target_run(case: &Case) -> String {
    let path = case.manifest().expectations.target_run.as_deref();
    case.read_file(path.expect("a targetRun expectation"))
        .expect("the expectation reads")
}

/// `ATK-stepper-quota-invariance`: each case of the slice gives the document
/// of its expectation on the stepper at both quotas. A copy of the stepper's
/// arm that drops the last event at a quota of one is reported with that quota
/// and the event.
#[test]
fn atk_stepper_quota_invariance() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    for case in slice_cases(&corpus) {
        let id = &case.manifest().id;
        let expected = expected_target_run(case);
        for &quota in Quota::ALL {
            let observation = observed_on_stepper(case, quota);
            let document = observation.document.as_deref().expect("a document");
            assert_eq!(compare(&expected, document), Ok(None), "{id} at {quota}");
        }
        assert_eq!(
            judge(case, Executor::Stepper, observe),
            Judged::Matched,
            "{id}"
        );

        let target = prepared(case);
        let world = world(case);
        let dropping = |case: &Case, executor: Executor, quota: Quota| {
            assert_eq!(executor, Executor::Stepper);
            let mut observation = observed_on_stepper(case, quota);
            if quota == Quota::One {
                let (mut outcome, _) = run_stepper(
                    &target,
                    &mut WorldDriver::new(&world),
                    quota,
                    MemoryBudget::DEFAULT,
                    streams,
                )
                .expect("the case lowers");
                outcome.trace.events.pop().expect("a last event");
                observation.document = Some(outcome.document());
            }
            Ok(Observed::Observation(Box::new(observation)))
        };
        let Judged::Failed(failure) = judge(case, Executor::Stepper, dropping) else {
            panic!("{id}: the dropped event is not seen")
        };
        names_the_dropped_event(&failure, case, Executor::Stepper);
    }
}

/// Holds `failure` to the one of a run of `case` on `executor` whose document
/// lost its last event at a quota of one.
fn names_the_dropped_event(failure: &ExecutorFailure, case: &Case, executor: Executor) {
    let id = &case.manifest().id;
    let events = decode_target_run(None, expected_target_run(case).as_bytes())
        .expect("the expectation decodes")
        .audit_trace
        .events
        .len();
    assert_eq!(&failure.case_id, id);
    assert_eq!(failure.executor, executor, "{id}");
    assert_eq!(failure.quota, Quota::One, "{id}");
    let difference = failure.difference.as_ref().expect("a first difference");
    assert_eq!(
        difference.path,
        format!("auditTrace.events[{}]", events - 1),
        "{id}"
    );
    assert!(difference.expected.is_some(), "{id}");
    assert_eq!(difference.observed, None, "{id}");
}

/// The world of a case, whose driver answers each text it reads as bytes: a
/// completed reply of a type the operation does not have.
struct Mistyped(WorldDriver);

impl Driver for Mistyped {
    fn identity(&self, provider: Provider) -> Option<DriverIdentity> {
        self.0.identity(provider)
    }

    fn acquire(&mut self, provider: Provider, resource: &Resolved) -> Acquire {
        self.0.acquire(provider, resource)
    }

    fn release(&mut self, resource: ResourceId) -> Result<(), String> {
        self.0.release(resource)
    }

    fn call(
        &mut self,
        resource: ResourceId,
        action: &Action<'_>,
        gate: &mut dyn Gate,
    ) -> Completion {
        match self.0.call(resource, action, gate) {
            Completion::Completed {
                reply: HostReply::Ok(HostOk::Text(text)),
                progress,
            } => Completion::Completed {
                reply: HostReply::Ok(HostOk::Bytes(text.into_bytes())),
                progress,
            },
            other => other,
        }
    }
}

/// `ATK-native-trap-origin`: a read answered with a value of the wrong type is
/// the same trap at the same place on the interpreter and on the stepper at
/// both quotas, and the place is the `await`'s span.
#[test]
fn atk_native_trap_origin() {
    const SOURCE: &str = "src/app/main.vib";
    const AWAIT: &str = "await DirReadText.read(notes at)";
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, "V2-RUNTIME-slice-reads-twice");
    let tree = case.tree_directory().expect("a tree").expect("a tree");
    let source = std::fs::read_to_string(tree.join(SOURCE)).expect("the source reads");
    let places: Vec<_> = source.match_indices(AWAIT).collect();
    let [(start, _)] = places.as_slice() else {
        panic!("the program has one read: {places:?}")
    };
    let trap = DecodedTrap {
        trap_code: "@runtime.invalidHostValue".to_owned(),
        origin: Some(DecodedOrigin {
            source_id: SOURCE.to_owned(),
            start: *start as u64,
            end: (start + AWAIT.len()) as u64,
        }),
    };

    let target = prepared(case);
    let world = world(case);
    let output = |driver: &Mistyped| streams(&driver.0);
    let reference: RunOutcome = target.run_with(
        &mut Mistyped(WorldDriver::new(&world)),
        &mut target.interpreter(MemoryBudget::DEFAULT),
        output,
    );
    let mut documents = vec![("interpreter".to_owned(), reference.document())];
    for &quota in Quota::ALL {
        let (outcome, dispatches) = run_stepper(
            &target,
            &mut Mistyped(WorldDriver::new(&world)),
            quota,
            MemoryBudget::DEFAULT,
            output,
        )
        .expect("the fixture lowers");
        assert_eq!(
            dispatches.len(),
            1,
            "the first read ends the run at {quota}"
        );
        documents.push((format!("stepper at {quota}"), outcome.document()));
    }
    assert_eq!(documents.len(), 3);
    for (name, document) in &documents {
        let run = decode_target_run(None, document.as_bytes()).expect("a document");
        assert_eq!(run.result, "@command.trap", "{name}");
        assert_eq!(run.trap.as_ref(), Some(&trap), "{name}");
        // The refused reply completed no call, so only startup left events.
        assert_eq!(run.audit_trace.events.len(), 3, "{name}");
        assert_eq!(compare(&documents[0].1, document), Ok(None), "{name}");
    }
}

/// One row of the parity inventory as an executor answered it at each of
/// [`Quota::ALL`].
struct Swept {
    case_id: String,
    unbounded: Result<Observed, HandlerError>,
    one: Result<Observed, HandlerError>,
}

impl Swept {
    fn at(&self, quota: Quota) -> &Result<Observed, HandlerError> {
        match quota {
            Quota::Unbounded => &self.unbounded,
            Quota::One => &self.one,
        }
    }
}

/// Every row of the committed parity inventory on `executor`, the stepper or
/// native code, at both quotas, in the order of the rows. It is observed once
/// for the whole run of the tests, by the test that asks first: the corpus is
/// run at a quota of one nowhere else.
fn swept(executor: Executor) -> &'static [Swept] {
    static STEPPER: OnceLock<Vec<Swept>> = OnceLock::new();
    static NATIVE: OnceLock<Vec<Swept>> = OnceLock::new();
    let kept = match executor {
        Executor::Stepper => &STEPPER,
        Executor::Native => &NATIVE,
        Executor::Interpreter => panic!("the interpreter has no quota"),
    };
    kept.get_or_init(|| {
        let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
        let inventory = parity::read(parity_path()).expect("the inventory reads");
        let rows: Vec<&Case> = inventory
            .rows()
            .map(|row| corpus_case(&corpus, &row.case))
            .collect();
        parallel::in_order(&rows, |case| Swept {
            case_id: case.manifest().id.clone(),
            unbounded: Shared.observe(case, executor, Quota::Unbounded),
            one: Shared.observe(case, executor, Quota::One),
        })
    })
}

/// Judges every row of the committed inventory on `executor`, from what
/// [`swept`] observed, in the order of the rows.
fn judged_in_sweep(corpus: &Corpus, executor: Executor) -> Vec<(String, Judged)> {
    swept(executor)
        .iter()
        .map(|row| {
            let case = corpus_case(corpus, &row.case_id);
            let answer = judge(case, executor, |_, _, quota| row.at(quota).clone());
            (row.case_id.clone(), answer)
        })
        .collect()
}

/// What comparing the quotas of some rows found.
#[derive(Debug, Default)]
struct Compared {
    /// The rows whose two runs were compared.
    ran: usize,
    /// Of those, the ones that yielded at a quota of one.
    yielded: usize,
    /// The rows the executor refused at both quotas, for one reason.
    refused: usize,
    failures: Vec<ExecutorFailure>,
}

/// Compares the two quotas of each of `rows` on `executor`, with no expectation.
fn quotas_of(executor: Executor, rows: &[Swept]) -> Compared {
    let mut compared = Compared::default();
    for row in rows {
        let id = row.case_id.clone();
        match (&row.unbounded, &row.one) {
            (Ok(Observed::Observation(unbounded)), Ok(Observed::Observation(one))) => {
                compared.ran += 1;
                let yields = one.turns.map_or(0, |turns| turns.yields);
                compared.yielded += usize::from(yields > 0);
                if let Some(mismatch) = compare_quotas(executor, unbounded, one) {
                    let failure = ExecutorFailure::from_mismatch(id, mismatch);
                    compared.failures.push(failure);
                }
            }
            (Ok(Observed::Unavailable(left)), Ok(Observed::Unavailable(right)))
                if left == right =>
            {
                compared.refused += 1;
            }
            (Err(error), _) => compared.failures.push(ExecutorFailure::from_error(
                id,
                executor,
                Quota::Unbounded,
                error.to_string(),
            )),
            (_, Err(error)) => compared.failures.push(ExecutorFailure::from_error(
                id,
                executor,
                Quota::One,
                error.to_string(),
            )),
            (unbounded, one) => compared.failures.push(ExecutorFailure::from_error(
                id,
                executor,
                Quota::One,
                format!("the quotas have different answers: {unbounded:?}, {one:?}"),
            )),
        }
    }
    compared
}

/// 07 Differential execution: "Every stepper and native case runs with an
/// unbounded scheduler quota and with a quota of one. The observations MUST
/// agree." Every row of the parity inventory, on the stepper and in this host's
/// linked process: the two runs are compared with each other and not with an
/// expectation, on the result, the trap and its origin, the events and the
/// dispatches. A run at one that is known to pass a checkpoint must yield.
/// What this reports is shown by `a_departure_between_the_quotas_is_reported`.
#[test]
fn yield_everywhere() {
    let rows = parity::read(parity_path())
        .expect("the inventory reads")
        .len();
    for executor in [Executor::Stepper, Executor::Native] {
        if let (Executor::Native, Err(reason)) = (executor, native_target()) {
            not_run("yield_everywhere", reason);
            continue;
        }
        let swept = swept(executor);
        let compared = quotas_of(executor, swept);
        let Compared {
            ran,
            yielded,
            refused,
            failures,
        } = &compared;
        uncaptured(&format!(
            "yield_everywhere: {executor}: {ran} compared, {yielded} yielded at one, \
             {refused} refused, {} differ",
            failures.len()
        ));
        let shown: Vec<String> = failures.iter().map(ToString::to_string).collect();
        assert!(shown.is_empty(), "{}", shown.join("\n"));
        assert_eq!(ran + refused, rows, "{executor}: every row is compared");
        assert!(*yielded > 0, "{executor}: no run yielded");
    }
}

/// A run that ignored its quota, one that lost its last event, and one that
/// submitted an operation twice are each reported by case, executor and quota.
/// The runs they are made of are not.
#[test]
fn a_departure_between_the_quotas_is_reported() {
    let id = "V2-RUNTIME-slice-reads-twice";
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, id);
    for executor in [Executor::Stepper, Executor::Native] {
        if let (Executor::Native, Err(reason)) = (executor, native_target()) {
            not_run("a_departure_between_the_quotas_is_reported", reason);
            continue;
        }
        let observed = |quota| match Shared.observe(case, executor, quota) {
            Ok(Observed::Observation(observation)) => *observation,
            other => panic!("{id} at {quota}: {other:?}"),
        };
        let (unbounded, one) = (observed(Quota::Unbounded), observed(Quota::One));
        let against = |unbounded: &Observation, one: &Observation| {
            let answer =
                |run: &Observation| Ok(Observed::Observation(Box::new(run.clone())));
            let row = Swept {
                case_id: id.to_owned(),
                unbounded: answer(unbounded),
                one: answer(one),
            };
            quotas_of(executor, &[row]).failures
        };
        assert_eq!(against(&unbounded, &one), [], "{executor}: the control");

        let mut dropped = one.clone();
        let document = dropped.document.as_deref().expect("a document");
        dropped.document = Some(without_last_event(document));
        let mut twice = one.clone();
        let dispatches = twice.dispatches.as_mut().expect("the dispatches");
        dispatches.push(*dispatches.last().expect("a dispatch"));
        let events =
            decode_target_run(None, one.document.as_deref().unwrap().as_bytes())
                .expect("a document")
                .audit_trace
                .events
                .len();
        for (unbounded, one, quota, path) in [
            (&unbounded, &unbounded, Quota::One, "yields".to_owned()),
            (&one, &one, Quota::Unbounded, "yields".to_owned()),
            (
                &unbounded,
                &dropped,
                Quota::One,
                format!("auditTrace.events[{}]", events - 1),
            ),
            (&unbounded, &twice, Quota::One, "dispatches[2]".to_owned()),
        ] {
            let failures = against(unbounded, one);
            let [failure] = failures.as_slice() else {
                panic!("{executor}: {path}: {failures:?}")
            };
            assert_eq!(failure.case_id, id);
            assert_eq!(failure.executor, executor, "{failure}");
            assert_eq!(failure.quota, quota, "{failure}");
            let difference = failure.difference.as_ref().expect("a difference");
            assert_eq!(difference.path, path, "{failure}");
        }
    }
}
/// How a cell of the parity inventory is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrong {
    /// Pending, and the executor matched.
    Stale,
    /// Matched, and the executor refused the case.
    Refused,
    /// Whatever it says, the run failed.
    Failed,
}

/// The cells of `column` that do not say what its executor did, each by case
/// and column.
fn wrong_cells(
    inventory: &Inventory,
    column: Column,
    judged: &[(String, Judged)],
) -> Vec<(String, Column, Wrong)> {
    judged
        .iter()
        .filter_map(|(id, answer)| {
            let matched = inventory
                .get(id)
                .is_some_and(|row| row.cell(column).is_matched());
            let wrong = match answer {
                Judged::Matched => (!matched).then_some(Wrong::Stale),
                Judged::Unavailable(_) => matched.then_some(Wrong::Refused),
                Judged::Failed(_) => Some(Wrong::Failed),
            };
            wrong.map(|wrong| (id.clone(), column, wrong))
        })
        .collect()
}

/// `text`, a parity inventory, with the cell `column` of the case `id` written
/// as `cell`.
fn with_cell(text: &str, id: &str, column: Column, cell: &str) -> String {
    let position = PARITY_HEADER
        .split('\t')
        .position(|header| header == column.as_str())
        .expect("the header names the column");
    let mut found = 0;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            let mut fields: Vec<&str> = line.split('\t').collect();
            if fields[0] == id {
                found += 1;
                fields[position] = cell;
            }
            fields.join("\t")
        })
        .collect();
    assert_eq!(found, 1, "one row of `{id}`");
    format!("{}\n", lines.join("\n"))
}

/// Each native column is held as the stepper's is. In a copy of the inventory
/// where the column was measured, the control has no wrong cell; a match left
/// pending, a matched cell whose run was refused and a matched cell whose run
/// failed are each named, alone, by case and column.
#[test]
fn a_wrong_cell_is_named_by_case_and_column() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let (id, other) = (
        "V2-RUNTIME-slice-reads-twice",
        "V2-RUNTIME-slice-limit-exact",
    );
    let text = std::fs::read_to_string(parity_path()).expect("the inventory reads");
    let native = |id: &str| {
        let case = corpus_case(&corpus, id);
        let answer = judge(case, Executor::Native, |case, _, quota| {
            observe(case, Executor::Stepper, quota)
        });
        (id.to_owned(), answer)
    };
    let agreed = [native(id), native(other)];
    assert!(agreed.iter().all(|(_, answer)| *answer == Judged::Matched));
    let failed = judge(corpus_case(&corpus, id), Executor::Native, |_, _, _| {
        Err(HandlerError::new("the run failed"))
    });
    assert!(matches!(failed, Judged::Failed(_)), "{failed:?}");

    for &column in Column::ALL {
        let measured = with_cell(&text, id, column, "matched");
        let measured = with_cell(&measured, other, column, "matched");
        let inventory = Inventory::parse(&measured).expect("the copy parses");
        assert_eq!(wrong_cells(&inventory, column, &agreed), []);
        let named = |wrong| [(id.to_owned(), column, wrong)];

        let owner = pending_owner(id, column);
        let pending = with_cell(&measured, id, column, &format!("pending {owner}"));
        let pending = Inventory::parse(&pending).expect("the copy parses");
        assert_eq!(wrong_cells(&pending, column, &agreed), named(Wrong::Stale));
        // The other columns of the same copy are not touched.
        for &beside in Column::ALL.iter().filter(|&&beside| beside != column) {
            let cell = |inventory: &Inventory| wrong_cells(inventory, beside, &agreed);
            assert_eq!(cell(&pending), cell(&inventory), "{column}, {beside}");
        }

        let refused = [refusal_of(id), agreed[1].clone()];
        assert_eq!(
            wrong_cells(&inventory, column, &refused),
            named(Wrong::Refused)
        );
        assert_eq!(wrong_cells(&pending, column, &refused), []);
        let failed = [(id.to_owned(), failed.clone()), agreed[1].clone()];
        assert_eq!(
            wrong_cells(&inventory, column, &failed),
            named(Wrong::Failed)
        );
    }
}

/// The name the lowering gives a refused form.
fn refused_form(reason: &str) -> Option<&'static str> {
    let reason = reason.strip_prefix("not lowered: ")?;
    form::REFUSED.iter().copied().find(|&name| name == reason)
}

/// How the answer of a table of tests starts one of whose tests is
/// unavailable.
const UNAVAILABLE_TEST: &str = "the test `";

/// Every row of the parity inventory on the stepper is a match, a refusal by
/// a name of the lowering's own list, or a root whose result type is not
/// rendered; none fails, and each cell says which.
#[test]
fn the_whole_corpus_is_classified() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let text = std::fs::read_to_string(parity_path()).expect("the inventory reads");
    let inventory = Inventory::parse(&text).expect("the inventory parses");
    let judged = judged_in_sweep(&corpus, Executor::Stepper);
    assert_eq!(judged.len(), inventory.len());

    let mut refusals: BTreeMap<String, usize> = BTreeMap::new();
    let mut failures = Vec::new();
    for (id, answer) in &judged {
        match answer {
            Judged::Matched => {}
            Judged::Failed(failure) => failures.push(failure.to_string()),
            Judged::Unavailable(reason) => {
                let operation = corpus_case(&corpus, id).manifest().operation;
                match operation {
                    ConformanceOperation::WorkspaceRun => {
                        assert!(refused_form(reason).is_some(), "{id}: {reason}");
                    }
                    // A root is refused as a target is, or for the type of a
                    // result that is not rendered yet.
                    ConformanceOperation::Interpret => assert!(
                        refused_form(reason).is_some()
                            || reason.starts_with(NOT_OBSERVED),
                        "{id}: {reason}"
                    ),
                    // A table of tests is refused whole when one of its
                    // tests is unavailable or reaches a refused form.
                    ConformanceOperation::WorkspaceTest => assert!(
                        refused_form(reason).is_some()
                            || reason.starts_with(UNAVAILABLE_TEST),
                        "{id}: {reason}"
                    ),
                    _ => assert_eq!(
                        reason,
                        &format!("the stepper does not run operation `{operation}`"),
                        "{id}"
                    ),
                }
                *refusals.entry(reason.clone()).or_default() += 1;
            }
        }
    }
    for (reason, count) in &refusals {
        println!("{count} unavailable: {reason}");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let stepper = Column::Stepper;
    assert_eq!(wrong_cells(&inventory, stepper, &judged), []);

    // Negative: a match left pending, and a refusal marked matched, are each
    // named.
    let id = "V2-RUNTIME-slice-reads-twice";
    let pending = text.replacen(
        &format!("{id}\tmatched"),
        &format!("{id}\tpending v0.0.2-m4"),
        1,
    );
    assert_ne!(pending, text);
    let pending = Inventory::parse(&pending).expect("the copy parses");
    let named = |wrong| [(id.to_owned(), stepper, wrong)];
    assert_eq!(wrong_cells(&pending, stepper, &judged), named(Wrong::Stale));
    assert_eq!(
        wrong_cells(&inventory, stepper, &[refusal_of(id)]),
        named(Wrong::Refused)
    );
}

/// The case `id` as an executor that refuses it for a form answers.
fn refusal_of(id: &str) -> (String, Judged) {
    let reason = format!("not lowered: {}", form::OTHER_LITERAL);
    (id.to_owned(), Judged::Unavailable(reason))
}

/// A form the lowering refuses, which only constructed IR has, is a refusal of
/// the run on the stepper and no defect: nothing is asked of the driver.
#[test]
fn a_refused_form_is_a_refusal_of_the_run() {
    let mut target = crate::targets::target(
        &crate::targets::project("", "[:]"),
        &format!(
            "use @std.process.ExitCode enduse
            proc main returns code: ExitCode do {} return ExitCode(0u8) endproc{}",
            crate::targets::REFUSED,
            crate::targets::REFUSED_TYPE
        ),
    );
    target.program = crate::targets::refusing(&target.program);
    for &quota in Quota::ALL {
        let error = run_stepper(
            &target,
            &mut WorldDriver::new(&HostWorld::default()),
            quota,
            MemoryBudget::DEFAULT,
            |_| panic!("nothing runs"),
        )
        .expect_err("a refused constant");
        assert_eq!(
            error,
            differential::StepperError::Refused(vibra_lower::Refusal::NotLowered(
                form::OTHER_LITERAL
            ))
        );
    }
}

/// Each run has a fresh world: one case run on both executors, in both orders,
/// in one process gives one document every time, whose ordinals and grants
/// count from the start. The leaf of the case admits exactly the invocations
/// of one run, so counters kept from an earlier run would refuse a read.
#[test]
fn each_run_has_a_fresh_world() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, "V2-RUNTIME-slice-limit-exact");
    let expected = expected_target_run(case);
    let mut dispatches: Vec<Vec<Dispatch>> = Vec::new();
    for order in [
        [Executor::Interpreter, Executor::Stepper],
        [Executor::Stepper, Executor::Interpreter],
    ] {
        for executor in order {
            for &quota in executor.quotas() {
                let Observed::Observation(observation) =
                    observe(case, executor, quota).expect("the case is observed")
                else {
                    panic!("{executor} at {quota} has no observation")
                };
                let document = observation.document.expect("a document");
                assert_eq!(
                    compare(&expected, &document),
                    Ok(None),
                    "{executor} at {quota}"
                );
                let run =
                    decode_target_run(None, document.as_bytes()).expect("decodes");
                let first =
                    run.audit_trace.events.iter().find_map(|event| match event {
                        Event::Host(event) => Some(event.invocation),
                        _ => None,
                    });
                assert_eq!(first, Some(1), "{executor} at {quota}");
                dispatches.extend(observation.dispatches);
            }
        }
    }
    assert_eq!(dispatches.len(), 4, "the stepper ran at two quotas, twice");
    // The entry is invocation 2, after the one read of startup.
    for run in &dispatches {
        assert!(
            run.iter().all(|dispatch| dispatch.invocation > 2),
            "{run:?}"
        );
        assert_eq!(run, &dispatches[0]);
    }
}

/// A scratch corpus holding a copy of the case `id` alone, whose stepper cell
/// is `cell` and whose other cells are pending. Answers the root of its cases.
fn corpus_of(label: &str, id: &str, cell: &str) -> PathBuf {
    corpus_in(label, id, &inventory_of(id, cell, None))
}

/// [`corpus_of`], whose cell of this host's column is `native`.
fn corpus_with_cells(label: &str, id: &str, stepper: &str, native: &str) -> PathBuf {
    corpus_in(label, id, &inventory_of(id, stepper, on_host(native)))
}

/// A scratch corpus holding a copy of the case `id` alone beside `inventory`.
fn corpus_in(label: &str, id: &str, inventory: &str) -> PathBuf {
    let base = scratch_directory(label);
    write(&base, "rules.tsv", &rules(&[(id, "active")]));
    write(&base, "native-parity.tsv", inventory);
    // A case lies in the directory of its family.
    let committed = Corpus::discover(corpus_root()).expect("corpus loads");
    let directory = corpus_case(&committed, id).directory();
    let family = directory
        .parent()
        .and_then(Path::file_name)
        .expect("a family");
    copy_dir(directory, &base.join("cases").join(family).join(id));
    base.join("cases")
}

/// A scratch corpus holding the case [`UNAVAILABLE_ROOT`] alone, whose cells of
/// the stepper and of this host's column are given. Answers the root of its
/// cases.
fn unavailable_with_cells(label: &str, stepper: &str, native: &str) -> PathBuf {
    let base = scratch_directory(label);
    let inventory = inventory_of(UNAVAILABLE_ROOT, stepper, on_host(native));
    write(&base, "native-parity.tsv", &inventory);
    unavailable_root(&base)
}

/// Runs the conformance runner on `cases`: its status and standard output.
fn runner(cases: &Path) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
        .args(["--root".as_ref(), cases.as_os_str()])
        .output()
        .expect("runner executes");
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    )
}

/// A row that marks an unavailable case `matched` fails the runner, which names
/// the case and the reason. The same corpus with the row pending passes.
#[test]
fn a_failed_match_fails_the_runner() {
    let pending = "pending v0.0.3-m1";
    let (status, stdout) =
        runner(&unavailable_with_cells("refused-pending", pending, pending));
    assert_eq!(status, Some(0), "{stdout}");
    assert!(
        stdout.contains("stepper: 0 matched, 0 pending, 1 unavailable, 0 failed"),
        "{stdout}"
    );

    let (status, stdout) = runner(&unavailable_with_cells(
        "refused-matched",
        "matched",
        pending,
    ));
    assert_eq!(status, Some(1), "{stdout}");
    let failure = stdout
        .lines()
        .find(|line| line.starts_with("DIFF FAIL "))
        .expect("the failure is named");
    assert!(
        failure.contains(UNAVAILABLE_ROOT)
            && failure.contains("stepper")
            && failure.contains(NOT_OBSERVED),
        "{failure}"
    );
    assert!(
        stdout.contains("stepper: 0 matched, 0 pending, 0 unavailable, 1 failed"),
        "{stdout}"
    );
}

/// What the stepper does decides a cell's count, and a difference is a failure
/// whatever the cell says: a pending case that lowers and differs is named as
/// a failure of lowering.
#[test]
fn a_cell_is_held_to_what_the_stepper_did() {
    let id = "V2-RUNTIME-slice-reads-twice";
    let none = ExecutorCounts::default();
    for (cell, differs, expected) in [
        ("matched", false, ExecutorCounts { matched: 1, ..none }),
        (
            "pending v0.0.2-m4",
            false,
            ExecutorCounts { pending: 1, ..none },
        ),
        ("matched", true, ExecutorCounts { failed: 1, ..none }),
        (
            "pending v0.0.2-m4",
            true,
            ExecutorCounts { failed: 1, ..none },
        ),
    ] {
        let cases = corpus_of("stepper-cell", id, cell);
        if differs {
            let path = cases.join("RUNTIME").join(id).join("target-run.vibon");
            let text = std::fs::read_to_string(&path).expect("the expectation reads");
            let altered =
                text.replacen("applicationCode: 0u8", "applicationCode: 9u8", 1);
            assert_ne!(altered, text);
            std::fs::write(&path, altered).expect("the copy is written");
        }
        let corpus = Corpus::discover(&cases).expect("the copy loads");
        let inventory =
            parity::read(cases.parent().expect("a root").join("native-parity.tsv"))
                .expect("the inventory reads");
        let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
        let stepper = &executor_reports(&corpus, &report, &inventory)[1];
        assert_eq!(
            stepper.status,
            ExecutorStatus::Available(expected),
            "{cell}, differs: {differs}"
        );
        assert_eq!(stepper.has_failures(), differs);
        if let [failure] = stepper.failures.as_slice() {
            assert_eq!(failure.case_id, id);
            assert_eq!(failure.quota, Quota::Unbounded);
            let difference = failure.difference.as_ref().expect("a difference");
            assert_eq!(difference.path, "applicationCode");
            assert_eq!(
                failure.reason.contains("a failure of lowering"),
                cell != "matched",
                "{failure}"
            );
        }
        let (status, stdout) = runner(&cases);
        assert_eq!(status, Some(i32::from(differs)), "{stdout}");
    }
}

/// The runner's count line of `executor` for one case it failed.
fn one_failed(executor: Executor) -> String {
    format!("{executor}: 0 matched, 0 pending, 0 unavailable, 1 failed")
}

/// The executors beside the interpreter that exist on this platform.
fn executors_to_compare() -> Vec<Executor> {
    let mut executors = vec![Executor::Stepper];
    if native_target().is_ok() {
        executors.push(Executor::Native);
    }
    executors
}

/// The line of the runner that says why `executor` failed `id`.
fn failure_of<'o>(stdout: &'o str, id: &str, executor: Executor) -> &'o str {
    let prefix = format!("DIFF FAIL {id}: executor `{executor}` ");
    stdout
        .lines()
        .find(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("{executor} fails `{id}`:\n{stdout}"))
}

/// 07 Differential execution: "For a `workspaceRun` case the compared
/// observation is the `@targetRun.v2` document". A case that declares none
/// fails on the stepper and on native code, whatever its cells say, and so does
/// an observation without one. The interpreter is held to what a case declares.
#[test]
fn a_run_without_a_document_to_compare_is_no_match() {
    let id = "V2-RUNTIME-slice-reads-twice";
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let whole = corpus_case(&corpus, id);
    let observation = observed_on_stepper(whole, Quota::Unbounded);

    for (label, cell) in [
        ("undeclared-matched", "matched"),
        ("undeclared-pending", "pending v0.0.2-m4"),
    ] {
        let cases = corpus_with_cells(label, id, cell, cell);
        let directory = cases.join("RUNTIME").join(id);
        let manifest = directory.join("case.toml");
        let text = std::fs::read_to_string(&manifest).expect("the manifest reads");
        let undeclared = text.replacen("targetRun = \"target-run.vibon\"\n", "", 1);
        assert_ne!(undeclared, text);
        std::fs::write(&manifest, undeclared).expect("the manifest is written");
        std::fs::remove_file(directory.join("target-run.vibon"))
            .expect("the expectation is removed");

        let (status, stdout) = runner(&cases);
        assert_eq!(status, Some(1), "{stdout}");
        assert!(stdout.contains("interpreter: 1 matched"), "{stdout}");
        for executor in executors_to_compare() {
            assert!(stdout.contains(&one_failed(executor)), "{stdout}");
            let failure = failure_of(&stdout, id, executor);
            assert!(failure.contains("no `expect.targetRun`"), "{failure}");
        }

        let copy = Corpus::discover(&cases).expect("the copy loads");
        let case = corpus_case(&copy, id);
        for document in [observation.document.clone(), None] {
            let observation = Observation {
                document,
                ..observation.clone()
            };
            let compared = |executor| {
                compare_observation(case, executor, Quota::Unbounded, &observation)
            };
            assert_eq!(compared(Executor::Interpreter), Ok(None));
            for executor in [Executor::Stepper, Executor::Native] {
                let reason = compared(executor).expect_err("nothing to compare");
                assert!(reason.contains("no `expect.targetRun`"), "{reason}");
            }
        }
    }

    // The case declares its document, and the run left none.
    for executor in [Executor::Stepper, Executor::Native] {
        let judged = judge(whole, executor, |_, _, _| {
            Ok(Observed::Observation(Box::new(Observation {
                document: None,
                ..observation.clone()
            })))
        });
        let Judged::Failed(failure) = judged else {
            panic!("{executor}: {judged:?}")
        };
        let difference = failure.difference.as_ref().expect("a difference");
        assert_eq!(difference.path, "targetRun", "{failure}");
        assert_eq!(difference.observed, None, "{failure}");
    }

    // A case of another operation, whose whole expectation is a host event:
    // a run that ended in the event has no value, and nothing is missing. A
    // run that left a document has nothing to be compared with.
    let exhausted = corpus_case(&corpus, "V2-RUNTIME-memory-exhausted");
    let ended = match observe(exhausted, Executor::Interpreter, Quota::Unbounded) {
        Ok(Observed::Observation(observation)) => *observation,
        other => panic!("{other:?}"),
    };
    assert_eq!(ended.document, None);
    for (document, compared) in [(None, true), (Some("void".to_owned()), false)] {
        let judged = judge(exhausted, Executor::Stepper, |_, _, _| {
            Ok(Observed::Observation(Box::new(Observation {
                document: document.clone(),
                ..ended.clone()
            })))
        });
        match judged {
            Judged::Matched => assert!(compared, "a document was not compared"),
            Judged::Failed(failure) => {
                assert!(!compared, "{failure}");
                assert!(failure.reason.contains("no `expect.result`"), "{failure}");
            }
            Judged::Unavailable(reason) => panic!("{reason}"),
        }
    }
}

/// 07 Differential execution: an executable case is one "whose program the
/// check accepts, however its run ends". A row that names another case fails
/// the runner on the stepper and on native code, whatever its cells say, and a
/// check that ended the run is a match of neither.
#[test]
fn a_row_of_a_case_that_is_not_executable_fails_the_runner() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    for id in [
        "V2-RUNTIME-run-static-error",
        "V2-RUNTIME-run-target-selection",
    ] {
        for cell in ["matched", "pending v0.0.3-m1"] {
            let (status, stdout) =
                runner(&corpus_with_cells("not-executable", id, cell, cell));
            assert_eq!(status, Some(1), "{cell}: {stdout}");
            // The case itself is met: the rows alone are wrong.
            assert!(stdout.contains(&format!("PASS {id}\n")), "{stdout}");
            for executor in executors_to_compare() {
                assert!(stdout.contains(&one_failed(executor)), "{cell}: {stdout}");
                let failure = failure_of(&stdout, id, executor);
                assert!(failure.contains("is not executable"), "{failure}");
            }
        }

        let case = corpus_case(&corpus, id);
        let native = Native::new("not-executable-judged");
        for executor in executors_to_compare() {
            let judged = judge(case, executor, |case, executor, quota| {
                native.observe(case, executor, quota)
            });
            let Judged::Failed(failure) = judged else {
                panic!("{id} on {executor}: {judged:?}")
            };
            assert!(
                failure.reason.contains("the check ended the run"),
                "{failure}"
            );
        }
        let executables = &native.executables;
        assert_eq!((executables.builds(), executables.runs()), (0, 0));
    }
}
/// 07 Differential execution: "A listed match that fails, fails the gate." Each
/// case is observed once at each quota of an executor, and every answer is
/// judged: a run that fails at the first call alone fails its executor, and no
/// call comes before the ones that are judged.
#[test]
fn every_answer_of_the_observer_is_judged() {
    let id = "V2-RUNTIME-slice-reads-twice";
    let cases = corpus_of("every-answer", id, "matched");
    let corpus = Corpus::discover(&cases).expect("the copy loads");
    let case = corpus_case(&corpus, id);
    let inventory = Inventory::parse(&format!(
        "{PARITY_HEADER}\n{id}\tmatched\tmatched\tmatched\tmatched\n"
    ))
    .expect("the inventory parses");
    let report = ConformanceRunner::new(standard_dispatcher()).run(&corpus);
    let observation = observed_on_stepper(case, Quota::Unbounded);

    let none = ExecutorCounts::default();
    let matched = ExecutorStatus::Available(ExecutorCounts { matched: 1, ..none });
    let failed = ExecutorStatus::Available(ExecutorCounts { failed: 1, ..none });
    let both = |executor| Quota::ALL.iter().map(move |&quota| (executor, quota));
    let whole = both(Executor::Stepper).chain(both(Executor::Native));
    let whole: Vec<(Executor, Quota)> = whole.collect();

    for failing in [None, Some(Executor::Stepper), Some(Executor::Native)] {
        let mut calls = Vec::new();
        let summaries = executor_reports_with(
            &corpus,
            &report,
            &inventory,
            |_| None,
            |_, executor, quota| {
                let first = calls.iter().all(|&(called, _)| called != executor);
                calls.push((executor, quota));
                if first && failing == Some(executor) {
                    return Err(HandlerError::new("the first run failed"));
                }
                Ok(Observed::Observation(Box::new(observation.clone())))
            },
        );
        for summary in &summaries[1..] {
            let fails = failing == Some(summary.executor);
            let expected = if fails { &failed } else { &matched };
            assert_eq!(&summary.status, expected, "{failing:?}: {summary}");
            assert_eq!(summary.has_failures(), fails, "{failing:?}: {summary}");
            if let [failure] = summary.failures.as_slice() {
                assert_eq!(failure.quota, Quota::Unbounded);
                assert!(failure.reason.contains("the first run failed"), "{failure}");
            }
        }
        // A failed run is the answer for its case, so nothing runs after it.
        let expected: Vec<(Executor, Quota)> = whole
            .iter()
            .copied()
            .filter(|&call| failing.is_none_or(|failing| call != (failing, Quota::One)))
            .collect();
        assert_eq!(calls, expected, "{failing:?}");
    }
}
// --- Native code -----------------------------------------------------------

/// The canonical text of the `@targetRun.v2` document `document` without its
/// last event.
fn without_last_event(document: &str) -> String {
    let mut trace = decode_target_run(None, document.as_bytes())
        .expect("a document")
        .audit_trace;
    let kept = document
        .strip_suffix(&format!("{}}}", trace::encode(&trace)))
        .expect("the trace ends the document");
    trace.events.pop().expect("a last event");
    format!("{kept}{}}}", trace::encode(&trace))
}

/// `ATK-native-quota-invariance`: each case of the slice gives the document of
/// its expectation on the linked executable at both quotas. The document of a
/// quota of one without its last event is reported with that quota and the
/// event.
#[test]
fn atk_native_quota_invariance() {
    if let Err(reason) = native_target() {
        return not_run("atk_native_quota_invariance", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Shared;
    for case in slice_cases(&corpus) {
        let id = &case.manifest().id;
        let expected = expected_target_run(case);
        for &quota in Quota::ALL {
            let observation = native.ran(case, quota);
            let document = observation.document.as_deref().expect("a document");
            assert_eq!(compare(&expected, document), Ok(None), "{id} at {quota}");
        }
        let mut quotas = Vec::new();
        let whole = judge(case, Executor::Native, |case, executor, quota| {
            quotas.push(quota);
            native.observe(case, executor, quota)
        });
        assert_eq!(whole, Judged::Matched, "{id}");
        assert_eq!(quotas, Quota::ALL, "{id}");

        let dropping = |case: &Case, executor: Executor, quota: Quota| {
            assert_eq!(executor, Executor::Native);
            let mut observation = native.ran(case, quota);
            if quota == Quota::One {
                let document = observation.document.as_deref().expect("a document");
                observation.document = Some(without_last_event(document));
            }
            Ok(Observed::Observation(Box::new(observation)))
        };
        let Judged::Failed(failure) = judge(case, Executor::Native, dropping) else {
            panic!("{id}: the dropped event is not seen")
        };
        names_the_dropped_event(&failure, case, Executor::Native);
    }
}

/// The gate's command: each case of the slice on each executor at each of its
/// quotas, one line for each run. Every document agrees with the expectation of
/// its case. On a platform with no native target the lines of native code say
/// why it did not run.
#[test]
fn slice_agrees() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Shared;
    let mut lines = BTreeMap::<Executor, usize>::new();
    let mut not_run = 0;
    let mut failures = Vec::new();
    for &executor in Executor::ALL {
        for case in slice_cases(&corpus) {
            for &quota in executor.quotas() {
                let answer = match native.observe(case, executor, quota) {
                    Ok(Observed::Observation(observation)) => {
                        match compare_observation(case, executor, quota, &observation) {
                            Ok(None) => Ok("agrees".to_owned()),
                            Ok(Some(mismatch)) => Err(mismatch.to_string()),
                            Err(error) => Err(error),
                        }
                    }
                    Ok(Observed::Missing(reason)) => {
                        not_run += 1;
                        Ok(format!("NOT RUN: {reason}"))
                    }
                    Ok(Observed::Unavailable(reason)) => Err(reason),
                    Err(error) => Err(error.to_string()),
                };
                let run = format!("{} {executor} {quota}", case.manifest().id);
                let answer = answer.unwrap_or_else(|reason| {
                    failures.push(format!("{run}: {reason}"));
                    format!("FAILED: {reason}")
                });
                uncaptured(&format!("slice_agrees: {run}: {answer}"));
                *lines.entry(executor).or_default() += 1;
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(
        lines.into_iter().collect::<Vec<_>>(),
        [
            (Executor::Interpreter, 9),
            (Executor::Stepper, 18),
            (Executor::Native, 18)
        ]
    );
    // Only a platform with no native target may leave a run out.
    assert_eq!(not_run, if native_target().is_ok() { 0 } else { 18 });
}

/// One build serves every run of a case: the nine cases at both quotas are nine
/// builds and eighteen processes, and an unavailable case is neither.
#[test]
fn one_build_per_case() {
    if let Err(reason) = native_target() {
        return not_run("one_build_per_case", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Native::new("one-build");
    for case in slice_cases(&corpus) {
        let judged = judge(case, Executor::Native, |case, executor, quota| {
            native.observe(case, executor, quota)
        });
        assert_eq!(judged, Judged::Matched, "{}", case.manifest().id);
    }
    let built = |native: &Native| {
        let directories = std::fs::read_dir(&native.directory).expect("a directory");
        (
            native.executables.builds(),
            native.executables.runs(),
            directories.count(),
        )
    };
    assert_eq!(built(&native), (9, 18, 9));

    let base = scratch_directory("one-build-unavailable");
    let unavailable =
        Corpus::discover(unavailable_root(&base)).expect("the corpus loads");
    for &quota in Quota::ALL {
        let observed = native.observe(&unavailable.cases()[0], Executor::Native, quota);
        assert!(
            matches!(observed, Ok(Observed::Unavailable(_))),
            "{quota}: {observed:?}"
        );
    }
    assert_eq!(built(&native), (9, 18, 9));
}

#[test]
fn a_wrong_limit_expectation_still_runs_native_code() {
    if let Err(reason) = native_target() {
        return not_run("a_wrong_limit_expectation_still_runs_native_code", reason);
    }
    let id = "V2-PROJECT-test-reductions-within";
    let native = Native::new("wrong-limit");
    let base = &native.directory;
    write(base, "rules.tsv", &rules(&[(id, "active")]));
    let dest = base.join("cases/PROJECT").join(id);
    copy_dir(&corpus_root().join("PROJECT").join(id), &dest);
    let manifest = std::fs::read_to_string(dest.join("case.toml")).unwrap();
    let wrong = format!(
        r#"{manifest}
[[expect.diagnostics]]
code = "@tool.limitExceeded"
level = "@error"
span = {{ start = 0, end = 0 }}
"#
    );
    write(&dest, "case.toml", &wrong);
    let corpus = Corpus::discover(base.join("cases")).unwrap();
    let result = judge(
        corpus_case(&corpus, id),
        Executor::Native,
        |case, executor, quota| native.observe(case, executor, quota),
    );
    assert!(
        matches!(&result,Judged::Failed(failure) if failure.difference.is_some()),
        "{result:?}"
    );
    assert_eq!(native.executables.runs(), 1);
}

#[test]
fn reduction_limits_are_observed_at_both_quotas() {
    check_reductions(&[
        "V2-PROJECT-test-exhausted-after-failed",
        "V2-PROJECT-test-reductions-limit",
        "V2-PROJECT-test-reductions-other-items-run",
    ]);
}

#[test]
fn world_reduction_limit_and_within_budget_control() {
    check_reductions(&[
        "V2-PROJECT-test-world-operations-charged",
        "V2-PROJECT-test-reductions-within",
    ]);
}

fn check_reductions(ids: &[&str]) {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Shared;
    for &id in ids {
        for executor in [Executor::Stepper, Executor::Native] {
            if executor == Executor::Native && native_target().is_err() {
                continue;
            }
            let answer = judge(
                corpus_case(&corpus, id),
                executor,
                |case, executor, quota| native.observe(case, executor, quota),
            );
            assert!(
                matches!(answer, Judged::Matched),
                "{id} {executor} {answer:?}"
            );
        }
    }
}

/// 06 Entry outcome: an executable "passes application codes 0 to 255 unchanged
/// and exits with one of four fixed values for its own endings", that of a failed
/// startup when a leaf stopped it. No case of the slice ends otherwise.
#[test]
fn the_status_of_a_native_run_is_the_one_of_its_ending() {
    if let Err(reason) = native_target() {
        return not_run(
            "the_status_of_a_native_run_is_the_one_of_its_ending",
            reason,
        );
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Shared;
    let mut statuses = std::collections::BTreeSet::new();
    let mut yielded = 0;
    for case in slice_cases(&corpus) {
        let id = &case.manifest().id;
        let expected = expected_target_run(case);
        let expected =
            decode_target_run(None, expected.as_bytes()).expect("the expectation");
        let status = expected.application_code.map_or_else(
            || {
                let stopped =
                    expected.startup.iter().any(|leaf| leaf.failure.is_some());
                assert!(stopped, "{id} ends in neither way");
                RuntimeEnding::FailedStartup.status()
            },
            i32::from,
        );
        let dispatched = expected.audit_trace.events.iter().any(|event| {
            matches!(event, Event::Host(host) if host.phase == trace::Phase::Entry)
        });
        for &quota in Quota::ALL {
            let process = native.ran(case, quota).process.expect("a process");
            assert_eq!(process.status, status, "{id} at {quota}");
            // A host transfer is a checkpoint (06 Native execution), so an entry
            // that dispatched yields at a quota of one, and startup that stopped
            // entered nothing.
            match (quota, process.yields) {
                (_, None) => assert_eq!(
                    status,
                    RuntimeEnding::FailedStartup.status(),
                    "{id} at {quota}"
                ),
                (Quota::Unbounded, Some(yields)) => assert_eq!(yields, 0, "{id}"),
                (Quota::One, Some(yields)) => {
                    assert!(yields > 0 || !dispatched, "{id}");
                    yielded += usize::from(yields > 0);
                }
            }
            assert!(
                process
                    .stderr
                    .lines()
                    .any(|line| line.starts_with("counters: ")),
                "{id} at {quota}: {}",
                process.stderr
            );
        }
        statuses.insert(status);
    }
    assert!(
        statuses.contains(&0)
            && statuses.contains(&RuntimeEnding::FailedStartup.status())
    );
    assert!(yielded > 0, "no run at a quota of one yielded");
}

/// 06 Entry outcome and 07 Differential execution: on Linux and macOS the four
/// statuses of the runtime are application codes too, and the ending the
/// harness records tells the two apart. Every application code, and each of the
/// runtime's endings, on both targets: the same status gives different
/// endings, and a status that is not the one of its recorded ending is refused.
#[test]
fn a_shared_status_is_told_apart_by_the_recorded_ending() {
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let refused = corpus_case(&corpus, "V2-RUNTIME-slice-required-refused");
    let refused = decode_target_run(None, expected_target_run(refused).as_bytes())
        .expect("the expectation");
    assert!(refused.startup.iter().any(|leaf| leaf.failure.is_some()));
    let recorded = |result: CommandResult, application_code, stopped: bool| {
        let mut run = refused.clone();
        if !stopped {
            run.startup.clear();
        }
        run.result = result.as_atom().to_owned();
        run.application_code = application_code;
        run
    };
    let exhausted = Some(DiagnosticCode::RuntimeMemoryExhausted);
    let failure = CommandResult::OperationalFailure;
    let endings = [
        (RuntimeEnding::DefectTrap, CommandResult::Trap, false, None),
        (RuntimeEnding::MemoryExhausted, failure, false, exhausted),
        (RuntimeEnding::FailedStartup, failure, true, None),
        (RuntimeEnding::RefusedAdmission, failure, false, None),
        (
            RuntimeEnding::RefusedAdmission,
            CommandResult::Unavailable,
            false,
            None,
        ),
    ];
    for target in StatusTarget::ALL {
        for code in 0..=u8::MAX {
            let result = if code == 0 {
                CommandResult::Ok
            } else {
                CommandResult::ProgramFailed
            };
            let run = recorded(result, Some(code), false);
            let status = i32::from(code);
            assert_eq!(ending(target, &run, status), Ok((result, None)), "{code}");
            assert!(ending(target, &run, status + 1).is_err(), "{code}");
        }
        for (own, result, stopped, event) in endings {
            let status = target.status(own);
            let run = recorded(result, None, stopped);
            assert_eq!(ending(target, &run, status), Ok((result, event)), "{own:?}");
            // The same status, of a program that returned it.
            if let Ok(code) = u8::try_from(status) {
                let returned =
                    recorded(CommandResult::ProgramFailed, Some(code), false);
                assert_eq!(
                    ending(target, &returned, status),
                    Ok((CommandResult::ProgramFailed, None)),
                    "{own:?} on {target:?}"
                );
            }
            // No status of the other target is one of this ending.
            for other in StatusTarget::ALL {
                let accepted = ending(target, &run, other.status(own)).is_ok();
                assert_eq!(accepted, other == target, "{own:?}, {other:?}");
            }
        }
    }
}

/// The standard error of a harness process that ran the fixture whole, at each
/// of [`Quota::ALL`]: it yields at a quota of one and at no other.
const COUNTED: [&str; 2] = [
    "counters: yields 0, charged 7, peak frames 4, tail transfers 1, peak live 900, \
     live 0; routines: [nexus_host 2]; dispatches: [fs.readText 4 100, \
     fs.readText 6 90]\n",
    "counters: yields 28, charged 7, peak frames 4, tail transfers 1, peak live 900, \
     live 0; routines: [nexus_host 2]; dispatches: [fs.readText 4 100, \
     fs.readText 6 90]\n",
];

/// A program that writes `output`, and `errors` to its standard error, the one
/// of the quota it is given among [`Quota::ALL`], and ends with `status`.
fn stand_in(directory: &Path, output: &str, errors: [&str; 2], status: i32) -> PathBuf {
    behaving(directory, output, errors, Behavior::Ends(status))
}

/// What a stand-in of [`behaving`] does besides writing its output and its
/// line of counters. Every behavior runs in the interpreter of the platform's
/// scripts itself, which starts no other process, so a kill of it ends every
/// writer of its pipes.
#[derive(Clone, Copy)]
enum Behavior {
    /// It ends with the status.
    Ends(i32),
    /// It floods its standard error with `rounds` copies of a mebibyte before
    /// it writes anything else, and ends with 0.
    FloodsFirst(u32),
    /// It writes all of it, then spins forever.
    Hangs,
    /// It writes all of it, then floods its standard error forever.
    FloodsForever,
}

/// A stand-in that writes `output`, and `errors` to its standard error by
/// quota, as [`stand_in`] does, and then does what `behavior` says.
fn behaving(
    directory: &Path,
    output: &str,
    errors: [&str; 2],
    behavior: Behavior,
) -> PathBuf {
    std::fs::write(directory.join("output.txt"), output).expect("the output");
    for (quota, text) in Quota::ALL.iter().zip(errors) {
        std::fs::write(directory.join(format!("{quota}.txt")), text)
            .expect("the standard error");
    }
    let mebibyte = format!("{}\r\n", "e".repeat(1022)).repeat(1024);
    std::fs::write(directory.join("flood.txt"), mebibyte).expect("the flood");
    let frame = "@type \"%~dp0output.txt\"\r\n@type \"%~dp0%~1.txt\" 1>&2\r\n";
    let flood = "@type \"%~dp0flood.txt\" 1>&2\r\n";
    let command = match behavior {
        Behavior::Ends(status) => format!("{frame}@exit /b {status}\r\n"),
        Behavior::FloodsFirst(rounds) => {
            format!("@for /L %%i in (1,1,{rounds}) do {flood}{frame}@exit /b 0\r\n")
        }
        Behavior::Hangs => format!("{frame}:spin\r\n@goto spin\r\n"),
        Behavior::FloodsForever => format!("{frame}:flood\r\n{flood}@goto flood\r\n"),
    };
    let written = Quota::ALL
        .iter()
        .zip(errors)
        .map(|(quota, text)| format!("{quota}) printf '%s' {} >&2;; ", quoted(text)));
    let written = written.collect::<String>();
    let frame = format!(
        "printf '%s' {}\ncase \"$1\" in {written}esac\n",
        quoted(output)
    );
    // A line of a kibibyte, doubled ten times.
    let mebibyte = format!(
        "x='{}\n'\nfor i in 1 2 3 4 5 6 7 8 9 10; do x=\"$x$x\"; done\n",
        "e".repeat(1023)
    );
    let flood = "printf '%s' \"$x\" >&2";
    let shell = match behavior {
        Behavior::Ends(status) => format!("{frame}exit {status}\n"),
        Behavior::FloodsFirst(rounds) => format!(
            "{mebibyte}i=0\nwhile [ $i -lt {rounds} ]; do {flood}; i=$((i+1)); done\n{frame}exit 0\n"
        ),
        Behavior::Hangs => format!("{frame}while :; do :; done\n"),
        Behavior::FloodsForever => {
            format!("{mebibyte}{frame}while :; do {flood}; done\n")
        }
    };
    script(directory, "program", &command, &shell)
}

/// 06 Native execution, "Profiles", and questions, Q7: the harness writes
/// exactly one `@targetRun.v2` document and nothing else, and the status is the
/// one of its ending. Anything else is a failure and never a match.
#[test]
fn a_malformed_output_is_a_failure() {
    if let Err(reason) = native_target() {
        return not_run("a_malformed_output_is_a_failure", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, "V2-RUNTIME-slice-reads-twice");
    let document = observed_on_stepper(case, Quota::Unbounded).document;
    let document = document.expect("a document");
    let directory = scratch_directory("stand-in");
    let judged = |output: &str, status| {
        let program = stand_in(&directory, output, COUNTED, status);
        judge(case, Executor::Native, |_, _, quota| {
            run_native(
                &program,
                b"{format: @hostWorld.v2}",
                quota,
                DEFAULT_DEADLINE,
            )
            .map(|observation| Observed::Observation(Box::new(observation)))
        })
    };

    assert_eq!(judged(&format!("{document}\n"), 0), Judged::Matched);
    let half = document.len() / 2;
    let cut = document.get(..half).expect("a half").trim_end_matches('}');
    let cut = format!("{cut}\n");
    let none = "the executable wrote no document";
    let other = "the standard output is not one document on one line";
    for (output, status, reason) in [
        (String::new(), 0, none),
        (format!("{document}\n{document}\n"), 0, other),
        (format!("{document}\nx"), 0, other),
        (format!("{document}x\n"), 0, other),
        (format!("{document} \n"), 0, other),
        (document.clone(), 0, other),
        // A frame cut in the middle of its document, and ended with a line feed
        // that no document ends with.
        (cut, 0, other),
        (
            format!("{document}{document}\n"),
            0,
            "is not a valid target run observation",
        ),
        (
            format!("{document}\n"),
            3,
            "the status is 3, and that of the document's ending is [0]",
        ),
    ] {
        let Judged::Failed(failure) = judged(&output, status) else {
            panic!("no failure for `{reason}`: {output}")
        };
        assert_eq!(failure.case_id, case.manifest().id);
        assert_eq!(failure.executor, Executor::Native);
        assert_eq!(failure.quota, Quota::Unbounded);
        assert!(failure.reason.contains(reason), "{reason}: {failure}");
    }
    std::fs::remove_dir_all(&directory).expect("the stand-in is removed");

    // No process at all is a failure too.
    let absent = directory.join("absent.exe");
    let error = run_native(&absent, b"", Quota::One, DEFAULT_DEADLINE)
        .expect_err("no such program");
    assert!(error.to_string().contains("did not run"), "{error}");
}

/// The deadline a test gives a stand-in that hangs.
const SHORT: Duration = Duration::from_secs(2);
/// A deadline for children that end by themselves, roomy enough for a busy machine.
const ROOMY: Duration = Duration::from_secs(600);

/// 07 Differential execution, "A memory or tool limit is recorded, and is never
/// a portable threshold or a proof of termination", and the M1 decision that
/// the process deadline diagnoses the test infrastructure. Real launched
/// processes, in order: one that writes the document and the counters of a
/// match and then hangs, one that floods its standard error forever after
/// them, one that floods it before them, one that cuts its line of counters,
/// and a healthy one. A process that does not end fails its comparison at the
/// deadline whatever it wrote, it is killed and reaped (its directory can be
/// removed), and the next process matches.
#[test]
fn a_wedged_child_fails_its_comparison_and_the_next_matches() {
    if let Err(reason) = native_target() {
        return not_run(
            "a_wedged_child_fails_its_comparison_and_the_next_matches",
            reason,
        );
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, "V2-RUNTIME-slice-reads-twice");
    let document = observed_on_stepper(case, Quota::Unbounded).document;
    let output = format!("{}\n", document.expect("a document"));
    let judged = |label: &str, errors: [&str; 2], behavior, deadline| {
        let directory = scratch_directory(label);
        let program = behaving(&directory, &output, errors, behavior);
        let started = Instant::now();
        let judged = judge(case, Executor::Native, |_, _, quota| {
            run_native(&program, b"{format: @hostWorld.v2}", quota, deadline)
                .map(|observation| Observed::Observation(Box::new(observation)))
        });
        let took = started.elapsed();
        // Killed and reaped: nothing holds the program or its files.
        std::fs::remove_dir_all(&directory).expect("the stand-in is removed");
        (judged, took)
    };
    let wedged = |label, behavior| {
        let (judged, took) = judged(label, COUNTED, behavior, SHORT);
        let Judged::Failed(failure) = judged else {
            panic!("{label}: a process that did not end matched: {judged:?}")
        };
        assert_eq!(failure.executor, Executor::Native, "{label}");
        assert_eq!(failure.quota, Quota::Unbounded, "{label}");
        assert!(
            failure
                .reason
                .contains("did not end within its deadline of 2000 ms and was killed"),
            "{label}: {failure}"
        );
        // One quota ran and failed; the judgment stops at the first failure.
        assert!(took >= SHORT, "{label}: killed early, {took:?}");
        assert!(took < SHORT * 10, "{label}: {took:?}");
    };

    wedged("hangs", Behavior::Hangs);
    wedged("floods-forever", Behavior::FloodsForever);
    let (flooded, _) =
        judged("floods-first", COUNTED, Behavior::FloodsFirst(16), ROOMY);
    assert_eq!(
        flooded,
        Judged::Matched,
        "sixteen mebibytes of standard error"
    );
    let cut = COUNTED.map(|line| line.strip_suffix('\n').expect("a whole line"));
    let (judged_cut, _) = judged("cut", cut, Behavior::Ends(0), ROOMY);
    let Judged::Failed(failure) = judged_cut else {
        panic!("a cut line of counters matched: {judged_cut:?}")
    };
    assert!(
        failure.reason.contains("the line of counters is cut"),
        "{failure}"
    );
    let (healthy, _) = judged("healthy", COUNTED, Behavior::Ends(0), DEFAULT_DEADLINE);
    assert_eq!(healthy, Judged::Matched);
}

/// [`Executables`] gives each process of a case its deadline, which a runner
/// sets and which defaults to the one of a bounded run.
#[test]
fn the_executables_carry_the_deadline_of_their_processes() {
    let executables = Executables::new(PathBuf::new());
    assert_eq!(executables.deadline(), DEFAULT_DEADLINE);
    assert_eq!(executables.with_deadline(SHORT).deadline(), SHORT);
}

/// `ATK-parity-matched-must-match`, 07 Differential execution: "A listed match
/// that fails, fails the gate." An unavailable case marked `matched`, and a case of
/// the slice marked `matched` whose expectation has another event, each fail
/// the runner by case, executor, and difference. The case itself, marked
/// `matched`, passes.
#[test]
fn atk_parity_matched_must_match() {
    if let Err(reason) = native_target() {
        return not_run("atk_parity_matched_must_match", reason);
    }
    let cases = unavailable_with_cells(
        "native-refused-matched",
        "pending v0.0.3-m1",
        "matched",
    );
    let (status, stdout) = runner(&cases);
    assert_eq!(status, Some(1), "{stdout}");
    let failure = failure_of(&stdout, UNAVAILABLE_ROOT, Executor::Native);
    assert!(failure.contains("marked matched"), "{failure}");
    assert!(failure.contains(NOT_OBSERVED), "{failure}");
    assert!(
        stdout.contains("native: 0 matched, 0 pending, 0 unavailable, 1 failed"),
        "{stdout}"
    );
    // Nothing else of that run failed, so the status is native code's.
    assert_eq!(stdout.matches("DIFF FAIL ").count(), 1, "{stdout}");

    let id = "V2-RUNTIME-slice-reads-twice";
    let cases = corpus_with_cells("native-matched", id, "matched", "matched");
    let (status, stdout) = runner(&cases);
    assert_eq!(status, Some(0), "{stdout}");
    assert!(
        stdout.contains("native: 1 matched, 0 pending, 0 unavailable, 0 failed"),
        "{stdout}"
    );

    let path = cases.join("RUNTIME").join(id).join("target-run.vibon");
    let text = std::fs::read_to_string(&path).expect("the expectation reads");
    let altered = text.replacen("value: \"hello\"", "value: \"goodbye\"", 1);
    assert_ne!(altered, text);
    std::fs::write(&path, altered).expect("the copy is written");
    let (status, stdout) = runner(&cases);
    assert_eq!(status, Some(1), "{stdout}");
    let failure = failure_of(&stdout, id, Executor::Native);
    assert!(
        failure.contains(
            "first difference at auditTrace.events[3].result.payload.value: \
             expected \"goodbye\", observed \"hello\""
        ),
        "{failure}"
    );
    assert!(
        stdout.contains("native: 0 matched, 0 pending, 0 unavailable, 1 failed"),
        "{stdout}"
    );
}

/// Every row of the parity inventory on native code is a match or a refusal,
/// and the cell of this host's column says which: a match left `pending` is a
/// wrong cell, as a refusal marked `matched` is.
#[test]
fn every_host_cell_says_what_native_code_did() {
    if let Err(reason) = native_target() {
        return not_run("every_host_cell_says_what_native_code_did", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let text = std::fs::read_to_string(parity_path()).expect("the inventory reads");
    let inventory = Inventory::parse(&text).expect("the inventory parses");
    let judged = judged_in_sweep(&corpus, Executor::Native);

    let failures: Vec<String> = judged
        .iter()
        .filter_map(|(_, answer)| match answer {
            Judged::Failed(failure) => Some(failure.to_string()),
            Judged::Matched | Judged::Unavailable(_) => None,
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    let host = Column::host().expect("a native target has a column");
    assert_eq!(wrong_cells(&inventory, host, &judged), []);

    let id = "V2-RUNTIME-slice-reads-twice";
    let owner = pending_owner(id, host);
    let pending = with_cell(&text, id, host, &format!("pending {owner}"));
    let pending = Inventory::parse(&pending).expect("the copy parses");
    let named = |wrong| [(id.to_owned(), host, wrong)];
    assert_eq!(wrong_cells(&pending, host, &judged), named(Wrong::Stale));
    assert_eq!(
        wrong_cells(&inventory, host, &[refusal_of(id)]),
        named(Wrong::Refused)
    );
}

/// On a platform with a native target, a machine without the linker or without
/// the archive fails the case and names what is absent: neither is a refusal of
/// the program, and neither is a missing executor.
#[test]
fn a_build_without_its_tools_is_a_failure() {
    if let Err(reason) = native_target() {
        return not_run("a_build_without_its_tools_is_a_failure", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let case = corpus_case(&corpus, "V2-RUNTIME-slice-reads-twice");
    let directory = scratch_directory("no-tools");
    let harness = || archive(ArchiveProfile::Harness);
    let no_linker = Executables::with_tools(directory.clone(), no_link_tools, harness)
        .without_cache();
    let no_archive =
        Executables::with_tools(directory.clone(), LinkTools::from_machine, || {
            Err(ArchiveProfile::Harness.build_command())
        })
        .without_cache();
    let gone =
        Executables::with_tools(directory.clone(), LinkTools::from_machine, || {
            Ok(PathBuf::from("no-such-archive"))
        })
        .without_cache();
    for (executables, named) in [
        (no_linker, "@tool.missingLinkTool"),
        (no_archive, "-p vibra-nexus-bridge --features harness"),
        (gone, "@tool.buildFileFailed"),
    ] {
        let judged = judge(case, Executor::Native, |case, executor, quota| {
            differential::observe(case, executor, quota, &executables)
        });
        let Judged::Failed(failure) = judged else {
            panic!("no failure for {named}: {judged:?}")
        };
        assert!(failure.reason.contains(named), "{named}: {failure}");
        assert_eq!((executables.builds(), executables.runs()), (0, 0));
    }
    std::fs::remove_dir_all(&directory).expect("the directory is removed");
}

/// Two runners at one time build in two directories, and each removes its own,
/// after a run that passed and after one that failed.
#[test]
fn each_runner_removes_a_directory_of_its_own() {
    let id = "V2-RUNTIME-slice-reads-twice";
    let passes = corpus_of("runner-directory", id, "matched");
    let fails = unavailable_with_cells(
        "runner-directory-failed",
        "matched",
        "pending v0.0.3-m1",
    );
    let temporary = scratch_directory("runner-temporary");
    let runs = [&passes, &passes, &fails].map(|cases| {
        Command::new(env!("CARGO_BIN_EXE_vibra-conformance"))
            .args(["--root".as_ref(), cases.as_os_str()])
            .env("TMP", &temporary)
            .env("TEMP", &temporary)
            .env("TMPDIR", &temporary)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("the runner starts")
    });
    let statuses = runs.map(|run| {
        let output = run.wait_with_output().expect("the runner ends");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(!stderr.contains("cannot remove"), "{stderr}");
        output.status.code()
    });
    assert_eq!(statuses, [Some(0), Some(0), Some(1)]);
    let left = std::fs::read_dir(&temporary)
        .expect("the directory")
        .count();
    assert_eq!(left, 0, "a runner left its directory");
}

#[test]
fn a_model_held_in_a_module_value_matches_once_its_assertion_lowers() {
    let corpus = Corpus::discover(corpus_root()).unwrap();
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-GRANT-module-value-holds-model")
        .unwrap();
    // Step 45 lowers its `assert.equal` over `Result(Str FsError)`.
    let judged = judge(case, Executor::Stepper, observe);
    assert!(matches!(judged, Judged::Matched), "{judged:?}");
}

#[test]
fn a_closure_and_a_direct_caller_share_one_initializer_in_the_lowered_program() {
    let corpus = Corpus::discover(corpus_root()).unwrap();
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-RUNTIME-module-value-closure")
        .unwrap();
    let source = case.read_file("main.vib").unwrap();
    let format = |text: &str| {
        let parsed = vibra_syntax::parse(
            vibra_syntax::DocumentMode::Source,
            None,
            text.as_bytes(),
        );
        vibra_fmt::format_document(&parsed).expect("source formats")
    };
    let once = format(&source);
    assert_eq!(format(&once), once);
    assert_eq!(once, source, "the closure case is in canonical format");
    let (_, Some(checked)) =
        vibra_types::interpret_program("main.vib", &source, "@app.main.main").unwrap()
    else {
        panic!("the closure case checks")
    };
    let program = vibra_lower::lower(&checked).unwrap();
    assert_eq!(program.globals.len(), 1);
    let mut reads = 0;
    for function in &program.functions {
        for block in &function.blocks {
            if let vibra_exec::Terminator::Global { global, .. } = block.term {
                assert_eq!(global, vibra_exec::GlobalId(0));
                reads += 1;
            }
        }
    }
    assert_eq!(reads, 2, "{program}");
}

#[test]
fn two_imports_share_one_initializer_in_the_lowered_program() {
    let corpus = Corpus::discover(corpus_root()).unwrap();
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-RUNTIME-module-value-diamond")
        .unwrap();
    let target = prepared(case);
    let program = vibra_lower::lower_with_leaves(&target.program, &["@out"]).unwrap();
    // Each reader, common.message and the forward declaration have one
    // initializer each. Only common.message has two incoming reads.
    assert_eq!(program.globals.len(), 4);
    let mut reads = vec![0; program.globals.len()];
    for function in &program.functions {
        for block in &function.blocks {
            if let vibra_exec::Terminator::Global { global, .. } = block.term {
                reads[global.index()] += 1;
            }
        }
    }
    reads.sort_unstable();
    assert_eq!(reads, [1, 1, 1, 2]);
    for quota in Quota::ALL {
        let observation = observed_on_stepper(case, *quota);
        assert_eq!(
            compare(
                &expected_target_run(case),
                observation.document.as_deref().unwrap()
            ),
            Ok(None)
        );
    }
}

#[test]
fn clock_and_random_worlds() {
    if let Err(reason) = native_target() {
        return not_run("clock_and_random_worlds", reason);
    }
    let corpus = Corpus::discover(corpus_root()).expect("corpus loads");
    let native = Shared;
    for id in [
        "V2-RUNTIME-clock-random",
        "V2-GRANT-test-clock-steps",
        "V2-GRANT-test-clock-overflow",
        "V2-GRANT-test-random-vector",
        "V2-RUNTIME-root-ordinals",
        "V2-RUNTIME-invocation-gaps",
    ] {
        let case = corpus_case(&corpus, id);
        for &executor in Executor::ALL {
            let answer = judge(case, executor, |case, executor, quota| {
                native.observe(case, executor, quota)
            });
            println!("{id} {executor} {answer:?}");
            if id == "V2-RUNTIME-clock-random" || executor == Executor::Interpreter {
                assert_eq!(answer, Judged::Matched, "{id} {executor}");
            } else {
                assert!(!matches!(answer, Judged::Failed(_)));
            }
        }
    }
}

/// Execute the static provider table unchanged. Both directory selectors
/// make an earlier name ready ahead of the remaining independent leaves.
#[test]
fn startup_matrix() {
    let corpus = Corpus::discover(corpus_root()).unwrap();
    let target = prepared(corpus_case(&corpus, "V2-GRANT-binding-each-provider"));
    let input = br#"{format: @hostWorld.v2 directories: ["/data" "/arg" "/home"] args: ["/arg"] env: ["HOME": "/home"]}"#;
    let world = decode_world(None, input).unwrap();
    let check = |document: &str| {
        let run = decode_target_run(None, document.as_bytes()).unwrap();
        assert_eq!(run.application_code, Some(0), "{:?}", run.startup);
        assert!(run.stdout.is_empty() && run.stderr.is_empty());
        let names = run
            .startup
            .iter()
            .map(|leaf| {
                assert_eq!(leaf.status, "@released");
                leaf.binding.as_str()
            })
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "@dirReadBytes",
                "@dirStat",
                "@dirWriteBytes",
                "@dirWriteText",
                "@envReadArgs",
                "@dirReadText",
                "@envReadVar",
                "@dirList",
                "@monotonicClock",
                "@randomBytes",
                "@stderrBytes",
                "@stderrText",
                "@stdinBytes",
                "@stdinText",
                "@stdoutBytes",
                "@stdoutText",
                "@wallClock",
            ]
        );
        let events = &run.audit_trace.events;
        assert_eq!(events.len(), 19);
        let mut reads = Vec::new();
        for (index, event) in events.iter().enumerate() {
            if let Event::Host(read) = event {
                assert_eq!(read.phase, trace::Phase::Startup);
                assert!(read.parent.is_none() && read.origin.is_none());
                reads.push((index, read.invocation, read.op.symbol()));
            }
        }
        assert_eq!(reads, [(5, 1, "env.readArgs"), (8, 2, "env.readVar")]);
    };
    let reference = target
        .run_with(
            &mut WorldDriver::new(&world),
            &mut target.interpreter(MemoryBudget::DEFAULT),
            streams,
        )
        .document();
    check(&reference);
    for &quota in Quota::ALL {
        let (outcome, dispatches) = run_stepper(
            &target,
            &mut WorldDriver::new(&world),
            quota,
            MemoryBudget::DEFAULT,
            streams,
        )
        .unwrap();
        assert!(dispatches.is_empty());
        check(&outcome.document());
        assert_eq!(compare(&reference, &outcome.document()), Ok(None));
    }
    let triple = match native_target() {
        Ok(native) => native.triple().to_owned(),
        Err(reason) => return not_run("startup_matrix", reason),
    };
    let native = Native::new("startup-matrix");
    let options = vibra_build::BuildOptions {
        triple,
        toolchain: LinkTools::from_machine().unwrap(),
        archive: archive(ArchiveProfile::Harness).unwrap(),
        profile: ArchiveProfile::Harness,
        work_dir: native.directory.join("work"),
        output: native.directory.join("program.exe"),
    };
    let built = vibra_build::build_target(&target, &options).unwrap();
    for &quota in Quota::ALL {
        let seen =
            run_native(&built.executable, input, quota, DEFAULT_DEADLINE).unwrap();
        let process = seen.process.unwrap();
        let counted = differential::counters(&process.stderr).unwrap();
        assert!(counted.entry.is_some(), "the entry must run");
        assert!(counted.dispatches.is_empty());
        let document = seen.document.unwrap();
        check(&document);
        assert_eq!(compare(&reference, &document), Ok(None));
    }
}
