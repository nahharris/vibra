# Step 21: ir-host

Kind: vertical. The first half of the Host transfer, in its new form: an
operation of the registry, performed through a grant, by the one broker,
in the order host, accept, advance, commit. The reply is written into the
arena through a shape the program carries, so the runtime never guesses a
variant's index. The generator rejects the transfer until step 22.
Depends on: 17.
Crates: `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q11, Q12, Q16;
  [architecture](../architecture.md) section 2 and rows I2, I12, I14;
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Host registry](../../../../spec/06-runtime.md#host-registry);
  [06 Audit trace](../../../../spec/06-runtime.md#audit-trace);
  [06 Activations and memory](../../../../spec/06-runtime.md#activations-and-memory);
  [M2 architecture](../../m2/architecture.md) on the broker's receipt.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/authority.rs:57` | `pub enum HostArgument<'v> {` | how an argument is handed to the broker |
| `crates/vibra-ir/src/authority.rs:71` | `pub struct HostRequest<'v> {` | the request: operation, grant, arguments, room, invocation, parent, origin |
| `crates/vibra-ir/src/authority.rs:161` | `pub enum HostReply {` | what the runtime accepts into the arena |
| `crates/vibra-ir/src/authority.rs:171` | `pub struct Receipt {` | committed only after the continuation advanced |
| `crates/vibra-ir/src/authority.rs:312` | `fn host(&mut self, request: HostRequest<'_>) -> Result<HostCompletion, HostFault>;` | the one dispatch |
| `crates/vibra-ir/src/authority.rs:320` | `fn commit(&mut self, receipt: Receipt) -> Result<(), HostFault>;` | the one commit |
| `crates/vibra-ir/src/external/host.rs:266` | `pub enum HostOp {` | the operation a transfer names |
| `crates/vibra-ir/src/external/host.rs:444` | `pub enum HostErrorType {` | the cases a reply shape must cover |
| `crates/vibra-interp/src/host.rs:338` | `pub(crate) fn host_body(` | the reference order of the five steps |
| `crates/vibra-interp/src/host.rs:562` | `pub(crate) fn commit(&mut self, pending: Option<Receipt>) -> Result<(), Halt> {` | the reference commit |
| `crates/vibra-exec/src/lib.rs:357` | `pub enum Terminator {` | regains `Host` |
| `crates/vibra-exec/src/lib.rs:504` | `pub fn host_symbols(&self) -> BTreeSet<&'static str> {` | the symbols of the program's transfers |
| `crates/vibra-nexus/src/context.rs:634` | `pub fn host(` | absent since step 05, so the new method is an addition; written against `HostContext` |

Proposed: `Terminator::Host { op, grant, args, shape, dst, resume }`;
`vibra_exec::ReplyShape`; `Context::host`; `vibra_nexus::reply`.

## Files owned

- `crates/vibra-exec/`
- `crates/vibra-nexus/`
- `crates/vibra-nexus-eval/`

## Ordered tasks

1. `vibra-exec`: the terminator and `ReplyShape`: the variant indices of
   `ok` and `err` in the result type, and one index per case name of the
   operation's registered error type. `HostOp` admits only registered
   operations. Rules: the operation belongs to `HOST_ROWS`, the public
   list in `vibra-exec` whose arguments and replies the runtime covers;
   the grant operand has the reference class and is not consumed; the
   argument count and classes are the operation's; the shape names every
   case of the error type exactly once and no other; the destination is
   empty; the resume block exists. `host_symbols` answers the symbols of
   the transfers. The kind joins `InstKind::ALL` with its
   `InstKind::example`, a read through a bound leaf, so the generator's
   test over the kinds covers it with no change of its source.
