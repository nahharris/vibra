# Step 15 proved invariants

The [step guide](../steps/15.md) covers constructions under a bare `where`
under X3-11: wrappers, declared tuples and declared records. A `where … else`
stays with [16](../steps/16.md), which landed first; the merge with it is
described below. Branch `m1/15-proved-invariants`.

## Expected behavior and probes

- [Type invariants](../../../../spec/02-type-system.md#type-invariants) and
  [Bare guards](../../../../spec/02-type-system.md#bare-guards): the checker
  discharges a bare `where` or refuses the program, and "a discharged guard
  leaves no code". The arguments are evaluated once, in written order. The
  checked IR keeps no node for a bare `where`, and reachability does not
  include its predicate, so the lowered program does not hold it.
- Lowering. A tuple or record whose type states a bare `where` is now in the
  slice under `construction with invariant`, the same name wrappers use. It
  is built by the same `Build` as a type without the invariant. With 16, a
  product whose `where` has an `else` lowers too, so no product-invariant
  refusal remains. A constant of a
  product type with a bare `where`, such as a wrapper's `else` consequence,
  now has a layout. Only a `where … else` type has none, and the checker
  admits no constant of one. No instruction, terminator, ABI or frame version
  is new.
- Result walk (`vibra-conformance` `root.rs`): a type with an invariant,
  bare or with an `else`, is rendered as its representation, so a
  `Result(T E)` root of a constructor is observed.
- Host tests in `crates/vibra-lower/tests/it/products.rs`:
  `a_proved_invariant_leaves_no_predicate_and_one_evaluation_of_each_operand`
  covers a wrapper, a record declared against the canonical order, and a
  tuple and a record with call operands. Each lowers to the same code as the
  type without `where`. The predicate is not in the program, and each operand
  function is entered once, in written order, at quota one and unbounded.
  `an_unproved_or_refuted_invariant_is_no_program_to_lower` is the
  proved/unproved pair (`@contract.unproved`, `@contract.refuted`).
  `a_constant_of_a_product_with_a_bare_invariant_is_built` covers the
  constant layout. `a_product_with_a_fallible_invariant_lowers` (formerly the
  residue test) builds a record and a tuple under `where … else`.
- Root tests in `expression_root.rs`: three proved roots (wrapper, record,
  tuple) join `product_roots` and match hand-encoded documents on the stepper
  and on linked Windows code at both quotas.
  `wrappers_require_one_cell_and_the_checked_representation` renders a bare
  and a fallible wrapper. `a_refused_form_and_an_unsupported_result_type_are_named`
  now samples an `Option(Char)` root for `NotObserved`.
- Red check: refusing bare products again fails three of the new lowering
  tests (`15-logs.zip`, `red.log`). The file was restored from git and
  touched, and the tests were rerun green.
- Conformance cases written from the spec:
  `V2-CONTRACT-where-bare-record-proved` (record declared against the
  canonical order), `V2-CONTRACT-where-bare-tuple-operands` (call operands),
  `V2-CONTRACT-where-else-record-boundary` (both sides of a `where … else` on
  a record, for 16) and `V2-CONTRACT-where-bare-tuple-refuted` (staticV2,
  `@contract.refuted` at the predicate, related to the construction, with a
  valid form after it). Each interpret source was formatted twice, was stable
  and passed again.

## Inventory

Merged with 16, both product cases lower. The residual key `product with
fallible invariant` this step had split from `product with invariant` is
gone from `form::REFUSED`, the `SUBFORMS` list of `vibra-lower`, the gap
inventory and the coverage samples; no product-invariant refusal remains.
`construction with invariant` stays supported on Windows and covers wrappers
and products, bare or with an `else`. `parity_agrees_with_the_gaps` now
samples `V2-CONTRACT-member-requires-open` (`non-static contract call`).

Cells this step measured, stepper and Windows: `V2-CONTRACT-where-bare-record-proved`,
`V2-CONTRACT-where-bare-tuple-operands`, `V2-TYPE-GENERIC-depth-invariant-within`,
and, after the merge, `V2-CONTRACT-where-else-record-boundary` (judged on
the interpreter, stepper and linked Windows code at both quotas by
`fallible_invariants_match_on_both_executors`). The merge with step 04's
integer comparisons also made `V2-CONTRACT-where-bare-construction` and
`V2-CONTRACT-where-generic-bare` match; `the_whole_corpus_is_classified` and
`every_windows_cell_says_what_native_code_did` reported them stale, and they
are now `matched`. Every measured cell of 16 and 04 is kept.

## Verification

On the merge of `origin/v0.0.3/m1` at `aa7ffcc8` (steps 16 and 04).
Windows x86_64-pc-windows-msvc, rustc 1.96.1. Archive SHA-256: system
`02F330813537906698EB11D672556D9DF64364CAFC6976A20E37CBEA6C957133`, harness
`7E6987DF69E72D0CFE901A3BBE499AC8DBE0D9DB1FC28EEA3DD94D07E93E1A9A`.

Every command of the block exited 0. On `5ac4366a`: both archives, build 48
passed, differential 42, coverage 27, the corpus (1,795 passed, 0 failed,
unknown or unavailable; interpreter 398 matched; stepper and Windows each 144
matched of 398, 254 unavailable, 0 pending, 0 failed) and rustdoc. That run's
workspace test failed one test,
`a_refused_form_and_an_unsupported_result_type_are_named`, whose
`NotObserved` sample was a `Result` of a `where … else` wrapper that now
renders; `c45d374e` samples an `Option(Char)` root instead, and changes only
that test. On `c45d374e`: workspace 3,828 passed, 0 failed, 6 ignored over
46 result lines, formatting, Windows and Linux Clippy, and the 46 boundary
checks. Logs are in `15-logs.zip` (`merged-16/` and `merged-16-rerun/`, next
to the earlier `pre-merge/` and `merged/` runs).