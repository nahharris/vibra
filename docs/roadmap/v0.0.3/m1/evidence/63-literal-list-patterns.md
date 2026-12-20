# Step 63 literal and list patterns

[Guide](../steps/63.md) · X3-12 · branch `m1/63-literal-list-patterns` ·
integration base `origin/v0.0.3/m1` at `b64be9c4` (steps 17 and 25,
merged in `c77fea65`; cut at `c1006569`) · [verification logs](63-logs.zip)

## Behavior

- [Patterns](../../../../spec/01-source-language.md#patterns) and
  [constant patterns](../../../../spec/02-type-system.md#constant-expressions-and-constant-patterns):
  `layout::pattern_parts` lowers `Pattern::Literal` and `Pattern::List`. A
  constant is expanded into the pattern of its value (`constant_parts`). An
  integer, a `Bool`, a `Str` or an atom leaf is one `Part::Equal`. A case
  tests its variant and then reads its fields. A tuple, a record or a user
  wrapper reads its components. A list first tests its length
  (`Part::Length`), then reads its elements in order. Any other leaf (`Char`,
  `Bytes`, `void`) has no comparison here, so the pattern keeps the refusal
  `other pattern`. Floats never reach the lowering: the checker rejects them
  (`V2-SRC-EXPR-pattern-float`, `V2-TYPE-CONTROL-match-constant-float`).
- Comparisons, in `emit.rs` `Frame::project`. An `I32` cell (integers of at
  most 32 bits and `Bool`) compares with `Int(Equal, U32)`. An `I64` cell
  compares with `I64Eq`. A `Str` or an atom compares with the intrinsic
  `str.equal`. A list's length is read with `list.length` and compared with
  `I64Eq`. Each test branches to the arm's single failure block through
  `Frame::test` (factored out of the variant test), and that block drops what
  the arm read. A test that cannot fail in an irrefutable position (an atom
  covering its singleton type in a `let`) checks the expansion but emits
  nothing.
- `str.equal` is appended to `INTRINSIC_ROWS` and `INTRINSICS` at position
  184 (rule `[Object Object] -> I32`). `ABI_VERSION` goes from 14 to 15.
  Nexus runs the row through the native chars routine
  (`vibra_native::arena::call`). It accepts two text objects of one kind, two
  `STR` or two `ATOM`, and charges one unit for each character of the shorter
  text. Two objects of different kinds are a toolchain defect.

## Probes

- `vibra-lower` `tests/it/matches.rs`. Each test runs against the
  interpreter and on the stepper at quota 1 and unbounded, and checks that
  nothing stays live:
  - `integer_and_bool_literals_select_their_arm` covers `U8`, `I64` at both
    extremes, `true`/`false`, a literal nested in a case, and a cold `match`.
  - `str_and_atom_literals_compare_their_text` covers `Str`, atom value parts
    `@k.(1)` against `@k.(2)`, the escape spelling, a bare atom, and a
    singleton.
  - `a_constant_pattern_is_the_pattern_of_its_value` covers a constant beside
    a binding of another name, and tuple, record, case and list constants
    with every mismatch, including short, long and empty lists.
  - `a_list_pattern_matches_exactly_its_length` covers short, exact, long and
    empty lists, a late mismatch after a binding, and a nested
    `List(List(Str))` pattern that fails after binding a `Str`.
  - `no_element_is_read_before_the_length` checks the IR order.
  - `a_char_literal_pattern_is_refused_by_name` and
    `a_float_literal_pattern_is_refused_by_the_checker` cover the refusals.
- `vibra-nexus` `intrinsic::tests`: `str_equal_compares_the_characters`
  (Str and atoms, combining marks, non-BMP),
  `str_equal_charges_the_shorter_text`,
  `str_equal_agrees_with_the_vectors_of_the_registry`,
  `str_equal_over_other_values_is_a_toolchain_defect` (mixed kinds, a list, a
  scalar, an arity of one), and the row tables.
- Red check: with the length test's branch removed, `a_list_pattern_matches_exactly_its_length`
  and `a_constant_pattern_is_the_pattern_of_its_value` fail, because a short
  list is read past its end. Restored afterwards.
- New cases, written from 01 and 02: `V2-TYPE-CONTROL-match-list-lengths`
  and `V2-TYPE-CONTROL-match-int-literal-wide`.

## Accounting

- Parity: 12 cells move to `matched` on both the stepper and Windows column.
  The run was measured unbounded and at quota 1 by
  `the_whole_corpus_is_classified` and
  `every_windows_cell_says_what_native_code_did`. The cells are `match-atom-singleton`,
  `-bool`, `-constant-covers`, `-constant-expanded`, `-constant-pattern`,
  `-list-exact`, `-str-literal`, the two new cases, and
  `V2-TOOL-atom-constant-pattern-value-part`, `-atom-escape-equal` and
  `-atom-singleton-inferred`. `V2-TYPE-INTERFACE-iter-filter-selects` and
  `-iter-map-filter` stay pending: they also need step 40.
- Gaps: `intrinsic str.equal` and `nativeRow str.equal` are supported on
  Windows, with owner v0.0.3-m2. `form other pattern` stays a gap, because
  `Char` literals and packed `Str`/`Bytes` wrapper patterns are still
  refused by that name.
- Stepper and Windows went from 192 of 437 matched at the base (the run
  before the cells moved, without the two new cases) to 204 of 439.

## Verification (tested SHA `c5d00509`)

Windows x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb). Archive SHA-256:
system `E936F655...9A68`, harness `DDADB6B0...80A4`. All exits 0: system archive, harness archive,
`vibra-build` (48 passed), differential (42), coverage (31), workspace
`--no-fail-fast` (46 result lines, 3,919 passed, 0 failed, 6 ignored), corpus
(1,838 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 439 matched;
stepper 204 matched, 235 unavailable, 0 failed; native the same), `fmt
--check`, clippy, Linux clippy, `doc`, boundary selection (46), `git diff
--check`.

## Merge of steps 17 and 25

`origin/v0.0.3/m1` moved to `b64be9c4` (steps 17 and 25) and was merged in
`c77fea65`. The only conflict was in `native-parity.tsv`. The resolution
keeps 25's matched `V2-SRC-EXPR-anon-fn-*` cells and this step's matched atom
cells. No `ABI_VERSION` or intrinsic row changed upstream, so `str.equal`
stays at 184 and the ABI stays at 15. On the merged head, the combination
earns one more cell: `V2-SRC-CALLS-default-fn-list` (a function default from
25 with a list pattern from 63) agreed on the stepper and Windows and moved
to `matched` in `2772baa5`.

Merged verification at `c77fea65`, Windows, rustc 1.96.1. Archive SHA-256:
system `BA2FD708...B5EC`, harness `21D765F3...D30B`.

- These commands exited 0: system and harness archives, `vibra-build` (48
  passed), coverage (31), fmt, clippy, Linux clippy, doc, boundary selection
  (46) and `git diff --check`. The corpus also exited 0: 1,843 passed;
  interpreter 443 matched; stepper and native each 231 matched, 1 pending
  (agreeing), 211 unavailable and 0 failed.
- differential and the workspace run exited 101. Both failures were the
  stale cell `V2-SRC-CALLS-default-fn-list` in
  `the_whole_corpus_is_classified` and
  `every_windows_cell_says_what_native_code_did`. The workspace run had 46
  result lines: 3,933 passed, 2 failed (those two) and 6 ignored.
- After the cell moved (`2772baa5`), differential exited 0 (42 passed). The
  corpus was rerun; see the report for its counts.