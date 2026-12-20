# Step 58 grant shapes

The [step guide](../steps/58.md) covers X3-29: an entry parameter that is a
structural record of grant shapes, nested or not, receives exactly its
named grant leaves. Branch `m1/58-grant-shapes`.

## Rule and probes

- [Targets](../../../../spec/04-programs-and-packages.md#targets): "A
  parameter of a record type has one leaf for each field, named by the
  parameter and the field, and so on through nested records". The
  checker lists the leaves in parameter order and then in canonical field
  order. A tuple of grants is no entry parameter type
  (`V2-PROJECT-entry-parameter-tuple`), so no tuple shape exists to map.
- [Startup order](../../../../spec/04-programs-and-packages.md#startup-order):
  a refused optional leaf is bound to `Option.none()`. A leaf inside a
  record is processed like any other leaf, in the byte order of its full
  spelling.
- Lowering. `layout::entry_shapes` gives each parameter its grant shape:
  a leaf (with the `some` and `none` indices of an optional one), or a
  record of shapes in storage order. `entry_params` holds each name the
  binding plan gives to its position. The field part must equal the
  checked field names of the leaf there. The first part must be the same
  for every leaf of one parameter and different from the others. The
  checked program does not hold parameter names. A count that differs
  stays `LowerError::LeafCount`. A name that differs is the new
  `LowerError::LeafName { position, leaf }`, which callers treat as an
  invalid checked program, as they treat `LeafCount`.
- When some parameter is a record, `emit::record_entry` adds one function
  and makes it the program's entry. It takes the leaves, builds each
  record innermost first with `Inst::Build` of `ObjectKind::Record`, moves
  every leaf into exactly one cell or argument, and calls the user's entry
  with `Terminator::TailCall`. The user's entry keeps its own frame,
  guards and ending, and calling it from elsewhere is unchanged. An entry
  of leaves only adds no function. Every instruction and the terminator of
  the added function have the origin of the entry. No instruction, ABI,
  frame, registry, diagnostic or schema change: ABI stays 11.
- Rust tests. `vibra-lower` `host.rs`:
  `a_record_parameter_is_built_from_its_leaves` (two nested records with
  one optional leaf and a leaf after the record; exact instructions and
  verification), `an_entry_of_leaves_adds_no_function`,
  `a_malformed_leaf_mapping_is_an_error` (a swap, a wrong or missing
  field, a field on a leaf, another parameter's first part, a repeated
  parameter, no `@`, an empty name, three wrong counts), and
  `an_entry_parameter_that_is_no_grant_shape_has_no_program`.
  `vibra-nexus-eval` `grants.rs`:
  `a_record_of_leaves_holds_each_grant_in_its_cell`. At both quotas it
  checks the required cell and the optional cell, `some` or `none`.
  Nothing is live after a run that releases the record. `coverage/gaps.rs`
  `a_record_entry_parameter_is_supported` checks the inventory row against
  the slice, and an inverted cell is reported untrue.
- Negative control. With the cells of each built record reversed, the
  nested case failed on the stepper and on Windows ("expected accepted,
  observed unknown"). Both passed again after the restore.

## Corpus

Two new `workspaceRun` cases, written from the spec:

- `V2-GRANT-entry-record-nested`: `io: {std: {out log: Option(...)}}`
  then `tail`; three stdout leaves, the optional one acquired.
- `V2-GRANT-entry-record-optional-absent`: `files: {notes:
  Option(DirReadText)}` over a missing fixed path is refused and arrives
  as `Option.none()`, then `out` writes.

Each event, ordinal, origin span, seed and byte was derived by hand from
06 Audit trace and 04 Startup order. The two workspace revisions are
identity hashes of the snapshot and were taken from the toolchain's first
observation. Every other field matched on the first comparison.

Both are matched on the interpreter, the stepper and Windows, unbounded
and at a quota of one. `V2-GRANT-release-optional-absent` and
`V2-RUNTIME-run-stale-approval-reported` no longer stop at the record
entry. They now stop at `Expr::Closure` and stay pending.

## Inventory

`form entry parameter that is a record` moves from `REFUSED` to `SLICE`.
It is supported on Windows, and its owner passes to v0.0.3-m2. Stepper and
Windows went from 164 of 414 to 166 of 416 matched before the merge of
step 74.
On the merged head, after step 74, the count is 168 of 418. Linux and macOS
are unchanged.

## Local verification

Tested head `98a4db9075ae44b3499fb4c450c4d72b48182c5a`, after merging
`origin/v0.0.3/m1` through `4b4b03de` (step 74). The tested head carries
only this file's verification section beyond that. Windows
x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb). Logs are outside the
repository and not committed.

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 (48 passed) |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 (42 passed) |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 (29 passed) |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| same with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| boundary tests (`architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::`) | 0 (46 passed) |
| `git diff --check` | 0 |

Archive SHA-256: system
`B6CC4E6CF6C0A98EA389E5A04A7DEA3216019D34022CA75EE89D61B0000EAAF0`;
harness `0DB4E2A786178DEF2A67E667D0D7A0659427FCE27C6ACA5CE472F4CE806C068D`.
Workspace 3,863 passed, 0 failed, 6 ignored, 46 targets. Corpus 1,816
passed, 0 failed, 0 unknown, 0 unavailable. Interpreter 418 matched.
Stepper and Windows each 168 matched, 250 unavailable, 0 failed.