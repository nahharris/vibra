# Value syntax local checks

On 2026-12-29, 9b29e57af recorded the target grammar, b04a04edf changed
the shared syntax and formatter, and 297689ca9 migrated consumers and
fixtures. These are intermediate commits on the local integration path.
Steps 01 through 04 remain open. Those first commits retained the previous
declaration and call grammar during the value delimiter change.

## Independent comparisons on Windows

- The former parser marked call labels, pattern fields, record fields and
  dictionary separators for a one-time migration. It was built outside
  the product from 9b29e57af. Comparing the diagnostic count per file on
  3,415 tracked source inputs outside the library and historical releases
  found two regressions, both in the same nested atom example. After
  converting its payload the counts agreed for every input. This comparison
  does not check diagnostic identity, spans or execution.
- The library manifest uses SHA-256 of each module's exact bytes.
  `conformance/tools/revisions.ps1 -Write` recomputed affected expectations.
  `conformance/tools/revisions.ps1 -Check` found every revision current.
  The toolchain vector uses `-Tree examples/hello`. Retain the fixture's own
  toolchain version in each fixed build pair.
- For scope policies and recipes, independently compact the fixed input
  fields in schema order, preserving quoted contents. Hash a policy as
  UTF-8. For a recipe prepend `vibraRecipeIdentityV2` and one zero byte.
  The host tests compare these fixed vectors with the production writers.

## Focused tests

Run `cargo test --locked --offline` with the package and filter below.
Only the named modules were selected. Runs were split as consumers changed.

| Package | Filter |
| --- | --- |
| vibra-syntax and vibra-fmt | `data:: schema:: lexer:: atom:: slot:: expr:: callable:: position:: nesting:: source:: tree::` |
| vibra-host | `launch_data:: root_data:: trace:: policy:: recipe::` |
| vibra-ir | `encode::` |
| vibra-resolve | `snapshot::` |
| vibra-workspace | `--test it -- snapshot:: revision:: project::` |
| vibra-build | `--lib -- manifest::` (16 passing) |
| vibra-workspace | `--test it -- build_identity:: claim:: witness::atk_witness_vector_framing` (63 passing) |
| vibra-conformance | `--test it -- projection::` |

A local selector called `ConformanceRunner::run_case` without the cache
on case IDs containing `PROJECT-` (138 passing) and on `SRC-READER-data-`,
`SRC-READER-vibon-`, `TOOL-atom-data-document`, `TOOL-format-vibon` or
`TOOL-eval-arg-dict` (16 passing). This exercised the standard dispatcher.
No native differential or hosted qualification is claimed.

## Import cutover

Plain imports end at the locator. Adding an alias inserts `enduse` and
removing the alias removes the closer. The focused integration tests
covered syntax (47), formatting (9), resolution (22), host (1) and
workspace (66). The uncached selector above also included `SRC-DECL-use-`,
`SRC-DECL-as-outside-use`, `SRC-READER-closer-wrong`,
`SRC-READER-comments-kept`, `SRC-READER-crlf`,
`SRC-READER-recovery-then-valid` and `TOOL-edit-imports-`. Of 179 cases,
177 passed on the first run. The missing-assert fix and path dependency
import edit still pinned the previous source bytes. After recalculating
their document hashes and full-file span, both passed on rerun.

## Runtime applications

The prefix application reader, resolver, type checker and formatter share
the source order of nested call groups. The checker measures a callee
separately from its enclosing application. A prefixed head retains its
`try`, `await` or `return` operand. The build-time standard library review
passed after updating the module bytes and digests.

The uncached `SRC-CALLS-` selection passed the initial 49 cases, including the
new positional-after-label rejection. The indirect order trace now writes
`C P Z A` in that order. The callee writes C before the positional operand
writes P. The two named operands write Z and A in source order.
A second case saves the selected function and the value of `z` in
temporaries, preserving the previous `C Z P A` trace. Both order cases
passed together. The host
expression tests include 100,000 nested applications. Full fixture
migration, native comparisons and the other application forms remain open.

