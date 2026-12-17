# Step 08: build-identity

Kind: vertical. The portable semantic inputs of a target: the
`@buildIdentity.v2` record and its hash, formed from a closed snapshot and
the target's name alone. No object, no linker, and no platform takes part.
Depends on: 03, 06.
Crates: `vibra-workspace`.

## Prerequisites

- Read: [04 Build products](../../../../spec/04-programs-and-packages.md#build-products);
  [questions](../spec-questions.md) Q3, Q22, Q25;
  [architecture](../architecture.md) row I25;
  [06 Determinism](../../../../spec/06-runtime.md#determinism-and-observability).
- Step 06 comes first for one reason: both steps add a module to the test
  list of `vibra-workspace`, and no two parallel steps own one file.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/identity/mod.rs:11` | `pub mod claim;` | the build identity is declared beside the declaration identities |
| `crates/vibra-workspace/src/run.rs:415` | `fn prepare(` | the prepared target (step 03) the record is formed from |
| `crates/vibra-host/src/recipe.rs:705` | `pub fn recipe_bytes(` | the canonical bytes of each binding of the `grants` field |
| `crates/vibra-workspace/src/revision.rs:203` | `pub fn workspace_revision(records: &[RevisionRecord]) -> Result<String, RevisionError> {` | the `revision` field |
| `crates/vibra-workspace/src/revision.rs:178` | `pub fn embedded_toolchain_record() -> Option<RevisionRecord> {` | the `toolchain` field |
| `crates/vibra-ir/src/external/host.rs:355` | `pub const fn symbol(self) -> &'static str {` | the `registry` field's symbols |

Proposed: `vibra_workspace::identity::build::{BuildIdentity, build_identity}`.

## Files owned

- `crates/vibra-workspace/src/identity/build.rs`
- `crates/vibra-workspace/src/identity/mod.rs`
- `crates/vibra-workspace/tests/it/build_identity.rs`
- `crates/vibra-workspace/tests/it/main.rs`

## Ordered tasks

1. `build_identity(prepared)` answers the canonical text of the record,
   with exactly the fields chapter 04 lists as Q3 leaves them, and
   `semanticIdentity`: `sha256:` and the SHA-256 of the tag, a zero byte,
   and the record's bytes. Invariant: the function reads the prepared
   target and nothing else: no path, no clock, no environment, no
   platform constant.
2. `sources` and `dependencies` come from the snapshot's revision records,
   the sources being those of the modules the check covered (questions, Q26);
   `effects` is the target's admission ceiling; `grants` is the target's
   `grants` dict, as validated; `registry` holds the registry's version
   and the symbols the build requires, sorted: the host operations of the
   members reachable from the entry in the checked program and those the
   startup plan performs
   ([Q25](../spec-questions.md#q25-whether-a-startup-read-is-a-symbol-of-the-build)).
   Invariant: reachability is one function, which step 26 compares with
   the lowered program's list.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| every field moves the identity | a source byte, a dependency's byte, the admission ceiling, a recipe, a reachable operation, an operation startup performs; against: the checkout's path, the build directory, the triple |
| `registry` moves with what the build performs | a member made reachable, a recipe read from the process; against: an unreachable function's body, which moves `sources` and `revision` and leaves `registry` as it is; a ceiling that names an operation no path performs |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-build-identity-path-independent` | negative | one tree captured under two directories of different depth | equal record bytes and equal identity | 06: "No clock, absolute checkout path, address, hash-table iteration order, or thread schedule may change the output." |
| `ATK-build-identity-platform-independent` | positive | a fixed tree in the test, against a digest written in the test | equal on Windows, Linux, and macOS | 04 Build products |
| `ATK-build-identity-moves-with-source` | negative | the tree with one byte of a source changed; with a recipe changed; with an operation made reachable | a different identity each time, and the changed field is the one expected | 04: "It depends on no emitted byte and on no target." |
| the record's fields | positive | the fixed tree of the test | exactly the fields of chapter 04, in canonical order | 04 Build products |
| an unchecked target has none | negative | a target whose check fails | the check's diagnostics, no record | 04 Build products |
| the symbols are the reachable ones | negative | a ceiling that names an operation no path performs | the operation's symbol is absent | questions, Q22 |
| a startup read is a symbol | positive | the fixed tree, whose startup reads the arguments and whose entry reaches no member that does; then its recipe made a `@fixedPath` | `env.readArgs` is among the symbols; then it is absent | 06: "The symbols a build requires are the host operations of the members reachable from its entry and those its startup plan performs." |

## Diagnostics and schema changes

None. The record is formed and never stored; no command prints it in this
release.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row; the fixed digest is the
evidence that the three agree.

## Stays unavailable

`build`, the build manifest, and the artifact identity.

## Excluded

Claim and witness identities in the record; the manifest of v0.0.3; any
emitted byte.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (the root path added to the record;
      a field left out of the hash).
- [ ] The report pastes the record of the fixture.
- [ ] The validation commands exit 0.
