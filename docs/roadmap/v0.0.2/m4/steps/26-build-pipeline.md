# Step 26: build-pipeline

Kind: vertical. One function builds a target: from a prepared target of a
closed snapshot it lowers, verifies, forms the launch record and the
origin table, emits the object, and links. Its failures are the four tool
diagnostics. No command reaches it; the differential harness and the link
tests do.
Depends on: 08, 23, 25.
Crates: `vibra-build`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q15, Q17, Q18, Q19, Q22, Q25,
  Q26;
  [architecture](../architecture.md) section 2 and rows I26, I27;
  [04 Build products](../../../../spec/04-programs-and-packages.md#build-products);
  [06 Determinism](../../../../spec/06-runtime.md#determinism-and-observability);
  [07 Runtime and tool failures](../../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-build/src/pipeline.rs:19` | `pub struct BuildOptions {` | the archive, the work directory, the output |
| `crates/vibra-build/src/pipeline.rs:104` | `pub fn build_executable(` | replaced by `build_target` |
| `crates/vibra-build/src/pipeline.rs:120` | `pub fn build_program(` | the half that ends at the object |
| `crates/vibra-build/src/pipeline.rs:172` | `pub fn link_object(` | the half that links |
| `crates/vibra-build/src/error.rs:11` | `pub enum BuildError {` | gains the refusal of a form, and maps to diagnostics |
| `crates/vibra-codegen/src/emit.rs:61` | `pub fn emit(` | the generator |
| `crates/vibra-codegen/src/descriptor.rs:27` | `pub struct Inputs {` | filled from the prepared target |
| `crates/vibra-workspace/src/run.rs:415` | `fn prepare(` | `prepare_target` (step 03) |
| `crates/vibra-workspace/src/run.rs:404` | `target_span: ByteSpan,` | the span of the target's `name` value, which the prepared target gives with the project's source id and the launch record carries |
| `crates/vibra-codegen/tests/it/determinism.rs:1` | `//!` | the model of the object's determinism rows |

Proposed: `vibra_build::build_target`, `vibra_build::build_object`;
`BuildError::diagnostic`.

## Files owned

- `crates/vibra-build/`

## Ordered tasks

1. `build_object(prepared, target)`: lower the checked program with the
   names of the entry shape's leaves (`lower_with_leaves`); verify;
   compute the origin table and its digest; encode the launch record
   from the prepared target's plan, entry shape, ceiling, and header,
   and the span of the target's `name` value in the project file, the
   one `vibra run` reports a missing driver at;
   compare the host symbols and fail on any difference: the operations of
   the lowered program equal the reachable operations of step 08
   (`reachable_symbols`), and the list the descriptor will require equals
   the build identity's (`required_symbols`), which adds the operations
   the startup plan performs (questions, Q22 and Q25); emit.
   Invariant: the function reads the prepared target and the target
   triple, and writes nothing.
2. `build_target(prepared, options)`: `build_object`, the object written
   to the work directory, and the link against the archive the options
   name. Invariant: nothing but the work directory and the output is
   written. A failure leaves no output unless the operating system refuses
   removal. If the previous executable cannot be removed, the build stops
   before writing a new one. File errors name the target, triple and
   toolchain and are `@tool.buildFileFailed`, with no location.
3. `BuildError::diagnostic`: a refused form or operation is
   `@tool.unavailable`, naming the form and the profile; a triple the
   generator does not emit or the host cannot link is
   `@tool.unsupportedTarget`; a linker or SDK that discovery does not
   find is `@tool.missingLinkTool`, with the places searched; a link
   command that fails is `@tool.linkFailed`, with its status and output;
   a file of the build that cannot be read or written is
   `@tool.buildFileFailed`. Each names the exact target and toolchain. A
   refused form carries its source and span, the call's for an operation or
   intrinsic. The other diagnostics have no location.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the object's inputs | the fixture; against: the same snapshot under another path, in another work directory, at another time; a source byte changed, which must change the object |
| each failure | a form outside the slice; an unknown triple; discovery with no linker; a link against a missing archive |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-object-deterministic` | negative | the fixture built twice, from two captures of the tree under different paths and into two work directories; then with a map's iteration order made observable in a copy of the origin table's builder | byte-equal objects; the copy differs and the row fails | 06: "compilation MUST produce byte-identical objects, artifacts, and canonical build data, before signing." |
| `ATK-native-symbols-equal` | negative | a target whose ceiling names an operation no path performs; then the comparison with one list replaced by the ceiling's | the lowered program's list equals the reachable operations and omits it, and the descriptor's equals the identity's, which adds only what startup performs; the replaced list fails the build | questions, Q22 and Q25 |
| the fixture's object is admitted | positive | the object's descriptor read back through admission | admitted; the decoded plan equals the prepared target's, and the decoded target origin is the span of the target's `name` in the fixture's project file | 06 Native execution |
| each failure has its code | negative | each negative position of the failures | the four codes, each with the target and toolchain; the source span of the refused form and no location for the other three; no output file | 07: "Native build failures name the exact target and toolchain. They are tool outcomes, not exit codes of the program." |
| a refusal emits nothing | negative | a program with one refused form | `@tool.unavailable`; no object, no partial file | 06: "It MUST reject an unsupported instruction and MUST NOT emit partial code." |
| the build links | positive | the fixture through `build_target` against the harness archive, on Windows | an executable; elsewhere `NOT RUN: no native target on this platform` | 06 Native execution |

## Diagnostics and schema changes

`@tool.unsupportedTarget`, `@tool.missingLinkTool`, `@tool.linkFailed`,
`@tool.buildFileFailed`, and `@tool.unavailable` are produced by `vibra-build` as diagnostics
values. No command prints them in this release, and no schema changes.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-build --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: Windows runs every row. Linux and macOS run
every row but "the build links", which prints its reason.

## Stays unavailable

`build` as a command; the build manifest; the artifact identity.

## Excluded

Running the executable (27); the comparison (31).

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed.
- [ ] The report gives the size of the fixture's object and executable.
- [ ] The validation commands exit 0.
