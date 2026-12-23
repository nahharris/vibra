# Step 25 evidence: Captured values

Step of v0.0.3 M1, [guide 25](../steps/25.md), X3-13. A module function used
as a value, an anonymous callable and its captures, and a call through a
value lower to the execution IR and run on the stepper and in native code. A
captured value outlives the activation that made it, and a function value, a
closure and a plan keep the descriptors of their type arguments.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `ff6beec7` (steps 20, 58 and 34 merged in) |
| Branch | `m1/25-captured-values` |
| Spec sections | 01 Calls; 02 Functions as values, Generics; 03 Cold plans and performed rows; 06 Evaluation, Test assertions, Value arena |
| Decisions | the [descriptor design](../design/descriptors.md), Function values, closures and plans |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | `ABI_VERSION` 13, the version of step 34: this step adds no instruction, routine or layout |
| Frame | `@rootFrame.v1`, unchanged |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| A module function as a value: one wrapper body for each function, which reads the descriptors from its environment and tail-calls the function | `vibra-lower` `emit.rs` (`Unit::Wrapper`, `Frame::wrapper`) | `vibra-lower` `captures::a_module_function_as_a_value_is_called_through_its_wrapper`, `a_function_value_of_a_generic_function_holds_the_descriptor_of_its_argument` |
| A closure: its body under its creator's positions, the value captures, then the creator's descriptors | `emit.rs` (`Unit::Closure`, `Frame::closure`, `Frame::passed`, `Task::Closure`) | `captures::a_closure_that_outlives_its_generic_creator_instantiates_with_its_argument`, `a_closure_of_a_closure_keeps_the_descriptor_of_the_first_creator` |
| A call through a value: the callee once, before the operands, borrowed by the call | `emit.rs` (`Frame::apply`, `Task::Apply`) | `captures::the_callee_of_an_indirect_call_is_evaluated_once_before_its_operands` |
| A plan over a procedure value: one body for each arity that calls the value | `emit.rs` (`Unit::Apply`, `Frame::apply_body`) | `captures::a_plan_over_a_procedure_value_calls_the_value_at_each_await` |
| An omitted default that is not a literal, evaluated at the type arguments of the call | `emit.rs` (`Task::Default`, `Frame::staged`, the contexts of `descriptor`) | `captures::a_default_that_names_a_generic_function_is_lowered_at_the_type_arguments_of_the_call`, `a_default_that_is_an_anonymous_callable_captures_the_type_arguments_of_the_call` |
| The refusal `omitted default of a callable value` | `vibra-lower` `lib.rs` (`form::VALUE_DEFAULT`) | `captures::a_call_of_a_value_that_omits_a_label_is_refused_by_name`, `closed::the_list_is_closed` |
| `FUNCTION_HEADER`, the cells of a function value before its captures, in one place | `vibra-ir` `arena.rs`; `vibra-nexus` `store.rs` uses it | the tests above read captures at it |
| `assert.equal` fails for an operand that holds a function, a plan or a grant, and the report is the observation failure `@tool.unsupportedValue` | `vibra-nexus` `intrinsic.rs`; `vibra-conformance` `test_root.rs` | `vibra-nexus` `intrinsic::tests::assert_equal_fails_for_an_operand_that_cannot_be_observed`; the case `V2-PROJECT-test-unobservable` |
| A native root whose result holds a value of a type that is not rendered is unavailable, as the stepper's is | `vibra-conformance` `differential.rs` (`native_root_observation`) | `differential::every_windows_cell_says_what_native_code_did` (`V2-TOOL-interpret-unshowable`) |

## Acceptance