The combined uncached selection of `SRC-EXPR-`, `SRC-DECL-`,
`SRC-READER-` and `SRC-CALLS-` passed 215 cases, including both traces.
For the separate source migration, compare the previous and new reader
diagnostic counts on 3,365 non-NUL inputs outside the call family,
standard library and historical witness. Of these, 2,062 changed. No
accepted input became rejected. Four previously rejected inputs changed
diagnostic counts, including two copies of a recovery example. This
comparison cannot establish equivalent semantics or identical spans.

## Applied types and constructor patterns

The reader now treats `(List U8)` and `(Option.some value = x)` as
groups with a head. The associated choice in `(Iter Item = (List U8))`
has its own span including both parentheses. A type without operands
has no parentheses. The formatter separates nested applications.

The source conversion changed 1,287 of 3,416 non-NUL source inputs
outside the standard library and the historical witness. The before and
after diagnostic counts agreed for every input. The standard library
passed its build-time review. After refreshing type spans the combined
215-case selection above passed again. The host integration filters
`canonical:: expr:: types:: fragment::application` passed 67 syntax and
27 formatting tests, excluding the known failure
`the_admissibility_table_is_the_chapters_grammar`. That test expects
the old macro sections including `given`. Reconcile the implementation,
grammar and table during the declaration cutover. Keep the test active.

## Anonymous callable openers

Use `lambda` and `procLambda` in expression position. The lexer recognizes
their own typed closers. The expression reader no longer infers anonymity
from the token after `fn` or `proc`. Signature and clause changes remain open.
The source conversion covered 207 anonymous callables in 191 files.
The `expr:: callable:: anonymous` host selection passed 43 syntax and 13
formatter tests. The `reserved_word lexer::` selection passed 15 syntax
tests. After adjusting the affected spans, all 215 cases above passed
with the new openers. These checks do not cover the remaining M4 forms.

## Workspace checks after the application changes

On the local integration of `0bb56b00c` and `a0b27671d`, the independent
revision script refreshed 202 snapshots and then four more after updating
fixture approval pins. Only example and conformance inputs are involved.
The fixed build vector was reproduced from the previous fixture bytes and
framing before computing its replacement. The hello vector comes from
`conformance/tools/revisions.ps1 -Tree examples/hello`.

The workspace filters `build_identity:: edit_imports:: slot:: revision::`
passed 51 tests. The uncached `PROJECT-`, `TOOL-edit-imports-` and
`GRANT-approval-current` selection initially passed 129 of 152 cases.
After correcting source spans, rerunning the failed IDs as substrings
selected 24 cases including all 23 failures. All 24 passed.

## Conditional branches

The flat source tree keeps each `elseif` marker. Scope resolution,
semantic facts and checking traverse every condition and body. The
checker builds nested conditional operations so evaluation stops at the
first true condition. Only a discarded conditional can omit `else`.
An expression block uses `block … endblock`.

The host filters `expr:: callable:: reserved_word` passed 48 syntax and
14 formatter tests. The four-family selection above plus `TYPE-CONTROL-if`
passed 222 cases. The new interpreter case selected each of four results
including the fallback. The negative case rejected a numeric `elseif`
condition at its own span. The revision scanner passed after updating
the changed standard library and case inputs. Earlier workspace results
refer to the preceding integration.

## Combined host selection after `a771a7c67`

After correcting nine stale fragment and reserved-name tests, the
following command passed 28 formatter, 113 syntax and 53 workspace tests.

```powershell
cargo test --locked --offline -j 5 -p vibra-syntax -p vibra-fmt -p vibra-workspace --test it --no-fail-fast -- expr:: types:: callable:: reserved_word canonical:: fragment::application build_identity:: edit_imports:: slot:: revision:: --skip the_admissibility_table_is_the_chapters_grammar
```

