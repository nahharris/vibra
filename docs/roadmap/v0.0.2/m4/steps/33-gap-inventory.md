# Step 33: gap-inventory

Kind: evidence. The gap inventory: one row for everything the native path
does not support, per platform, with the milestone that owes it, and a
test that holds each kind of row to the code's own list, so a gap cannot
be dropped by omission.
Depends on: 31.
Crates: `vibra-conformance`, `conformance`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q5, Q15;
  [architecture](../architecture.md) sections 1 and 4 and rows I3, I28;
  [07 Required coverage](../../../../spec/07-diagnostics-and-conformance.md#required-coverage),
  item 13; [v0.0.3](../../../v0.0.3/README.md), for the owners;
  the [remainder list](../../../nexus/x2-01-remainder.md); the reports of
  steps 02, 05, 12, 21, and 25, which name what each left out.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-lower/src/lib.rs:118` | `pub mod form` | `SLICE` and `REFUSED`: the rows of kind `form` |
| `crates/vibra-ir/src/external/compiler.rs:332` | `pub enum CompilerIntrinsic {` | the rows of kind `intrinsic` |
| `crates/vibra-ir/src/external/host.rs:266` | `pub enum HostOp {` | the rows of kind `hostOperation` |
| `crates/vibra-ir/src/external/host.rs:91` | `pub enum HostInterface {` | the rows of kind `interface` |
| `crates/vibra-host/src/recipe.rs:60` | `pub enum Provider {` | the rows of kind `provider` |
| `crates/vibra-conformance/tests/it/coverage.rs:313` | `pub(super) fn audit(milestone: &Milestone) -> Findings {` | the audit the completeness test joins |
| `crates/vibra-conformance/tests/it/coverage/m3.rs:1` | `//!` | the model of rows bound to a document |

## Files owned

- `conformance/native-gaps.tsv`
- `crates/vibra-conformance/src/parity.rs`
- `crates/vibra-conformance/tests/it/coverage.rs`
- `crates/vibra-conformance/tests/it/coverage/m4.rs`
- `crates/vibra-conformance/tests/it/coverage/gaps.rs`

## Ordered tasks

1. The file: a header, then `kind`, `name`, `windows`, `linux`, `macos`,
   `owner`, tab-separated; a platform cell is `supported` or `gap`; the
   owner is a milestone of v0.0.3 and is empty only when the three cells
   are `supported`. The reader rejects a duplicate, an unknown kind or
   cell, and a gap without an owner.
2. Rows, by kind: `form`, every name of the lowering's list; `intrinsic`,
   every row of the compiler registry; `nativeRow`, every row of the
   native registry; `hostOperation`, every operation; `interface`, every
   host interface; `provider`, every provider and resource kind;
   `coverage`, each requirement of item 13 of the required coverage;
   `operation`, each case operation an executor runs (`interpret`,
   `workspaceRun`, `workspaceTest`); `command`, `build`; `suite`, each
   test of the remainder list that has no home. The rows of
   `Expr::WidenToInterface` and of a contract call without a static
   target include a receiver that holds either a grant or a package's own
   type (X3-15, and X3-29 for its plans). The rows of the `Bytes` and
   `Str` constructors are `gap` with the owner of the intrinsics that pack
   them, `bytes.fromList` and `str.fromChars` (Q-01 of the second gate).
   The memory limit of the system profile is the toolchain's choice and no
   chapter states it, so it is a note of the file's header and no row
   (P-05). On Linux and macOS every
   row is `gap`, owned by the milestone that brings those platforms.
3. The completeness test, per kind: the names in the file equal the
   code's enumeration, and a `supported` cell is true: the form is in
   `SLICE`, the intrinsic in `INTRINSIC_ROWS`, the operation performed by
   some program of the slice (the execution IR has its row and the slice
   can make a value of each of its argument types), the interface and
   provider accepted by the launcher. The enumeration is read from the
   code, never restated.
4. The parity inventory's reader gains the cross-check: a case is
   `matched` on a platform only if no form, operation, or interface it
   uses is a `gap` there.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| completeness of a kind | the file as written; against: a name removed, a name invented, a variant added to a copy of the code's list |
| truth of a cell | `supported` for a form of `SLICE`; against: `supported` for a form of `REFUSED`, `gap` for a form of `SLICE` |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-gaps-complete` | negative | the file against every enumeration; then, per kind, a copy with one name removed, one invented, and one cell inverted | complete and true as written; each copy is reported by kind and name | M4 README, "Exit evidence" |
| every gap has an owner | negative | a copy with an owner erased, and one with a milestone that does not exist | both rejected by the reader | questions, Q5 |
| the old constructs are named | positive | the constructs the old lowering admitted and the reports of steps 02 and 05 list | each is a row | architecture, section 1 |
| item 13 is itemised | positive | the rows of kind `coverage` against the sentences of item 13 | one row per requirement; those the slice meets are `supported` on Windows with the test that meets them | 07 Required coverage |
| parity agrees with the gaps | negative | a copy of the parity inventory that marks `matched` a case using a refused form | rejected by the cross-check | 07: "The parity inventory lists every executable case once, with its owner." |

## Diagnostics and schema changes

None. `conformance/native-gaps.tsv` is new.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-conformance --all-features
git diff --check
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

Everything the file marks `gap`.

## Excluded

Closing a gap; estimating one.

## Completion evidence

- [ ] Each row is a test, named in the report; the `ATK-` row was seen to
      fail with a wildcard arm in one enumeration.
- [ ] The report gives the count of rows by kind, cell, and owner.
- [ ] The validation commands exit 0.
