# Step 14 private representation

The [step guide](../steps/14.md) covers representation visibility under
X3-11: the same representation stays private across module imports. Branch
`m1/14-private-representation`.

## Expected behavior and probes

- [Representation visibility](../../../../spec/02-type-system.md#representation-visibility),
  [Patterns](../../../../spec/01-source-language.md#patterns),
  [Brands](../../../../spec/03-effects.md#brands) and
  [Evaluation](../../../../spec/06-runtime.md#evaluation):
  `representation @private` hides a type's constructor, its unwrapping and
  destructuring patterns, and its field reads from every other module.
  `representation @public` exposes them wherever the type is visible. When
  the section is omitted, the representation has the declaration's own
  visibility. Use of a hidden constructor, pattern, or field is
  `@name.inaccessibleRepresentation`.
- The checker already decides that access before lowering.
  `types/check/expr.rs:hidden` gates constructor access and `field_read`.
  `types/check/expr/patterns.rs:case_level` and `construct_level` check the
  pattern owner. Lowering takes only a checked program. There is no
  visibility instruction, ABI, frame, registry, diagnostic or schema change.
  ABI remains 13, as landed by step 34.
- Host tests in `crates/vibra-lower/tests/it/private.rs`, each against the
  interpreter and on the stepper at quota one and unbounded, with nothing
  live after the run: the owner builds, unwraps and matches a private
  wrapper; a private field is read in the owner; a public representation
  and an omitted section stay open; the owner builds and matches a private
  variant; a factory value crosses the import and returns unchanged; imported
  private uses are refused before lowering, with a following valid
  declaration still checked; a public or omitted representation is
  constructed across modules; a same-shaped type from another module is not
  the imported type; a forged brand is refused and never lowered; lowering
  emits no visibility instruction.
- Conformance cases written from the spec:
  `V2-TYPE-NOMINAL-representation-private-owner`,
  `V2-TYPE-NOMINAL-representation-private-owner-read`,
  `V2-TYPE-NOMINAL-representation-public-owner`,
  `V2-TYPE-NOMINAL-representation-omitted-owner` and the two-module factory
  `V2-TYPE-NOMINAL-representation-private-factory`. Each interpret case
  names `entry = '@app.main.main'`.
  `private_representation_matches_on_both_executors` formats each interpret
  case, rechecks it and judges it on the interpreter, the stepper and
  linked Windows code. The existing negative cases keep
  `@name.inaccessibleRepresentation`. `V2-GRANT-brand` stays pending: it
  uses `logs.wrap` and TestWorld.

## Inventory

No new form key. `Construction::Wrapper`, `Construction::Case`,
`Construction::Record`, `Construction::Tuple` and `Expr::Field` stay
supported. `form::SLICE.contains` still decides each form row.

Stepper and Windows each move from 180 of 428 matched at
`origin/v0.0.3/m1` (`ff6beec7`, after steps 20, 24, 34, 58 and 74) to 185
of 433:

- `V2-TYPE-NOMINAL-representation-private-owner`
- `V2-TYPE-NOMINAL-representation-private-owner-read`
- `V2-TYPE-NOMINAL-representation-public-owner`
- `V2-TYPE-NOMINAL-representation-omitted-owner`
- `V2-TYPE-NOMINAL-representation-private-factory`

`V2-GRANT-brand` stays pending. Linux and macOS are unchanged.

## Local verification

Tested head `358fb370f3bda9a5dabf6e6cd80e7bc38aad62fe`, after merging
`origin/v0.0.3/m1` through `ff6beec7`. Windows x86_64-pc-windows-msvc,
rustc 1.96.1 (31fca3adb). Logs in the worktree under
`target/14-verify-merged/` (not committed). ABI remains 13. No frame,
registry, diagnostic or schema change.

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 (48 passed) |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 (42 passed) |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 (30 passed) |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| same with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| boundary tests | 0 (46 passed) |
| `git diff --check` | 0 |

Archive SHA-256: system
`6EB49C5378062B45AEEE53D3397327334E9AFCCBE69F323093D97804949DF9E5`;
harness `1ECBCC136E137BF6C9CCD2ECC01A7C4CD912A3BA63E431C26ABB184D104DAD73`.
Workspace 3,906 passed, 0 failed, 6 ignored, 46 result lines. Corpus 1,832
passed, 0 failed, 0 unknown, 0 unavailable. Interpreter 433 matched.
Stepper and Windows each 185 matched, 248 unavailable, 0 failed.
