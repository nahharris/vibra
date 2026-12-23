# Step 04 evidence: Integer primitives

Step of v0.0.3 M1, [guide 04](../steps/04.md), X3-10. Integer literals of
every width lower, and the plain integer rows of the registry (add, sub, mul,
neg, the two shifts, equal and compare) run on the stepper and in a linked
process through the one `Context::intrinsic`.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `259189ff`, merged up to `a9ddce40` (steps 71, 42, 23, 72, 10, 62, 09, 11, 68, 21, 18, 27, 22 and 12) |
| Branch | `m1/04-integer-primitives` |
| Spec sections | 06 Integer operations, Compiler intrinsic registry, Native implementations, Canonical value encoding, Activations and memory; 02 Conversion; 05 Profiles (`m1Default`); 07 Differential execution |
| Target | `x86_64-pc-windows-msvc`; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |

## What was built

| Part | Where | Held by |
| --- | --- | --- |
| A rule for each of the 59 integer rows: operands and result of the checked width, a shift amount of `U32`, neg on signed types only, equal to `Bool`, compare to an object | `vibra-exec` `lib.rs` (`INTRINSIC_ROWS`, `intrinsic_rule`; `IntrinsicRule.result` is an `ExpectedClass`) | `tests/it/intrinsic.rs` (the table is written from the spec signatures) |
| The rows run: arithmetic through `arith::apply`, neg as `0 - x` clamped, compare builds the fieldless `Ordering` case by declaration index (less 0, equal 1, greater 2) | `vibra-nexus` `intrinsic.rs` | `intrinsic::tests`: every registry vector of every row, the limits of every width, a compare that cannot allocate is the host event |
| Row numbers across the bridge: the rows held before keep 0 to 4 (`fs.validNames`, `u8.equal`, and the three assertion rows of 62), `i8.add` is 5 and `u64.compare` is 63 | `vibra-nexus-bridge`; `ABI_VERSION` 9 to 10, on top of 23 (6), 62 (7), 68 (8) and 12 (9) | `tests/it/boundary.rs`, `ops.rs`, `admission.rs`, `misuse.rs` |
| Every row of the bridge emits for every target; a row outside the list is refused before emission | `vibra-codegen` | `tests/it/totality.rs` |
| Integer literals of every width, with signed minima and the `U64` maximum | `vibra-lower` `layout.rs` (`Literal::Scalar(class, bits)`), `emit.rs` | `tests/it/source.rs::integers_at_their_limits_through_every_row` (interpreter and stepper at both quotas) |
| A result of every integer type is observed; `Ordering` is read by 10's variant shape | `vibra-conformance` `root.rs` (`Shape::Integer`, `integer_value`, in 12's `index` walk) | `tests/it/expression_root.rs` |
| `assert.equal` of every integer type and of a list of a compared type lowers, with 12's interface values: the types the walker renders | `vibra-lower` `layout.rs` (`observed`) | `test_root::the_types_the_process_compares_are_the_types_it_renders` |
| A case the reference ends at a reduction limit is not started on the stepper or native code | `vibra-conformance` `differential.rs` (`reaches_a_limit`, `LIMIT_DECIDED`) | `differential::a_case_a_limit_decides_is_not_started` |

## Acceptance

| Requirement | Test or case |
| --- | --- |
| The three orderings | `V2-RUNTIME-integer-compare-less`, `-equal`, `-greater`; `expression_root::compare_answers_less_equal_and_greater_on_every_executor` (interpreter, stepper and Windows at both quotas) |
| Zero shifted beyond the width, and an arithmetic shift of the minimum | `V2-RUNTIME-integer-shift-zero`, `V2-RUNTIME-integer-shift-right-negative` |
| Signed minimum negation | `V2-RUNTIME-integer-neg-minimum` |
| Equal operands at a limit | `V2-RUNTIME-integer-equal` |
| Unsigned negation and an operand of another class are rejected | `V2-RUNTIME-integer-neg-unsigned` (`@name.unknownSymbol`), `V2-RUNTIME-integer-operand-class` (`@type.argumentMismatch`); `expression_root::the_checker_rejects_what_an_integer_type_has_no_operation_for` |
| Minimum, maximum, overshift and equal operands at every width | `vibra-lower` `integers_at_their_limits_through_every_row`; `vibra-nexus` `the_limits_of_every_width_follow_the_specification`, `every_vector_of_every_integer_row_matches_through_the_context` |
| A missing operation is rejected | the two checker cases; the verifier refuses a row without a rule (`intrinsic.rs`) |
| The three newly reachable host rows | `coverage::gaps::a_host_operation_is_supported_exactly_when_a_program_can_perform_it`: a read of standard input with a `U64` count lowers, and `io.stdinBytes`, `io.stdinText` and `random.generateBytes` are in the closure of what a program performs. What a stream or the random source answers is left to 47 and 50 |
| `V2-RUNTIME-memory-exhausted`: verdict `unknown`, the memory event, its diagnostic, no result, on the stepper and the linked process at both quotas | `expression_root::the_committed_exhaustion_case_is_the_host_event_on_every_path` |

No case of this step traps, so none waits on 72.

## Parity

Measured with a scratch copy of the corpus in which every `pending v0.0.3-m1`
cell of the stepper and Windows columns was marked `matched`, and after each
merge by the stale-cell tests (`differential::the_whole_corpus_is_classified`
and `differential::every_windows_cell_says_what_native_code_did`). Every
moved cell matched at both quotas.

