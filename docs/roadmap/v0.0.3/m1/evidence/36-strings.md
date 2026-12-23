# Step 36 — Strings

Spec sections: 06 Character, sequence and dictionary operations, Native
implementations, Value arena; 02 Dict keys, equality, and order,
Interfaces. Quotas: unbounded and one on every stepper and native run.

## Rows

ABI 25 appends seven compiler rows at 231 through 237, after the three grant
narrowings of step 48, in both
`INTRINSIC_ROWS` and the runtime's `INTRINSICS`: `str.concat`,
`str.length`, `str.slice`, `str.toChars`, `str.fromChars`, `str.toUtf8`
and `str.fromUtf8`. `str.equal` stays at its earlier position. The
verifier classes: `str.length` takes an object and answers a `W64`;
`str.concat` takes two objects; `str.slice` takes an object and two `W64`
bounds; the other four take one object. Each answers an object.

`Context::intrinsic` runs them through the building-row protocol of
`vibra_native::arena::call`: measure, allocate, fill. A slice reserves its
`some` holder and `fromUtf8` its `ok` holder before filling, so an
allocation failure leaves nothing half built and is the memory host
event. A slice out of bounds is `none`. `fromUtf8` over ill-formed bytes
is `err(invalidFormat)` and builds no text. `fromChars` checks every
element is a scalar before it builds anything. Each row charges the
larger of what it reads and what it writes. `str.toChars` also reads an
atom, whose canonical spelling is its text.

## Lowering

- The registered `Str` wrapper packs with `str.fromChars`, and its pattern
  unpacks with `str.toChars`, as `Bytes` does with `bytes.fromList` and
  `bytes.toList` (`layout.rs` `Part::Unpack`, `emit.rs` `packing`). A
  user wrapper keeps its one-cell layout. The form `Str constructor`
  moves from the refused list to the slice.
- `Ordered` has a structural row for `Atom` (`compare.rs` `atom_order`).
  It reads both spellings with `str.toChars` and walks them in a loop:
  the first differing scalar decides, else the shorter is `less`. Scalar
  order is the order of UTF-8 encodings, so this is the order by the
  UTF-8 bytes of the spelling that 02 states. 76's refusal of an
  `Ordered` call an atom can reach, and of a dict whose key mentions an
  atom, is gone, with the flag that carried it.

## Checks

- `vibra-nexus` `intrinsic.rs`: every registry vector of the text rows
  through the context; non-BMP scalars, combining marks and the empty
  text counted and sliced, with the source released before the result is
  read; round trips and overlong, truncated, surrogate, above-U+10FFFF
  and lone-continuation sequences as typed errors; allocation failure of
  every building row as the memory host event; a wrong operand kind as a
  toolchain defect.
- `vibra-lower` `selection.rs` `an_atom_is_ordered_by_its_spelling`: nine
  pairs, each the reference interpreter's answer as well.
  `destructure.rs`, `matches.rs` and `source.rs`: packed `Str` patterns
  lower and agree.
- New corpus cases, written from 06 and 02:
  `V2-TYPE-INTERFACE-str-scalar-boundaries` (a non-BMP scalar counted
  and sliced, an end past the length, the encoding, the text kept after
  unpacking), `V2-TYPE-INTERFACE-str-empty`,
  `V2-TYPE-INTERFACE-str-utf8-ill-formed` (six ill-formed inputs, one
  with a well-formed prefix) and `V2-TYPE-NOMINAL-atom-order`.

## Inventory

Both kinds of the seven new rows, and the form `Str constructor`, move to
supported on Windows, owned by v0.0.3-m2. Seven cells move from pending to
matched on the stepper and Windows, measured by the stale-cell tests
(`differential::the_whole_corpus_is_classified` and
`differential::every_windows_cell_says_what_native_code_did`):
`V2-RUNTIME-run-stdin`, `V2-RUNTIME-trace-library-origin`,
`V2-TYPE-INTERFACE-bytes-members`, `-str-members`,
`-str-representation`, `-str-utf8` and `V2-TYPE-NOMINAL-dict-key-atom`.
The four new cases are matched. `V2-TYPE-INTERFACE-str-order` and
`-str-trim` stay pending: `Str`'s `Ordered` and `trim` reach `list.next`
(step 39).