| Requirement | Test |
| --- | --- |
| A module function as a value | `captures::a_module_function_as_a_value_is_called_through_its_wrapper`; the case `V2-SRC-CALLS-function-value`, matched on the stepper and on Windows |
| A capture survives its creator | `vibra-conformance` `expression_root::linked_hand_built_roots_agree_with_the_stepper`, the root `a capture read after its creator returned` (the tuple of the capture and the argument, stepped and linked at both quotas, with and without memory); the cases `V2-RUNTIME-closure-captures-value` and `V2-SRC-EXPR-anon-fn-capture`, matched in both columns |
| The callee is evaluated once | `captures::the_callee_of_an_indirect_call_is_evaluated_once_before_its_operands`; the case `V2-SRC-CALLS-callee-expression`, matched in both columns |
| An invalid capture slot | `vibra-ir` `shape::a_capture_slot_past_the_captures_is_rejected` (the checked IR refuses it, so no lowering meets one); in the execution IR, the root `a capture slot past the captures` of `linked_hand_built_roots_agree_with_the_stepper`: the trap `InvalidCheckedProgram` on both executors at both quotas |
| A function value of a generic function at `U8` | The case `V2-RUNTIME-function-value-generic`, matched in both columns; `captures::a_function_value_of_a_generic_function_holds_the_descriptor_of_its_argument` (at `U8` and at `Str`) |
| A closure that outlives its generic creator instantiates with the creator's argument | The case `V2-RUNTIME-closure-outlives-generic-creator`, matched in both columns; `captures::a_closure_that_outlives_its_generic_creator_instantiates_with_its_argument` |
| A plan awaited twice instantiates each time | The case `V2-RUNTIME-plan-awaited-twice-generic`, matched in both columns; `captures::a_plan_awaited_twice_instantiates_each_time` (the stepper at both quotas, the interned bytes charged once) |

"Both columns" is the stepper and Windows, each at both quotas.

## Pinned layout and version tests changed

| Test | Change |
| --- | --- |
| `vibra-lower` `closed::the_list_is_closed`, `SUBFORMS` | `Expr::Function`, `Expr::Closure`, `Expr::Captured` and `CallTarget::Value` are forms of the slice; `omitted default of a callable value` is a refused subform, 15 to 16 |
| `vibra-lower` `tests::the_walk_meets_the_forms_that_are_never_first` | the new subform after `Expr::Call` |
| `vibra-lower` `source::residual_default_shapes_keep_their_own_refusal` | a default that names a function lowers; the dictionary default stays refused |
| `vibra-conformance` `coverage::gaps` `OLD_CONSTRUCTS` | an indirect call names the new row too |
| `vibra-conformance` `expression_root::native_code_refuses_a_root_as_the_stepper_does_and_builds_nothing` | `V2-CONTRACT-anonymous-ensures-ok` now runs; the test names `V2-CONTRACT-anonymous-ensures-else` |
| `vibra-conformance` `expression_root::the_interned_result_type_of_every_root_is_its_checked_type` | a table can hold head rows the result type does not reach (`V2-TOOL-interpret-unshowable`, a result of `Any`): the swap of two such rows is counted apart |

The numbering of functions changed: the bodies of closures, wrappers and
plans over values follow every function and module value, where a closure
had no body before. No layout of the boundary changed.

## Parity

Three cases were added and measured `matched` on the stepper and on
Windows: `V2-RUNTIME-function-value-generic`,
`V2-RUNTIME-closure-outlives-generic-creator` and
`V2-RUNTIME-plan-awaited-twice-generic`. The revision digest of the last
one's test run is the digest of its tree; everything else of the three was
written from the specification.

