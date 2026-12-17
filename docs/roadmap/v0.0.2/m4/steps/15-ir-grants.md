# Step 15: ir-grants

Kind: vertical. The first half of grants in native memory: an entry with
parameters, the sealed object that stands for a grant, the rule that no
instruction builds one, and the run of an entry as an `Entry`, which is
what the launch sequence calls. The generator rejects an entry with
parameters until step 16.
Depends on: 12.
Crates: `vibra-ir`, `vibra-exec`, `vibra-nexus`, `vibra-nexus-eval`.

## Prerequisites

- Read: [architecture](../architecture.md) section 2, "Data that crosses a
  crate boundary", and rows I2, I14;
  [03 Effects](../../../../spec/03-effects.md), on grants as values;
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome);
  [06 Value arena](../../../../spec/06-runtime.md#value-arena).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/authority.rs:19` | `pub struct GrantToken {` | what a sealed object names, never holds |
| `crates/vibra-ir/src/authority.rs:304` | `pub trait HostContext {` | `Entry`, from step 03, is beside it |
| `crates/vibra-ir/src/arena.rs:83` | `pub const FUNCTION: u8 = 9;` | the last kind; the grant kind follows it |
| `crates/vibra-exec/src/lib.rs:126` | `pub enum ObjectKind {` | gains the sealed kind, which no build may name; the enum is `#[non_exhaustive]` since step 02, so the generator builds unchanged |
| `crates/vibra-exec/src/lib.rs:474` | `pub struct Program {` | gains the entry's parameters |
| `crates/vibra-exec/src/lib.rs:478` | `pub entry: FuncId,` | the function the parameters belong to |
| `crates/vibra-nexus/src/store.rs:242` | `pub fn alloc(` | refuses the sealed kind from a build |
| `crates/vibra-nexus/src/context.rs:774` | `pub fn build(` | the refusal's caller |
| `crates/vibra-nexus/src/lib.rs:102` | `pub fn run(ctx: &mut Context<'_>, code: &dyn Code, quota: u64) -> Outcome {` | what `Run` calls until the run ends |
| `crates/vibra-nexus-eval/src/lib.rs:134` | `pub fn start(&self, ctx: &mut Context<'_>) -> Result<(), Halt> {` | `Run` enters the entry; the method keeps its signature, which the bridge's tests name |
| `crates/vibra-interp/src/host.rs:49` | `pub enum EntryArgument {` | the interpreter's form of the same binding |

Proposed: `vibra_ir::arena::kind::GRANT`; `vibra_exec::EntryParam`;
`vibra_nexus::entry::Run`; `Context::install_grant`, `Context::token_of`.

## Files owned

- `crates/vibra-ir/src/arena.rs`
- `crates/vibra-exec/`
- `crates/vibra-nexus/`
- `crates/vibra-nexus-eval/`

## Ordered tasks

1. `vibra-ir::arena`: the kind code of a grant object, whose payload is
   one index. Invariant: additive; no existing code changes.
2. `vibra-exec`: `Program` carries `entry_params`, one per parameter of
   the entry: the leaf's name and, for an optional leaf, the variant
   indices of `some` and `none`. Rules: the count equals the entry's
   parameter count; each parameter's slot has the reference class; a
   build instruction naming the sealed kind is rejected; a program with
   parameters uses the kind `InstKind::EntryParams`, which joins
   `STEPPED` here and `GENERATED` in step 16, and whose
   `InstKind::example` is added here: an entry with one required leaf.
   The generator's test over the kinds then covers it with no change of
   its source.
3. `vibra-nexus`: the context holds a table of the tokens installed for
   this run; `install_grant(token)` allocates the sealed object naming the
   next index; `token_of(ref)` answers the token, or the trap
   `@runtime.invalidHostValue` when the value is no sealed object or its
   index is not in the table. The store's build path refuses the sealed
   kind, and the store neither reads nor writes a cell of a sealed object:
   each is the trap `@runtime.invalidCheckedProgram`. Invariant: a token's
   bytes are never written into the arena.
4. `vibra-nexus::entry::Run`, an `Entry`: builds the context on the given
   `HostContext` with the limit; for each parameter installs the bound
   token, or builds `some` or `none` through the recorded indices, or
   answers the trap `@runtime.invalidHostValue` with no origin when a
   required leaf has no binding; enters the entry's frame; calls `run`
   with the quota until the outcome is not a yield; maps a completed run
   whose value is an `ExitCode`, a wrapper object whose one cell is a
   `U8`, to `Returned` of that code, and releases the wrapper; a completed
   run whose value is anything else to the trap
   `@runtime.invalidCheckedProgram` with no origin, as the interpreter's
   entry does, a trap to its code and the origin record its ordinal
   names, exhaustion to `MemoryExhausted`. Invariant: `Run` is generic in
   the code it steps and holds no state between calls of `enter`.

This is a runtime half. Invariant: no public item of `vibra-nexus` or
`vibra-exec` that `vibra-codegen` or `vibra-nexus-bridge` names changes
its signature; additions only. The same holds for the items of
`vibra-nexus-eval` their tests name. The second test command of the
validation block builds and tests those two crates unchanged.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the entry's parameters | none, one required, one optional bound, one optional absent, two; against: a count that differs from the entry's, a scalar-class slot, a required leaf with no binding |
| the sealed kind | moved, passed to a call, returned, released; against: built by an instruction, read as a tuple, forged from an index by a hand-built unverified program |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-verify-grant` | negative | one hand-built program per negative position of the entry's parameters, and one that builds the sealed kind | each rejected for exactly its kind; the accepted twins pass | 06: "The verifier checks references; function, block, and resume ranges; arities and classes; and slot ownership on every path: no read of an empty slot, no write over a full slot without a release, and no consumed operand used twice." |
| `ATK-native-grant-forged` | negative | an unverified program, stepped directly, that builds the sealed kind and one that reads a tuple as a grant | `@runtime.invalidCheckedProgram` at the build and `@runtime.invalidHostValue` at `token_of`; no token is answered | 03 Effects |
| `Run` at each ending | positive | hand-built entries that return an `ExitCode`, return a value that is no `ExitCode`, trap, and exhaust the limit, each at a quota of one and unbounded | `Returned`, and nothing left live; `@runtime.invalidCheckedProgram` with no origin; the trap with its origin record; `MemoryExhausted`; equal at both quotas | 06 Entry outcome |
| an optional leaf | positive | an entry that tests its `Option` parameter, bound and absent | the `some` and the `none` branch | 04 Startup order |
| a grant survives transfers | positive | a grant passed through a call, a tail call, and a return | `token_of` answers the installed token | 06 Native execution |
| the generator still rejects | negative | a verified program with parameters, to `emit` | unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-ir -p vibra-exec -p vibra-nexus -p vibra-nexus-eval --all-features
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

A host operation through a grant (21); an entry with parameters in
generated code (16). An entry parameter that is a record of leaves
(`@name.field`): the slice's entry has leaf parameters only, and the
lowering refuses the other.

## Excluded

Narrowing a grant, which is outside the slice and a row of the gap
inventory; the launcher (23).

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (the build rule dropped; the kind
      check of `token_of` dropped).
- [ ] The validation commands exit 0.
