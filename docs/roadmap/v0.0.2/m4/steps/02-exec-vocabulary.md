# Step 02: exec-vocabulary

Kind: infrastructure. The execution IR and everything built on it stop
naming the old checked IR: origins, traps, host operations, and intrinsics
come from `vibra-ir`, the lowering becomes a function of the new checked
program that refuses every form by name, and the crates above compile
against the result. The step changes types and deletes what cannot be
typed; it adds no behaviour. The Host transfer, whose old form carried no
grant, leaves the execution IR here and returns whole in steps 21 and 22.
After the step the native path admits no program.
Depends on: 01.
Crates: `vibra-exec`, `vibra-lower`, `vibra-nexus-eval`, `vibra-codegen`,
`vibra-build`, `vibra-nexus-bridge` (its tests), `vibra-conformance`.

## Prerequisites

- Read: [architecture](../architecture.md) sections 1 and 2;
  [M0 native contract](../../m0/native-contract.md) section 4;
  [06 Native execution](../../../../spec/06-runtime.md#native-execution);
  [06 Traps](../../../../spec/06-runtime.md#traps);
  [questions](../spec-questions.md) Q15, Q17.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-exec/src/lib.rs:40` | `use vibra_ir_v1::SourceOrigin;` | the four imports that change |
| `crates/vibra-exec/src/lib.rs:126` | `pub enum ObjectKind` | `Array` becomes `List`; `Union` leaves; the enum is `#[non_exhaustive]`, since step 15 adds a kind while the generator's own step runs |
| `crates/vibra-exec/src/lib.rs:357` | `pub enum Terminator` | `Host` leaves; `Trap` names one of the two traps; the enum is `#[non_exhaustive]` |
| `crates/vibra-exec/src/lib.rs:251` | `pub enum Inst` | `#[non_exhaustive]`, with a kind for each variant |
| `crates/vibra-exec/src/lib.rs:474` | `pub struct Program` | built through a constructor, so a later field breaks no caller |
| `crates/vibra-exec/src/lib.rs:504` | `pub fn host_symbols` | empty until step 21 |
| `crates/vibra-exec/src/verify.rs:123` | `pub fn verify` | unchanged rules over the new vocabulary |
| `crates/vibra-lower/src/lib.rs:118` | `pub mod form` | the closed list, rebuilt over the new IR |
| `crates/vibra-lower/src/lib.rs:223` | `pub fn lower` | takes the new checked program |
| `crates/vibra-nexus-eval/src/lib.rs:280` | `Terminator::Host` | the arm leaves with the variant; one arm rejects any kind outside `STEPPED` |
| `crates/vibra-codegen/src/function.rs:493` | `Terminator::Host` | the arm leaves with the variant; one arm rejects any kind outside `GENERATED` |
| `crates/vibra-build/src/pipeline.rs:104` | `pub fn build_executable` | takes the new checked program |
| `crates/vibra-nexus-bridge/tests/it/stepper.rs:6` | `use vibra_exec::{` | the bridge's tests build execution-IR programs: the one file outside the five crates that the retyping breaks |
| `crates/vibra-nexus-bridge/tests/it/stepper.rs:64` | `Terminator::Host {` | the demo's host write, which leaves with the variant |
| `crates/vibra-nexus-bridge/tests/it/demo.rs:10` | `use crate::stepper;` | the hand-written step functions are compared with those programs, so the write leaves both sides |
| `crates/vibra-codegen/tests/it/totality.rs:401` | `#[test]` | `every_instruction_the_stepper_runs_is_generated`, rewritten over `InstKind::ALL` and `InstKind::example`: its own list of instructions and its builder per arm leave |
| `crates/vibra-codegen/src/function.rs:22` | `use vibra_ir_v1::boundary::TrapCode;` | the one use of an old crate the generator keeps until step 05: the number a trap has on the wire |
| `crates/vibra-nexus-bridge/src/routines.rs:386` | `let code = i32::try_from(code).ok().and_then(TrapCode::from_code);` | the reader of that number, untouched by this step |
| `crates/vibra-ir/src/program.rs:113` | `pub fn for_entry(` | the checked program a test builds by hand, as the tests of `vibra-ir` do |
| `crates/vibra-ir/src/expr.rs:698` | `pub enum Expr` | the variants the refusal list is bound to |
| `crates/vibra-ir/src/trap.rs:9` | `pub enum Trap` | the two defect traps |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:23` | `const ARCHITECTURE` | the rows of the five crates lose their `-v1` edges to the IR, but for the two that task 7 keeps until step 05 |

## Files owned

- `crates/vibra-exec/`
- `crates/vibra-lower/`
- `crates/vibra-nexus-eval/`
- `crates/vibra-codegen/`
- `crates/vibra-build/`
- `crates/vibra-nexus-bridge/tests/it/`
- `crates/vibra-nexus-bridge/Cargo.toml`
- `Cargo.lock`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`

## Ordered tasks

1. `vibra-exec`: origins are `vibra_ir::SourceOrigin`; a trap is
   `vibra_ir::Trap`; `Terminator::Host` is removed with its rule and its
   tests; an intrinsic is a row of the new compiler registry; the integer
   types of the scalar operations are the new registry's (`IntegerType`,
   which cannot express a float, so `NotAnIntegerType` leaves with the
   union rule). `ObjectKind::Array` is
   renamed `List` and `ObjectKind::Union` is removed, with its verifier
   rule and tests. The text form follows. Invariant: the verifier's rules
   are the same set minus the union and float-as-integer rules; every
   rejected-program test still rejects for its own kind.
2. `vibra-exec`: `Inst`, `Terminator`, `Callee`, and `ObjectKind` are
   `#[non_exhaustive]`; `InstKind`, `#[non_exhaustive]` too, names every
   instruction and terminator kind, and later every property of a program
   an executor must support, with `InstKind::ALL`, `Program::kinds()`, and
   `InstKind::example`, one small program per kind that verifies and holds
   that kind, written as a total `match` so that a kind cannot be added
   without one; `RULES` names, per kind,
   the rejections of its verification rule, and the verifier's suite is
   checked against it; `Program` and
   `Function` are built through constructors. The stepper declares
   `STEPPED` and the generator `GENERATED`, each a list of kinds, and
   each has one arm that rejects, by the kind's name, a kind outside its
   list. Invariant: `GENERATED` is a subset of `STEPPED`, which is a
   subset of `InstKind::ALL`; a later step that adds a variant to
   `vibra-exec` breaks no other crate's build.
3. `vibra-lower`: `lower(&vibra_ir::CheckedProgram)` walks the functions
   reachable from the entry with a work list and returns
   `LowerError::NotLowered(name)` at the first form, in a fixed order of
   functions and nodes. `form::ALL` has one name for every variant of
   `Expr`, `CallTarget`, `Construction`, `FunctionBody`, and for the entry
   with parameters, the guards with a consequence, and the closure.
   Invariant: no program lowers; the list is in the order of the IR's
   declarations. The tests build their checked programs by hand, with
   `vibra-ir` alone, so the crate gains no edge here; the corpus reaches
   the lowering in step 11, after step 07 has set that edge.
4. `vibra-nexus-eval` and `vibra-codegen`: a trap of the execution IR
   maps to the runtime's trap by a total `match` of two arms. The runtime
   and the bridge still hold the old trap type until step 05, and
   generated code passes a trap to `nexus_trap` as a number, so the
   generator's two arms answer `TrapCode::InvalidCheckedProgram.code()`
   and `TrapCode::InvalidHostValue.code()`, the numbers 1 and 3, through
   the edge to `vibra-ir-v1` it keeps for this one use. No number is
   copied into the generator. Tests that ran a host terminator are
   removed and listed in the report for steps 21 and 22. The generator's
   two tests that every instruction and every terminator emits become one
   test over `InstKind::ALL`: it emits `kind.example()`, and requires an
   object for a kind of `GENERATED` and a rejection by the kind's name for
   any other. The test builds no program of its own and matches on no
   kind, so it holds between the two halves of an instruction and its
   source does not change when a kind is added.
5. The bridge's tests: `stepper.rs` builds its programs with the origins
   and traps of `vibra-ir`, which the test target names through one new
   test edge in the bridge's manifest, an edge the architecture's graph
   has; the demo's host write leaves the program and the hand-written
   step functions `demo.rs` compares it with, and is listed for step 22,
   which owns the three files then and restores it. The bridge's source
   is untouched: it names `vibra-nexus`, not
   `vibra-exec`. Invariant: every other bridge test passes unchanged.
6. `vibra-build`: `build_executable` takes the new checked program and
   reports the lowering's refusal; `entry_outcome` and `inputs_for` are
   removed with the descriptor input they fed, which the generator sets to
   a constant until step 18.
7. The architecture table: `vibra-exec`, `vibra-lower`, `vibra-codegen`,
   and `vibra-build` name `vibra-ir` and `vibra-diagnostics`;
   `vibra-nexus-eval` keeps its edges to the old crates only as far as
   `vibra-nexus` still needs them, and `vibra-codegen` its edge to
   `vibra-ir-v1` for the trap numbers alone; the bridge's tests name
   `vibra-ir`.

No file outside "Files owned" stops compiling when these tasks are done.
The crates that name `vibra-exec` are `vibra-lower`, `vibra-nexus-eval`,
`vibra-codegen`, and `vibra-build`, all owned, and the bridge, in its tests
only; the crates that name `vibra-nexus-eval` are the bridge's tests again.
Nothing else in the workspace reaches a native crate.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every form has a name | each variant of the five enums named once; against: a variant added to a copy of the list's source without a name |
| the refusal is the first form | a program whose first reachable form is a literal; against: a form in an unreachable function is never the reason |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| nothing lowers | negative | one hand-built checked program per first-reachable name of `form::ALL`, plus walk-order coverage of the nine prerequisite-gated names (`NEVER_FIRST`) | `NotLowered` with that name; no `Program` | 06: "An executor that does not support an admitted operation MUST reject the program before running any of it." |
| the list is closed | positive | `form::ALL` against the variants of `Expr`, `CallTarget`, `Construction`, `FunctionBody` | one name per variant, no name without one | architecture, section 2, "The slice" |
| unreachable forms do not refuse | negative | an entry of one literal beside an unreachable function with a `match` | the reason is the literal's name | architecture, section 2 |
| a kind outside a list is rejected | negative | a verified program with an intrinsic instruction | the stepper and the generator answer unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |
| the kind lists nest | positive | `GENERATED`, `STEPPED`, `InstKind::ALL` | each a subset of the next; every variant has one kind | questions, Q21 |
| every kind emits or is rejected by name | positive | `InstKind::example` of every kind of `InstKind::ALL`, to `emit` | an object for a kind of `GENERATED`; unsupported, naming the kind, for any other | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |
| every kind has its example | negative | `InstKind::example` of every kind, to `verify` and to `Program::kinds()`; then a copy of `InstKind::ALL` with one kind more | each verifies and holds its kind; the copy has a kind with no example and fails | questions, Q21 |
| a trap keeps its number | positive | a program that ends in each of the two traps, to `emit`, and the listing of each | the number passed to `nexus_trap` is the one `TrapCode::from_code` reads back as the trap the program named | 06: "The observation holds the exact trap code and the source origin record, or no origin when none is known, and every executor MUST agree on them." |
| the bridge's suite on the retyped programs | positive | the bridge's tests, the demo without its host write | pass; the removed write is listed | execution model |
| the Host transfer is gone | negative | the declared variants of `Terminator` and `InstKind::ALL`, and the printed text of every `InstKind::example` | `Host` is absent from `Terminator` and `InstKind::ALL`, and no example prints a `host` terminator (`text.rs` prints only) | architecture, section 2 |
| the union kind is gone | negative | the declared variants of `ObjectKind` and the printed text of every `InstKind::example` | `ObjectKind` lists `Tuple`, `List`, `Record`, `Enum`, `Wrapper` only, and no example prints `build Union` or `build Array` (`text.rs` prints only) | M0 native contract, section 4 |
| the kept suites | positive | the tests of the five crates that use no host terminator | pass unchanged | execution model |

## Diagnostics and schema changes

None. The retired trap atoms leave the execution IR with the old trap type.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-exec -p vibra-lower -p vibra-nexus-eval -p vibra-codegen -p vibra-build -p vibra-nexus-bridge --all-features
cargo test --locked --offline -p vibra-conformance --all-features architecture_boundary
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: Windows, Linux, and macOS run every row; no
row needs a linker.

## Stays unavailable

The whole native path: no program lowers.

## Excluded

Any new instruction; the Host transfer (21, 22); the runtime and the
bridge (05); deleting the `-v1`
crates (07); lowering any form (11).

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The report lists every removed test with the step that owns its
      replacement, and the count of changed lines per crate.
- [ ] `vibra-exec`, `vibra-lower`, `vibra-codegen`, and `vibra-build` name
      no `-v1` crate in a manifest or a source file, with one exception:
      `vibra-codegen` names `vibra_ir_v1::boundary::TrapCode`, and lists
      `vibra-ir-v1` for it, until step 05 removes both.
- [ ] The workspace's `clippy` command of the validation block exits 0 on
      this step's commit alone, with no other step merged after step 01.
- [ ] The validation commands exit 0.
