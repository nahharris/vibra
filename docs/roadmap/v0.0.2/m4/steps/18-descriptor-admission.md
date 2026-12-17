# Step 18: descriptor-admission

Kind: vertical. The descriptor carries every fact admission must check,
and admission checks each before anything else happens, in one order that
this step defines as the list `ADMISSION_FACTS`: the ABI, the registry
and its symbols, the counts, the target and its CPU baseline, the digest
of the origin table, the launch record, the recipes and policies it
holds, and the entry's shape. Whether the profile has a driver for each
provider is decided after the list, by the launch sequence, as for every
executor. The guessed error-variant flag is removed.
Depends on: 13, 16.
Crates: `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q8, Q17;
  [architecture](../architecture.md) row I17;
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  "Admission"; [M0 native contract](../../m0/native-contract.md)
  section 4; step 13's guide.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-codegen/src/descriptor.rs:27` | `pub struct Inputs {` | what a caller gives the generator beside the program |
| `crates/vibra-codegen/src/descriptor.rs:31` | `pub entry_outcome: u32,` | removed |
| `crates/vibra-codegen/src/descriptor.rs:159` | `pub(crate) fn define_program(` | where the descriptor's bytes are laid out |
| `crates/vibra-codegen/src/target.rs:59` | `pub struct Target {` | the triple and the settings that are the CPU baseline |
| `crates/vibra-nexus-bridge/src/abi.rs:321` | `pub struct VibraProgram {` | the descriptor as the runtime reads it |
| `crates/vibra-nexus-bridge/src/abi.rs:333` | `pub entry_outcome: u32,` | removed |
| `crates/vibra-nexus-bridge/src/admission.rs:118` | `pub enum Refusal {` | one variant per fact, each naming what it found and what it wanted |
| `crates/vibra-nexus-bridge/src/admission.rs:214` | `pub const fn entry_err_variant(&self) -> Option<u32> {` | removed with its callers |
| `crates/vibra-nexus-bridge/src/admission.rs:283` | `pub unsafe fn admit(program: &VibraProgram) -> Result<Admitted, Refusal> {` | the one admission |
| `crates/vibra-nexus/src/lib.rs:165` | `pub fn admit(requirements: &Requirements<'_>) -> Result<(), AdmitError> {` | the runtime's half: ABI and registry |
| `crates/vibra-host/src/startup.rs:93` | `pub struct EntryShape {` | compared with the program's entry parameters |
| `crates/vibra-host/src/startup.rs:141` | `pub enum AdmissionRefusal {` | the launch sequence's refusals, `Unavailable` among them: the driver requirement is decided there, not in this step's list |
| `crates/vibra-nexus-bridge/tests/it/admission.rs:1` | `//!` | a refused descriptor runs nothing |
| `crates/vibra-codegen/tests/it/image.rs:1` | `//!` | the descriptor's bytes as emitted |

## Files owned

- `crates/vibra-codegen/`
- `crates/vibra-nexus-bridge/`
- `crates/vibra-build/src/pipeline.rs`

## Ordered tasks

1. `Inputs` holds the launch record's bytes, the origin table's bytes,
   and its digest; the generator writes them, the entry's parameters, the
   target's triple, and the baseline's name into the descriptor as
   read-only data, and writes no `entry_outcome`. `Admitted` owns the
   decoded plan, the entry's shape, the ceiling, the header, the target's
   origin, and the origin table. Invariant: the generator computes no
   digest and decodes no record; it copies bytes.
2. `ADMISSION_FACTS` is the one order of the artifact's admission; the
   questions and the architecture cite it and define none.
   `admission::admit` iterates it and stops at the first mismatch:

   | # | Fact | Check |
   | --- | --- | --- |
   | 1 | runtime ABI | the version equals the archive's |
   | 2 | registry | the major, the minor, and each required symbol |
   | 3 | function and block counts | against the tables' lengths |
   | 4 | target and CPU profile | the triple and the baseline against the constants the archive was built for |
   | 5 | source-origin mapping | the digest against the origin table's bytes |
   | 6 | launch record | the envelope decodes and each recipe identity recomputes: every rejection of `launch_data::decode` but an undecodable recipe |
   | 7 | binding policy requirements | each recipe decodes, its policy being a document of the format the broker decodes: the decoder's other rejection; then the list of required symbols has each operation the decoded plan's startup performs, and each listed operation's interface is in the record's ceiling |
   | 8 | entry's shape | the entry's parameters against the decoded shape, leaf by leaf, name and optionality; an optional one has the variants `0` and `1` of its `Option`, in either order |

   The order is that of what a check needs: fact 7 reads the recipes fact
   6 found whole, and fact 8 the shape both gave. Fact 2 holds each symbol
   to the registry and no further: what startup performs and what the
   ceiling allows are in the record, which the decoder answers only with
   every recipe, so fact 7 holds the list to both. An operation of a body
   that the list lacks is refused by the generator, which has the bodies. Every refusal of the
   list is `@tool.incompatibleArtifact`, names the fact, the value found,
   and the value wanted, and is made before any driver is built. Fact 5
   shows the integrity of the object, that the table the launcher reads
   is the one the generator wrote, and binds the mapping to nothing
   outside the object. Invariant: `ADMISSION_FACTS` is the list the
   function iterates, and no pointer of the descriptor is read before its
   length is checked.

   The chapter's last requirement, the driver, is no fact of this list.
   A provider is in the registry or the recipe does not decode, which is
   fact 7. Whether the profile has a driver for it is asked of the
   driver, by the admission of the binding plan that
   `vibra_host::launch::launch` performs for the interpreter and for an
   executable alike: `AdmissionRefusal::Unavailable`, reported as
   `@tool.unavailable`. Step 23 holds its row. A list of providers in the
   bridge would be a second answer to that question, and a wrong one for
   the harness, whose drivers are its world's.
