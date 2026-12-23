# Step 39 — Iteration

Spec sections: 02 Dict keys, equality, and order, Iteration; 06 Native
implementations, Value arena. Quotas: unbounded and one on every stepper and
native run.

## Rows

`list.next` (238) and `dict.next` (239) are appended to `INTRINSIC_ROWS` and
`INTRINSICS`, which now hold 240 rows. The ABI goes from 25 to 26. No host
operation, instruction or status is added.

- Both take one LIST object and answer the `Option({Item Self})` object. A
  dict is the LIST of its `{K V}` tuples in key order, so a dict item is that
  tuple and the pair nests as in the source type.
- The length is read before the first cell. An empty sequence answers `none`
  and reads no child.
- The remainder is an immutable list of its own, made by the copy of
  `list.slice` and charged one unit per element of the remainder. There is no
  cursor on the source. The operand is not changed.
- A failed allocation of the pair or of the enclosing case releases what was
  made before it.
- `Str`, `Bytes` and `Option` iterate through their library source.

## Checks

`vibra-nexus` unit tests: first element and remainder, the same step twice,
dict entries, independence from a released operand, wrong operands, and an
allocation failure at every limit. `vibra-lower` `iteration.rs`: programs on
the interpreter and on the stepper at both quotas.

New corpus cases, written from 02: `V2-TYPE-INTERFACE-iter-next-exhausted`,
`-iter-next-dict-entries`, `-iter-next-independent` and `-iter-next-library`.

## Inventory

`intrinsic` `list.next` and `dict.next` are supported on Windows, owned by
v0.0.3-m2. Neither has a `nativeRow`. The stepper and Windows each gain 74
matched cells: 70 that were pending and the four new cases. They include the five
cases of the guide, `V2-SRC-CALLS-lookup-dict`,
`V2-GRANT-release-optional-absent` and
`V2-RUNTIME-run-stale-approval-reported`. Cases of steps 40 and 41 (adapters,
folds, collect) are among them, because their library source now lowers.

Eight cells stay pending. Four `V2-PROJECT-test-*` cases need the reduction
limits of step 73. `V2-SRC-CALLS-default-dict` needs `other literal`.
`V2-TYPE-CONVERT-dict-from-list`, `V2-TYPE-CONVERT-dict-from-list-duplicate`
and `V2-TYPE-GENERIC-dict-bounded-key` need `dict.fromList`.

The tests that used `Iter.next([1u8])` as their refused example convert a
list to a dict, refused for `dict.fromList`.

## Verification

Tested at a1d2c3c9, the merge of `origin/v0.0.3/m1` at eae15a24. The commit
after it changes only this page, its logs and the step row. Step 73 landed at
655fb156 during the run and is not included. Windows x86_64-pc-windows-msvc.
Archives:

- System 2815E6405D851C57706721D21F5BAA8AE703BABA4C103B4BC19990F1B300F4D3
- Harness A6F23C4BD4D64FB245EF23F80A78900FDA811CB787796054CAA11F3C48CC9647

The commands are those of `affected.ps1`, for the 14 crates it lists. Its one
`cargo test` was split: the same build with `--no-run`, then each test binary
on its own, several at a time, the conformance binary in five disjoint parts.

| Command | Exit |
| --- | --- |
| both `vibra-nexus-bridge` archives | 0 |
| tests of the 14 affected crates, `--all-targets --all-features` | 0 |
| corpus runner over `conformance/cases`, no cache hit | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy` on the affected crates, `-D warnings` | 0 |
| `cargo clippy --workspace --target x86_64-unknown-linux-gnu`, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `git diff --check`, `check-table.ps1` | 0 |

Tests: 3354 passed, 0 failed, 5 ignored in 35 result lines. Corpus: 1908
passed, 0 failed, unknown or unavailable. Interpreter matched 506. Stepper
and Windows each moved from 424 of 502 to 498 of 506 matched, with 8
unavailable and 0 failed, at both quotas. No first difference. Linux was
linted only; macOS was not run. Review and CI pending. Logs:
[39-logs.zip](39-logs.zip).
