# Step 32: submission-evidence

Kind: evidence. The evidence that no host operation is submitted twice,
at any quota, on any executor: the dispatches `Watched` records at the
boundary between each entry and the broker, the exact invocation limit of
the fixture, and the state of the broker at every yield. The step adds
tests and no mechanism.
Depends on: 31.
Crates: `vibra-conformance`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q11, Q12, Q16;
  [architecture](../architecture.md) section 3 and rows I12, I13, I31;
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  "Scheduling"; [M2 architecture](../../m2/architecture.md) on the
  pending receipt.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/run.rs:300` | `pub fn run_target_on<D: Driver>(` | the interpreter's run, which `run_with` gives an entry the test wraps in `Watched` |
| `crates/vibra-host/src/broker.rs:850` | `pub fn new(driver: &'d mut dyn Driver, header: TraceHeader) -> Self {` | the broker every executor's requests pass |
| `crates/vibra-ir/src/authority.rs:71` | `pub struct HostRequest<'v> {` | the ordinal and the room a dispatch carries; a driver sees neither, so nothing is counted there |
| `crates/vibra-nexus/src/lib.rs:61` | `pub enum Step {` | what a step answers; a yield is one of them |
| `crates/vibra-nexus/src/lib.rs:102` | `pub fn run(ctx: &mut Context<'_>, code: &dyn Code, quota: u64) -> Outcome {` | the dispatcher the yield row drives one step at a time |
| `crates/vibra-interp/src/lib.rs:55` | `pub const DEFAULT: Self = Self::new(256 * 1024 * 1024);` | the memory profile every executor shares |

## Files owned

- `crates/vibra-conformance/tests/it/differential.rs`
- `crates/vibra-conformance/tests/it/differential/submission.rs`
- `crates/vibra-conformance/tests/it/differential/exhausted.vibon`

## Ordered tasks

1. Each fixture case runs under `Watched` on the three executors: the
   interpreter once and the stepper at both quotas in the test's process,
   and generated code at both quotas inside the harness executable, whose
   counters line the test parses. A list holds the entry's dispatches,
   from the entry's ordinal on; the startup read is the launch sequence's
   and is in none. Within a list no ordinal appears twice, and the list
   equals, as pairs of operation and ordinal, the host events of the
   entry in the run's own trace together with the dispatches the broker
   refused. Across executors the five lists of a case are compared as
   pairs of operation and ordinal, and are equal. The room is never
   compared across executors: each measures its own memory, which Q1
   excludes. Invariant: the test holds no counter of its own and wraps no
   driver; a dispatch the broker refuses is in the list like any other.
2. The yield row: the stepper is driven one step at a time; after every
   step that yields, the test reads the broker's pending receipt and the
   recorded dispatches, then resumes.
3. What a linked executable shows. The harness executable shows its
   dispatches, as above. The system executable shows none: its status,
   its streams, and the directory are all it gives, so on it a duplicate
   is visible only through the fixture case whose leaf allows exactly as
   many invocations as the program awaits, which step 27 runs.
4. The exhaustion row states its limits, as chapter 06 requires of a
   comparison: one limit for the three executors, the one step 06's
   report records (64 KiB unless the fixture does not fit in it on the
   interpreter), and a file sixteen times as large. Before the row is
   trusted the fixture with its small file is run under that limit on the
   stepper and on the harness executable, as step 06 ran it on the
   interpreter, and ends `ok`: startup and both reads fit. The row's
   expectation is a document written by hand: the result of memory
   exhaustion, the startup events, and no event of the entry. The row
   requires that document, and exactly one recorded dispatch, whose room,
   read within that run, is below the file's size: a run that exhausts
   before the read records none and fails.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| one dispatch per ordinal | each fixture case, on the interpreter, on the stepper at each quota, and in the harness executable at each quota, the lists compared as pairs of operation and ordinal; against: two executors whose rooms differ at every dispatch, which is no difference; a copy of the stepper's context that calls the broker again when a step is resumed, and a second call the broker refuses |
| a yield | after a Call, a TailCall, a Return, a Host transfer, and an `await`; against: a yield with a receipt pending |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-submit-once-quota-one` | negative | the nine cases under `Watched` on the three executors, the generated code's list read from the harness executable's counters line; then the copy that dispatches again on resume, whose second call the broker refuses | no ordinal has two dispatches, each list is the entry's host events of its own trace, and the five lists of a case are equal as pairs of operation and ordinal, their rooms differing; the copy shows two for one ordinal and fails, though its trace is the expectation's | M4 README, "Exit evidence" |
| `ATK-native-yield-every-checkpoint` | negative | the reads-twice case stepped one step at a time | at every yield no receipt is pending and the dispatch count equals the number of committed host events of the entry; the final trace is the expectation's | 06 Host calls |
| the exact limit on the executable | positive | the limit-exact case on the linked harness executable at both quotas | both reads succeed and the document agrees with the expectation; a duplicate would have been refused by the limit | 06: "A yield is not a source error, and is not a proof of fairness or of a time bound." |
| `ATK-native-exhaustion-kind` | negative | the fixture under the stated limit with a file sixteen times the limit, on the interpreter, the stepper, and the linked executable through the harness's limit argument; the fixture with its small file under the same limit; then the large file at a limit so small that the entry's frame exhausts it | the small file ends `ok` on each executor; with the large file each document agrees with the hand-written expectation: memory exhaustion, the startup events, no event of the entry; each run recorded exactly one dispatch, with a room below the file's size; the executable's status is 1002; the last input records no dispatch and fails the row | 06: "A comparison MUST state the limits and compare like profiles." |
| a long primitive charges after it completes | positive | the path validation over a list of 10,000 names at a quota of one | one step; the result is unchanged | 06: "A long primitive charges its proportional work after it completes." |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-conformance --all-features differential
```

Read: all exit 0. Platforms: the three run the in-process rows. The parts
of three rows that start the linked executable run on Windows and print
`NOT RUN: no native target on this platform` elsewhere.

## Stays unavailable

Evidence for operations outside the slice; operations that suspend.

## Excluded

A change to the runtime: a row that fails is a finding for step 34.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed.
- [ ] The report gives the dispatch counts per case, executor, and quota.
- [ ] The validation commands exit 0.
