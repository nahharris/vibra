# 08 Number and character conversion (X3-10)

Chapter 06 "Integer operations", "Floating-point operations", "Character,
sequence and dictionary operations", "Compiler intrinsic registry" and
"Canonical value encoding", with 02 "Conversion". No source, diagnostic,
formatter, registry signature or schema change.

## What runs

- **Rows.** `char.toU32`, `char.fromU32`, then `toStr` and `parse` of
  `I8` to `U64` and of `F32` and `F64`, are intrinsic slots 206 to 227. They
  come after the six byte rows of step 37 (199 to 204) and `dict.entries` of
  step 35 (205). ABI 23, on top of 35's 21 and 46's 22.
- **Characters.** A `Char` is an `I32` cell holding its Unicode scalar.
  `char.toU32` answers it. `char.fromU32` answers `Option(Char)`, `none` for
  a surrogate (U+D800 to U+DFFF) or a value above U+10FFFF. The lowering now
  takes a `Char` constant and a `Char` literal pattern, which compares the
  scalar. The process compares a `Char` in `assert.equal`, and the root
  renderer reads it.
- **Render.** `toStr` checks that the operand fits its type. It measures the
  text with the native row, allocates a `Str` of that length, fills it, and
  charges one unit for each character written. Every NaN is written `nan`.
  A store that cannot hold the text is the memory host event, and nothing
  is left allocated.
- **Parse.** `parse` reads the scalars of the stored `Str` through a
  `vibra_native::Source` adapter and calls `vibra_native::number` directly.
  It answers `Result(T ConversionError)`: `invalidFormat` for text outside
  the grammar, and `outOfRange` for well-formed digits outside the type. It
  charges one unit for each character read.

## Host tests

| Crate | Tests |
| --- | --- |
| `vibra-nexus` (`intrinsic.rs`) | `every_vector_of_every_character_and_text_row_matches_through_the_context`, `from_u32_checks_the_surrogates_and_the_upper_bound`, `parse_tells_a_malformed_text_from_a_well_formed_overflow`, `a_character_or_text_operand_of_another_type_is_a_toolchain_defect`, `a_text_row_that_cannot_allocate_is_the_memory_host_event`, and the new arms of `a_row_runs_over_exactly_its_operand_count` and `a_row_outside_the_list_is_a_toolchain_defect` |
| `vibra-exec` | rule table and order of the 22 rows in `tests/it/intrinsic.rs`. The fuzz test's unruled row is now `str.toChars`. |
| `vibra-lower` | `the_text_and_character_rows_lower_and_run`, `a_char_literal_pattern_compares_its_scalar`, and the Char tuple constant in `products.rs` |
| `vibra-codegen`, `vibra-nexus-eval` | row counts `+ 6 + 1 + 2 + 20` |
| `vibra-nexus-bridge` | boundary rows 206 to 227 and ABI 23, admission pins, misuse row count 228 |
| `vibra-conformance` | root, test-root and compared-type tests now take a function type, `Never`, `Option(U8)` or a packed `Str` pattern as their unsupported case. `Char` is compared and rendered. |
| `vibra-build` | the unavailable-span test points at a dict literal with an `Atom` key (`other dict key`) and at the pattern `Str(_)` of `let Str(_) be "a" endlet` (`other pattern`) |
| `vibra-types` | a destructuring `let` and a `let … else` take the pattern's span as their node's origin, so a refused pattern is reported at the pattern |

The acceptance items map to these tests. The scalar bounds U+D7FF, U+D800,
U+DBFF, U+DC00, U+DFFF, U+E000, U+10FFFF, U+110000 and `u32::MAX` are in
`from_u32_checks_the_surrogates_and_the_upper_bound`. Malformed input
against well-formed overflow is in
`parse_tells_a_malformed_text_from_a_well_formed_overflow`. The low-memory
render is in `a_text_row_that_cannot_allocate_is_the_memory_host_event`. The
round-trip vectors are in the corpus.

## Corpus

Four new `interpret` cases, each with `entry = '@app.main.main'`. Every
expectation was written from chapter 06:

| Case | Observation |
| --- | --- |
| `V2-TYPE-INTERFACE-char-scalar-bounds` | `fromU32` of 55295, 55296, 57343, 57344, 1114111 and 1114112: some, none, none, some, some, none |
| `V2-TYPE-CONVERT-parse-format-before-range` | `U64` max ok and max + 1 `outOfRange`; a trailing `x` `invalidFormat`; `I64` min ok and min − 1 `outOfRange`; empty `U8` text `invalidFormat` |
| `V2-TYPE-CONVERT-text-round-trip` | `-128i8`, `U64` max, `0.1f64` and `-0.0f32` round trip to `ok` |
| `V2-TYPE-CONVERT-float-text-special` | `nan`, `inf`, `-inf`, `-0.0`, `1.5e-7`, and a NaN rendered as `nan` |

## Inventory

- **Parity.** 472 to 476 cases. Stepper and Windows each go from 288 to 299
  matched, and pending M1 goes from 184 to 177. Moved: the four new cases,
  plus `V2-TYPE-CONVERT-float-parse`, `-float-text`, `-parse-integer`,
  `-parse-unsigned-minus` and `-render-integer`, plus
  `V2-TYPE-INTERFACE-char` and `-dispatch-tryfrom-str`.
