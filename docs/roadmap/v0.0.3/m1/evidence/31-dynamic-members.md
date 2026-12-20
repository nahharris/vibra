# Step 31 evidence: Dynamic members

Step of v0.0.3 M1, [guide 31](../steps/31.md), X3-15. A contract call
through an interface value reads the held value and the held descriptor from
the object, selects the member of the held type's row with `Inst::Select`,
and passes the held value in the receiver slot. Each `Self` position of the
result is boxed again with a copy of the same descriptor. A receiver that is
a sealed grant enters the host member of its interface instead, and the new
instruction `Inst::Sealed` tells the two receivers apart by the kind of the
object.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `7318480f` (steps 33, 26 and 07 merged in) |
| Branch | `m1/31-dynamic-members` |
| Spec sections | 02 Interfaces (Dispatch, Interface values), Application; 03 Operation interfaces; 06 Tail calls |
| Decisions | the [descriptor design](../design/descriptors.md), Selection and dynamic dispatch, What the verifier guarantees (rule VK) |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 18 (step 07 took 17): the routine `nexus_sealed`, last of the routines |
| Frame | unchanged |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| `Inst::Sealed` (`1` for a sealed grant, `0` for an interface value), its kind, text and example | `vibra-exec` `lib.rs`, `kinds.rs`, `text.rs` | `tests/it/inst_kinds.rs`, `kinds.rs` |
| Rule VK: the operand holds an object, the result is an `I32` | `vibra-exec` `verify.rs` | `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule` (four rejections) |
| `Context::sealed_of`, shared by the stepper and `nexus_sealed`: an object of another kind is `@runtime.invalidCheckedProgram` | `vibra-nexus` `context.rs` | `vibra-nexus-eval` `grants::sealed_tells_a_grant_from_an_interface_value` |
| The stepper's arm and its `METHODS` row | `vibra-nexus-eval` `lib.rs` | the same test, at a quota of one and unbounded; `methods.rs` |
| The routine `nexus_sealed` and its code generation | `vibra-nexus-bridge` `routines.rs`; `vibra-codegen` `function.rs`, `emit.rs` | `hygiene.rs`, `boundary.rs`, `admission.rs`; `vibra-codegen` `clif.rs`, the totality tests; the linked corpus cases below |
| `CheckedModuleSet::grant_contract_target`: the member an interface binds for a grant | `vibra-ir` `module_set.rs` | the lowering tests below |
| The call: unbox, select, call, rebox along the `Self` map; the plan of a `proc` member and its reboxing body; the test of the receiver's kind and the grant's path | `vibra-lower` `emit.rs` (`held_call`, `held`, `rebox`, `rebox_cells`, `rebox_list`, `reboxed_body`), `select.rs` (`held`), `lib.rs` (`call_items`), `layout.rs` | `vibra-lower` `tests/it/held.rs`, `host::a_call_a_model_could_receive_tests_its_receiver`, `model_dispatch_depends_on_reachable_widening` |
| A default member through an interface value: the entries of [33](../steps/33.md) enter the inherited body under the held type's row, with no code of this step | `vibra-lower` `select.rs` (`held`, `supplied_by_every_row`) | `held::a_default_member_runs_under_the_held_row`; the case `V2-TYPE-GENERIC-depth-self-within` |
| The type of a pattern's subject that is a selected call | `vibra-lower` `layout.rs` (`subject_type`) | `model_dispatch_depends_on_reachable_widening`, the case `V2-RUNTIME-grant-and-model-one-call` |

The call is lowered in the frame of its caller, with no function added for
a `fn` member. A `proc` member adds one plan body for each call whose
result has a `Self` position. The elements of a `List` are reboxed one at a
time with `list.slice` and `list.append`, which is quadratic in the length
of the list.

## Acceptance

