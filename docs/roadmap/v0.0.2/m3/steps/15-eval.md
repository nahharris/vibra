# Step 15: eval

Kind: vertical. `vibra eval SUBJECT [--arg VIBON]...`: one checked pure
module function called with decoded arguments, each a whole `@value.v2`
document, against a fresh snapshot under the published limits, with its
result as a canonical value document or an explicit observation error.
Depends on: 02.
Crates: `vibra-workspace`, `vibra-cli`, `vibra-schema`, `vibra-conformance`,
`conformance/cases`.

## Prerequisites

- Read: [05 Program arguments, execution and evaluation](../../../../spec/05-tooling.md#program-arguments-execution-and-evaluation)
  ("Eval", "Limits", as the batch leaves them); [05 Command payloads](../../../../spec/05-tooling.md#command-payloads) (`eval`);
  [06 Values](../../../../spec/06-runtime.md#values), [06 What has no encoding](../../../../spec/06-runtime.md#what-has-no-encoding);
  [02 Bare guards](../../../../spec/02-type-system.md#bare-guards) GUARD-1;
  [architecture](../architecture.md) rows I15, I16;
  [questions](../spec-questions.md) Q23 to Q26, Q31.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-interp/src/evaluate.rs:461` | `pub fn evaluate` | the compile-time evaluator, with no host context |
| `crates/vibra-interp/src/lib.rs:85` | `pub struct LimitProfile` | `M1_DEFAULT` |
| `crates/vibra-interp/src/lib.rs:127` | `pub enum Evaluation` | a value, a reached limit, a defect |
| `crates/vibra-interp/src/lib.rs:47` | `pub struct MemoryBudget` | the default budget |
| `crates/vibra-types/src/check/mod.rs:292` | `pub fn functions` | the function index of a named declaration |
| `crates/vibra-types/src/check/mod.rs:273` | `pub fn obligations` | the obligations of the check |
| `crates/vibra-ir/src/encode.rs:852` | `pub fn value_document` | the `@value.v2` text of the result; no reader exists, so the argument decoder is `eval::decode_argument` |
| `crates/vibra-cli/src/test.rs:65` | `pub fn run` | the model of a command that executes under a budget |
| `crates/vibra-conformance/src/interpret.rs:53` | `pub struct InterpretHandler` | the model of an `interpreterV2` handler |

Proposed: `eval::{eval, EvalRequest, EvalOutcome, decode_argument}`;
`vibra-cli::eval::run`; `vibra-schema::eval_payload::EvalPayload`;
`vibra-conformance::eval::EvalHandler`.

## Files owned

- `crates/vibra-workspace/src/eval.rs`
- `crates/vibra-workspace/tests/it/eval.rs`
- `crates/vibra-cli/src/eval.rs`
- `crates/vibra-cli/tests/it/eval.rs`
- `crates/vibra-schema/src/eval_payload.rs`
- `crates/vibra-schema/schemas/v2/payloads/eval.json`
- `crates/vibra-schema/tests/it/eval_payload.rs`
- `crates/vibra-conformance/src/eval.rs`
- the case directories of the matrix below

## Ordered tasks

1. Subject: a canonical entity atom resolving to a top-level `fn` of any
   unit with no type parameters; a `proc`, a member, a generic, a type, or
   an unknown atom is invalid input (I15). A workspace whose check has an
   error is `@command.diagnostics`.
2. Arguments (Q23): one `--arg` per positional parameter, each one
   `@value.v2` document decoded by the value decoder, whose `typeInfo` must
   equal the parameter's type and whose value must decode against it, with
   every width, invariant, and nominal identity checked; a wrong count, a
   `typeInfo` that differs from the parameter's type, or a value that does
   not decode is invalid input; labelled parameters take their defaults.
   The human format of `query … --include signature` already gives the
   agent the parameter types with their `seed`s, so the two-command
   exchange of Q23 needs nothing new here.
3. A bare `requires` of the subject is discharged at the checked call
   boundary as GUARD-1 discharges a call with constant operands (Q24):
   refuted is `@contract.refuted` at the predicate; a discharge the
   compile-time reduction limit stops is `@tool.limitExceeded` at the
   predicate with status `unknown` and
   `limits.reached: ["compileTimeReductions"]`; in each case nothing runs.
   The predicate is certified, so the discharge is an evaluation and is
   never `@contract.unproved`.
4. Evaluation through `vibra_interp::evaluate_observed`, the evaluator of
   `vibra_interp::evaluate` with no `HostContext` that also gives the
   canonical result text and the observation error,
   under 10,000,000 reductions and the default memory budget, against a
   snapshot taken for this command alone. A reached reduction limit is
   `@tool.limitExceeded` with no location, status `unknown`,
   `limits.reached: ["evalReductions"]`; memory exhaustion is
   `@runtime.memoryExhausted`, `@command.operationalFailure`, `["memory"]`.
5. The result: `value` as the canonical `@value.v2` text; a subject whose
   result type is not `Encodable` is invalid input; an interface value
   holding a callable, a plan, or a grant gives `observationError` with
   `@tool.unsupportedValue` and `value: null` (Q25).
6. `EvalPayload {subject, value, observationError}`, its schema, its
   exhausted form (`value: null`, `observationError: null`); the command;
   `EvalHandler` reading each `arguments` file as a `@value.v2` document
   and comparing `expect.eval` as a decoded `@value.v2` document (Q31), or
   `expect.observationError` as the observation error record of a test
   record.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| an argument decodes against its parameter type | a scalar; a string; a record; a wrapper with `where`; a variant with payload; a list; a dict; against: a wrong width, a refuted `where`, a wrong variant, a wrong field, a missing argument, a `typeInfo` that is not the parameter's |
| the call boundary discharges a bare guard | a true predicate; against: refuted; the compile-time reduction limit reached |

## Test matrix

Cases are `eval` under `interpreterV2`; `D(T, v)` abbreviates the document
`{format: @value.v2 typeInfo: T value: v}`.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-eval-scalar` | positive | `@app.math.double --arg D(@i32, 21i32)` | `value` the `@value.v2` text of `42i32`; `subject` the identity | 05: "Eval calls one checked pure module function" |
| `V2-TOOL-eval-arg-record` | positive | a `fn` taking `User`; `--arg D(the declared type of User, {kind: @record typeInfo: … fields: {name: "a" id: {kind: @wrapper typeInfo: … value: 1u64}}})` | the function's result | Q23; 06 Values |
| `V2-TOOL-eval-arg-variant` | positive | `--arg D(Shape's type, {kind: @enum typeInfo: … variant: @circle payload: {radius: 1.5f64}})` | the result | Q23 |
| `V2-TOOL-eval-arg-where-refuted` | negative | a `Positive` wrapper with `--arg D(Positive's type, {kind: @wrapper typeInfo: … value: 0i32})` | `@command.invalidInput` | 06 Values: "A decoder MUST check … any `where`" |
| `V2-TOOL-eval-arg-wrong-width` | negative | `--arg D(@u8, 1u8)` for an `I32` parameter | `@command.invalidInput` | 05: "An argument that cannot have the required type is an input error" |
| `V2-TOOL-eval-arg-type-mismatch` | negative | `--arg D(@i64, 21i64)` for an `I32` parameter | `@command.invalidInput` | 05: "each one `@value.v2` document whose `typeInfo` is the parameter's type" |
| `V2-TOOL-eval-arg-not-a-document` | negative | `--arg 21i32` | `@command.invalidInput` | the same |
| `V2-TOOL-eval-arg-count` | negative | one argument for two parameters | `@command.invalidInput` | 05: "one `--arg` per positional parameter" |
| `V2-TOOL-eval-arg-labelled-default` | positive | a `fn` with a labelled parameter, no argument for it | the default is used | 05: "labelled parameters take their defaults" |
| `V2-TOOL-eval-generic-invalid` | negative | `fn first(T)` | `@command.invalidInput` | Q23 |
| `V2-TOOL-eval-proc-subject-invalid` | negative | a `proc` subject | `@command.invalidInput` | 05: "It MUST NOT run a procedure or a plan" |
| `V2-TOOL-eval-member-subject-invalid` | negative | `@app.model.User.nameLength` | `@command.invalidInput` | 05: "one checked pure module function" |
| `V2-TOOL-eval-requires-passed` | positive | `half --arg D(@i32, 2i32)` with a bare `requires Ordered.greater(n 0i32)` | the value | Q24 |
| `V2-TOOL-eval-requires-refuted` | negative | `half --arg D(@i32, 0i32)` | `@contract.refuted` at the predicate, `@command.diagnostics` | Q24; 02 GUARD-1 |
| `V2-TOOL-eval-requires-exhausted` | negative | a `fn` whose bare `requires` is a predicate whose evaluation needs more than 10,000,000 reductions | `@tool.limitExceeded` at the predicate, status `unknown`, `limits.reached: ["compileTimeReductions"]`, nothing evaluated | 07: "the predicate when the limit stopped an obligation, whose status is then `unknown`"; 05 Limits: "the reduction limit of a compile-time evaluation is `compileTimeReductions`" |
| `V2-TOOL-eval-check-error` | negative | a workspace with a type error elsewhere | `@command.diagnostics` with that error, no value | 05: "An unproved static obligation is an error for eval as for check" |
| `V2-TOOL-eval-std-subject` | positive | a parameterless top-level `fn` of the embedded library | its value | 05: "one checked pure module function" |
| `V2-TOOL-eval-path-dependency-under-dep` | positive | `@money.cents.cents`, the project declaring `money` at `dep/money` | its value | 05: "a module of a unit of the snapshot is local wherever it lies, for every command"; Q64 |
| `V2-TOOL-eval-unencodable-type-invalid` | negative | a `fn` returning a `Fn` | `@command.invalidInput` | Q25; 06: "A function, a procedure, a plan, and a sealed authority have no value encoding" |
| `V2-TOOL-eval-interface-value-observation-error` | positive | a `fn` returning `Any` that holds a function | `@command.ok`, `value: null`, `observationError.code: "@tool.unsupportedValue"` with the operand's type | 05: "A result that cannot be shown is an explicit tool outcome, not a trap" |
| `V2-TOOL-eval-plan-built-not-run` | positive | a `fn` returning `Any` that holds a plan built from a `proc` | `@command.ok`, `value: null`, the observation error; the host test shows no `await` ran and no host call was made | 05: "It MUST NOT run a procedure or a plan"; Q25 |
| `V2-TOOL-eval-reductions-limit` | negative | a `fn` that recurses without end in tail position | `@tool.limitExceeded`, status `unknown`, `limits.reached: ["evalReductions"]`, `complete: false` | 05 Limits: "Reaching a tool limit is an unknown outcome"; "of an `eval` `evalReductions`" |
| `V2-TOOL-eval-memory-exhausted` | negative | a `fn` that builds a list without bound in non-tail recursion | `@runtime.memoryExhausted`, `@command.operationalFailure`, exit 3, `["memory"]` | 06 Activations and memory |
| `V2-TOOL-eval-fresh-snapshot` | positive | two evaluations of a `fn` reading a module value with a side-free initializer | equal results; the host test shows two captures | 05: "Each call runs against a fresh snapshot" |
| `V2-TOOL-eval-value-changed-between-calls` | positive | the module value's initializer changed between two `eval` commands | the second result is the new value and its envelope names the new revision | 05: "Each call runs against a fresh snapshot"; Q26 |
| `ATK-eval-no-host-context` | negative | the host test: `eval` of a `fn` whose module imports `@std.io` | no `HostContext` is constructed; the evaluator is called with none | 05: "make a grant, or use ambient authority" |
| JSON validates | positive | every envelope above | validates | 05 Versioned envelope and results |

The row `V2-TOOL-eval-std-subject` uses a parameterless top-level `fn` of
the library if one exists at the step; if none does, the row is a `fn` of
a `@path` dependency and the report says so. The two-command exchange of
Q23 (`query … --include signature` then `eval`) is a row of step 38, the
first step whose dependencies own both commands.

## Diagnostics and schema changes

Codes: `@contract.refuted`, `@tool.limitExceeded`,
`@tool.unsupportedValue`, `@runtime.memoryExhausted`; a subject whose bare
`requires` is outside the fragment answers the checker's
`@contract.unsupportedPredicate`. Schema: the `eval` payload. The limit
name `evalReductions` is the `limits.reached` value step 01 wrote into 05
(Q26); the discharge of a bare `requires` reaches
`compileTimeReductions`.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; `help` lists `eval` as supported.

## Stays unavailable

Labelled arguments on the command line; a generic subject; a member
subject.

## Excluded

Procedures, plans, grants, worlds.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] The report quotes the call of `evaluate` showing no host context and
      the decoder call that checks the argument's `typeInfo` against the
      parameter.
- [ ] The validation commands exit 0.
