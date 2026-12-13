# Step 05: nexus-rebase

Kind: infrastructure. The runtime and the bridge stop naming the old
contracts: the store is built on the arena of `vibra-native`, a trap is one
of the two of `vibra-ir`, and the context holds a `HostContext` in place of
the old provider, whose dispatch is deleted. The step changes types and
deletes; no host operation can be performed after it, and none is until
step 21.
Depends on: 02.
Crates: `vibra-nexus`, `vibra-nexus-eval`, `vibra-nexus-bridge`,
`vibra-codegen`, `vibra-build`, `vibra-conformance`.

## Prerequisites

- Read: [architecture](../architecture.md) sections 1 and 2 and row I24;
  [M0 native contract](../../m0/native-contract.md) section 4;
  [06 Value arena](../../../../spec/06-runtime.md#value-arena);
  [06 Traps](../../../../spec/06-runtime.md#traps);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-nexus/src/context.rs:15` | `use vibra_host_v1::{AuditEvent, HostCall, HostProvider, build_reply, perform};` | the dispatch that is deleted |
| `crates/vibra-nexus/src/context.rs:73` | `pub struct Trap {` | holds a `vibra_ir::Trap` and an origin ordinal |
| `crates/vibra-nexus/src/context.rs:152` | `pub fn new(limit: u64, globals: usize, host: &'h mut dyn HostProvider) -> Self {` | takes `&mut dyn HostContext` |
| `crates/vibra-nexus/src/context.rs:634` | `pub fn host(` | removed; step 21 writes it against `HostContext` |
| `crates/vibra-nexus/src/store.rs:20` | `use vibra_ir_v1::arena::{` | the layout of `vibra-ir`, through `vibra-native` |
| `crates/vibra-nexus/src/host.rs:12` | `use vibra_host_v1::{HostEnum, HostRecord, HostValues, ReadError};` | the module is deleted |
| `crates/vibra-nexus/src/lib.rs:35` | `use vibra_ir_v1::external::host::{HOST_REGISTRY_MINOR, host_row};` | registry major 2 of `vibra-ir` |
| `crates/vibra-nexus/src/lib.rs:47` | `pub const ABI_VERSION: u32 = 0;` | raised: the object kinds and the routine list change |
| `crates/vibra-nexus-bridge/src/abi.rs:197` | `pub const KIND_ARRAY: u32 = 1;` | becomes the list kind |
| `crates/vibra-nexus-bridge/src/abi.rs:205` | `pub const KIND_UNION: u32 = 5;` | removed |
| `crates/vibra-nexus-bridge/src/launcher.rs:14` | `use vibra_host_v1::{AuditEvent, HostProvider, SystemProvider};` | the launcher takes its `HostContext` from its caller; the process entry has none to give until step 23 |
| `crates/vibra-nexus-bridge/src/launcher.rs:182` | `pub const fn trap_atom(code: TrapCode) -> &'static str {` | removed: the trap's own code is its atom |
| `crates/vibra-nexus-bridge/src/harness.rs:64` | `use vibra_host_v1::{HostWorld, WorldProvider, trace_to_vibon};` | the old world and trace leave the harness |
| `crates/vibra-nexus-bridge/src/routines.rs:386` | `let code = i32::try_from(code).ok().and_then(TrapCode::from_code);` | reads a trap's number through the function the bridge's `abi` now defines |
| `crates/vibra-codegen/src/function.rs:568` | `let code = u32::try_from(code.code())` | writes it through the other |
| `crates/vibra-nexus-bridge/src/routines.rs:316` | `pub unsafe extern "C" fn nexus_host(` | removed with its row of `ROUTINES`; step 22 writes it |
| `crates/vibra-native/src/arena.rs:29` | `pub fn memory(bytes: &mut [u8]) -> Memory<'_> {` | the arena the store is built on |
| `crates/vibra-ir/src/arena.rs:34` | `pub const STRIDE_CELLS: u32 = 8;` | the one layout |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:649` | `fn only_nexus_runs_the_v1_native_code() {` | removed with the edge |

## Files owned

- `crates/vibra-nexus/`
- `crates/vibra-nexus-eval/`
- `crates/vibra-nexus-bridge/`
- `crates/vibra-codegen/`
- `crates/vibra-build/`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`
- `Cargo.lock`

## Ordered tasks

1. `vibra-nexus::store`: objects are laid out by the header, strides,
   classes, and kinds of `vibra_ir::arena`, read and written through
   `vibra-native`. Invariant: the store's accounting of live and peak bytes
   is unchanged for the kinds that stay; every store test passes or is
   rewritten for the new kind's name, never deleted without a row in the
   report.
2. `vibra-nexus::context`: `Trap` holds `vibra_ir::Trap`; exhaustion stays
   a separate halt; `Context::new` takes `&mut dyn HostContext` and stores
   it; `Context::host`, the audit list, and `host.rs` are deleted. An
   operation of `arith.rs` whose only failure was a retired trap is removed
   and named in the report. Invariant: `vibra-nexus` names no host crate.
3. `vibra-nexus::admit`: the registry is major 2 of `vibra-ir`; the ABI
   version is raised.
4. `vibra-nexus-bridge`: the object-kind constants follow the store;
   `nexus_host` and its row leave `ROUTINES`; the launcher's and the
   harness's functions take the `HostContext` from their caller, read no
   world, and write the result as before. The process entry of both
   archives has no context to give until step 23 gives it the launch
   sequence: it admits the descriptor and answers the status of a refused
   admission, running nothing. The tests pass a context of their own that
   answers every request with a fault. Invariant: every routine is still
   one context method; the misuse tests pass; the bridge's source holds no
   implementation of `HostContext`, which row I11 forbids.
5. The number of a trap. `vibra_ir::Trap` has no number, and the old type
   that gave one leaves here, so the bridge's `abi` defines the two
   numbers beside its other wire constants, with one total function from a
   trap to its number and one from a number to a trap; `nexus_trap` reads
   through the second and answers the defect for a number outside the
   two. The generator's two arms name the first, and its edge to
   `vibra-ir-v1` leaves. Invariant: the number of a trap is written in one
   place, which both sides of the call name.
6. `vibra-codegen`, `vibra-build`, `vibra-nexus-eval`: compile against the
   renamed constants and the new trap; no behaviour changes.
7. The architecture table and its lists: `vibra-nexus` names `vibra-ir`
   and `vibra-native`; the bridge names `vibra-nexus` and `vibra-ir`.

No file outside "Files owned" stops compiling when these tasks are done.
The crates that name `vibra-nexus` are `vibra-nexus-eval` and the bridge;
`vibra-codegen` names the bridge and `vibra-build` names `vibra-codegen`:
the four are owned whole, tests included. `vibra-lower` names `vibra-exec`
alone and is untouched.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-trap-codes-closed` | negative | the atoms the runtime, the bridge, and the launcher can print for a trap, against the two codes of the registry; a scan of the three crates for a string beginning `@runtime.` | exactly the two; the scan finds none outside `vibra-ir` | 06: "The observation holds the exact trap code and the source origin record, or no origin when none is known, and every executor MUST agree on them." |
| a trap's number has one definition | negative | the two functions of the bridge's `abi` over `Trap::ALL` and over every number from 0 to 8; a scan of the generator for a literal trap number | each trap's number reads back as that trap; every other number is the defect; the generator holds no such literal | 06: "An unknown engine trap is reported as this one" |
| the foundation's proof cases | positive | the hand-built programs of the stepper's and the bridge's suites that use no host operation | the same results, at a quota of one and unbounded | 06: "The stepper and generated code share these transfers." |
| the store on the shared layout | positive | `Str`, `Atom`, `Bytes`, `List`, and `Dict` built and read back through `vibra-native` rows; `Tuple`, `Record`, `Variant`, `Wrapper`, and `Function` read through store cells with a negative `vibra-native` check | equal cells; live and peak bytes as before | 06 Value arena |
| the union kind is refused | negative | a build of the removed kind through the bridge | the defect trap, no allocation | M0 native contract, section 4 |
| a host request cannot be made | negative | the routine list and the context's methods | no routine and no method performs a host operation | architecture, section 1 |
| the bridge holds no authority | negative | a scan of the bridge's source, tests aside, for an implementation of `HostContext` | none | architecture, row I11 |
| the old ABI is refused | negative | a descriptor with the previous ABI version | refused before any code runs | 06: "An incompatible change is rejected; it is never run on a best-effort basis." |

## Diagnostics and schema changes

The runtime's trap atoms become the two codes of the registry
(`@runtime.invalidCheckedProgram` and `@runtime.invalidHostValue`); the
launcher's exit statuses and Q6 diagnostic lines move in step 23. No
schema changes.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-nexus -p vibra-nexus-eval -p vibra-nexus-bridge -p vibra-codegen -p vibra-build --all-features
cargo test --locked --offline -p vibra-conformance --all-features architecture_boundary
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row; no row links.

## Stays unavailable

The whole native path: no program lowers, and no host operation exists in
the execution IR.

## Excluded

Deleting the `-v1` crates and setting the new edges (07); the launcher on
the launch sequence (23); any new routine.

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with a third atom added to the launcher.
- [ ] The report lists every removed test and operation with the step or
      the gap row that owns it.
- [ ] `vibra-exec`, `vibra-lower`, `vibra-codegen`, and `vibra-build` name
      no `-v1` crate in a manifest or a source file.
- [ ] No native crate names one of the five `-v1` crates in a source file
      or a test file; only manifests other than those four still list
      them, which step 07 removes.
- [ ] The validation commands exit 0.
