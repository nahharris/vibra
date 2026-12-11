# Step 32: submission-evidence

Kind: evidence. The evidence that no host operation is submitted twice,
at any quota, on any executor: a driver that counts dispatches per
ordinal in process, the exact invocation limit of the fixture on the
linked executable, and the state of the broker at every yield. The step
adds tests and no mechanism.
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
| `crates/vibra-workspace/src/run.rs:300` | `pub fn run_target_on<D: Driver>(` | the model: a run on a driver the test wraps |
| `crates/vibra-host/src/broker.rs:850` | `pub fn new(driver: &'d mut dyn Driver, header: TraceHeader) -> Self {` | the broker every executor's requests pass |
| `crates/vibra-ir/src/authority.rs:71` | `pub struct HostRequest<'v> {` | the ordinal a dispatch carries |
| `crates/vibra-nexus/src/lib.rs:61` | `pub enum Step {` | what a step answers; a yield is one of them |
| `crates/vibra-nexus/src/lib.rs:102` | `pub fn run(ctx: &mut Context<'_>, code: &dyn Code, quota: u64) -> Outcome {` | the dispatcher the yield row drives one step at a time |
| `crates/vibra-interp/src/lib.rs:55` | `pub const DEFAULT: Self = Self::new(256 * 1024 * 1024);` | the memory profile every executor shares |

## Files owned

- `crates/vibra-conformance/tests/it/differential.rs`
- `crates/vibra-conformance/tests/it/differential/submission.rs`

## Ordered tasks

1. A driver of the test wraps the world driver and records, for each
   call it receives, the operation and the invocation ordinal of the
   request. Each fixture case runs on the interpreter and on the stepper
   at both quotas through it. Invariant: the wrapper changes no reply.
2. The yield row: the stepper is driven one step at a time; after every
   step that yields, the test reads the broker's pending receipt and the
   wrapper's counts, then resumes.
3. The linked executable cannot hold the wrapper. Its evidence is the
   fixture case whose leaf allows exactly as many invocations as the
   program awaits, at both quotas, and the equality of its trace with the
   stepper's, whose dispatches were counted.
4. The exhaustion row: one program reads a file larger than the limit it
   runs under, on the three executors.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| one dispatch per ordinal | each fixture case, each quota, interpreter and stepper; against: a copy of the stepper's context that calls the broker again when a step is resumed |
| a yield | after a Call, a TailCall, a Return, a Host transfer, and an `await`; against: a yield with a receipt pending |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-submit-once-quota-one` | negative | the nine cases through the counting driver at both quotas; then the copy that dispatches again on resume | every ordinal has one dispatch, and the counts are equal at both quotas and on both executors; the copy shows two for one ordinal and fails | M4 README, "Exit evidence" |
| `ATK-native-yield-every-checkpoint` | negative | the reads-twice case stepped one step at a time | at every yield no receipt is pending and the dispatch count equals the number of committed events; the final trace is the expectation's | 06 Host calls |
| the exact limit on the executable | positive | the limit-exact case on the linked executable at both quotas | both reads succeed and the document equals the expectation; a duplicate would have been refused by the limit | 06: "A yield is not a source error, and is not a proof of fairness or of a time bound." |
| `ATK-native-exhaustion-kind` | negative | a read of a 1 MiB file under a limit of 64 KiB, on the interpreter, the stepper, and the linked executable through the harness's limit argument | the memory-exhaustion result on each; no event for the read; the executable's status is 1002 | 06 Activations and memory |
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

Read: all exit 0. Platforms: the three run the in-process rows. The two
rows on the linked executable run on Windows and print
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
