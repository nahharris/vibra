# Step 13 projections

The [step guide](../steps/13.md) covers field reads under X3-11: a projected
value remains valid after its container is released. Branch
`m1/13-projections`.

## Expected behavior and probes

- [Names and paths](../../../../spec/01-source-language.md#names-and-paths),
  [Declared types](../../../../spec/02-type-system.md#declared-types) and
  [Evaluation](../../../../spec/06-runtime.md#evaluation): a field read
  yields the selected component of a record. A tuple has no field index.
  The receiver is evaluated once. Dropping the container does not
  invalidate a live child ([Reclamation](../../../../spec/06-runtime.md#reclamation)).
- Lowering. `layout::field` resolves the name on the product layout of
  step 09 and refuses a missing name before any index is taken.
  `layout::subject_type` recovers the checked type of a call, a binding
  and a chained read. Emission evaluates the receiver into a temporary,
  reads the cell, then drops the temporary. The projected value keeps its
  own reference.
- Host tests in `crates/vibra-lower/tests/it/projections.rs`, each against
  the interpreter and on the stepper at quota one and unbounded, with
  nothing live after the run: declared and structural order, a call, a
  binding, two nested records, a temporary, two aliases, a `Bool` field
  used as an `if` condition, and a `U8` field passed where a `U8` is
  required.
- `Inst::Cell` already existed. The verifier still requires an object and
  records `ANY` of the cell; it does not establish a field name or bounds.
  `a_cell_read_requires_an_object_and_leaves_the_index_to_the_runtime`
  rejects a scalar receiver and accepts an unread index.
  `a_projected_cell_is_accepted_where_an_integer_scalar_is_required` holds
  a later branch to that `ANY` result. The stepper tests
  `a_projected_cell_outlives_its_parent_and_aliases_twice`,
  `an_invalid_index_traps_and_a_scalar_receiver_is_rejected` and
  `a_projected_scalar_branches_on_both_quotas` cover release, a bad
  runtime index and a typed scalar use.

## Inventory

`form Expr::Field` is supported on Windows; its owner passes to
v0.0.3-m2. `other pattern` and `entry parameter that is a record` stay
gaps: neither follows from field access.

Stepper and Windows each move from 138/395 matched at `origin/v0.0.3/m1`
(`6f8c4231`, after steps 04, 12, 16 and 22) to 141/396:

- `V2-TYPE-NOMINAL-field-read-str` (new, `Str` fields only)
- `V2-TYPE-NOMINAL-field-read` (`U64` beside `Str`, measurable after 04)
- `V2-TYPE-NOMINAL-structural-record-order` (reverse-written `I32` and
  `Str`, measurable after 04)

`V2-CONTRACT-where-generic-bare` stays pending: it also destructures a
product and returns `I32` through a generic invariant. Linux and macOS
are unchanged.

## Local verification

Tested head `ac4439fae8ebe3f69d7c169978e537a4455825da`, after merging
`origin/v0.0.3/m1` through `6f8c4231`. Windows x86_64-pc-windows-msvc,
rustc 1.96.1 (31fca3adb). Logs in the worktree under
`target/13-verify-final3/` (not committed). ABI remains 10, as landed by
step 04. No frame, registry, diagnostic or schema change.

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| same with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| boundary tests | 0 |
| `git diff --check` | 0 |

Archive SHA-256: system
`E99815A5BD72786560D780E375DA6F11D6189181CCFCF804E4006863D980999F`;
harness `342C1BCEC7199D4626B7B6910A7E6197F4CE2EBAC8309643A4C8B0CC4250C67F`.
Workspace 3,841 passed, 0 failed, 6 ignored. Corpus 1,792 passed.
Interpreter 396 matched. Stepper and Windows 141 matched, 255 unavailable.
