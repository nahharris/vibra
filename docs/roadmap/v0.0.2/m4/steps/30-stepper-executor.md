# Step 30: stepper-executor

Kind: vertical. The differential harness drives its second executor: a
case's target is prepared, lowered, verified, and run on the stepper
through the launch sequence, under the case's world, at a quota of one and
unbounded, and the document is compared with the case's one expectation.
Depends on: 29.
Crates: `vibra-conformance`, `conformance`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q1, Q11, Q20;
  [architecture](../architecture.md) section 4 and rows I21, I22;
  [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  "Scheduling"; step 04's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-conformance/src/workspace_run.rs:33` | `pub struct WorkspaceRunHandler` | how a case's tree, project, and world are read |
| `crates/vibra-workspace/src/run.rs:300` | `pub fn run_target_on<D: Driver>(` | the interpreter's run on a driver; `run_with` (step 03) is its general form |
| `crates/vibra-host/src/world.rs:1004` | `pub struct WorldDriver {` | a fresh world per executor and quota |
| `crates/vibra-nexus-eval/src/lib.rs:78` | `pub struct Evaluator<'p> {` | the stepper |
| `crates/vibra-exec/src/verify.rs:174` | `pub fn verified(program: &Program) -> Result<Verified<'_>, VerifyError> {` | nothing unverified is stepped |
| `crates/vibra-conformance/src/bin/conformance.rs:44` | `for (profile, counts) in report.profile_counts() {` | the runner's executor lines, from step 04 |

## Files owned

- `crates/vibra-conformance/src/differential.rs`
- `crates/vibra-conformance/src/bin/conformance.rs`
- `crates/vibra-conformance/tests/it/differential.rs`
- `conformance/native-parity.tsv`

## Ordered tasks

1. The stepper's arm of `observe`: `prepare_target`; `lower`, where a
   refusal answers `Unavailable` with the form's name; `verified`; an
   `Evaluator`; `run_with` on a new world driver with `Run` at the quota
   and the memory profile's limit, under `Watched`; the document, and the
   recorded dispatches beside it. Invariant: each call
   builds its own world from the case's bytes; nothing is shared between
   two runs.
2. The driver compares every case whose stepper cell is `matched` at
   both quotas, and requires `Unavailable` or a match for a `pending`
   one: a pending case that lowers and does not match is reported as a
   failure of lowering, not left pending, and one that matches fails the
   inventory's test until its cell says `matched`. The stepper arm runs
   `workspaceRun` cases; the other two operations answer `Unavailable`
   with the operation's name. The nine fixture cases, and any other case
   the slice already covers, become `matched` in the stepper column.
3. The runner's `stepper` line counts matched, pending, unavailable, and
   failed cases, and a failed one makes the runner's status non-zero.
4. A trap row outside the corpus: a fixture program run by the
   interpreter and by the stepper on a driver of the test that answers
   the read with a value of the wrong type.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a quota | unbounded and one, on each fixture case; against: an executor made to drop the last event at a quota of one in a copy |
| a cell | `matched` that matches; `pending` that is refused; against: `matched` that differs, `pending` that lowers and differs |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-stepper-quota-invariance` | negative | the nine fixture cases on the stepper at both quotas; then a copy of the stepper's arm that drops the last event at a quota of one | each document equals the expectation at both quotas; the copy is reported with the quota and the first difference | 06: "The executable corpus is run both with an unrestricted scheduling quota and with a quota of one. Results, traps and their origins, typed outcomes, and the order of completed events MUST agree." |
| `ATK-native-trap-origin` | negative | the trap row of task 4, on the interpreter once and on the stepper at both quotas | the same trap code and the same origin record in the three documents; the origin is the `await`'s span | 06: "The observation holds the exact trap code and the source origin record, or no origin when none is known, and every executor MUST agree on them." |
| the whole corpus is classified | positive | every row of the parity inventory through the stepper | matched, or unavailable with a form of the lowering's refusal list; none failed | 07: "Every admitted source form lowers, verifies, and emits completely, or the profile fails. A program is never partly executed." |
| fresh worlds | positive | one case run twice in one process, in both orders of executor | equal documents; the world's counters start at zero each time | 07: "Each required executor runs it in its own fresh, equivalent world." |
| a failed match fails the runner | negative | a copy of the inventory that marks an unavailable case `matched` | the runner's status is non-zero and names the case | 07: "A listed match that fails, fails the gate." |

## Diagnostics and schema changes

None. The runner prints one more line.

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

Read: all exit 0; the runner prints `stepper:` with at least the nine
fixture cases matched and none failed, and `native: missing`. Platforms:
the three, every row.

## Stays unavailable

The native executor (31).

## Excluded

Changing an expectation; lowering a form to make a pending case match.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed.
- [ ] The report pastes the runner's lines and the count of unavailable
      cases by refused form.
- [ ] The validation commands exit 0.