A separate `cargo test --offline --locked -p vibra-syntax --test it -- the_admissibility_table_is_the_chapters_grammar examples::`
failed both tests. The first unparsed chapter example is the new `greet`
signature. The declaration section table still expects `given`.

## Ordered signatures and binding boundaries

All 44 tests selected by `cargo test --offline -p vibra-syntax --test it -- callable:: expr::` passed.
The same 222 source and conditional conformance cases passed without cache
after migration. A first run failed 101 cases, principally changed spans,
revisions and tree or formatting snapshots. Rechecked lossless leaves,
formatted parse and second formatting on the accepted reader fixtures.
The wider syntax test run still had failures in editor positions, slots,
nesting, declarations, reserved words and grammar checks. This result
covers only the named selections.

## Guarded case arms

The 30 expression tests and the guarded case checker test passed, including
a recursive predicate rejection. After correcting primary and related spans,
40 `TYPE-CONTROL-match-` cases passed. The other 222 selected cases passed
in the preceding combined run. This checks interpreter behavior. Native
lowering of the temporary subject slot and repeated binder use remains to
be qualified.

## Declaration tails and ordered contracts

The chapter example and admissibility checks passed after the declaration
migration. `cargo check --offline --tests --workspace` compiled all test
targets. The three selected `vibra-types` tests (`ordered_preconditions`
and `guarded_cases`) passed. The runtime probes check first failure,
skipping postconditions and the successful path for lambdas and functions.
The static test checks independent obligations at the same call span.

Of 174 uncached `CONTRACT-` cases, 98 initially failed. Corrected missing
typed closers and updated diagnostic spans. For the changed type snapshots,
removing only byte offsets produced equal documents. The next combined
run left four related spans to fix and those four then passed in isolation.
This evidence precedes the contextual keyword changes.

## Contextual words and structural edits

All 229 `vibra-syntax` integration tests passed on Windows. The 379-case
selection covered SRC-DECL, SRC-EXPR, SRC-READER, SRC-CALLS, TYPE-GENERIC
and the if and match cases of TYPE-CONTROL. Twelve reader expectations
still treated clause words as reserved. Switched three reserved-name
negatives to `type` and tested reading `visibility` as a binding in a
function body. After updating token classifications, all 216 source
cases passed together. The formatter corpus idempotence test passed.
After the layout migration, `cargo test --offline -p vibra-fmt` passed
all 21 unit and 65 integration tests. Refreshed five changed declaration
layouts, checked a second formatting pass and reran all 77 SRC-DECL
cases with the rebuilt conformance library. All passed.

Six focused checker tests and all 41 TYPE-CONTROL match cases passed
after distinguishing positional enum payloads from labelled and empty
cases. The checker tests include tuple destructuring, generic substitution,
invalid arity and positional value encoding.

The resolver integration suite passed all 101 tests. The checker library
passed 317 of 322 in one run and the remaining five on a focused rerun.
These runs cover the expression and callee spans of prefix calls, local
names, ordered arguments, effects, contract proofs and member identity.
A further focused run passed three checker tests and two IR tests after
updating the display of applied types.

## Workspace and editing

The `vibra-workspace` integration run excluding the deep chain test passed
617 tests with four ignored. The three failures passed on a focused rerun
along with the 100,000-link chains. This includes the file and claim pins,
the single observation writer, prefix call spans, edits to complete signatures,
and rename through enum cases. All 22 formatter library tests passed,
including bounded indentation with 1,000 levels. The unbounded version
exceeded 17 GB on nested calls. The four-test rerun stayed below the
1 GB process cutoff.

## Structural enum checks

All 327 `vibra-types` library tests and all 43 `TYPE-CONTROL-match-`
conformance cases passed. These include anonymous constructor context,
canonical case and field order, matching, rejection without an expected
type and the first missing case. The focused formatter test preserves a
leading dot through two passes. Native descriptors, tool queries and
programmer examples still require integrated checks.

## Associated constants

