# Step 30 evidence: Static members

Step of v0.0.3 M1, [guide 30](../steps/30.md), X3-15. A contract call on an
open receiver selects the row of the implementation table whose key matches
the descriptors of the receiver and of the interface's arguments, and calls
the member that row supplies. `Inst::Select` writes either a member, as a
function value whose captures are the descriptors of the row's binders, or
a choice, as the node of the row instantiated over those binders. The
chosen implementation supplies its own associated types: a binder its key
leaves open is fixed by the choice of a bound, which the member's entry
selects before it transfers to the member.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `b64be9c4` (steps 58, 34, 14, 06, 25 and 17 merged in) |
| Branch | `m1/30-static-members` |
| Spec sections | 02 Generics, Functions as values, Application, Interfaces, Bounds, Dispatch; 06 Generic instantiation, Tail calls |
| Decisions | the [descriptor design](../design/descriptors.md), Selection and dynamic dispatch, What the verifier guarantees |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 15 (steps 34 and 06 took 13 and 14): the routine `nexus_select`, last of the routines, and the implementation table of `VibraProgram` (`implementations` at 224, `implementation_words` at 240; the descriptor is 256 bytes, a `VibraImplementation` 32) |
| Frame | unchanged |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| `Program::implementations`, `Implementation` (interface, binders, receiver, arguments, choices, members), `Inst::Select` with `Part::Member` and `Part::Choice`, `FUNCTION_CAPTURES` | `vibra-exec` `lib.rs`, `kinds.rs`, `text.rs` | `tests/it/inst_kinds.rs`, `kinds.rs` |
| Rules VI1 (the table: binders, scope of keys and choices, ascending members, member arity) and VS (the selection: interface, part, operand classes and counts) | `vibra-exec` `verify.rs` | `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule`, `a_selected_choice_is_a_descriptor`, `two_keys_sharing_a_receiver_are_two_rows_and_a_valid_second_row_verifies` |
| `Implementations::new` (a binder no key fixes, too many binders, a node past the table or open past the row, members out of order are refused) and the match of a key | `vibra-nexus` `select.rs` | `select::tests::two_keys_sharing_a_receiver_select_two_rows_and_two_choices`, `a_binder_is_fixed_by_its_key_and_held_to_one_node`, `two_rows_that_match_and_an_invalid_binder_are_refused` |
| `Context::select`, shared by the stepper and `nexus_select` | `vibra-nexus` `context.rs`, `entry.rs` | `vibra-nexus-eval` `selection.rs` |
| The stepper's arm and its `METHODS` row | `vibra-nexus-eval` `lib.rs` | `selection::the_stepper_installs_the_implementation_table`, `two_keys_sharing_a_receiver_select_two_members_and_two_choices`, `a_binder_the_key_fixes_is_captured_and_instantiates_the_choice`, `missing_and_ambiguous_evidence_trap_as_a_defect`; `methods.rs` |
| The routine `nexus_select`, the table of the descriptor and its admission | `vibra-nexus-bridge` `abi.rs`, `admission.rs`, `routines.rs`, `owned.rs` | `admission::an_implementation_table_is_admitted_with_its_entries`, the fuzzed fixture (two mutations of the table, the fact `implementations_hold`), `a_length_is_checked_before_its_address_is_read`; `hygiene.rs` |
| Its code generation and the table of an object | `vibra-codegen` `descriptor.rs`, `function.rs`, `emit.rs` | `tests/it/admitted.rs`, `object_shape.rs`, `routine_table.rs`, `clif.rs`, the totality tests; `vibra-build` `image.rs` |
| The plan of a row (key binders, binders a bound's label fixes), its entries, and the selection of a call, also in the body of a closure of [25](../steps/25.md) (the table is part of the state every frame is built from) | `vibra-lower` `select.rs`, `emit.rs` (`select_call`, `selected`, `Shared`), `lib.rs` (`call_items`), `layout.rs` | `vibra-lower` `tests/it/selection.rs` |

A row's binders in the table are the binders its key fixes, in ascending
order. Each member of a row has an entry: a wrapper over the captured
descriptors that reads the key binders, selects the choice of each bound
whose label fixes another binder, and transfers in tail position to the
member with the row's binders, the member's own descriptors and the
operands. The entries follow every other function, the closures, wrappers
and plan entries of step 25 among them. A caller writes the descriptors of
the receiver and of the
interface's arguments, selects the member, and calls or tail-calls the
function value.

## Acceptance

| Requirement | Test |
| --- | --- |
| Two keys sharing a receiver produce distinct choices | `vibra-nexus` `select::tests::two_keys_sharing_a_receiver_select_two_rows_and_two_choices`; `vibra-nexus-eval` `selection::two_keys_sharing_a_receiver_select_two_members_and_two_choices` (stepper); `vibra-exec` `inst_kinds::two_keys_sharing_a_receiver_are_two_rows_and_a_valid_second_row_verifies`; from source, the case `V2-TYPE-INTERFACE-expected-positional-selected` (`Box` implements `Read(U8)` and `Read(U16)`; a generic `get` selects each), matched on the stepper and Windows |
| An invalid binder fails verification | `vibra-exec` `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule` (VI1: `ImplementationScope`, a key or choice open past the row's binders; `UnfixedBinder`, a binder no key mentions; `ImplementationShape`, more binders than `MAX_TYPE_PARAMS` or members out of order; `MemberSignature`); admission by `vibra-nexus` `select::tests::two_rows_that_match_and_an_invalid_binder_are_refused` |
| Two implementations with different choices | `vibra-lower` `selection::an_entry_selects_the_choice_that_fixes_a_binder_its_key_leaves_open` (a `Holder` row per type, each with its own `Item`); `selection::a_call_on_a_parameter_selects_the_member_of_the_row_of_its_type`; the case `V2-TYPE-GENERIC-bound-open-item-impl-selected`, matched |
| Missing implementation evidence | `vibra-nexus-eval` `selection::missing_and_ambiguous_evidence_trap_as_a_defect`; `vibra-nexus` `select::tests::two_rows_that_match_and_an_invalid_binder_are_refused` |
| A selected call in tail position is a tail transfer | `vibra-lower` `selection::a_selected_call_in_tail_position_is_a_tail_transfer` |
| What selection does not cover keeps its refusal | `vibra-lower` `selection::a_structural_interface_keeps_its_refusal`; `source::refuses_unsupported_subforms` (`Ordered.compare` through a type parameter) |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 14 to 15 |
| `vibra-nexus-bridge` `admission` | the pairs `(15, 14)`, `(13, 14)` and `(2, 14)` of step 06 to `(16, 15)`, `(14, 15)` and `(2, 15)`; `PREVIOUS_ABI` 13 to 14; the fixture's version 14 to 15; the fuzzed fixture holds a table and mutates it; the table-bound list of `a_length_is_checked_before_its_address_is_read` gains the two entries of the table |
| `vibra-nexus-bridge` `hygiene` | the routine `nexus_select` after `nexus_switch` |
| `vibra-codegen` `totality` | four inline routines where there were three |
| `vibra-build` `image` | reads the implementation rows and words of an image, empty for every program before this step |
| `vibra-exec` `kinds`, `inst_kinds` | the kinds of VI1 and VS, and `Inst::Select` |
| `vibra-nexus-eval` `methods` | the `select` row |
| `vibra-lower` `source::refuses_unsupported_subforms` | the refused contract call is `Ordered.compare` through a type parameter, which still refuses; `Read.get` lowers now |
| `vibra-conformance` `coverage::gaps::parity_agrees_with_the_gaps` | its example of a refused contract call is `V2-TYPE-INTERFACE-labelled-member` (a call on an interface value): `V2-CONTRACT-member-requires-open` is matched |
| roots of `vibra-lower` `source.rs` and `vibra-conformance` `expression_root.rs` | an empty implementation table |

## Parity

Two cases were added: `V2-TYPE-GENERIC-bound-open-item-impl-selected` and
`V2-TYPE-INTERFACE-expected-positional-selected`. With them, eleven cells of
the stepper and eleven of Windows moved from `pending v0.0.3-m1` to
`matched`, each agreeing at both quotas in the differential run:
`V2-CONTRACT-member-requires-open`, `V2-TYPE-GENERIC-bound-open-item`,
`-bound-open-item-default`, `-bound-open-item-impl`,
`-bound-open-item-impl-own`, `-bound-open-item-impl-selected`,
`-bound-open-item-let`, `-bound-open-item-type-member`,
`-bound-satisfied`, `V2-TYPE-INTERFACE-expected-positional-selected` and
`V2-TYPE-INTERFACE-labelled-default-member`.

One more cell of each column moved after step 25 was merged:
the value of a contract member taken through a type parameter, in
`V2-TYPE-INTERFACE-member-value-bound`, runs with the closures of step 25
and the selection of this one, and agrees at both quotas.

Of the cases the guide names, `V2-TYPE-INTERFACE-assoc-any-choice`,
`-assoc-once`, `-receiver-dispatch`, `-expected-positional` and
`-impl-in-type` were matched before this step. Two stay pending:
`V2-TYPE-INTERFACE-assoc-bound-parameter` calls the standard `Iter`, whose
rows reach refused forms (`list.next`, `dict.next`, other patterns), and
`V2-TYPE-GENERIC-bounded-type-implementation` builds a `Dict` and calls the
structural `Ordered`. The form row `non-static contract call` of
`native-gaps.tsv` stays a gap, as the guide says, for what selection does not
cover: a receiver that is an interface value, the structural `Equatable` and
`Ordered`, a procedure member, a default member, a binder no key or label
fixes, and an omitted labelled argument. Linux and macOS are unchanged. The
step adds no form of the language, source diagnostic, registry row or manual
page.

## Local verification

Tested head `ffb3ea03c385f5c8a8d8653a8c24d5a40225ed6a`, which holds
`origin/v0.0.3/m1` at `b64be9c4` (step 17). Archives: system SHA-256
`DC7583D25B430C8E041E6F76BBA43AC16DE065FEB66E806767162251BE55C8F3`, harness
`F18F060C7DC8A462122B7D3F115BB113DC1176B445C83AB854019ECD5481C6E8`. Logs and
exit codes under `final-ffb3ea03/` in [30-logs.zip](30-logs.zip).

| Command | Exit | Count |
| --- | ---: | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 42 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 30 passed |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 | 3938 passed, 0 failed, 6 ignored, 46 targets |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1843 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 443 matched; stepper and native 231 matched, 0 pending, 212 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed |
| `git diff --check` | 0 | |

Steps landed on the integration branch while the block ran, and the block
ran again after each merge. Exit codes of every run are under `earlier/` and
`first-b0370f30/` in the archive:

- `b0370f30`, the merge of step 34 (ABI 13 taken; this step raised to 14):
  the workspace run failed `vibra-conformance`
  `expression_root::the_interned_result_type_of_every_root_is_its_checked_type`.
  `V2-TYPE-GENERIC-bound-open-item` lowers since this step; it declares
  `Box` and `Flag` and returns `I32`, so swapping its two head rows left the
  root's type as it was, where the test expected a failure. `cargo fmt
  --all --check` named a blank line the resolution of the conflict in
  `admission.rs` left. Both were corrected in `7820630d`, on which every
  command passed (3910 passed, corpus 1829).
- `7474817a`, the merge of step 14: every command passed (3920, corpus
  1834).
- `75e9e171`, the merge of step 06 (ABI 14 taken; this step raised to 15):
  every command passed (3922, corpus 1838).
- `45956c57`, the merge of step 25: the differential run named
  `V2-TYPE-INTERFACE-member-value-bound` a match left pending on the
  stepper and Windows, which the closures of step 25 and the selection of
  this step run together. Its cells are matched in `9cfb9503`, on which
  every command passed (3934, corpus 1841). Step 25 fixed the same root
  test by counting the swaps the result type does not reach; its version
  is kept, and this step's correction of `7820630d` is gone.
- `b99b513a`, the merge of step 17: the run was stopped to place this
  step's two rows of `rules.tsv` after the rows steps 25 and 17 appended
  (`ffb3ea03`), the head of the table above.

Before the merges, on the lowering (`d4542642`) the corpus runner had 1820
passed and the stepper and native 171 matched, 9 pending (cells this step
moves) and 241 unavailable; the base before the lowering had 171 matched,
0 pending and 250 unavailable.

The branch head differs from `ffb3ea03` by this page and its logs. After them the boundary selection and `git diff --check`
ran again and passed.