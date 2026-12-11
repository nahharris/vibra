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
`vibra-build`, `vibra-conformance`.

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
| `crates/vibra-exec/src/lib.rs:126` | `pub enum ObjectKind` | `Array` becomes `List`; `Union` leaves |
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
| `crates/vibra-ir/src/expr.rs:698` | `pub enum Expr` | the variants the refusal list is bound to |
| `crates/vibra-ir/src/trap.rs:9` | `pub enum Trap` | the two defect traps |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:23` | `const ARCHITECTURE` | the rows of the five crates lose their `-v1` edges to the IR |

## Files owned

- `crates/vibra-exec/`
- `crates/vibra-lower/`
- `crates/vibra-nexus-eval/`
- `crates/vibra-codegen/`
- `crates/vibra-build/`
- `Cargo.lock`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`

## Ordered tasks

1. `vibra-exec`: origins are `vibra_ir::SourceOrigin`; a trap is
   `vibra_ir::Trap`; `Terminator::Host` is removed with its rule and its
   tests; an intrinsic is a row of the new compiler registry; the integer
   types of the scalar operations are the new registry's. `ObjectKind::Array` is
   renamed `List` and `ObjectKind::Union` is removed, with its verifier
   rule and tests. The text form follows. Invariant: the verifier's rules
   are the same set minus the union's; every rejected-program test still
   rejects for its own kind.
2. `vibra-exec`: `Inst`, `Terminator`, and `Callee` are
   `#[non_exhaustive]`; `InstKind` names every instruction and terminator
   kind, and later every property of a program an executor must support,
   with `InstKind::ALL` and `Program::kinds()`; `RULES` names, per kind,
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
   declarations.
4. `vibra-nexus-eval` and `vibra-codegen`: a trap of the execution IR
   maps to the runtime's trap by a total `match` of two arms. Tests that
   ran a host terminator are removed and listed in the report for steps
   21 and 22.
5. `vibra-build`: `build_executable` takes the new checked program and
   reports the lowering's refusal; `entry_outcome` and `inputs_for` are
   removed with the descriptor input they fed, which the generator sets to
   a constant until step 18.
6. The architecture table: `vibra-exec`, `vibra-lower`, `vibra-codegen`,
   and `vibra-build` name `vibra-ir` and `vibra-diagnostics`;
   `vibra-nexus-eval` keeps its edges to the old crates only as far as
   `vibra-nexus` still needs them.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every form has a name | each variant of the five enums named once; against: a variant added to a copy of the list's source without a name |
| the refusal is the first form | a program whose first reachable form is a literal; against: a form in an unreachable function is never the reason |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| nothing lowers | negative | the checked program of every accepted `workspaceRun` case of the corpus | `NotLowered` with a name of `form::ALL`; no `Program` | 06: "An executor that does not support an admitted operation MUST reject the program before running any of it." |
| the list is closed | positive | `form::ALL` against the variants of `Expr`, `CallTarget`, `Construction`, `FunctionBody` | one name per variant, no name without one | architecture, section 2, "The slice" |
| unreachable forms do not refuse | negative | an entry of one literal beside an unreachable function with a `match` | the reason is the literal's name | architecture, section 2 |
| a kind outside a list is rejected | negative | a verified program with an intrinsic instruction | the stepper and the generator answer unsupported, naming the kind; no object | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |
| the kind lists nest | positive | `GENERATED`, `STEPPED`, `InstKind::ALL` | each a subset of the next; every variant has one kind | questions, Q21 |
| the Host transfer is gone | negative | the text form of a program with a host terminator | a parse error of the text form | architecture, section 2 |
| the union kind is gone | negative | the text form of a program that builds a union | a parse error of the text form | M0 native contract, section 4 |
| the kept suites | positive | the tests of the five crates that use no host terminator | pass unchanged | execution model |

## Diagnostics and schema changes

None. The retired trap atoms leave the execution IR with the old trap type.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-exec -p vibra-lower -p vibra-nexus-eval -p vibra-codegen -p vibra-build --all-features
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
      no `-v1` crate in a manifest or a source file.
- [ ] The validation commands exit 0.