- **Trial run.** On the merged head, a trial marked every remaining pending
  M1 cell `matched`. All 177 were unavailable on both executors and none
  disagreed, so no further cell was promoted. Two cells are refused as
  `other literal` and two as `other pattern`, and none of them holds a `Char`.
- **`V2-TYPE-INTERFACE-char-classifiers`** was pending here: `isAsciiDigit`
  calls `Ordered.inRange`, a non-static contract call. It is `matched` once
  merged with step 76 (see Integration).
- **Gaps.** The 22 intrinsic rows and the 20 `nativeRow` rows are
  `supported` on Windows and owed by M2. M1 gap obligations go from 94 to 52
  of 422. `other literal` stays out of `form::SLICE`: `Bytes` and `Dict`
  constants remain.

## Integration

The branch was cut at `7318480f`. Before final verification, `origin/v0.0.3/m1`
was still `7525fcac`, but steps 37 and 31 had landed on the local standing
branch `v0.0.3/m1` (`496feb6b`). The merge `2080c884` took that branch, which
contains origin's head. The six byte rows keep 199 to 204. The 22 rows moved
to 205 to 226 in `vibra-exec` `INTRINSIC_ROWS` and `vibra-nexus`
`INTRINSICS`, and the ABI went to 20. Moved pins:

- `ABI_VERSION` and the boundary table
- admission pairs (21, 20), (19, 20), (2, 20), `PREVIOUS_ABI` 19 and
  `fixture.abi` 20
- misuse `(0, 1, 227)`
- the row counts and slices in nexus `intrinsic::tests`, codegen
  `totality.rs`, the nexus-eval stepping test and `vibra-exec`
  `tests/it/intrinsic.rs`

A step 32 dead-branch dispatch test that used a `Char` literal as its
refused form now uses a packed `Str` pattern.

The later merges took steps 50, 52, 35, 56, 53, 76, 57, 46, 77, 45 and `b5d2f6de`
from `origin/v0.0.3/m1`. `dict.entries` keeps 205, so the 22 rows moved to
206 to 227. Step 46 took ABI 22, so this step's ABI is 23. The admission
pairs are (24, 23), (22, 23) and (2, 23), `PREVIOUS_ABI` is 22 (it has no
character or text row) and `fixture.abi` is 23. Misuse counts 228 rows. The gap rows of `char.toU32`,
`char.fromU32` and `dict.entries` are all `supported` on Windows and owed by
M2. Every measured parity cell of both sides is kept. With step 76's
structural rows, the differential stale-cell check named two cells this
combination earns, now `matched` on the stepper and Windows:
`V2-TYPE-INTERFACE-char-classifiers` (needs 76's `Ordered.inRange`) and
`V2-TYPE-INTERFACE-equatable-str-tuple` (needs 08's `char.toU32`).

A refused pattern of a destructuring `let` or a `let … else` is reported at
the pattern (integrator ruling): the checker gives that node the pattern's
span. Stand-ins that later steps made supported were replaced: a root that
is not observed holds `Never` (functions are opaque since 44 and 46), a
residual default is a non-empty `Dict` constant, and the case refused whole
in `test_root.rs` holds a packed `Str` pattern (every operand type compares
since 45). The compared-types test compares a `Char` again: 12 types, 6 of
them in the process.

The first full run at `2080c884` failed `vibra-build` (1), the workspace (7)
and Clippy (`to_str` naming). The failing tests came from steps 61 and 62 and
held `Char` as unsupported. `e4530a8c` gave them forms that are still
unsupported, and `044179e4` formatted them.

## Results

Tested `e14cb0c1` on Windows MSVC (`x86_64-pc-windows-msvc`, rustc 1.96.1,
cargo 1.96.1) with `RUSTFLAGS` and `RUSTDOCFLAGS` at `-D warnings`, after
the last fetch of `origin/v0.0.3/m1` (`d5f5cef5`). Every one of the 13
commands exited 0. The [merged logs](08-merged-logs.zip) hold this run; the
[pre-merge logs](08-logs.zip) hold the run on `044179e4`.

| Gate | Result |
| --- | --- |
| `cargo fmt --all --check`, Clippy (Windows and Linux target), `cargo doc`, `git diff --check` | exit 0 |
| System and harness archives | built; SHA-256 `B4A215E4…554D95A3` and `095500D6…5EA15216` |
| `vibra-build` | 52 passed |
| `vibra-conformance differential` | 46 passed |
| `vibra-conformance coverage` | 32 passed |
| Boundary selection | 46 passed |
| Workspace | 46 targets, 4068 passed, 0 failed, 6 ignored |
| Corpus | 1891 passed, 0 failed, 0 unknown, 0 unavailable |
| Interpreter | 489 matched |
| Stepper, native (Windows) | 385 matched, 0 pending, 104 unavailable, 0 failed each |

No difference between executors was observed. Linux and macOS were not
executed. The Linux target was linted only. Review and CI are pending.
