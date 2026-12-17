# Step 04: harness-seam

Kind: infrastructure. The comparison harness exists before the executors
it compares: the list of executors and quotas, the comparison of an
observation with a case's expectation, the parity inventory with its
reader and its completeness test, and the M4 data table of the coverage
audit. Only the interpreter is driven; the stepper and native code answer
"missing" with a reason until steps 30 and 31.
Depends on: 01.
Crates: `vibra-conformance`, `conformance`.

## Prerequisites

- Read: [architecture](../architecture.md) section 4 and rows I19, I20,
  I28; [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  [07 Conformance profiles](../../../../spec/07-diagnostics-and-conformance.md#conformance-profiles);
  [questions](../spec-questions.md) Q1, Q5, Q20.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/src/workspace_run.rs:33` | `pub struct WorkspaceRunHandler` | how a case becomes a run under its world |
| `crates/vibra-conformance/src/runner.rs:104` | `pub fn profile_counts` | the counts the executor lines stand beside |
| `crates/vibra-conformance/src/runner.rs:412` | `"targetRun" => same_document(` | the runner's comparison of a `targetRun`, which becomes one function the harness calls too |
| `crates/vibra-conformance/src/runner.rs:457` | `fn without_failure_messages(document: &[u8]) -> Vec<u8> {` | the one projection: chapter 06 places a failure's message outside the contract |
| `crates/vibra-conformance/src/bin/conformance.rs:44` | `for (profile, counts) in report.profile_counts() {` | where the lines are printed |
| `crates/vibra-conformance/tests/it/coverage.rs:39` | `mod m3;` | the M4 table is declared beside it |
| `crates/vibra-conformance/tests/it/coverage/m3.rs:1` | `//!` | the model of a milestone's data table |
| `crates/vibra-conformance/tests/it/coverage.rs:313` | `pub(super) fn audit(milestone: &Milestone) -> Findings {` | the one audit engine |
| `crates/vibra-cli/tests/it/endings.rs:1` | `//!` | the model of a table bound to the code's own list |

Proposed: `vibra_conformance::differential::{Executor, Quota, Observed,
observe, compare}`; `vibra_conformance::runner::same_observation`;
`vibra_conformance::parity::{Inventory, Cell, read}`;
`conformance/native-parity.tsv`; `tests/it/coverage/m4.rs`;
`tests/it/differential.rs`.

## Files owned

- `crates/vibra-conformance/src/differential.rs`
- `crates/vibra-conformance/src/parity.rs`
- `crates/vibra-conformance/src/runner.rs`
- `crates/vibra-conformance/src/lib.rs`
- `crates/vibra-conformance/src/bin/conformance.rs`
- `crates/vibra-conformance/tests/it/main.rs`
- `crates/vibra-conformance/tests/it/differential.rs`
- `crates/vibra-conformance/tests/it/coverage.rs`
- `crates/vibra-conformance/tests/it/coverage/m4.rs`
- `conformance/native-parity.tsv`

## Ordered tasks

1. `Executor::ALL` is the interpreter, the stepper, and native, in that
   order; `Quota::ALL` is unbounded and one; `Executor::quotas` answers
   the quotas an executor is run at: one entry for the interpreter, which
   has no scheduler, and `Quota::ALL` for the other two. `observe(case,
   executor, quota)` answers `Observed::Observation(Box<Observation>)`
   (verdict, optional host event, diagnostics, and optional document),
   `Observed::Unavailable(reason)` for a program the executor refuses, or
   `Observed::Missing(reason)` for an executor that does not exist here.
   The interpreter's arm runs the case under its world, once. Invariant:
   the function writes nothing under the corpus root.
2. `runner::same_observation`: the comparison the runner makes of a
   `targetRun`, as one function: the two documents decoded and validated
   under the `@targetRun.v2` and `@auditTrace.v2` schemas, only the
   `message` text of each valid `@startup` event's `failure` record set
   aside, and the decoded values compared. The runner's arm calls it.
   `compare(expected, observed)` calls it too, and on a difference answers
   the path of the first field that differs and both decoded canonical
   values, found by walking the two decoded values together.
   Invariant: there is one comparison, the walk is iterative, and it
   reports a difference exactly when `same_observation` is false.
3. `parity`: the reader of `conformance/native-parity.tsv` (a header line,
   then `case`, `stepper`, `windows`, `linux`, `macos`, tab-separated, each
   cell `matched` or `pending <owner>`), rejecting a duplicate case, an
   unknown cell, and a `pending` without an owner. The file is written
   with one row per executable case (questions, Q23), its pending owners
   derived by `parity::pending_owner`: `pending v0.0.2-m4` for the nine
   `V2-RUNTIME-slice-*` cases and `pending v0.0.3-m1` for every other case
   on the stepper and Windows, and `pending v0.0.3-m2` for Linux and macOS.
4. The runner prints, after its profile lines, any differential mismatch
   (naming the case, executor, quota, and first difference or error) and
   one line per executor of `nativeV1` with the counts of matched, pending,
   and failed rows, and `missing` with the reason for an executor `observe`
   reports missing. A pending or missing executor leaves the process status
   unchanged; a failed match makes it non-zero.
5. `coverage/m4.rs`: the `Milestone` value of M4 for the audit engine: the
   owner-table rows that name an M4 step, the codes the table gives to
   M4, and the authority document
   `docs/roadmap/v0.0.2/m4/architecture.md` with its rows. A row is owed
   once the step table of the milestone's README marks its step `landed`,
   so no step edits this file to register its rows; an `ATK-` id is met
   as the engine reads one, by a test function named after it
   (`ATK-launch-sequence-single` is `atk_launch_sequence_single` or a name
   that extends it), a `V2-` id by a case of the corpus. Invariant: the
   audit fails when a landed step's row has no test or case, and reports
   every gap at once.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the inventory is the corpus | every executable case present; against: a case added without a row, a row for a case that is gone, a refuted case listed |
| a difference is located | equal documents; two layouts of one value; two failures that differ only in `message`; against: a differing scalar, a missing field, an extra event, a different order of events, a failure with another `code` |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-parity-inventory-complete` | negative | the file against the corpus; then with one row removed, one added, and one refuted case listed | complete as checked in; each change reported by its case | 07: "The parity inventory lists every executable case once, with its owner." |
| `ATK-differential-first-difference` | negative | an expectation and a copy with one event's `op` changed, one field removed, two events swapped | each reported with the executor, the quota, and the path of the first difference | 07: "A mismatch names the executor and the first difference." |
| `ATK-differential-no-regeneration` | negative | the parity inventory check and differential driver run over a complete read-only copy of the corpus across all eligible operations, checking permission changes; a scan of `differential.rs`, `parity.rs`, and `observation.rs` for a write to a file | the run succeeds with identical before/after paths and bytes; permission errors fail; the scan finds no write | 07: "Expected results are never regenerated from native or stepper output to make a failure pass." |
| the interpreter column | positive | every `workspaceRun` case through `observe` and `compare`, V2-RUNTIME-run-required-refused among them | each agrees with its expectation, the one whose expectation holds a message no executor writes included | 06: "conformance compares the record by its fields and its `code` only" |
| one comparison | positive | pairs of documents, equal and different in each position, through the runner's arm and through `compare` | the two answer alike on every pair | questions, Q1 |
| the interpreter is run once | positive | `Executor::quotas` over `Executor::ALL` | one entry for the interpreter, two for each other | questions, Q11 |
| a missing executor is reported | positive | `observe` for the stepper and for native | `Missing` with a reason; the runner prints `missing` | 07: "a missing executor is reported missing" |
| the lists are the code's own | positive | the runner's lines against `Executor::ALL` | one line per element, in order | architecture, section 4 |
| the M4 audit reports gaps | negative | the M4 table with one invented row | exactly that row reported | execution model, "Definition of done for a step" |

## Diagnostics and schema changes

None. `conformance/native-parity.tsv` is new; chapter 07 names it by the
ruling of Q5, which step 01 writes.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; the runner prints `stepper: missing` and `native:
missing`, each with its reason. Platforms: the three, every row.

## Stays unavailable

The stepper and native executors.

## Excluded

Driving the stepper (30) or an executable (31); the gap inventory (33);
any change of a case.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed, and the report says how.
- [ ] The report gives the number of rows of the inventory by operation.
- [ ] The validation commands exit 0.
