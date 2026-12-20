# Step 19 destructuring

The [step guide](../steps/19.md) covers irrefutable product destructuring
under X3-12: a `let` and a parameter pattern expose only successful
bindings. Branch `m1/19-destructuring`.

## Expected behavior and probes

- [Patterns](../../../../spec/01-source-language.md#patterns),
  [`fn` and `proc`](../../../../spec/01-source-language.md#fn-and-proc),
  [Coverage](../../../../spec/02-type-system.md#coverage) and
  [Evaluation](../../../../spec/06-runtime.md#evaluation): a `let` evaluates
  its initializer once. Tuple components are obtained by pattern. A
  parameter pattern MUST be irrefutable. Dropping a parent does not
  invalidate a live child
  ([Reclamation](../../../../spec/06-runtime.md#reclamation)).
- Lowering. The checker already lowers an irrefutable `let` that takes a
  value apart, and each parameter a pattern takes apart, as a one-arm
  `match`. Step 18 projects tuple and record patterns through
  `layout::pattern_parts` and `emit.rs:pattern`. This step adds no
  instruction, ABI, frame, registry, diagnostic or schema change. ABI
  remains 11, as landed by step 05.
- Host tests in `crates/vibra-lower/tests/it/destructure.rs`, each against
  the interpreter and on the stepper at quota one and unbounded, with
  nothing live after the run:
  `a_reverse_written_record_parameter_and_local_pattern_agree` (structural
  and declared, cell order `b` then `a`),
  `dropping_the_parent_leaves_the_selected_child_live`,
  `a_nested_product_and_a_discarded_child_bind_only_the_named_cells`,
  `a_refutable_parameter_is_refused_and_a_packed_wrapper_stays_other_pattern`
  (`@pattern.refutableBinding`; `Str(chars)` stays `other pattern`) and
  `the_initializer_of_a_destructuring_let_is_evaluated_once`.
- Conformance cases written from the spec, each a root of type `U8`:
  `V2-TYPE-CONTROL-param-record-reverse` and
  `V2-TYPE-CONTROL-let-nested-discard`.
  `destructured_bindings_match_on_both_executors` formats each twice,
  rechecks it and judges it on the interpreter, the stepper and linked
  Windows code, together with the guide cases that already matched.

## Inventory

`Expr::Let` and `one-arm irrefutable match` stay supported. `other pattern`
stays a gap of v0.0.3-m1: literal, constant, list and packed `Str`/`Bytes`
wrapper patterns keep it.

The six cases the guide names were measured on the stepper and Windows at
both quotas:

| Case | Stepper and Windows |
| --- | --- |
| `V2-TYPE-CONTROL-let-record-pattern` | already `matched` at the cut |
| `V2-TYPE-CONTROL-let-tuple-pattern` | already `matched` at the cut |
| `V2-TYPE-CONTROL-param-tuple` | already `matched` at the cut |
| `V2-TYPE-NOMINAL-record-distinct-fields` | already `matched` at the cut |
| `V2-TYPE-CONTROL-match-record-omitted` | already `matched` at the cut |
| `V2-TYPE-CONTROL-let-wrapper-pattern` | still pending: `other literal` (`F64`) |

Stepper and Windows each move from 162 of 412 matched at
`origin/v0.0.3/m1` (`0e2a55eb`, after steps 15 and 05) to 164 of 414 at
the tested head: the two new cases. Linux and macOS are unchanged.

## Local verification

Tested head `cede2904a2fd02f4f1a6de0d76aa06edd83ab12b`, a merge of
`origin/v0.0.3/m1` at `0e2a55eb`. Windows x86_64-pc-windows-msvc, rustc
1.96.1 (31fca3adb). Logs in the worktree under `target/19-verify-merged/`
(not committed).

| Command | Exit |
| --- | ---: |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 |
| `cargo fmt --all --check` | 0 |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 |
| same with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0 |
| `cargo doc --locked --offline --workspace --no-deps --all-features` | 0 |
| boundary tests | 0 |
| `git diff --check` | 0 |

Archive SHA-256: system
`26BE44521334E293B5F6BB7071975B5BBF5CA8CFAEDDBECAD04590AE79A871E5`;
harness `E1CAEA79A3C5DFEB1B88F24A0CA1F35E3C1865AF51903200854AA4FD1C1DA0B9`.
Workspace 3,854 passed, 0 failed, 6 ignored, 46 result lines. Build 48,
differential 42, coverage 28, boundary 46. Corpus 1,811 passed.
Interpreter 414 matched. Stepper and Windows 164 matched, 250 unavailable.