Four focused checker tests cover plain selectors, two applied keys, a
type parameter with a bound, missing and malformed keys, and a dynamic
initializer. All passed, along with the formatter selector round trip
and `V2-TYPE-INTERFACE-constant-key`. The workspace test targets compiled
with `cargo check --offline --workspace --tests`. Query and native
qualification are separate from that compilation check.

## Local consumer checks on 2026-12-30

The migrated edit and query fixtures cover alias renames, enum insertions,
source positions and approval invalidation. The first combined run through
`ConformanceRunner::without_cache` passed 1,931 of 1,948 cases. Six tooling
snapshots disagreed in that run and passed in isolation with both copies
of the same runner. Recheck them together before closing the gate. Eleven
public builds require Windows SDK 10.0.26100.0. The local SDK is 10.0.22621.0.

The eight manual Vibra blocks and project manifest formed a local
`hello` project. `vibra check` and `vibra test` passed, including the greeting
assertion. All 99 schema integration tests passed. The 82 CLI checks for
check, edit operations, index and structural queries, reference and test
commands passed together. The remaining CLI and conformance integration
suites still have failures in the migration.

The fixed build manifests include the workspace revision computed from
the canonical toolchain and synthetic inputs. The chapter 04 example
matches the first manifest. All 17 manifest and selection conformance
reader tests and 16 `vibra-build` manifest unit tests passed locally.

## Integrated Windows checks

2026-12-30, x86_64-pc-windows-msvc. Integration `7c810e8a7`, study
protocol `6fd98d55e`. This section supersedes intermediate failure counts.
The syntax branch is collected in [PR 548](https://github.com/nahharris/vibra/pull/548).

- Discovered the committed corpus and ran the standard dispatcher with
  `ConformanceRunner::without_cache` using five local workers. **1,938 passed
  out of 1,949**. The 11 unavailable cases are all public TOOL builds.
  No other mismatch remained, including the six snapshot cases. The
  `conformance/tools/revisions.ps1 -Check` command reported every expected
  revision current.
- `cargo test --locked --offline -p vibra-syntax -p vibra-fmt --test it`
  passed 229 reader and 65 formatter tests. The nested applied selector
  formatter unit test passed separately. Chapter and specification example
  filters passed 23 tests across conformance, host, IR and syntax.
- `cargo test --locked --offline -p vibra-lower --test it` passed 257
  of 259 before correcting the remaining dictionary and constant-pattern
  input strings. Both passed on rerun. A further test observed entry and
  exit predicate calls at both quotas, including simultaneous failures.
- The CLI and conformance `it` suites with filters for installed builds,
  index integrity, slice agreement, limits and nesting omitted passed 408
  and 376 tests respectively. Two CLI build tests and four conformance
  tests reached the missing public build profile. The exhausted build
  also returned operational failure with `@tool.limitExceeded` instead
  of the expected diagnostics exit. Recheck on the pinned profile. The remaining parity
  assertion correctly exposes incomplete host evidence. One test was
  ignored. The `run::`, `test_runner::` and `pipeline::` library selections
  passed across CLI, workspace and build after correcting a recursion fixture.
- The affected build integration selections passed 92 of 100 across the
  initial run and focused reruns. One discovery and seven identity tests
  require SDK 10.0.26100.0. This host has SDK 10.0.22621.0 and MSVC
  14.43.34808. The qualified profile also requires MSVC 14.52.37025.
- `expression_root::syntax_pass_on_every_executor` matched the interpreter,
  stepper and Windows native executor at both quotas on the six added
  executable rows. The [inventory](../../../../conformance/native-parity.tsv)
  requires matches on all three hosts for these rows. These expectations
  make a mismatch fail the gate. They do not establish macOS execution
  or public build qualification.
- The original study grader, audit, follow-up controls and pilot scorer
  exited successfully. See the [composition replay](composition/README.md)
  and [held-out project](heldout/README.md) for commands and limits.

The Windows package and both POSIX hosts still require full qualification
on the exact release tree. No hosted result or release approval is claimed.
