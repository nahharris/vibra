# Step 26 evidence: Generic callables

Step of v0.0.3 M1, [guide 26](../steps/26.md), X3-13. A generic anonymous
callable keeps the type arguments of the activation that created it and
adds its own at each use, on the stepper and in native code.

| Field | Value |
| --- | --- |
| Integration base | `v0.0.3/m1` at `51304b2e` (steps 28, 43, 55, 30 and 63 merged in) |
| Branch | `m1/26-generic-callables` |
| Spec sections | 02 Generics, Functions as values; 06 Generic instantiation |
| Decisions | the [descriptor design](../design/descriptors.md), Function values, closures and plans |
| Target | `x86_64-pc-windows-msvc`, rustc 1.96.1; lint also for `x86_64-unknown-linux-gnu` |
| Quotas | unbounded and one, on every stepper and native run |
| Runtime ABI | the version of the integration base: this step adds no instruction, routine, row or layout |
| Frame | `@rootFrame.v1`, unchanged |

## What was found

Nothing under any `src` changed. The checked IR has no generic closure
(`vibra-types` `check/callables.rs`): the checker checks a generic anonymous
callable once over its own type parameters, and each use is a closure in
which those parameters are already replaced by the type arguments of the
use. A use is therefore a closure written in the positions of its creator
alone, which step 25 lowers. Each use has a body of its own that takes the
operands and no descriptor. The creator's descriptors are captures, and a
type argument of the use is a type of the body: `Inst::Type` when closed,
the capture or an instantiation over the captures when open in the creator.

The guide and the design note expected the callable's own binders as
leading parameters of its body. That needs a generic closure in the checked
IR, which neither the checker nor the interpreter has. The design note and
the guide now say what is built. The question is in the step's report.

## Acceptance

| Requirement | Test |
| --- | --- |
| Two uses | `vibra-lower` `callables::each_use_of_a_generic_anonymous_callable_is_a_closure_at_its_type_arguments` (at `Str`, `U8` and `List(U8)`: three bodies, no capture, one closed descriptor each); the case `V2-SRC-EXPR-anon-fn-generic-let`, matched in both columns since step 25 |
| Creator and use kept apart | `callables::a_use_at_the_creators_parameter_reads_the_creators_descriptor` (a use at `T`, at `List(T)` and at `U8` inside a creator run at two types); the case `V2-TYPE-GENERIC-anonymous-creator-and-use`, which shows the held type of each use through `Any` |
| Shadowed type parameters | `callables::a_type_parameter_named_as_another_callables_is_its_own`; the case `V2-TYPE-GENERIC-anonymous-parameter-named-twice`. A callable that declares a parameter of an enclosing declaration again is `@name.genericRedeclaration` (`V2-TYPE-NAMES-anonymous-type-parameter-inherited`, already in the corpus), so the accepted shape is two callables that each declare `T`, one using the other |
| An unbound type argument | The case `V2-TYPE-GENERIC-anonymous-let-ambiguous`: `@type.ambiguousInference` at the application. The accepted side is `V2-TYPE-GENERIC-anonymous-expected-type` and `callables::a_type_argument_no_operand_fixes_comes_from_the_expected_type` |

"Both columns" is the stepper and Windows, each at both quotas. The lowering
tests hold the stepper to the interpreter and to the value written in the
test, at both quotas, and require that a run leaves live only the types its
context interned.

## Parity

Three executable cases were added and measured `matched` on the stepper and
on Windows: `V2-TYPE-GENERIC-anonymous-creator-and-use`,
`V2-TYPE-GENERIC-anonymous-parameter-named-twice` and
`V2-TYPE-GENERIC-anonymous-expected-type`. Their rows were added `pending`
first; the differential run named each as a match left pending, and names
none now. The fourth case is a `workspaceCheck` and has no row. All four
expectations were written from the specification, and the interpreter
agreed with each on its first run.

No other cell moved. `V2-TYPE-GENERIC-anonymous-bound-converted`, `-let`,
`-outer` and `-value` stay pending: the differential run on the merged head
names no match left pending. No row of `native-gaps.tsv` and no entry of
`coverage/gaps.rs` changed, since no form moved between the slice and the
refusals. Linux and macOS are unchanged.

## Local verification

Logs and exit codes are in [26-logs.zip](26-logs.zip), one directory for
each run. The whole block ran on `eb563ef5`, the merge of `51304b2e`
(`merged-30/`). Archives: system SHA-256
`98152EC409A4002098C522529AD79F400E8CE98D195A681C5FAB83F20E31C260`, harness
`95AEB50F545A22B068D7A49FE69E0EB1FFE949FA3A79504E6C091C962140F3B5`.

| Command | Exit | Count |
| --- | ---: | --- |
| `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | |
| `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 48 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 44 passed |
| `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 31 passed |
| `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 | 3965 passed, 0 failed, 6 ignored, 46 targets |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | 1854 passed, 0 failed, 0 unknown, 0 unavailable; interpreter 453 matched; stepper and native 255 matched, 0 pending, 198 unavailable, 0 failed |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings` | 0 | |
| `cargo doc --locked --offline --workspace --no-deps --all-features` with `RUSTDOCFLAGS=-D warnings` | 0 | |
| `cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::` | 0 | 46 passed |
| `git diff --check origin/v0.0.3/m1` | 0 | |

The branch head differs from `eb563ef5` by this page, its logs and the
step's row of the milestone table. After them the boundary selection and
`git diff --check` ran again.

Earlier runs:

- On `2f9e251f`, before any merge (`first/`): both archives and the corpus
  runner, each exit 0 (1845 passed). The four new cases passed on the
  interpreter.
- On `52bac926`, the merge of step 28 (`merged/`): the differential
  selection exited 101 twice. First the three new executable cases had no
  row in `native-parity.tsv` (40 passed, 2 failed). With the rows added as
  `pending`, the two classification tests named the three as matches left
  pending and nothing else (40 passed, 2 failed). Their cells moved in
  `9eeec72b`.
- On `9eeec72b` (`final/`): the whole block, every command exit 0 but
  `cargo fmt --all --check`, which refused three lines of the new test
  file (workspace 3931 passed, 0 failed, 6 ignored; corpus 1847 passed;
  stepper and native 226 matched). Formatted in `83b44c78`.
