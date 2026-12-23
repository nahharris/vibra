# Step 35 dictionaries

[Guide](../steps/35.md) · X3-16 · branch `m1/35-dictionaries` ·
integration base `b1193a5b` · [merged verification logs](35-merged-logs.zip)

## Behavior

- [Evaluation](../../../../spec/06-runtime.md#evaluation) and
  [dict keys, equality, and order](../../../../spec/02-type-system.md#dict-keys-equality-and-order).
  A dict literal evaluates the key and then the value of each pair, in
  written order, and builds a `{K V}` tuple for each pair and a list of the
  pairs. It then makes a non-tail direct call to one insertion function
  for the whole program (`dict.rs`, `Unit::Insertion`). The call passes the
  function value of the key's static `Ordered.compare` and the pending
  pairs. The insertion is the binary insertion of the interpreter
  (`interp/compare.rs`). For each pending pair it calls the comparer on the
  new key and the key at `low + (high - low) / 2`. `less` and `greater`
  narrow the bounds. `equal` keeps the earlier key and puts the later value
  in its place. Otherwise the pair is spliced in at `low`. The pending
  entry and the search bounds are slots of the insertion's frame, so a
  comparer that suspends (a user `compare` at quota 1) resumes the same
  insertion.
- Representation. A `Dict(K V)` is held as a `LIST`-kind object of its
  `{K V}` entries in key order. The stdlib declares
  `type Dict(K V) of List({K V})`, and
  [representation latitude](../../../../spec/06-runtime.md#representation-latitude)
  lets an implementation unbox wrappers. The store's `DICT` kind is not
  produced. Entries are read with
  `list.slice` and a cell read, and rebuilt with `list.slice`, `list.append`
  and `list.concat`. A displaced value is released when the list that held
  it is dropped.
- `dict.entries` is appended to `INTRINSIC_ROWS` and `INTRINSICS` at
  position 205 (rule `[Object] -> LIST`), and `ABI_VERSION` goes from 20 to
  21. Nexus runs it through the native arena row: it accepts a `LIST`- or
  `DICT`-kind object and copies its cells into a new list.
- Keys. `layout::key_comparer` gives the static `compare` of a closed,
  nominal or builtin key whose implementation has no type parameters and no
  defaults. An atom, a tuple or a record key conforms structurally. A key
  open in a type parameter has no static member, and a generic
  implementation needs a selection. Each of these is refused as the new
  form `other dict key`, a gap owned by v0.0.3-m1. `dict.fromList` stays
  `unsupported intrinsic`: its stdlib body's key is open, and 30's
  `selectable` refuses the structural `Ordered`. The insertion takes the
  comparer as a value, so a select-based expansion can share it.
- Reachability. Before this step, a dict literal, a lookup or
  `dict.fromList` entered every `Ordered.compare` implementation, and
  through `Str.compare` it reached refused forms. `Facts::compare_keys` now
  makes a closed key reach only its static `compare`. An atom key reaches
  none, a tuple or record key reaches its components' compares, and an open
  key still reaches all of them. Only the unconditional edges change.
  `calls`, which the module-value cycle check reads, keeps every compare, so
  no verdict of the checker changes.
- Rendering. `vibra-conformance` `root.rs` reads a `Dict` result as that
  list of two-cell tuples and renders each key and value at its own type.

## Probes

- `vibra-lower` `tests/it/products.rs`
  `a_dict_runs_its_pairs_in_written_order_and_keeps_the_later_value`. It
  runs against the interpreter and on the stepper at quota 1 and unbounded,
  and checks that nothing stays live once the result is dropped. Unsorted
  `U8` keys from traced functions are entered in the order `three one one
  two three three`, and the repeated key keeps the later value. A repeated
  key whose earlier value is a list releases that list. The empty literal
  is the empty list of entries.
- `vibra-lower` `lib.rs`
  `str_patterns_and_structural_dict_keys_are_refused_but_bytes_and_package_wrappers_lower`.
  `Dict(Atom U8)` and `Dict({I32 I32} U8)` are refused as `other dict key`.
  `Dict(I32 U8)` lowers four units: `main`, `I32`'s `compare`, its function
  value and the insertion.
- `vibra-conformance` `expression_root.rs` `dict_literals_on_every_executor`
  judges the three new cases and `V2-TYPE-NOMINAL-dict-user-key` (a `Rank`
  key whose `compare` reverses `U8`) on the interpreter, the stepper at both
  quotas, and native code.
- `coverage/gaps.rs`
  `dict_entries_and_literals_are_supported_and_their_neighbours_stay_gaps`.
  Each of the three supported cells, inverted, is untrue. `dict.next`,
  `dict.fromList` and `other dict key` stay gaps.
- Row tables: `vibra-exec` `tests/it/intrinsic.rs`, `vibra-nexus`
  `intrinsic::tests` (operand count, the row list), codegen `totality.rs`,
  the nexus-eval stepping test, and the bridge pins (`boundary.rs`,
  `admission.rs`, `misuse.rs`).
- Red check: with `less` and `greater` swapped in the insertion's switch,
  `a_dict_runs_its_pairs_in_written_order_and_keeps_the_later_value` fails.
  Restored afterwards.
- New cases, written from 06 "Character, sequence and dictionary
  operations" and 02: `V2-RUNTIME-dict-integer-keys` (unsorted, repeated
  and negative `I32` keys), `V2-RUNTIME-dict-empty-integer-key` and
  `V2-RUNTIME-dict-entries-integer`.

## Accounting before integration

- Parity. A trial run with every M1-pending cell marked `matched` found one
  guide case that agrees on the stepper and Windows:
  `V2-TYPE-NOMINAL-dict-user-key`. It moved, with the three new cases. No
  matched cell went stale. The other guide cases stay pending:

  | Case | First refusal |
  | --- | --- |
  | `V2-TYPE-NOMINAL-dict-order-and-duplicate` | non-static contract call (reached through `Str.compare`) |
  | `V2-TYPE-INTERFACE-dict-entries` | non-static contract call |
  | `V2-TYPE-INFER-empty-dict-expected` | non-static contract call |
  | `V2-SRC-CALLS-order-observed` | non-static contract call; assertion order needs test execution |
  | `V2-TYPE-NOMINAL-dict-key-atom` | other dict key |
  | `V2-TYPE-NOMINAL-dict-key-tuple` | other dict key |
  | `V2-TYPE-GENERIC-dict-bounded-key` | other dict key |
  | `V2-TYPE-GENERIC-dict-key-of-type` | `Expr::Lookup` (step 38) |
  | `V2-TYPE-CONVERT-dict-from-list` | unsupported intrinsic `dict.fromList` |
  | `V2-TYPE-CONVERT-dict-from-list-duplicate` | unsupported intrinsic `dict.fromList` |
  | `V2-SRC-CALLS-default-dict` | other literal |

- Gaps: `form Construction::Dict`, `intrinsic dict.entries` and
  `nativeRow dict.entries` are supported on Windows, with owner v0.0.3-m2.
  The new row `form other dict key` is a gap owned by v0.0.3-m1.
  `dict.fromList` and `dict.next` stay gaps.

## Original verification (tested SHA `d1a0373a`)

Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb). `origin/v0.0.3/m1`
was fetched before and after the run and had not moved from `7318480f`, so
the merge was empty. Archive SHA-256: system `61DAFB3F...9E771`, harness
`D63F5A4F...A7EF5`. All exits 0: system archive, harness archive,
`vibra-build` (48 passed), differential (44), coverage (32), workspace
`--no-fail-fast` (46 result lines, 3,990 passed, 0 failed, 6 ignored), corpus
(1,865 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 464 matched;
stepper 274 matched, 190 unavailable, 0 failed; native the same), `fmt
--check`, clippy, Linux clippy, `doc`, boundary selection (46), `git diff
--check`. Stepper and Windows went from 270 of 461 matched at the base to 274
of 464. The [logs](35-logs.zip) hold each gate's output and exit status.

## Merge onto 37 and 31

Merge `9e7f5b4f` integrated `496feb6b` at ABI 20. All 13 gates passed
(4,015 workspace tests and 1,876 corpus cases). Step 50 took ABI 20 during
that run. Merge `fc31b14b1bd7e2676e557875ab6a82b5dfc9526f` integrated
`b1193a5b` and raised the ABI to 21. The fetch and merge immediately before
the second sweep found no further changes. Step 52 (`d36ed6d3`) arrived
during that sweep and is outside the tested base. It keeps ABI 20 upstream.

Byte rows 199–204 and `nexus_sealed` retain their positions. Both lists end
at `dict.entries` (205, 206 rows). ABI 20 lacks that row. Admission pins
are (22, 21), (20, 21), (2, 21), previous 20 and fixture 21. The agreed
representation remains a key-ordered list of tuples. Equal keys keep the
first key and last value. The module-value cycle check stays conservative.
Step 56 owns `other dict key`. Both differential inventory checks passed
without extra promotions. The Str-keyed guide cases and `dict.fromList`
remain unavailable. The refusal table above describes the original run.

[Final logs](35-merged-logs.zip) cover all 13 commands on `fc31b14b`, each
with exit 0. On Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb),
both bridge archives built before linked tests. SHA-256 digests follow.

- System `9D5053F3B67E096B92DAE7E40A45BB856D03BD171CA0FAFDA3025947FD3CF970`
- Harness `D5957602886AD4EC3E7276CADCEB679C7A42986F2848996603778717F2213FCB`

Build 50, differential 45, coverage 32 and boundary 46 passed. Workspace
had 4,020 passed, 0 failed and 6 ignored across 46 targets. Corpus had
1,877 passed, 0 failed, unknown or unavailable. Interpreter matched 476.
Stepper and Windows each moved from 289/473 to 293/476 at quotas one and
unbounded, with 183 unavailable and no differences. Native workspaceRun
diagnostics remain excluded. Formatting, Windows and Linux Clippy,
documentation and diff checks passed. Linux was linted only. Review and
CI remain pending.