Twenty-two pending cases match in both columns and their cells moved:
`V2-CONTRACT-anonymous-ensures-ok`, `V2-PROJECT-test-unobservable`,
`V2-RUNTIME-anon-proc-captures`, `V2-RUNTIME-callback-awaited`,
`V2-RUNTIME-closure-captures-value`, `V2-RUNTIME-tail-through-closure`,
`V2-RUNTIME-tail-through-value`, `V2-SRC-CALLS-callee-expression`,
`V2-SRC-CALLS-default-fn-anonymous`, `V2-SRC-CALLS-default-fn-generic`,
`V2-SRC-CALLS-default-fn-module-value`, `V2-SRC-CALLS-default-fn-named`,
`V2-SRC-CALLS-default-fn-option-none`, `V2-SRC-CALLS-default-fn-option-some`,
`V2-SRC-CALLS-function-value`, `V2-SRC-EXPR-anon-fn-capture`,
`V2-SRC-EXPR-anon-fn-generic-let`, `V2-TOOL-interpret-unshowable-shown`,
`V2-TYPE-GENERIC-bound-contract-value-satisfied`,
`V2-TYPE-GENERIC-bound-function-value-satisfied`,
`V2-TYPE-GENERIC-bound-open-item-anonymous` and
`V2-TYPE-GENERIC-depth-abstract-default-within`. The differential run named
each as a match left pending, and names none now. Every measured cell of
steps 20, 34 and 58 is kept. With step 34 merged in,
`V2-TYPE-INFER-member-value` matches in both columns too, since it needs a
list and a function value, and its cell moved. Linux and macOS are
unchanged.

In `native-gaps.tsv` the form rows `Expr::Function`, `Expr::Closure`,
`Expr::Captured` and `CallTarget::Value` are `supported` on Windows with
the owner v0.0.3-m2, and the row `omitted default of a callable value` is a
gap of v0.0.3-m1. The coverage rows of tail calls through a value stay with
steps 28 and 29.

## Local verification

Logs and exit codes are in [25-logs.zip](25-logs.zip), one directory for
each run. Archives of the last run: system SHA-256
`E3BFE1B360788F3D0A26E3CA1776B258DBEA814DF1BB7E4EF8299620CBDEB3F1`, harness
`64C0D776C91A0761367D7688EC37631A974822AE7EB41B2FCA3E60CCA6C7C3CF`.

The whole block ran on `85b8766c`, the merge of steps 34 and 58
(`merge-34-58/`):

| Command | Exit | Count |
| --- | ---: | --- |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 101 | 40 passed, 2 failed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 30 passed |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 101 | 3906 passed, 2 failed, 6 ignored, 46 targets |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1830 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 431 matched; stepper and native 205 matched, 1 pending, 225 unavailable, 0 failed |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed |
| `git diff --check origin/v0.0.3/m1` | 0 | |

The two failures, the same two in both commands, were
`differential::the_whole_corpus_is_classified` and
`differential::every_windows_cell_says_what_native_code_did`, each naming
`V2-TYPE-INFER-member-value` as a match left pending and nothing else. Its
cell moved in `2ae8ee17`, the one line that commit changes. On `2ae8ee17`
these ran, each exit 0 (`final/`): `cargo fmt --all --check`, the
differential selection (42 passed), the corpus runner (1830 passed, 0
failed, 0 unknown, 0 unavailable; interpreter 431 matched; stepper and
native 206 matched, 0 pending, 225 unavailable, 0 failed), the boundary
selection (46 passed) and `git diff --check`. The whole-workspace run, both
lints, `cargo doc`, `vibra-build` and the coverage selection were not run
again on `2ae8ee17`.

The branch head differs from `2ae8ee17` by this page, its logs and the
step's row of the milestone table. After them the boundary selection and
`git diff --check` ran again and passed.

Earlier runs:

- On `9f3a4c42` (step 20 merged, `./`) the block failed in three places.
  Both lints refused a loop over one element in `vibra-lower`
  `source::residual_default_shapes_keep_their_own_refusal`, which this step
  had cut to one entry. The workspace run failed two tests of
  `vibra-conformance` `expression_root` (3893 passed, 2 failed):
  `native_code_refuses_a_root_as_the_stepper_does_and_builds_nothing` named
  a case that now runs, and
  `the_interned_result_type_of_every_root_is_its_checked_type` swapped two
  head rows the result type of `V2-TOOL-interpret-unshowable` does not
  reach. All three are in the table of changed tests above. Every other
  command passed (corpus 1823 passed; stepper and native 196 matched).
- On `a491178f`, with those fixed (`rerun/`): fmt, both lints, the
  workspace run (3895 passed, 0 failed, 6 ignored, 46 targets), the
  boundary selection and `git diff --check`, each exit 0.