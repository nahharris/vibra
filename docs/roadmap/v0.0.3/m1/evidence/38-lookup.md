# Step 38 — Lookup

Spec sections: 02 Application, Dict keys, equality, and order; 06
Evaluation. Quotas: unbounded and one on every stepper and native run.

## Lowering

No intrinsic row, host operation or instruction is added, and the ABI stays
at 25. `Expr::Lookup` moves from the refused forms to the slice.

- The collection is evaluated, then the index or the key, each once.
- An index of a `List`, `Str` or `Bytes` (`emit.rs` `lookup`) is compared
  with the length as a `U64` before anything is added to it, so no index
  wraps or is read as negative. The item is the one element of the slice at
  the index, through `list.slice`, or `str.slice` and `str.toChars`, or
  `bytes.slice` and `bytes.toList`. A miss builds `none` and has no slice
  and no cell read. The item holds its own reference before the collection
  is released.
- A key of a `Dict` is found by one function of the program (`dict.rs`
  `find`), a binary search over the key-ordered entries of step 35. It calls
  the key type's `Ordered.compare` through a function value, the key looked
  up on the left, with the bounds held in its frame across the call. The
  comparison is the static one of the key type or, for an atom, tuple,
  record or open key, the one selected at its descriptor. A key type with
  neither is refused as `other dict key`, as for a literal.
- `layout.rs` `subject_type` answers the `Option` of a lookup, so a `match`
  or a `let … else` takes one apart.

## Checks

`vibra-lower` `lookup.rs`, each program on the interpreter and on the stepper
at both quotas: the first and last position, the length, 2^32, both sides of
2^63 and the largest `U64` on the three indexed collections; empty
collections; a present `none` in a list and a dict; every key and every gap
of dicts of zero to five entries; a reversed order whose equal keys differ;
atom, tuple and open keys; evaluation order; one search per program; no read
on a miss; an item that outlives its collection.

New corpus cases, written from 02 and 06: `V2-RUNTIME-lookup-list-bounds`,
`-lookup-present-none`, `-lookup-bytes`, `-lookup-str-scalars` and
`-lookup-dict-reversed-key`.

## Inventory

`form Expr::Lookup` is supported on Windows, owned by v0.0.3-m2. No family
of collection is left out, so there is no residual row. Cells moved from
pending to matched on the stepper and Windows:
`V2-SRC-CALLS-lookup-list`, `V2-TYPE-INTERFACE-str-lookup`,
`V2-TYPE-CONTROL-let-else`, `V2-TYPE-GENERIC-dict-key-of-type`,
`V2-TYPE-GENERIC-bounded-type`, `-bounded-type-implementation`,
`-inferred-argument` and `V2-GRANT-dict-key-generic-box`. The five new cases
are matched.

Two cases of the guide stay pending on step 39. `V2-SRC-CALLS-lookup-dict`
has a `Str` key, whose `Ordered.compare` reaches `list.next`.
`V2-TYPE-GENERIC-dict-bounded-key` converts a list to a dict and folds it.

The tests that used a lookup as their refused example use
`Iter.next([1u8])`, refused for `list.next`, and
`V2-TYPE-INTERFACE-iter-next-pure`. The gap-owner tests use the form
`other literal`. Step 39 must replace the first two.

## Verification

Integration base `origin/v0.0.3/m1` at 62db2de4, unmoved before and after the
run, so the merge was empty. Tested at d689d40e; the commit after it changes
only this page and adds the logs. Windows x86_64-pc-windows-msvc, rustc
1.96.1 (31fca3adb). Archives:

- System 3BCD51D1012A59949BFDBEDA2B5D40F77362FCFBC579931DA4836082FF0560CC
- Harness 2404CD7D628F60CFD29FF16D6A7F2CE09115F68591D0617ACA5F7CACAEB7E557

The commands are those of `affected.ps1`, for the 12 crates it lists. Its
one `cargo test` was split: the same build with `--no-run`, then each test
binary run on its own, several at a time.

| Command | Exit |
| --- | --- |
| both `vibra-nexus-bridge` archives | 0 |
| tests of the 12 affected crates, `--all-targets --all-features` | 0 |
| corpus runner over `conformance/cases`, no cache hit | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy` on the affected crates, `-D warnings` | 0 |
| `cargo clippy --workspace --target x86_64-unknown-linux-gnu`, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `git diff --check`, `check-table.ps1` | 0 |

Tests: 3139 passed, 0 failed, 5 ignored in 31 result lines. Corpus: 1903
passed, 0 failed, unknown or unavailable. Interpreter matched 501. Stepper
and Windows each moved from 410 of 496 to 423 of 501 matched, with 78
unavailable and 0 failed, at both quotas. No first difference. Gap rows
owned by v0.0.3-m1 go from 19 to 18. Linux was linted only; macOS was not
run. Review and CI pending. Logs: [38-logs.zip](38-logs.zip).
