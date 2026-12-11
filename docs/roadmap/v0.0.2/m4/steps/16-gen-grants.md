# Step 16: gen-grants

Kind: vertical. The second half of grants: generated code for an entry
with parameters, entered by the same `Run` as the stepper. The generator
accepts the kind, and the bridge's wrapper of generated functions is a
`Code` that `Run` steps.
Depends on: 14, 15.
Crates: `vibra-codegen`, `vibra-nexus-bridge`.

## Prerequisites

- Read: [architecture](../architecture.md) section 2, on `Run`, and row
  I1; [06 Native execution](../../../../spec/06-runtime.md#native-execution);
  step 15's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-nexus-bridge/src/generated.rs:16` | `pub struct Generated {` | the functions of a descriptor as a `Code` |
| `crates/vibra-nexus-bridge/src/generated.rs:44` | `pub fn start(&self, ctx: &mut Context<'_>) -> Result<(), Halt> {` | removed: `Run` enters the entry |
| `crates/vibra-nexus-bridge/src/generated.rs:53` | `impl Code for Generated {` | what `Run` steps |
| `crates/vibra-nexus-bridge/src/launcher.rs:122` | `pub(crate) fn run_admitted<T>(` | its caller of `start`, moved onto `Run` with no bindings |
| `crates/vibra-codegen/src/function.rs:411` | `fn terminator(&mut self, term: &Terminator) -> Result<(), EmitError> {` | unchanged: a parameter is a slot |
| `crates/vibra-codegen/tests/it/programs.rs:1` | `//!` | the suite's programs gain entries with parameters |
| `crates/vibra-nexus-bridge/tests/it/stepper.rs:1` | `//!` | the same programs on the stepper |

## Files owned

- `crates/vibra-codegen/`
- `crates/vibra-nexus-bridge/src/lib.rs`
- `crates/vibra-nexus-bridge/src/routines.rs`
- `crates/vibra-nexus-bridge/src/generated.rs`
- `crates/vibra-nexus-bridge/src/launcher.rs`
- `crates/vibra-nexus-bridge/tests/it/fixture.rs`
- `crates/vibra-nexus-bridge/tests/it/stepper.rs`
- `crates/vibra-nexus-bridge/tests/it/ops.rs`
- `crates/vibra-nexus-bridge/tests/it/sys.rs`
- `crates/vibra-nexus-bridge/tests/it/misuse.rs`
- `crates/vibra-nexus-bridge/tests/it/hygiene.rs`

## Ordered tasks

1. The bridge: `Generated` keeps its functions and loses `start`; every
   caller runs a descriptor through `vibra_nexus::entry::Run`. The
   launcher passes no bindings until step 23, so a descriptor whose entry
   has parameters is refused there by name. Invariant: generated code and
   the stepper enter the entry through the same lines of `Run`.
2. The generator: `InstKind::EntryParams` joins `GENERATED`; nothing is
   emitted for a parameter beyond the frame size the entry
   already declares.
3. The tests: for each program of step 15's positive rows, a step
   function written by hand against the routines, run through `Run`, and
   the program itself on the stepper through `Run`; the two observations
   are compared.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| one entry path | positive | a scan of the bridge for a call that pushes the entry's frame | none outside `vibra-nexus` | architecture, row I1 |
| an entry with parameters, both ways | positive | each positive position of step 15, on hand-written step functions and on the stepper, at a quota of one and unbounded | equal `Entered` values and equal context statistics | 06: "The stepper and generated code share these transfers." |
| the emitted entry | positive | the listing of a program whose entry has two parameters | the frame holds the two slots; no routine is called for them | 06 Native execution |
| a parameterised entry without bindings | negative | the launcher on a descriptor whose entry has one parameter | refused by name before any step | 06 Entry outcome |
| emission is deterministic | positive | each program emitted twice | byte-equal objects | 06 Determinism and observability |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row; no row links.

## Stays unavailable

The entry's shape in the descriptor (18); a launcher that binds grants
(23).

## Excluded

Admission; any host operation.

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The validation commands exit 0.