| Requirement | Test |
| --- | --- |
| The same interface with both receivers | the case `V2-RUNTIME-grant-and-model-one-call`: one call of `DirReadText.read` receives the grant of the entry and then a model, the grant's read is a host event and the model's is none; matched on the stepper and Windows. `vibra-lower` `host::a_call_a_model_could_receive_tests_its_receiver` (one `Inst::Sealed` where a model can reach the receiver, none where it cannot); `vibra-nexus-eval` `grants::sealed_tells_a_grant_from_an_interface_value` |
| A forbidden `Self` position | rejected by the checker before lowering, for every executor: the cases `V2-TYPE-INTERFACE-value-self-input` and `V2-TYPE-INTERFACE-self-position`, unchanged |
| A non-tail rebox | `vibra-lower` `held::a_reboxed_call_in_tail_position_is_no_tail_call`; `held::a_result_without_self_stays_a_tail_transfer` for the other side |
| Two held types behind one interface value type each run their own member | `vibra-lower` `held::each_held_type_runs_its_own_member_and_a_reboxed_result_keeps_it`; the case `V2-TYPE-INTERFACE-value-two-held-types` |
| A reboxed result encodes the held type it started from | the case `V2-TYPE-INTERFACE-value-two-held-types` (the results show `@u8` and `@u16` as the held types); `V2-TYPE-INTERFACE-value-self-map-reboxed` and `held::every_self_position_of_the_result_is_reboxed` for each position of the `Self` map; `V2-RUNTIME-model-proc-self-reboxed` for the plan of a `proc` member |

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-nexus-bridge` `boundary::a_number_of_the_boundary_belongs_to_its_version` | `ABI_VERSION` 17 to 18 |
| `vibra-nexus-bridge` `admission` | the pairs of step 07 to `(19, 18)`, `(17, 18)` and `(2, 18)`; `PREVIOUS_ABI` 16 to 17; the fixture's version 17 to 18 |
| `vibra-nexus-bridge` `hygiene` | the routine `nexus_sealed` after `nexus_select` |
| `vibra-exec` `kinds`, `inst_kinds` | `Inst::Sealed`; sixteen instruction kinds with an example where there were fifteen |
| `vibra-nexus-eval` `methods` | the `sealed_of` row |
| `vibra-codegen` `clif` | the routine of `Inst::Sealed` |
| `vibra-lower` `model_dispatch_depends_on_reachable_widening` | the call a model can reach lowers and tests its receiver; it was refused |
| `vibra-lower` `host::a_call_a_model_could_receive_tests_its_receiver` | renamed from `a_call_a_model_could_receive_is_refused`; the call lowers and verifies |

## Parity

Four cases were added: `V2-TYPE-INTERFACE-value-two-held-types`,
`V2-TYPE-INTERFACE-value-self-map-reboxed`,
`V2-RUNTIME-model-proc-self-reboxed` and
`V2-RUNTIME-grant-and-model-one-call`. Their values, events, origins and
exit codes were written from the specification; the identity hashes (the
seed of the two interfaces and the two revisions) are the tool's. The
interpreter, the stepper and native code agree with each at both quotas.

With them, ten cells of the stepper and ten of Windows are `matched`
that were not: the four new cases, and six that moved from
`pending v0.0.3-m1`, each agreeing in the differential run:
`V2-TYPE-INTERFACE-value-widen`, `V2-RUNTIME-model-impl-interface-value`,
`V2-CONTRACT-ingress-interface-value`,
`V2-CONTRACT-member-requires-interface-value`,
`V2-TYPE-GENERIC-bound-interface-satisfied` and, after step 33 was merged,
`V2-TYPE-GENERIC-depth-self-within` (a default member through an interface
value).

Three cases that call through an interface value stay pending for forms of
other steps: `V2-TYPE-INTERFACE-value-self-result` (`list.next`),
`V2-GRANT-forward-model-reads` (a `Dict` construction) and
`V2-GRANT-model-is-not-grant` (`assert.equal` of a `Result`). The form row
`non-static contract call` of `native-gaps.tsv` stays a gap for what this
step does not select through an interface value: the structural
`Equatable` and `Ordered`, and a call that omits a labelled argument. Linux and macOS are
unchanged. The step adds no form of the language, source diagnostic or
registry row. The feature map row of interface values is updated.

## Local verification

Tested head `e5409431eb6db13eb3a85920842b9194d9b7714e`, which holds
`origin/v0.0.3/m1` at `7318480f` (step 07). Archives: system SHA-256
`50E130B794984EBA18491BF56483C9416B8FE8DCEF6FE5C155A309030E0BE065`, harness
`14036FD32961DBCD30DA71635C0729C1A7B01A38B3EBC39890498E64C1438FF3`. Logs and
exit codes under `final-e5409431/` in [31-logs.zip](31-logs.zip).

| Command | Exit | Count |
| --- | ---: | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 44 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 31 passed |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 | 3993 passed, 0 failed, 6 ignored, 46 targets |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1866 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 465 matched; stepper and native 280 matched, 0 pending, 185 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed |
| `git diff --check` | 0 | |

Steps landed on the integration branch while the block ran, and the block
ran again after each merge. Exit codes of every run are in the archive:

- `0d3cdf4f`, before any step landed (`earlier-0d3cdf4f/`): the workspace
  run failed `differential::the_whole_corpus_is_classified` and
  `differential::every_windows_cell_says_what_native_code_did`. Each named
  `V2-CONTRACT-ingress-interface-value`,
  `V2-CONTRACT-member-requires-interface-value` and
  `V2-TYPE-GENERIC-bound-interface-satisfied` as matches left pending.
  Their cells are matched in `2b910725`.
- `7dd84a19` (`final-7dd84a19/`): every command passed (3966 passed,
  corpus 1854, stepper and native 261 matched).
- `f4df8fdb`, the merge of steps 33 and 26 (`final-f4df8fdb/`): the
  differential run named `V2-TYPE-GENERIC-depth-self-within` a match left
  pending, a default member of step 33 called through an interface value.
  Its cells are matched in `dc922a95`.
- `dc922a95` (`final-dc922a95/`): every test command passed (3976 passed).
  The corpus runner exited 1 with two native link failures, `LNK1108` on
  `V2-TYPE-GENERIC-depth-written-bound-within` and
  `V2-TYPE-GENERIC-field-read-of-parameter`, and a rebuild of the runner
  then failed with `LNK1102`: the disk had under 1 GB free. With space
  free again the runner passed on the same head (1859, stepper and native
  267 matched, 0 failed).
- `e5409431`, the merge of step 07 (ABI 17 taken; this step raised to 18):
  the table above.

The parity of the base before the lowering was not measured.

The branch head differs from `e5409431` by this section and its logs. After
them the boundary selection and `git diff --check` ran again and passed.