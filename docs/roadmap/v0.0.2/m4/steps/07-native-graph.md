# Step 07: native-graph

Kind: infrastructure. The five `-v1` crates are deleted, and every
dependency edge the rest of the milestone needs, beyond those steps 02 and
05 set while retyping, is set at once, so that no later step edits a
manifest, the lock file, or the architecture table.
Depends on: 05.
Crates: `vibra-exec`, `vibra-lower`, `vibra-nexus`, `vibra-nexus-eval`,
`vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`, `vibra-conformance`,
`vibra-ir-v1`, `vibra-host-v1`, `vibra-native-v1`, `vibra-diagnostics-v1`,
`vibra-syntax-v1`.

## Prerequisites

- Read: [architecture](../architecture.md) section 2, "The dependency
  graph", and row I11; [questions](../spec-questions.md) Q4;
  [06 Native execution](../../../../spec/06-runtime.md#native-execution).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `Cargo.toml:21` | `vibra-diagnostics-v1 = { path = "crates/vibra-diagnostics-v1" }` | the five workspace entries that leave |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:23` | `const ARCHITECTURE: &[(&str, &[&str])] = &[` | the table equals the manifests, both ways |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:368` | `const NATIVE_TRACK_V1_CRATES: &[&str] = &[` | removed |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:378` | `const NATIVE_TRACK_CRATES: &[&str] = &[` | the native crates and what each may name |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:676` | `fn only_the_native_track_depends_on_the_v1_host_provider() {` | removed |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:863` | `const UNSAFE_CRATES: &[&str] = &[BRIDGE_CRATE, FS_SCOPE_CRATE];` | unchanged: the two unsafe places |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:1164` | `fn the_bridge_carries_no_compiler_ir() {` | the bridge names the runtime, the vocabulary of `vibra-ir`, and `vibra-host` |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:1226` | `fn only_codegen_depends_on_cranelift() {` | unchanged |

## Files owned

- `Cargo.toml`
- `Cargo.lock`
- `crates/vibra-ir-v1/`
- `crates/vibra-host-v1/`
- `crates/vibra-native-v1/`
- `crates/vibra-diagnostics-v1/`
- `crates/vibra-syntax-v1/`
- `crates/vibra-exec/Cargo.toml`
- `crates/vibra-lower/Cargo.toml`
- `crates/vibra-nexus/Cargo.toml`
- `crates/vibra-nexus-eval/Cargo.toml`
- `crates/vibra-codegen/Cargo.toml`
- `crates/vibra-nexus-bridge/Cargo.toml`
- `crates/vibra-build/Cargo.toml`
- `crates/vibra-conformance/Cargo.toml`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`

## Ordered tasks

1. Delete the five crates and their workspace entries. Invariant: no
   manifest, lock file, or source file of the workspace names one of them,
   the archive directory aside.
2. Set the edges of the architecture's graph: the bridge gains
   `vibra-host`; `vibra-build` gains `vibra-host` and `vibra-workspace`;
   `vibra-conformance` gains `vibra-build`, `vibra-lower`, `vibra-exec`,
   `vibra-nexus`, `vibra-nexus-eval`, and `vibra-host`; the bridge's test
   edge to `vibra-ir`, which step 02 set, becomes the crate's own edge.
   Set the test-only edges: the tests of
   `vibra-lower` name `vibra-workspace`, `vibra-nexus`, `vibra-nexus-eval`,
   and `vibra-host`; the tests of `vibra-nexus-eval` name `vibra-host`;
   the tests of `vibra-codegen` name `vibra-nexus-eval`. Invariant: the
   graph has no cycle; `vibra-nexus` names neither `vibra-host` nor a
   compiler crate, in any section.
3. The architecture table and its lists follow the manifests. The test of
   the bridge's dependencies states the three crates and the modules of
   `vibra-ir` the bridge may name (`arena`, `authority`, `trap`, `origin`,
   `external::host`, and the one name `external::IntegerType`).
4. Add the test of the single authority path: `vibra-nexus` names
   `vibra-host` in no section; among the native crates other than the build
   driver `vibra-build` (`vibra-exec`, `vibra-lower`, `vibra-nexus`,
   `vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`),
   `vibra-nexus-bridge` alone names `vibra-host` in `[dependencies]` or
   `[build-dependencies]`; `vibra-build` names `vibra-host` in
   `[dependencies]`; the `[dev-dependencies]` edges to `vibra-host` among
   native crates are exactly those of `vibra-lower` and
   `vibra-nexus-eval`; and no native crate, `vibra-build` included, holds
   an implementation of `HostContext` outside a test.

No file outside "Files owned" stops compiling when these tasks are done:
step 05 left no source or test file naming a deleted crate, so deleting
them and their manifest entries breaks nothing, and a new edge is used by
no file yet.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-authority-single-path` | negative | the manifests and sources of the native crates; then a copy of the table with `vibra-host` added to the runtime's row | `vibra-nexus` names `vibra-host` in no section; among the native crates other than `vibra-build`, `vibra-nexus-bridge` alone names `vibra-host` in `[dependencies]` or `[build-dependencies]`; `vibra-build` names `vibra-host` in `[dependencies]`; only `vibra-lower` and `vibra-nexus-eval` name `vibra-host` in `[dev-dependencies]`; no native crate holds an `impl HostContext` outside tests; the copy fails against the manifests | architecture, row I11 |
| the table equals the manifests | positive | every manifest, every section | equal both ways | execution model |
| the old crates are gone | negative | a scan of manifests, sources, and the lock file for `-v1` | none outside `archive/` | M1 architecture, decision 5 |
| the graph is acyclic | positive | `cargo metadata` | resolves; no native crate is reached from `vibra-workspace` or `vibra-cli` | standing rule: no dependency cycles |
| unsafe stays in two places | positive | the unsafe scan | the bridge and the file-scope adapter | questions, Q4 |
| nothing else moved | positive | the tests of every crate whose manifest changed | pass | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo metadata --locked --offline --format-version 1 > $null
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-exec -p vibra-lower -p vibra-nexus -p vibra-nexus-eval -p vibra-codegen -p vibra-nexus-bridge -p vibra-build --all-features
cargo test --locked --offline -p vibra-conformance --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

The whole native path.

## Excluded

Any use of a new edge; any source change beyond what deleting the crates
forces.

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with the edge added.
- [ ] The report lists every edge added, with the step that first uses it.
- [ ] The validation commands exit 0.
