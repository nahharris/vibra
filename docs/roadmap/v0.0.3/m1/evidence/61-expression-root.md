# Step 61 evidence: Expression root

Step of v0.0.3 M1, [guide 61](../steps/61.md), X3-18. An `interpret` case
runs on the stepper as a root and is observed as the `@value.v2` document of
its result, for results of type `Bool`, `U8`, `Str` and `Void`.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `96d485ab` |
| Branch | `m1/61-expression-root` |
| Tested SHA | `404cbf15` |
| Spec sections | 07 Case operations and inputs, Differential execution; 06 Activations and memory |
| Decisions | O1 to O7 of [Harness roots and private observation](../README.md#harness-roots-and-private-observation) |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper run |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| The root beside `Run`: `Root`, `Rooted`, sharing the frame, the dispatch loop, the origin table and the endings | `vibra-nexus` `entry.rs` | `entry::tests::a_root_*`, `a_module_value_is_what_a_root_leaves_live` |
| The structural walk of the store, one for every executor | `vibra-nexus` `tree.rs` (`walk`, `Tree`, `Node`) | `tree::tests` (7, one of them 200,000 deep) |
| What the module values keep | `Store::reachable_size`, `Context::retained` | the root tests, and `observe_root` on every run |
| The checked program of an `interpret` source | `vibra_types::interpret_program`, which `interpret` now calls | the `interpret` cases of the corpus |
| The rendering at the checked result type, with the interpreter's encoder, and the host that refuses every request | `vibra-conformance` `root.rs` (`Rendering`, `observe_root`, `run_stepper_root`, `RootError`) | `tests/it/expression_root.rs` (12) |
| The stepper answers an `interpret` case | `differential::observe_stepper` | `the_whole_corpus_is_classified`, `expression_root` |
| A run that ended in the expected host event has no document to compare | `differential::compare_observation` | `a_root_that_exhausts_a_small_limit_is_the_host_event_without_a_document`, `a_run_without_a_document_to_compare_is_no_match` |

The named answers, each with its text:

| Answer | Kind | Text |
| --- | --- | --- |
| A refused form | unavailable | `not lowered: <form>` |
| A result type that is not converted | unavailable, before anything runs | `not observed: a result of type <type>` |
| A tree that does not fit the type | failure | `the result does not fit its checked type: expected a value of <type>, and the store holds <what>` |
| A trap | failure | the text of the `interpret` handler for an ending it does not observe |
| Memory exhaustion | observation | verdict `unknown`, host event `@runtime.memoryExhausted`, its diagnostic, no document |

## Parity

Seven cases moved their stepper cell from `pending v0.0.3-m1` to `matched`.
Each returns a `U8`. Their Windows, Linux and macOS cells and the
`operation interpret` row of the gap inventory are unchanged
([step 03](../steps/03.md) owns them).

- `V2-TYPE-CONTROL-module-value`
- `V2-TYPE-CONTROL-module-value-forward`
- `V2-TYPE-GENERIC-bound-contract-expected-satisfied`
- `V2-TYPE-GENERIC-bound-impl-target-satisfied`
- `V2-TYPE-INFER-literal-suffix`
- `V2-TYPE-INTERFACE-assoc-any-choice`
- `V2-TYPE-INTERFACE-expected-positional`

| Executor (361 executable cases) | Before | After |
| --- | --- | --- |
| interpreter | 361 matched | 361 matched |
| stepper | 19 matched, 342 unavailable | 26 matched, 335 unavailable |
| native | 19 matched, 342 unavailable | 19 matched, 342 unavailable |

Stepper cells `matched` in `conformance/native-parity.tsv`: 19 before, 26
after. No case failed and none is pending without a refusal. First
difference: none.

## Commands

Run on `404cbf15`, Windows 11, offline.

| Command | Exit | Result |
| --- | --- | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | built |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | built |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 43 passed, 0 failed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 38 passed, 0 failed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 26 passed, 0 failed |
| `cargo test --locked --offline --workspace --all-targets --all-features` | 0 | 3650 passed, 0 failed, 6 ignored, in 45 test binaries |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1747 passed, 0 failed, 0 unknown, 0 unavailable |
| `cargo fmt --all --check` | 0 | clean |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | clean |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | clean |

The `build`, `differential`, `coverage` and corpus runner rows were run on `bf1b1a84`. The
one later commit changes two strings of the unit tests of `vibra-nexus`, and
the workspace row, which holds all three, ran after it.

## Red checks

Each was made on the tested tree, seen to fail, and restored.

| Change | Test that failed |
| --- | --- |
| `compare_observation` never takes the expected host event for the absent document | `a_root_that_exhausts_a_small_limit_is_the_host_event_without_a_document`: `Err("the case declares no expect.result …")` where `Ok(None)` is required |
| `Void` is read from any scalar of the 32-bit slot | `a_tree_that_does_not_fit_the_checked_type_is_a_named_failure`: a `Void` document for the scalar one |