| Rows | Before | After |
| --- | --- | --- |
| The 59 integer `intrinsic` rows of `native-gaps.tsv` | `gap gap gap v0.0.3-m1` | `supported gap gap v0.0.3-m2` |
| `hostOperation` `io.stdinText`, `io.stdinBytes`, `random.generateBytes` | `gap gap gap v0.0.3-m1` | `supported gap gap v0.0.3-m2` |
| The seven new interpret cases | none | stepper and Windows `matched` |
| `V2-CONTRACT-folded-guard-evaluates-operands`, `-guard-else-folds`, `-member-guard-obligation`, `-member-requires-constant`, `-member-requires-generic-impl`, `-no-runtime-check`, `-rule1-constant-true`, `-rule2-invariant`, `-where-anonymous-guards-ok` | `pending v0.0.3-m1` twice | `matched` twice |
| `V2-RUNTIME-memory-exhausted`, `-run-exhausted`, `V2-SRC-CALLS-labelled-any-position`, `-literal-argument-fits` | `pending v0.0.3-m1` twice | `matched` twice |
| `V2-TYPE-CONTROL-do-ends-in-let`, `-do-value`, `-let-written-type`, `V2-TYPE-GENERIC-bound-contract-argument-satisfied`, `-depth-instantiation-within`, `-joint-inference`, `V2-TYPE-INFER-literal-expected`, `-written-never-binds` | `pending v0.0.3-m1` twice | `matched` twice |
| Windows cell of `V2-TYPE-GENERIC-depth-associated-within`, `-depth-written-bound-within` | `pending v0.0.3-m1` | `matched` |
| With 62 and 10: `V2-EFFECT-await-in-test`, `V2-PROJECT-path-dependency-from-test`, `V2-PROJECT-test-fails`, `-test-fresh-state`, `-test-passes`, `-test-stops-at-failure`, `V2-RUNTIME-non-tail-depth`, `-plan-awaited-twice`, `-tail-loop`, `V2-TOOL-sequence-lets`, `V2-TYPE-CONTROL-if-statement-void`, `-never-branch-skipped`, `V2-TYPE-GENERIC-depth-recursion-within`, `-fn-inferred-result`, `V2-TYPE-NOMINAL-list` | `pending v0.0.3-m1` twice | `matched` twice |
| With 09: `V2-RUNTIME-model-impl-runs`, `V2-RUNTIME-saturating`, `V2-SRC-CALLS-evaluation-order`, `-order`, `V2-TYPE-GENERIC-pair`, `V2-TYPE-NOMINAL-declared-tuple`, `-record-construct` | `pending v0.0.3-m1` twice | `matched` twice |
| With 18, 21, 11 and 12: `V2-CONTRACT-ensures-through-try`, `-where-generic-else`, `V2-TYPE-CONTROL-let-record-pattern`, `-let-tuple-pattern`, `-match-record-omitted`, `-param-tuple`, `-try-option`, `-try-result`, `V2-TYPE-INFER-case-applied-value`, `V2-TYPE-INTERFACE-destination-dispatch`, `-impl-in-type`, `-receiver-dispatch`, `V2-TYPE-NOMINAL-record-distinct-fields` | `pending v0.0.3-m1` twice | `matched` twice |
| With 27: `V2-SRC-CALLS-default-proc-option-none`, `-labelled-default`, `V2-TYPE-INFER-default-open-assoc`, `-default-open-assoc-abstract`, `-default-open-self`, `-default-open-self-abstract` | `pending v0.0.3-m1` twice | `matched` twice |

A case whose expected outcome is the reduction limit of the profile
`m1Default` (spec 05: 100,000,000 reductions for a test item) is not started
on the stepper or native code: neither counts reductions, so such a case
spins until a deadline. `differential::observe` answers it unavailable with
`LIMIT_DECIDED` before building anything
(`differential::a_case_a_limit_decides_is_not_started`, on
`V2-PROJECT-test-exhausted-after-failed`). Four cases of the corpus are
answered so; their cells stay `pending v0.0.3-m1`.

Still refused, with the reason the run gave: `V2-RUNTIME-checked` (the
checked rows `divChecked` and `shiftLeftChecked`, a later step) and
`V2-RUNTIME-run-stdin` (a literal pattern in `io.readAllText`, another
intrinsic and `Str.concat`).

## Inherited suites

| Suite of the remainder list | Now |
| --- | --- |
| `compare_answers_less_equal_and_greater_in_every_executor` | Successors `compare_answers_less_equal_and_greater_on_every_executor`, `every_vector_of_every_integer_row_matches_through_the_context`, `integers_at_their_limits_through_every_row`; row removed |
| `the_checker_still_rejects_what_has_no_such_operation` | Successor `the_checker_rejects_what_an_integer_type_has_no_operation_for`; row removed |

## Verification

The block of [`handoff.md`](../../handoff.md), on Windows, at `7cdd7763`.
Raw logs and exit codes are in [runs/04](runs/04/summary.txt).

| Command | Exit |
| --- | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| `cargo clippy ... --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 |

Build tests passed 48, differential 42, coverage 27 and the boundary tests 46.
The workspace passed 3,822 tests across 46 targets with six ignored and none
failed.

The independent corpus passed 1,790 cases with zero failed, unknown or
unavailable. Of the 394 executable cases the interpreter matched all, and the
stepper and Windows each matched 137 with 257 unavailable and no failures.

SHA-256 for the system and harness bridge archives, respectively

```
0BB1DE8CF9AC2AB49E2CBDB287637896AFE43B869B0668D2EBFC99B8760D502F
72EA11FFCE59EA9634793D13AA36EF1AF86FCC3C1E44234F79F55E3C5DA62DAE
```