3. Remove `Inputs::entry_outcome`, `VibraProgram::entry_outcome`,
   `Admitted::entry_err_variant`, and every reader, comment, and test of
   that guessed error-variant flag in `vibra-codegen` and
   `vibra-nexus-bridge` (including `launcher.rs` and the flag-driven cases
   in `tests/it/exit_codes.rs` that gave identical returned values
   different statuses under `entry_enum(1, 0)` vs `(1, 2)`). The entry
   flag leaves with the descriptor, and the launcher maps a completed run
   by the entry contract alone (whose full status table lands in step 23).
4. `vibra-build`: the pipeline fills the new inputs with an empty record
   and an empty origin table until step 26.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| each fact | the descriptor the generator emits; against: the fact changed alone, for every element of `ADMISSION_FACTS`; two facts changed at once, for every pair in order |
| the entry's shape | zero, one required, one optional leaf; against: a leaf renamed, a required one made optional, one missing, one extra |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-admission-table` | negative | for every element of `ADMISSION_FACTS`, a descriptor with that fact alone changed; then a copy of the list with one element removed | each refused, naming that fact; the copy leaves a fact with no row and fails | 06: "Before startup or any program action, the runtime MUST check the runtime ABI; the registry major, minor, and required symbols; the function and block counts; the entry's shape; the identity of the source-origin mapping; the target and CPU profile; and the driver and binding policy requirements." |
| the first mismatch is the earlier fact | negative | for every ordered pair of `ADMISSION_FACTS`, a descriptor with both changed | refused naming the earlier of the two | questions, Q8 |
| a policy the broker cannot decode is refused here | negative | a record one of whose recipes holds a policy of an unknown format; one whose recipe names a provider the registry lacks | refused as fact 7, `@tool.incompatibleArtifact`; no driver was built and no startup event exists; the source of `admission` names no provider | 06: "Before startup or any program action, the runtime MUST check the runtime ABI; the registry major, minor, and required symbols; the function and block counts; the entry's shape; the identity of the source-origin mapping; the target and CPU profile; and the driver and binding policy requirements." |
| the emitted descriptor is admitted | positive | every program of the generator's suite with the launch record of its own leaves; those that have leaves, with a record of none | admitted, and the decoded plan equals the encoded one; the second refused at fact 8 | questions, Q8 |
| the flag is gone | negative | a scan of `vibra-codegen` and `vibra-nexus-bridge` (source and tests) for `entry_outcome`, `entry_err_variant`, and `result_is_variant`; a descriptor of the old layout | none found; old descriptor refused by its ABI version; no variant flag decides `ExitCode` | 06: "An old descriptor's guessed error-variant flag MUST NOT decide how `ExitCode` behaves." |
| lengths before pointers | negative | a descriptor whose counts exceed its tables; a null table with a count | refused; no read outside the descriptor | architecture, "What the argument does not cover" |
| admission is fuzzed | positive | random single-field mutations of an admitted descriptor | admitted only when every fact still holds; no panic | 07 Required implementation suites |
| the object is deterministic | positive | each program emitted twice with equal inputs | byte-equal | 06 Determinism and observability |

## Diagnostics and schema changes

`@tool.incompatibleArtifact`: the message names the first fact that did
not match. No schema changes; the ABI version is raised.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-codegen -p vibra-nexus-bridge -p vibra-build --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row; no row links.

## Stays unavailable

A launcher that uses what admission decoded (23); a pipeline that fills
the inputs from a target (26).

## Excluded

The exit status of a refusal (23); the artifact identity.

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with one check removed from `admit`.
- [ ] The report lists `ADMISSION_FACTS` with the carrier of each.
- [ ] The `unsafe` blocks the step touches are listed with the invariant
      each relies on.
- [ ] The validation commands exit 0.