2. `vibra-nexus::Context::host`: read the token through `token_of`; read
   each argument from the arena into a `HostArgument`; compute the room
   the store has left; call `HostContext::host` once with the frame's
   ordinal, parent, and origin; accept the reply by writing its value
   through the shape into the destination; advance the frame to the
   resume block; commit the receipt; end the step. A fault of the broker
   maps as the interpreter maps it: a refused or failed operation to the
   typed error through the shape, a defect to its trap, exhaustion to the
   exhaustion halt. Invariant: between the dispatch and the commit nothing
   can yield; a failure before the commit leaves the continuation where it
   was and commits nothing; a trap after the commit keeps the event.
3. `vibra-nexus::reply`: the one place a reply becomes arena objects: a
   string, bytes, a list of strings, a unit, and an error case by name
   through the shape. A case name the shape lacks is the defect trap.
4. `vibra-nexus-eval`: the arm; the kind joins `STEPPED`. The tests run
   on the broker of `vibra-host` with a world driver, under `Watched`,
   which records each dispatch with its ordinal and room, and on a driver
   of the test that can answer a wrong value. A room is read within one
   run and never compared with another executor's.

This is a runtime half. Invariant: no public item of `vibra-nexus` or
`vibra-exec` that `vibra-codegen` or `vibra-nexus-bridge` names changes
its signature; additions only. The same holds for the items of
`vibra-nexus-eval` their tests name. The second test command of the
validation block builds and tests those two crates unchanged.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the rule | a read with its shape; against: each operation outside `vibra_exec::HOST_ROWS` (checked against the argument reader and reply writer over `HostOp::ALL`), a consumed grant, a scalar grant, an argument missing, a shape missing a case, a shape with a case twice, a full destination, a resume block out of range |
| the protocol | a success; a typed error; against: a reply larger than the room, a stale grant, a wrong-typed reply, a fault of the driver, a trap raised by the next instruction after the commit |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-verify-host` | negative | one hand-built program per negative position of the rule | each rejected for exactly its kind; the accepted twin passes | 06: "A new IR operation arrives together with its verification rule, its accepted and rejected tests, its stepper semantics, and its code generation." |
| `ATK-native-commit-after-advance` | negative | a read on a context whose `HostContext` records the order of calls and the frame's resume block at each; then a trap in the instruction after the transfer | host, then the frame advanced, then commit; the trace keeps the event of the trapped run | 06 Host calls |
| `ATK-native-reply-too-large-no-event` | negative | a read of a 1 MiB file under a limit of 64 KiB | the exhaustion halt; the trace has no event for the read; `Watched` recorded one dispatch, whose room is below the file's size | 06 Activations and memory |
| `ATK-native-grant-stale` | negative | a read through a sealed object whose token the broker has released, and through one whose index is outside the table | the defect trap the interpreter raises for the same token; no event | 03 Effects |
| the reply shape decides the indices | positive | one program whose `Result` declares `err` before `ok`, and an error type whose cases are in another order than the registry's | the value the lowered pattern expects, in both | architecture, section 2 |
| the stepper agrees with the interpreter | positive | a read that succeeds, a missing file, a denied path, on the stepper at both quotas and on `vibra-interp` once, under one world, with a first ordinal of 2 | equal traces as decoded values, and equal values | 07: "The comparison covers canonical values, exit codes, typed errors, assertion outcomes, trap codes and origins, startup results, and the ordered audit events." |
| a wrong-typed reply | negative | the test's driver answers a list where a string is owed | the defect trap with the origin of the transfer, as on the interpreter | 06 Traps |
| the generator still rejects | negative | a verified program with the transfer, to `emit` | unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |

## Diagnostics and schema changes

None. The runtime raises only the two registered traps.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-exec -p vibra-nexus -p vibra-nexus-eval --all-features
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

The transfer in generated code (22); every operation whose arguments or
reply `reply` and the argument reader do not cover, each named by its
symbol in the gap inventory.

## Excluded

Narrowing, the test world, and host operations that suspend, each a row
of the gap inventory.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (the commit moved before the
      advance; the room not passed; the token check dropped).
- [ ] The report lists the operations the argument reader and `reply`
      cover.
- [ ] The validation commands exit 0.
