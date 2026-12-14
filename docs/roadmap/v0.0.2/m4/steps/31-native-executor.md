# Step 31: native-executor

Kind: vertical. The differential harness drives its third executor: a
case's target is built against the `harness` archive, the executable is
run with the case's world on standard input at each quota, and the
document it writes is compared, by the one comparison of step 04, with
the same expectation the interpreter and the stepper met.
Depends on: 30.
Crates: `vibra-conformance`, `conformance`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q1, Q7, Q19, Q20;
  [architecture](../architecture.md) section 4 and rows I21, I28;
  [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  steps 23, 26, 27, and 30's guides.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-build/src/pipeline.rs` | `pub fn build_target(` | builds the executable of a prepared target |
| `crates/vibra-build/src/pipeline.rs:19` | `pub struct BuildOptions {` | the harness archive and a work directory per case |
| `crates/vibra-nexus-bridge/src/harness.rs:349` | `pub unsafe fn launch_harness(` | the profile the executable runs |
| `crates/vibra-conformance/src/runner.rs:104` | `pub fn profile_counts(&self) -> Vec<(ConformanceProfile, ProfileCounts)> {` | the counts beside the executor lines |

## Files owned

- `crates/vibra-conformance/src/differential.rs`
- `crates/vibra-conformance/src/bin/conformance.rs`
- `crates/vibra-conformance/tests/it/differential.rs`
- `conformance/native-parity.tsv`

## Ordered tasks

1. The native arm of `observe`: `native_target()`, whose reason answers
   `Missing`; `build_target` into a work directory of the test's own,
   once per case; the executable run once per quota with a new copy of
   the world's bytes on standard input and the quota as its argument; the
   bytes of standard output. A build refusal answers `Unavailable` with
   the form's name. Invariant: the process's status and standard error
   are kept beside the document: the status must be the one Q9's table
   gives the document's ending, and the dispatches of the counters line
   are read by step 32; a process that writes nothing is a failure, never
   an empty match.
2. The driver compares every case whose cell for this platform is
   `matched`, at both quotas, under the rules of step 30 for a pending
   cell. The cases matched on the stepper become `matched` in the
   `windows` column; `linux` and `macos` stay pending with their
   owner.
3. The runner's `native` line: on Windows the counts; elsewhere
   `native: missing` with the reason. A failed match makes the runner's
   status non-zero.
4. The gate's command is one test, `differential::slice_agrees`, which
   runs the nine cases on each executor at `Executor::quotas`, the
   interpreter once and the other two at both quotas, and prints one
   line per run: 45 lines.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a cell of the platform | `matched` that matches; against: `matched` on a case the build refuses, `matched` whose document differs in one event |
| the process | a document on standard output; against: no output, two documents, a document followed by a byte |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-quota-invariance` | negative | the nine fixture cases on the linked executable at both quotas; then the comparison given a document with its last event removed | each document equals the expectation at both quotas; the altered one is reported with the executor, the quota, and the first difference | 07: "Every stepper and native case runs with an unbounded scheduler quota and with a quota of one. The observations MUST agree. Equal step counts between engines are not required." |
| `ATK-parity-matched-must-match` | negative | a copy of the inventory that marks one refused case `matched` for this platform, and one that marks a fixture case `matched` with its expectation altered in a copy of the case | both reported as failed by case, executor, and first difference; the runner's status is non-zero | 07: "A listed match that fails, fails the gate." |
| the slice agrees | positive | `differential::slice_agrees` | 45 lines, nine for the interpreter and eighteen for each of the stepper and native code: every document agrees with its expectation, on Windows; elsewhere the eighteen native lines read `NOT RUN: no native target on this platform` and the others pass | M4 README, "Exit evidence" |
| the status is the ending's | positive | each native run of the nine cases | the process status is the one Q9's table gives the document's result and code | questions, Q9 |
| a malformed output is a failure | negative | the three negative positions of the process, through a stand-in executable the test writes | each reported as failed, none as matched | questions, Q7 |
| one build per case | positive | the build count of a run over the nine cases | nine builds, eighteen runs | architecture, section 6 |

## Diagnostics and schema changes

None. The runner prints one more line.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
```

Read: all exit 0. On Windows the runner prints `native:` with at least
the nine fixture cases matched and none failed. On Linux and macOS it
prints `native: missing` with the reason, and the native lines of
`slice_agrees` print `NOT RUN: no native target on this platform`.

## Stays unavailable

On native code, every case the lowering refuses and the operations
`interpret` and `workspaceTest`; native code on Linux and macOS.

## Excluded

Changing an expectation; comparing counters, statuses, or standard error.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed.
- [ ] The report pastes the output of `slice_agrees` on Windows, and its
      wall time and peak memory.
- [ ] The validation commands exit 0 on Windows, and on Linux or macOS
      with the reason lines.
