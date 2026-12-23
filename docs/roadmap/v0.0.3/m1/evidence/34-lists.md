# Step 34 lists

The [step guide](../steps/34.md) covers `List.length`, `List.append`,
`List.concat` and `List.slice` under X3-16: a list and a retained slice
keep their contents after the lists they came from are released. Branch
`m1/34-lists`.

## Expected behavior and probes

- [Character, sequence and dictionary operations](../../../../spec/06-runtime.md#character-sequence-and-dictionary-operations):
  `length` is the element count (`U64`); `append` adds one element at the
  end; `concat` gives the first list's elements, then the second's; `slice`
  gives the half-open range in `some`, or `none` when the start exceeds the
  end or the end exceeds the length.
  [Reclamation](../../../../spec/06-runtime.md#reclamation): a result keeps
  its own references.
- Rules. `vibra-exec` `INTRINSIC_ROWS` gains the four rows at its end,
  after the 60 checked rows of step 05.
  `length`: `Object -> I64`; `append`: `Object Element -> Object`;
  `concat`: `Object Object -> Object`; `slice`: `Object I64 I64 -> Object`.
  `ExpectedClass::Element` is new: any cell but a type descriptor, plans
  included, because a list may hold a plan (03 "A plan can be stored").
- Runtime. `vibra-nexus` `INTRINSICS` gains the same four rows at its end
  (positions 124 to 127, after step 05's checked rows at 64 to 123). `length` reads `Store::len`. The other three run
  `vibra_native::arena::call` over the store's bytes: measure, allocate the
  list (and the `some` of a slice) and only then fill. Filling takes one
  reference for every copied reference cell, so a repeated element and a
  list concatenated with itself are counted at each place. A row that cannot
  allocate is the memory host event and leaves every count as it was. The
  bounds are compared as `U64` before anything is narrowed and before any
  element is read. `none` is `VARIANT` 0 with no cell, `some` `VARIANT` 1
  with one cell, by the declaration of `Option`. Copying charges one quota
  unit per element after it completes (06 "Scheduling").
- Host tests: `vibra-nexus` `intrinsic::tests` (`length_counts_the_elements`,
  `append_and_concat_keep_the_order_of_their_elements`,
  `slice_answers_the_half_open_range_or_none` including an empty end slice
  and a bound of `2^32 + 1`,
  `a_result_keeps_its_elements_after_the_sources_are_released` including
  self-concatenation, `a_list_row_that_cannot_allocate_is_the_host_event_and_balanced`
  at every limit below the one that fits, and
  `a_list_row_over_a_wrong_operand_is_a_toolchain_defect`); `vibra-exec`
  `intrinsic::a_plan_is_an_item_of_a_list_and_no_list` and the rule tables;
  codegen totality emits every list row; `coverage::gaps::the_list_rows_are_supported_and_their_neighbours_stay_gaps`
  inverts each moved cell.
- ABI 13 (was 12, step 24): four new `nexus_intrinsic` row numbers. Boundary
  rows `list.length` 124 to `list.slice` 127.

## Inventory

Gaps: `intrinsic` `list.length`, `list.append`, `list.concat`, `list.slice`
and `nativeRow` `list.append`, `list.concat`, `list.slice` are supported on
Windows and pass to v0.0.3-m2. `list.next` (39) and `list.fold` (41) stay
gaps. `Construction::List` stays supported.

Parity, stepper and Windows each: 143 matched of 398 at the base
(`03d31608`) to 150 of 403.

- New, written from 06: `V2-RUNTIME-list-length`, `V2-RUNTIME-list-append`,
  `V2-RUNTIME-list-concat`, `V2-RUNTIME-list-slice-bounds`,
  `V2-RUNTIME-list-slice-nested`.
- Moved: `V2-SRC-CALLS-default-generic` (length and concat with a labelled
  generic default), `V2-PROJECT-test-exhaustion-isolated` (a test that
  exhausts memory by repeated `List.concat`).
- Kept pending: `V2-TYPE-INFER-member-value` (refused: `Expr::Function`)
  and `V2-TYPE-INTERFACE-iter-collect` (refused: non-static contract call,
  needs Iter defaults). `V2-TYPE-NOMINAL-list` and
  `V2-TYPE-NOMINAL-recursive-list` were already matched controls.

The probe ran the whole corpus with every `pending v0.0.3-m1` stepper and
Windows cell marked matched; exactly these seven cases agreed on both
quotas and both executors.

## Local verification

The first run, before the merge onto step 05, is kept below; the merged run
follows in [Merged verification](#merged-verification).

Tested head `94bb693d49700c40564b68427ed4d8900d5e3e9e`, after merging
`origin/v0.0.3/m1` at `fb86bf77`. Windows x86_64-pc-windows-msvc, rustc
1.96.1 (31fca3adb). Raw logs: [34-logs.zip](34-logs.zip).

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
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 (46 passed) |
| `git diff --check 03d31608 HEAD` | 0 |

Archive SHA-256: system
`DBD2C5003CA951E72930B71BEA387111CBC45EA7B1E093610A9B00239BD2098B`;
harness `22D0827F2FE44C6307C402B05F0176C0ED237D65E2754DC68230C38DE1C7A2F2`.
Workspace 3,850 passed, 0 failed, 6 ignored, 46 targets. Corpus 1,799
passed, 0 failed, 0 unknown, 0 unavailable. Interpreter 403 matched.
Stepper and Windows each 150 matched, 253 unavailable, 0 failed.

## Merged verification

`origin/v0.0.3/m1` at `8e5730de` (steps 05, 15, 19, 24, 74 and 75) merged
in `41e0e39f`. Step 05's checked rows keep 64 to 123; the list rows moved to
124 to 127 in both lists, and the ABI rose to 13 on top of step 24's 12. The
five list interpret cases name `entry = '@app.main.main'` (step 75).

Tested head `41e0e39f6e58fbd41a9d7b60dc29c186e770e7f9`. Windows
x86_64-pc-windows-msvc, rustc 1.96.1 (31fca3adb). Raw logs: `merged/` in
[34-logs.zip](34-logs.zip); the first run is under `pre-merge/`.

| Command | Exit |
| --- | ---: |
| system archive build | 0 |
| harness archive build | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 (48 passed) |
| `cargo test ... -p vibra-conformance --all-features differential` | 0 (42 passed) |
| `cargo test ... -p vibra-conformance --all-features coverage` | 0 (29 passed) |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| corpus runner | 0 |
| `cargo fmt --all --check` | 0 |
| clippy, Windows | 0 |
| clippy, `x86_64-unknown-linux-gnu` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| boundary selection (`architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::`) | 0 (46 passed) |
| `git diff --check 03d31608 HEAD` | 0 |

Archive SHA-256: system
`C8F31D858DDC5D1027D78C6B32972A5A6B1D995A32745AE55440D3EE88649848`;
harness `9D512B2ED77FA7D31195236B4326771AF355D030C13E4183A4E86FC5BF6BD0EC`.
Workspace 3,886 passed, 0 failed, 6 ignored, 46 targets. Corpus 1,823
passed, 0 failed, 0 unknown, 0 unavailable. Interpreter 425 matched.
Stepper and Windows each 177 matched, 248 unavailable, 0 failed.

Cells the combination earns: none. With every `pending v0.0.3-m1` stepper
and Windows cell marked matched, all 248 pending cases were refused as
unavailable by the stepper or native code; none disagreed and none agreed
(`merged/probe-all-pending-matched.log`).