Stepper and Windows each move from 386/490 to 397/494 matched; Windows
cells pending on v0.0.3-m1 go from 104 to 97. Gap rows owned by
v0.0.3-m1 go from 38 to 23.

The examples that stood for a refusal now lower, so the tests that need
one use another: a list lookup (`Expr::Lookup`, step 38) in the lowering,
build and conformance tests; `V2-RUNTIME-run-stale-approval-reported` and
`V2-GRANT-release-optional-absent`, refused for `list.next` and
`dict.next` (step 39), in the differential and gap tests; `list.next` as
the row no rule covers in the exec, codegen and stepper tests.

## Verification

Integration base `origin/v0.0.3/m1` at dd04cf73 (step 47), merged once
in f15e98fb; no row or ABI conflict. Tested at f15e98fb plus this page
and the step row. Windows x86_64-pc-windows-msvc, rustc 1.96.1
(31fca3adb). Archives rebuilt on the merged head:

- System 30C34AA0186BDC4B334481AC263A81755A54470C0851BFB99F4F45292A718D7E
- Harness 18739E47928322C25B37B88CD7EC5CCA8FD7EE2D108829EDC7F46320F1288655

| Command | Exit |
| --- | --- |
| both `vibra-nexus-bridge` archives | 0 |
| `affected.ps1` tests, 14 affected crates, `--all-targets --all-features` | 0 |
| `cargo run -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy` on the affected crates, `-D warnings` | 0 |
| `cargo clippy --workspace --target x86_64-unknown-linux-gnu`, `-D warnings` | 0 |
| `cargo doc --workspace --no-deps`, `RUSTDOCFLAGS=-D warnings` | 0 |
| `git diff --check` | 0 |

The `affected.ps1` run passed its tests (3332 passed, 0 failed, 5 ignored
across 31 targets) and was stopped at the two-hour limit of this session
during its corpus stage; the corpus, formatting and Clippy were then run
on their own with the same commands. Corpus: 1896 passed, 0 failed,
unknown or unavailable. Interpreter matched 494. Stepper and Windows each
matched 397, unavailable 97, pending 0, failed 0, at both quotas. No first
difference. Linux was linted only; macOS was not run. Review and CI
pending. Logs: [36-logs.zip](36-logs.zip).

## Merge onto step 48

`origin/v0.0.3/m1` at a5a7efd4 merged in b4e53890. Step 48 keeps rows 228
through 230; the seven text rows moved to 231 through 237 and the ABI to 25.
The verification above is of the earlier merge, at ABI 24. This one is of
24c4274a plus this page.

Step 48's pending text cells were measured again. `V2-RUNTIME-run-stdin`,
`V2-RUNTIME-trace-library-origin`, `V2-TYPE-INTERFACE-str-members`,
`-bytes-members` and `-str-utf8` match on the stepper and Windows at both
quotas. `V2-GRANT-release-optional-absent`,
`V2-RUNTIME-run-stale-approval-reported` and `V2-TYPE-INTERFACE-iter-bytes`
stay pending, refused for `list.next` (step 39). The stale-cell tests found
no other pending cell that matches.

Archives rebuilt on the merged head:

- System 369439759FEB94CC539D5186E92C8F6EB200A4E19B7E3190BBE79E746D6433B6
- Harness 896EE8F67BD66A07D360FA67F9FAC659CF253E5B71D74222B9C850BC63BBD111

`affected.ps1` exited 0 on every command: both archives, tests of 17
affected crates (3745 passed, 0 failed, 5 ignored across 37 targets), the
corpus runner, formatting and Clippy. Corpus: 1898 passed, 0 failed, unknown
or unavailable, with no cache hit. Interpreter matched 496. Stepper and
Windows each matched 410, unavailable 86, failed 0. Gap rows owned by
v0.0.3-m1: 19. The Linux workspace Clippy, `cargo doc`, `git diff --check`
and the step-table check exited 0. Linux was linted only; macOS was not run.
