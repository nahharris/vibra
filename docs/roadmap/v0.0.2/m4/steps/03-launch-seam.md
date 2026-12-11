# Step 03: launch-seam

Kind: infrastructure. The run of a target after its check becomes one
function of `vibra-host`, parameterised by what executes the entry:
admission, startup, the entry, release, and the `@targetRun.v2` document.
`vibra run` calls it with the interpreter. Nothing observable changes.
Depends on: 01.
Crates: `vibra-ir`, `vibra-host`, `vibra-workspace`.

## Prerequisites

- Read: [architecture](../architecture.md) section 2, "Data that crosses a
  crate boundary", and rows I16, I19;
  [M2 architecture](../../m2/architecture.md) on the broker and startup;
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome);
  [07 Persistent observations](../../../../spec/07-diagnostics-and-conformance.md#persistent-observations);
  [questions](../spec-questions.md) Q1, Q7.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/authority.rs:304` | `pub trait HostContext` | `Entry` and `Entered` are declared beside it |
| `crates/vibra-host/src/startup.rs:283` | `pub fn admit<'p>(` | the first call of the sequence |
| `crates/vibra-host/src/startup.rs:802` | `pub fn start<'c, 'd>(` | the second |
| `crates/vibra-host/src/startup.rs:866` | `pub fn release(` | the one release |
| `crates/vibra-host/src/broker.rs:850` | `pub fn new(driver: &'d mut dyn Driver, header: TraceHeader) -> Self {` | the context the entry runs on |
| `crates/vibra-host/src/trace.rs:613` | `pub fn encode(` | the trace inside the document |
| `crates/vibra-workspace/src/run.rs:193` | `pub fn document(` | the writer that moves |
| `crates/vibra-workspace/src/run.rs:415` | `fn prepare(` | becomes `prepare_target` |
| `crates/vibra-workspace/src/run.rs:567` | `fn run<D: Driver>(` | the sequence that moves |
| `crates/vibra-workspace/src/run.rs:850` | `fn arguments(` | stays: the interpreter's `Entry` uses it |
| `crates/vibra-interp/src/evaluate.rs:195` | `pub fn run_entry(` | what the interpreter's `Entry` calls |
| `crates/vibra-workspace/tests/it/dual_run.rs:1` | `//!` | a regression of the move |

Proposed: `vibra_ir::authority::{Entry, Entered}`;
`vibra_host::launch::{Launch, Ending, Launched, launch, observation}`;
`vibra_workspace::run::{prepare_target, PreparedTarget}` with
`PreparedTarget::run_with(driver, entry, output)`.

## Files owned

- `crates/vibra-ir/src/authority.rs`
- `crates/vibra-host/src/launch.rs`
- `crates/vibra-host/src/lib.rs`
- `crates/vibra-host/tests/it/launch.rs`
- `crates/vibra-host/tests/it/main.rs`
- `crates/vibra-workspace/src/run.rs`
- `crates/vibra-workspace/tests/it/run.rs`

## Ordered tasks

1. `vibra-ir::authority`: the enum `Entered` and the trait `Entry` of the
   architecture. Invariant: the module still names no host crate and no
   interpreter type.
2. `vibra-host::launch::launch`: admit; on refusal answer with no startup
   record and an empty trace; otherwise build the broker context, start,
   call `entry.enter` with the bindings and the next ordinal when startup
   bound every leaf, release in reverse order, and answer the ending, the
   record, the trace, and the release log. Invariant: every path after
   admission releases exactly once; the function reads no clock, no
   environment, and no file.
3. `vibra-host::launch::observation`: the `@targetRun.v2` text, moved from
   `RunOutcome::document` with its field order and its byte records.
   Invariant: the result atom is a function of the ending; the trap's
   origin is a span record or absent.
4. `vibra-workspace::run`: `prepare_target` is public and answers a
   `PreparedTarget`; `run_target` and `run_target_on` are
   `PreparedTarget::run_with` over the interpreter's `Entry`, which builds
   the arguments, calls `run_entry` under the budget, and maps the result
   to `Entered`; the diagnostics of an ending stay here, where the
   project's spans are. `RunOutcome::document` calls `observation`.
   Invariant: `RunOutcome` is field for field what it was.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| one release on every ending | a return, a trap, exhaustion, a failed startup, a startup fault; against: a refused admission releases nothing |
| the entry runs only after a whole startup | every leaf bound; against: a leaf that stopped startup, a fault |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-launch-sequence-single` | positive | every `workspaceRun` case of the corpus and the dual run, through the moved sequence; a scan of `vibra-workspace` for a call of `startup::start` or `startup::release` | the corpus counts are those before the step; the scan finds none outside `vibra-host` | 06: "On every ending of the process (a return, a defect trap, memory exhaustion, or a failed startup) every acquired grant is released, in reverse acquisition order." |
| `ATK-observation-single-writer` | positive | the expectation of each M2 run case against `observation`; a scan of the workspace's source for the text `format: @targetRun` | byte equal; one writer | questions, Q7: "exactly one `@targetRun.v2` document" |
| a stub entry at each ending | positive | `launch` with an `Entry` that answers each variant of `Entered` | the ending, the record with every acquired binding released, the trace | architecture, section 2 |
| the entry is not entered | negative | a required leaf the world refuses; a driver fault at acquisition | `enter` is never called; the ending names the cause | 06: "A required grant that is refused fails startup before the entry runs" |
| refused admission starts nothing | negative | a plan outside the ceiling | no startup event, no acquisition, the driver's counters at zero | 04 Startup order |

## Diagnostics and schema changes

None. `@targetRun.v2` is written by one function and is unchanged.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-ir -p vibra-host -p vibra-workspace -p vibra-cli --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0, and the runner's counts equal those of the commit before
the step, which the report pastes. Platforms: the three, every row.

## Stays unavailable

Unchanged: the step moves code.

## Excluded

The stepper's and the launcher's `Entry` (15, 23); the launch record (13);
any change of an observation.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (a second writer added; a release
      skipped on the trap path), and the report says how.
- [ ] The corpus counts before and after are pasted.
- [ ] The validation commands exit 0.
