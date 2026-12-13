# M4 gate 1: the fixes of the rebaseline review

Step [10](../steps/10-fix-rebase.md). The findings and their rulings are in
the [review](review-rebase.md). Three groups fixed them, each in its own
branch, and group H merged the three.

| Group | Model | Findings |
| --- | --- | --- |
| H | Fable 5.2 | F-01 to F-05, F-08 to F-12, A-17; F-06 stopped |
| C | Neon 4 | A-03 to A-08, A-14, A-15, A-19, N-04 |
| E | Neon 4 | A-01, A-02, A-09 with N-01, A-12, A-13, A-16, A-18, N-02, N-03, N-05; the guide tasks of A-10 and A-11 |

Each fixed finding, its test, the run that showed the test failing before
the fix, and its commit on the group's branch are in the group's table
below. The branches are squashed into one commit of the standing branch.

## Rulings that changed while fixing

| Finding | Ruled | Outcome |
| --- | --- | --- |
| A-15 | fix: remove the two dev edges to `vibra-diagnostics` | kept: the tests of `vibra-lower` and `vibra-build` include the shared fixtures of `vibra-ir`, which name `vibra_diagnostics::ByteSpan`; removing either edge fails the build. The table's comment says so |
| F-06 | fix, by Q26 | tabled: Hannah, then step 26. The checked data keeps no import edge, so "the identity parses nothing" needs a change of the check result, and the review's probe contradicts part of the ruling's theory. [Q26](../spec-questions.md#q26-the-sources-a-build-lists) is open with two choices; step 26's guide waits on it |
| F-09 with A-03 | two fixes that met | the reader of `@targetRun.v2` moved into `vibra_host::launch` beside the writer; the conformance crate keeps the comparison only |
| N-03 | fix, the expectation derived again | reviewer A (Astra 6.3) derived every field of the rewritten case from the chapters before opening the file: all match, no finding. Its derivation is the last section |

## Tabled, with owners

| Finding | Owner |
| --- | --- |
| A-10 | steps 18 and 23; both guides hold the tasks and rows |
| A-11 | step 23; its guide holds the task and rows |
| A-16 | Hannah; step 06's guide states the two fields and why each value is the one written |
| F-06 | Hannah (Q26), then step 26 |
| F-07 | the release that admits `@git` dependencies |
| N-05, the unawaited plan | steps 17 (`ATK-native-plan-build-inert`) and 24 |
| the ledger's one property without an owner | none owed: a module value's initializer is pure in this release, so that it runs once is observable only as allocation, which `a_module_value_is_initialized_once_however_often_it_is_read` asserts |

Group H's notes for the integrator are answered: Q22's sentence stands as
group H wrote it (the lowered program's list is compared with the reachable
members' operations, and the descriptor carries the identity's list); step
26's guide says the same.

## Validation

On the merged tree (group H's table has every command): format, clippy,
and documentation exit 0; the corpus gives 1746 passed, 0 failed, 0
unknown, 0 unavailable, with the interpreter's 360 cases matched;
`vibra-conformance` 165 passed and 1 ignored; `vibra-workspace` 640 passed
and 4 ignored; `vibra-host` 346; `vibra-ir` 150; `vibra-types` 369;
`vibra-cli` 426; `vibra-nexus-bridge` 48; `vibra-nexus` 24; `vibra-exec`
21; `vibra-codegen` 19; `vibra-nexus-eval` 14; `vibra-build` 13;
`vibra-lower` 9; none failed.
## Group H

Branch `m4/10-fix-rebase-h`, worktree `.worktrees\m4-10h`, head `2a1d80ca`,
on top of `81b73203` (step 09). `m4/10-fix-rebase` (groups C and E, head
`1858c876`) is merged in. The working tree is clean. Every validation
command exits 0 on the merged tree.

Eleven findings are fixed. One is stopped: **F-06**, as the brief's
condition says (the checked data holds no unit-level import edge). F-07 is
tabled and untouched.

### Findings

| Id | What changed | Test | Failing before the fix | Commit |
| --- | --- | --- | --- | --- |
| F-01 | `crates/vibra-host/src/startup.rs`: `start`, `release`, `Started` live in a private module, public only under the crate's own `testing` feature. `crates/vibra-host/tests/it/launch.rs`: the scan reads every other crate's `src` for a path, a bare import, a glob, or an alias. `architecture.md` I16. No caller outside `vibra-host` needed the three names. | `atk_launch_sequence_single`, `the_sequence_scan_sees_paths_bare_names_globs_and_aliases`, `crates/vibra-host/tests/it/launch.rs` | With `use vibra_host::startup::{release, start};` and a call planted in `crates/vibra-workspace/src/run.rs` (it built, and the old scan passed it): `cargo test --locked --offline -p vibra-host --all-features --test it launch::` printed ``a startup or a release outside `vibra_host::launch`: ["startup::{release} in …\vibra-workspace\src\run.rs", "startup::{start} in …\run.rs"]``, 4 passed, 1 failed. After the fix the plant does not build: ``error[E0603]: function `release` is private``. | `523b19ae` |
| F-02 | `crates/vibra-host/src/launch.rs`: `pub fn diagnostic(ending, startup, target)`, the code, location, and message of every shared ending. `crates/vibra-workspace/src/run.rs`: its own `PreparedTarget::diagnostic` and `startup_failure` are gone; `outcome` calls the seam's. `architecture.md`, the launch section. | `each_shared_ending_has_its_diagnostic`, `crates/vibra-host/tests/it/launch.rs`; `the_diagnostic_of_a_shared_ending_is_the_seams`, unit test of `crates/vibra-workspace/src/run.rs` | `cargo test --locked --offline -p vibra-host --all-features --test it -- launch::each_shared` printed ``error[E0432]: unresolved import `vibra_host::launch::diagnostic` `` (``no `diagnostic` in `launch` ``). | `d045fb7e` |
| F-03 | `crates/vibra-workspace/src/run.rs`: the interpreter leaves its exact diagnostic with the `PreparedTarget` (`detail`), and `run_with` reports it, so the public `interpreter` plus `run_with` gives the `RunOutcome` of `run_target`. `Interpreter::complete` and `interpret` are gone. | `prepared_target_names_the_project_span_and_runs_the_same_entry`, `crates/vibra-workspace/tests/it/run.rs` | `cargo test --locked --offline -p vibra-workspace --all-features --test it -- run::prepared_target` failed at `assert_eq!(plain, command)`: left message `the entry exhausted its memory`, right `the memory budget of 1048576 bytes is exhausted`. | `d96b2053` |
| F-04 | Tests only. The `programResult` text of a returning run is asserted (the `@value.v2` document of `ExitCode`, written by hand), and the `Ending::StartupFailed` row exists with its `@grant.requiredUnavailable` diagnostic at the recipe's span. | `each_present_ending_keeps_its_document`, unit test of `crates/vibra-workspace/src/run.rs`; `prepared_target_names_the_project_span_and_runs_the_same_entry`, `crates/vibra-workspace/tests/it/run.rs`; `hello_json`, `crates/vibra-cli/tests/it/run_command.rs` | No code was wrong, so the pins passed at once. Two temporary mutations show them biting (`cargo test --locked --offline -p vibra-workspace --all-features --lib -- run::tests::each_present`, each restored): `Value::U8(code.wrapping_add(1))` in `program_result` gave left `… value: 1u8}}`, right `… value: 0u8}}`; `RequiredUnavailable => GrantAcquisitionFailed` in `launch.rs` gave left `GrantAcquisitionFailed`, right `GrantRequiredUnavailable`. | `7441b84f` |
| F-05 (Q25) | `docs/spec/06-runtime.md`, Registry versioning: Q25's Text, exactly, after the sentence on the derived minor. `crates/vibra-host/src/recipe.rs`: `Resource::startup_read` and `BindingPlan::startup_operations`, the one table; `startup.rs` and `source_problem` read it. `crates/vibra-workspace/src/identity/build.rs`: `required_symbols(program, plan)`, which `build_identity` records; the minor is the greatest `since` of all of them. `spec-questions.md` Q22; `architecture.md` I27. | `symbols_include_the_operations_startup_performs` and five more of `crates/vibra-workspace/tests/it/build_identity.rs`; `a_plan_names_the_operations_its_startup_performs`, `crates/vibra-host/tests/it/startup.rs` | `cargo test --locked --offline -p vibra-workspace --all-features --test it -- build_identity::` printed 8 passed, 6 failed: left `… registry: {major: 2u32 minor: 0u32 symbols: ["fs.readText"]}}`, right `… symbols: ["env.readArgs" "fs.readText"]}}`; and for the fixed digest, left `sha256:37cb…b5fa`, right `sha256:a9d1…4a3e`. | `86b6ff5c` |
| F-06 (Q26) | Nothing. Stopped, below. | none | none | none |
| F-08 | `crates/vibra-ir/src/program.rs`, `lib.rs`: `pub enum Body` and `CheckedProgram::reachable()`, which destructures `Facts` naming every field. `crates/vibra-lower/src/lib.rs` and `identity/build.rs` both call it; neither reads the flow. `architecture.md` I27. | `the_bodies_an_entry_reaches_are_listed_once_in_one_order`, `crates/vibra-ir/tests/it/shape.rs`; `reachability_is_one_function_of_the_checked_program`, `crates/vibra-workspace/tests/it/build_identity.rs` | `cargo test --locked --offline -p vibra-ir --all-features --test it -- shape::the_bodies` printed ``error[E0432]: unresolved import `vibra_ir::Body` `` and ``E0599: no method named `reachable` ``; `cargo test … -p vibra-workspace … -- build_identity::reachability …` printed `vibra-lower/src/lib.rs calls the function`. | `f0545563` |
| F-09 | `crates/vibra-host/src/launch.rs`: `TARGET_RUN_FORMAT` is private; the re-export of `run.rs` is gone. `crates/vibra-workspace/tests/it/run.rs`: the scan reads code outside comments and unit tests in every crate's `src`, for the atom and for the constant's name. `architecture.md` I19. | `atk_observation_single_writer`, `the_writer_scan_reads_code_outside_comments_and_unit_tests`, `crates/vibra-workspace/tests/it/run.rs` | With `format!("format: {}", TARGET_RUN_FORMAT)` planted in `crates/vibra-workspace/src/run.rs` (the old scan passed it): `cargo test --locked --offline -p vibra-workspace --all-features --test it -- run::atk_observation` failed, left naming `vibra-workspace/src/run.rs` twice and `pub const TARGET_RUN_FORMAT`, right the private constant in `launch.rs` alone. After the fix the plant does not build: ``error[E0603]: constant `TARGET_RUN_FORMAT` is private``. | `a581c0d8`, then `b3f6e8a0`, `2a1d80ca` at the merge |
| F-10 | `crates/vibra-workspace/tests/it/build_identity.rs`: the tree is two constants of the test, a literal to a line; no `include_str!`, no path of the corpus. | `the_fixed_tree_is_read_from_no_file`, same file | On the committed file with only the new test: `cargo test --locked --offline -p vibra-workspace --all-features --test it -- build_identity::the_fixed_tree` printed left `["const PROJECT: &str = include_str!(", "const SOURCE: &str = include_str!("]`, right `[]`. The 13 other tests passed unchanged on the constants. | `4ea2dd07` |
| F-11 | `docs/roadmap/v0.0.2/m4/steps/08-build-identity.md`: task 2 says `effects` is the target's admission ceiling and `grants` the target's `grants` dict, as validated; the position on an unreachable body holds for `registry` only, in a row of its own; the entry-point row for `grants` names `recipe_bytes` (`crates/vibra-host/src/recipe.rs:705`). The guide also agrees with Q25. | document only | none | `fd2eb02e` |
| F-12 | `vibra_host::launch::Launch` is `LaunchInputs`; `InterpreterFailure` is `ToolEnding`. `crates/vibra-host/src/launch.rs`, `crates/vibra-workspace/src/run.rs`, their tests, `architecture.md`, `steps/03-launch-seam.md` (one word). | `one_public_type_is_named_launch`, `an_executor_states_its_own_ending_as_a_tool_ending`, `crates/vibra-workspace/tests/it/run.rs` | `cargo test --locked --offline -p vibra-workspace --all-features --test it -- run::one_public run::an_executor` printed ``error[E0432]: unresolved import `vibra_workspace::run::ToolEnding` ``; with only the enum renamed, left `[("vibra-host/src/launch.rs", "struct Launch<'p> {"), ("vibra-workspace/src/run.rs", "enum Launch<'a> {")]`, right the enum alone. | `2acd75c9` |
| A-17 | `docs/spec/04-programs-and-packages.md`, Build products: "and on no target" is "and on no platform triple". Nothing else in the paragraph changed but the line breaks. | document only | none | `ba5227ea` |

`21943c22` rewords six test comments that named the review, so that they
state the present.

#### The new identity of the fixed tree (F-05)

The digest literal was derived by hand, outside the repository's code: a
PowerShell script frames the preimage from chapters 02, 04, and 05 and
hashes it with .NET's SHA-256. With the old symbols it reproduces the old
literal, `sha256:37cb62730e0f731f2be91ff33c3c6ab4b630a1c39bd24e2232ffdb7377ddb5fa`;
with Q25's it gives
`sha256:a9d18e234c49c9e2edb0cfdaa9dbe637fec4c97bce22929a55e8d53e8e5b4a3e`,
which the code then matched. The script is
`10-h-derive-identity.ps1`.
The record:

```vibon
{format: @buildIdentity.v2 toolchain: {format: @toolchain.v2 version: "0.0.2" grammar: "sourceV2" checker: "staticV2" stdlib: "sha256:b0a01b9ed7965e19c20623df7700a40bbbfc397bcd89afbb80d432f9e27df3f7" drivers: "systemV2" policy: "scopePolicyV1" registry: {major: 2u32 minor: 0u32}} revision: "sha256:c86c419bdca686122cc0d3c201c731bf31418b53d98ec7f25718d9f1a97f9a73" target: @app sources: [{sourceId: "src/app/main.vib" digest: "sha256:a47fdc7c0653995d418d3bb46ae44a6c67b5a4eb1f4f5375ec70662ce0e5ddcb"}] dependencies: [] effects: [{path: @std.env.EnvReadArgs seed: "sha256:c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225"} {path: @std.fs.DirReadText seed: "sha256:8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1"}] grants: [@args: {provider: @host.env.args resource: {kind: @processArguments} after: []} @notes: {provider: @host.fs.directory resource: {kind: @argumentPath index: 0u64 source: @args} policy: {format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: ".txt"}}} after: [@args]}] registry: {major: 2u32 minor: 0u32 symbols: ["env.readArgs" "fs.readText"]}}
```

The row "a ceiling names an operation no path performs" keeps two honest
cases: `@std.io.StdoutText`, and `EnvReadArgs` under a `@fixedPath` recipe,
where startup reads nothing.

### Stopped: F-06 (Q26)

Nothing changed for it: chapter 04 does not hold Q26's sentence,
`source_ids` still parses, and
`sources_follow_the_selected_binary_and_its_local_imports_only` still pins
the import closure of modules.

The two sentences that disagree:

- Q26, the ruling: "The set of units is the one the check resolved; the
  identity parses nothing."
- `crates/vibra-types/src/check/declare.rs:837`, `mark_scope`: "Marks the
  embedded modules, the modules of `units` (each a unit or a module path),
  and every module they import, transitively, as checked."

What the checked data holds, none of it a unit-level import edge:

1. The check closes over **modules**, not units, and keeps the result as a
   private flag (`in_scope`) of `vibra-types`. That closure is the one Q26
   calls the alternative.
2. `vibra_resolve::Resolution::imports()` and `modules()` are module-level
   records. `check_targets` builds the resolution and drops it;
   `CheckResult`, `WorkspaceCheck`, and `PreparedTarget` keep none of it.
3. `SourceUnit::dependencies()` is the declared dependency keys, not what
   was imported.
4. `CheckedModuleSet` holds declarations with their origins and no edge.

Two ways forward, for a ruling:

- `CheckResult` keeps the unit-level edges, projected from the resolution
  it already computes (`vibra-types`, outside my files). The identity then
  reads them and `source_ids` loses its parse.
- `prepare_target` runs `vibra_resolve::resolve` again and closes over
  units: a second resolver run and a new walk, which the brief rules out.

One more thing to weigh. Q26's theory says "an unimported module of an
imported library can already stop the build". The reviewer's probe in F-06
found that a name error in such a module stops the target's preparation
and a type error does not.

### Integration

`git merge m4/10-fix-rebase` in `.worktrees\m4-10h`, commit `b3f6e8a0`. I
edited nothing in `.worktrees\m4-10`, no case, and no line of
`crates/vibra-conformance/tests/it/differential.rs`.

- **One conflict**, `crates/vibra-lower/src/lib.rs`, the import list. It
  keeps `Body` (F-08) and E's `MatchArm` and `Pattern` (N-02). E's form
  list and `Expr::Match` arm merged cleanly beside the reachability change.
- **The reader moved** (F-09 against A-03). `DecodedTargetRun`, its three
  record types, `decode_target_run`, and the schema are in
  `crates/vibra-host/src/launch.rs` beside `document`, public; the atom is
  still private to that file. `crates/vibra-conformance/src/observation.rs`
  keeps the comparison only, as two functions over the host's type:
  `clear_startup_failure_messages` and `first_difference`.
  `differential.rs` and `runner.rs` changed their imports and those four
  calls.
- **The scan holds over the conformance crate.** `atk_observation_single_writer`
  now asserts the exact three lines of `launch.rs` that name the constant:
  the definition, the writer, and the reader's schema. A writer planted in
  `crates/vibra-conformance/src/observation.rs` that builds the atom from
  parts fails it.
- **One wording change in the moved code.** C's error text held the atom
  through the constant (`is not a valid {TARGET_RUN_FORMAT} document`); it
  now reads `is not a valid target run observation`, so that no `format!`
  beside the writer names the constant. C's tests assert `is_err()` only.
- **A test for the pair**, `the_reader_reads_what_the_writer_wrote`,
  `crates/vibra-host/tests/it/launch.rs`: three documents written by
  `document` read back part by part, and five malformed ones refused.
- **Renames (F-12).** Nothing in C's or E's code named `Launch`,
  `InterpreterFailure`, `TARGET_RUN_FORMAT` (but the import above),
  `Interpreter::complete`, or `interpret`.
- `architecture.md`: the launch-sequence row, the code block, and I19
  state the reader beside the writer.

### Validation, merged tree at `2a1d80ca`

`$env:RUSTFLAGS='-D warnings'` throughout. The first clippy run on the
merge failed on one lint of my own scan test
(`clippy::cloned_ref_to_slice_refs`); `2a1d80ca` fixes it, and every line
below ran on that commit.

| Command | Exit | Counts |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | total 1746 passed, 0 failed, 0 unknown, 0 unavailable (reader 181, static 858, interpreter 398, tooling 309); interpreter: 360 matched, 0 pending, 0 failed; stepper and native: missing |
| `cargo test --locked --offline -p vibra-conformance --all-features` | 0 | 165 passed, 0 failed, 1 ignored |
| `cargo test --locked --offline -p vibra-workspace --all-features` | 0 | 30 + 610 passed, 0 failed, 4 ignored |
| `cargo test --locked --offline -p vibra-host --all-features` | 0 | 7 + 339 passed, 0 failed |
| `cargo test --locked --offline -p vibra-ir --all-features` | 0 | 8 + 142 passed, 0 failed |
| `cargo test --locked --offline -p vibra-lower --all-features` | 0 | 3 + 6 passed, 0 failed |
| `cargo test --locked --offline -p vibra-exec --all-features` | 0 | 21 passed, 0 failed |
| `cargo test --locked --offline -p vibra-types --all-features` | 0 | 287 + 82 passed, 0 failed |
| `cargo test --locked --offline -p vibra-nexus --all-features` | 0 | 24 passed, 0 failed |
| `cargo test --locked --offline -p vibra-nexus-eval --all-features` | 0 | 14 passed, 0 failed |
| `cargo test --locked --offline -p vibra-codegen --all-features` | 0 | 19 passed, 0 failed |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | 13 passed, 0 failed |
| `cargo test --locked --offline -p vibra-nexus-bridge --all-features` | 0 | 48 passed, 0 failed |
| `cargo test --locked --offline -p vibra-cli --all-features` | 0 | 8 + 418 passed, 0 failed |
| `$env:RUSTDOCFLAGS='-D warnings'; cargo doc --locked --offline --workspace --no-deps --all-features` | 0 | |
| `git diff --check v0.0.2/m4` | 0 | |

Beyond the list: `cargo clippy` and `cargo doc` of `vibra-host` without
features exit 0, since `-p vibra-workspace` builds it without `testing`.

### Files touched outside my list

- `crates/vibra-cli/tests/it/run_command.rs` (F-04): `hello_json` asserts
  the `programResult` text. No rename reaches it.
- `docs/roadmap/v0.0.2/m4/steps/03-launch-seam.md` (F-12): `Launch` is
  `LaunchInputs` in the "Proposed:" line.
- For the integration only: `crates/vibra-conformance/src/observation.rs`,
  `src/differential.rs`, `src/runner.rs`, as above.

### For the integrator

1. **Q22, the reading I took.** Q22 said the lowered program's list is
   re-validated against the identity's, "the two sets are equal". After
   Q25 the identity's list also holds the operations of startup, which no
   body performs. Q22 now says the lowered program's list is compared with
   the operations of the reachable members, and "the descriptor carries
   the same list as the identity", since Q25's theory is about what
   admission checks. Confirm or correct that sentence.
2. **Guides I did not edit still say three equal lists.**
   `steps/26-build-pipeline.md`, task 1: "compare three lists of host
   symbols and fail on any difference", and its row
   `ATK-native-symbols-equal`: "the three lists are equal and omit it".
   The I27 row now says the identity's and the descriptor's symbols are
   those of the lowered program together with startup's. Step 25's row
   compares with "the reachability of step 08", which still holds:
   `reachable_symbols` stays public beside `required_symbols`.
3. **F-10, the half the fix does not reach.** The expected toolchain text
   still pins the embedded library's digest, so an edit of the library
   still moves the literal. The script takes the new digest by hand.
4. **The reader's error type** is C's `Result<_, String>`, moved as it
   was. Its sibling `trace::decode` returns diagnostics.

## Group C

Worktree: `.worktrees\m4-10c`
Branch: `m4/10-fix-rebase-c`
Base commit: `81b73203` (`M4 step 09: review-rebase`)
Head commit: `21d8307a`

### Findings

| Id | What changed (files) | Test name and file | Failing command before fix and output | Commit |
| --- | --- | --- | --- | --- |
| A-03 | Added schema-typed `@targetRun.v2` decoder (`vibra_syntax::decode` + `vibra_host::trace::decode`) in `crates/vibra-conformance/src/observation.rs` (no new crate edges; `crates/vibra-schema` holds CLI JSON schemas while `vibra-host` already exposes `trace::decode`), wired `runner::same_observation` and `differential::compare` to decode/validate both documents, ignore only `StartupFailure.message` of valid `@startup` events, and walk the decoded `DecodedTargetRun` fields directly (preserving I19 single-writer invariant) without raw-byte `without_failure_messages`. Updated `SAMPLE_TARGET_RUN` and tests in `crates/vibra-conformance/tests/it/differential.rs`; updated `crates/vibra-conformance/src/lib.rs`, `runner.rs`, `differential.rs`, and `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`. | `differential::observation_comparison_decodes_under_target_run_schema`, `differential::atk_differential_first_difference`, `differential::one_comparison_agrees_between_runner_and_differential_compare` in `crates/vibra-conformance/tests/it/differential.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- differential::observation_comparison_decodes_under_target_run_schema` -> exit 101: `assertion \`left == right\` failed: invocation: 1 and invocation: 1u64 are the same decoded U64 / left: Ok(false) / right: Ok(true)` | `9728901f`, `21d8307a` |
| A-04 | Replaced `Observed::Document(String)` with `Observed::Observation(Box<Observation>)` carrying `verdict`, `host_event`, `diagnostics`, and optional `document`; added `differential::compare_observation` to check every declared expectation (verdict, host event, diagnostics, and optional snapshot) so `V2-RUNTIME-memory-exhausted` and `V2-PROJECT-test-world-operations-charged` observe and compare without requiring a snapshot document. Files: `crates/vibra-conformance/src/differential.rs`, `crates/vibra-conformance/tests/it/differential.rs`, `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`. | `differential::observe_handles_executable_cases_without_document` in `crates/vibra-conformance/tests/it/differential.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- differential::observe_handles_executable_cases_without_document` -> exit 101: `` `V2-RUNTIME-memory-exhausted` must observe without error: interpret case `V2-RUNTIME-memory-exhausted` produced no result document `` | `bd628dd8` |
| A-05 | Propagated mismatch case id, executor, quota, and first differing path (or observation error) through `runner.rs` (including `first difference at ...` on VIBON snapshot mismatches), `differential.rs` (`ExecutorFailure`, `ExecutorReport.failures`, `executor_reports_with`), and `crates/vibra-conformance/src/bin/conformance.rs` (printing `DIFF FAIL ...` lines before each executor summary). Files: `crates/vibra-conformance/src/runner.rs`, `crates/vibra-conformance/src/differential.rs`, `crates/vibra-conformance/src/bin/conformance.rs`, `crates/vibra-conformance/tests/it/differential.rs`, `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`. | `differential::runner_command_reports_mismatch_path_and_observation_error` in `crates/vibra-conformance/tests/it/differential.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- differential::runner_command_reports_mismatch_path_and_observation_error` -> exit 101: `runner output must name case, executor, quota, and first difference: FAIL V2-RUNTIME-slice-reads-twice: targetRun snapshot mismatch (\`target-run.vibon\`)` (path, executor, and quota dropped) | `bd628dd8`, `07ffbd51` |
| A-06 | Updated `workspace_functions` in `crates/vibra-conformance/tests/it/coverage.rs` to walk Cargo-included modules from crate/target roots (`included_workspace_sources`) and index only `#[test]`-annotated functions (`index_test_functions`), rejecting unannotated helper functions in both owner-table and authority-argument audits. Added unannotated helper + negative test in `crates/vibra-conformance/tests/it/coverage/m4.rs`. | `coverage::m4::m4_audit_rejects_unannotated_atk_helper` in `crates/vibra-conformance/tests/it/coverage/m4.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- coverage::m4::m4_audit_rejects_unannotated_atk_helper` -> exit 101: ``unannotated helper `atk_m4_unannotated_helper` must not satisfy `ATK-m4-unannotated-helper`: []`` | `9a04904b` |
| A-07 | Unified manifest dependency resolution in `crates/vibra-conformance/tests/it/architecture_boundary.rs` (`section_dependency_entries` / `section_dependencies`) to inspect `[target.<cfg>.<section>]` tables and resolve renamed `package = "..."` entries across all architecture and bridge checks; added token-based `forbidden_native_aliases` prohibiting aliases of `vibra_ir`, `vibra_host`, and `HostContext` (direct `as`, `extern crate`, grouped `self as`, trait alias) in native crates; added all four negative tests. | `architecture_boundary::disguised_dependency_and_alias_violations_are_reported`, `architecture_boundary::atk_native_authority_single_path`, `architecture_boundary::the_bridge_carries_no_compiler_ir` in `crates/vibra-conformance/tests/it/architecture_boundary.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- architecture_boundary::disguised_dependency_and_alias_violations_are_reported` -> exit 101: ``target-specific dependency on `vibra-host` must be resolved`` | `91d8af0e` |
| A-08 | Updated `crates/vibra-workspace/tests/it/slice_fields.rs` to read per-leaf policies from `tree/project.vibon` (`recipe_leaf_policies`) and enumerate every owed revision, policy dict key, grant policy hash (or required empty string for policy-less providers), grant interface seed, and declared `typeInfo` seed from the inputs and event shapes, reporting missing or blanked occurrences. Added negative tests for blanking `events[2].grant.policy` to `""` and omitting repeated interface and type seeds. | `slice_fields::atk_slice_computed_fields` in `crates/vibra-workspace/tests/it/slice_fields.rs` | `cargo test --locked --offline -p vibra-workspace --all-features --test it -- slice_fields` -> exit 101: `one difference for blanked policy: []` | `cf469cf6` |
| A-14 | Hardened `set_readonly_recursive` in `crates/vibra-conformance/tests/it/differential.rs` to return `Result<usize, String>`, fail on any I/O or permission error, verify `permissions().readonly()` on every file, and lock directories on Unix; updated `atk_differential_no_regeneration` to copy the complete corpus (`rules.tsv`, `native-parity.tsv`, and all 1,745 cases), run the parity inventory check and `observe` + `compare_observation` across all 360 executable cases covering `interpret`, `workspaceRun`, and `workspaceTest` in parallel, assert exact before/after path and byte equality, and statically scan `differential.rs`, `parity.rs`, and `observation.rs`. Updated `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`. | `differential::atk_differential_no_regeneration` in `crates/vibra-conformance/tests/it/differential.rs` | Before fix, `set_readonly_recursive` returned `()` and silently ignored `read_dir`/`metadata`/`set_permissions` errors, and `atk_differential_no_regeneration` ran only 3 hardcoded `workspaceRun` cases (`interpret` = 0, `workspaceTest` = 0, no inventory check). After fix, `set_readonly_recursive(&base.join("does-not-exist"), true).is_err()` is asserted and all 360 executable cases across all 3 operation shapes are exercised on a complete 1,745-case read-only copy. | `96490494` |
| A-15 | Kept both `vibra-diagnostics` `[dev-dependencies]` edges in `crates/vibra-lower/Cargo.toml` and `crates/vibra-build/Cargo.toml` (and their rows in `ARCHITECTURE`, clarifying the `vibra-lower` comment in `crates/vibra-conformance/tests/it/architecture_boundary.rs`) because both crates' tests actively use `vibra-diagnostics` via `#[path = ".../vibra-ir/tests/it/fixtures.rs"] mod fixtures;` (`crates/vibra-ir/tests/it/fixtures.rs:8` imports `vibra_diagnostics::ByteSpan`). Tests using it: `vibra-lower` unit tests in `crates/vibra-lower/src/lib.rs` (`tests::every_form_is_named_through_the_constants`, `tests::the_walk_follows_the_reachable_bodies_in_order`, `tests::the_walk_meets_the_forms_that_are_never_first`) and integration tests in `crates/vibra-lower/tests/it/main.rs` + `programs.rs` + `closed.rs`; `vibra-build` integration test `refusal::the_lowerings_refusal_is_the_builds_and_nothing_is_written` in `crates/vibra-build/tests/it/refusal.rs` via `crates/vibra-build/tests/it/main.rs:19`. Manifests and `Cargo.lock` restored unchanged. | `vibra-lower` (`lib` + `it`), `vibra-build` (`it`), and `architecture_boundary::workspace_matches_the_declared_architecture` | Removing the two dev edges and running `cargo test --locked --offline -p vibra-lower --all-features; cargo test --locked --offline -p vibra-build --all-features` failed with exit 101: `error[E0432]: unresolved import \`vibra_diagnostics\` --> crates\vibra-lower\tests\it\..\..\..\vibra-ir\tests\it\fixtures.rs:8:5`, `crates\vibra-lower\src\..\..\vibra-ir\tests\it\fixtures.rs:8:5`, and `crates\vibra-build\tests\it\..\..\..\vibra-ir\tests\it\fixtures.rs:8:5`. | `91d8af0e` |
| A-19 | Removed expected-snapshot/result shortcuts (`expectation_result_atom`) from `parity::is_executable_case` in `crates/vibra-conformance/src/parity.rs` so membership is derived solely from the check (`interpret_check_accepts`, `workspace_run_check_accepts`, `workspace_test_check_accepts`); added parallel `ExecutableIndex::from_corpus` used by `Inventory::completeness_gaps` and `differential::executor_reports`. Files: `crates/vibra-conformance/src/parity.rs`, `crates/vibra-conformance/src/differential.rs`, `crates/vibra-conformance/tests/it/differential.rs`. | `differential::executable_case_membership_is_independent_of_expected_result` in `crates/vibra-conformance/tests/it/differential.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- differential::executable_case_membership_is_independent_of_expected_result` -> exit 101: ``case `V2-PROJECT-test-world-operations-charged` has an accepted program and must remain executable regardless of its expected snapshot`` | `a2b8edb5` |
| N-04 | Added derived pending-owner logic in `crates/vibra-conformance/src/parity.rs` (`SLICE_CASE_PREFIX`, `M4_SLICE_OWNER`, `NATIVE_WINDOWS_OWNER`, `NATIVE_POSIX_OWNER`, `Column`, `pending_owner`, and `CompletenessGap::WrongOwner` checked by `completeness_gaps`), binding `conformance/native-parity.tsv` pending owners to the code's derivation (`v0.0.2-m4` for the nine `V2-RUNTIME-slice-*` rows' `stepper` and `windows` cells; `v0.0.3-m1` for other cases' `stepper` and `windows`; `v0.0.3-m2` for `linux` and `macos`). Updated `conformance/native-parity.tsv` and `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`. | `differential::atk_parity_inventory_complete` in `crates/vibra-conformance/tests/it/differential.rs` | `cargo test --locked --offline -p vibra-conformance --all-features --test it -- differential::atk_parity_inventory_complete` -> exit 101: `assertion \`left == right\` failed: V2-RUNTIME-slice-exit-guard-replaces: stepper owner / left: Pending { owner: "v0.0.3-m1" } / right: Pending { owner: "v0.0.2-m4" }` | `a2b8edb5` |

### Validation

All commands ran in `.worktrees\m4-10c` on final commit `21d8307a` with `$env:RUSTFLAGS='-D warnings'` (and `$env:RUSTDOCFLAGS='-D warnings'` for `cargo doc`):

| Command | Exit code | Result / exact counts |
| --- | --- | --- |
| `cargo fmt --all --check` | 0 | clean |
| `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | 0 warnings, 0 errors |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0 | `readerV2`: 181 passed, 0 failed, 0 unknown, 0 unavailable; `staticV2`: 857 passed, 0 failed, 0 unknown, 0 unavailable; `interpreterV2`: 398 passed, 0 failed, 0 unknown, 0 unavailable; `toolingV2`: 309 passed, 0 failed, 0 unknown, 0 unavailable; `interpreter`: 360 matched, 0 pending, 0 failed; `stepper`: missing; `native`: missing; total: **1745 passed, 0 failed, 0 unknown, 0 unavailable** |
| `cargo test --locked --offline -p vibra-conformance --all-features` | 0 | unit (`lib`, `fuzz`, `conformance`): 0 passed, 0 failed; integration (`it`): **165 passed, 0 failed, 1 ignored** (`facts_cost::recording_the_facts_costs_less_than_a_fifth`); doc-tests: 0 passed, 0 failed |
| `cargo test --locked --offline -p vibra-workspace --all-features` | 0 | unit (`lib`): **29 passed, 0 failed**; integration (`it`): **605 passed, 0 failed, 4 ignored**; doc-tests: 0 passed, 0 failed |
| `cargo test --locked --offline -p vibra-lower --all-features` | 0 | unit (`lib`): **3 passed, 0 failed**; integration (`it`): **5 passed, 0 failed**; doc-tests: 0 passed, 0 failed |
| `cargo test --locked --offline -p vibra-build --all-features` | 0 | unit (`lib`): 0 passed, 0 failed; integration (`it`): **13 passed, 0 failed**; doc-tests: 0 passed, 0 failed |
| `$env:RUSTDOCFLAGS='-D warnings'; cargo doc --locked --offline --workspace --no-deps --all-features` | 0 | 24 crates documented, 0 warnings |
| `git diff --check v0.0.2/m4` | 0 | clean |

### Files touched outside assigned list

None. All 13 modified/added files are within the group C file list:
- `conformance/native-parity.tsv`
- `crates/vibra-conformance/src/bin/conformance.rs`
- `crates/vibra-conformance/src/differential.rs`
- `crates/vibra-conformance/src/lib.rs`
- `crates/vibra-conformance/src/observation.rs` (new)
- `crates/vibra-conformance/src/parity.rs`
- `crates/vibra-conformance/src/runner.rs`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`
- `crates/vibra-conformance/tests/it/coverage.rs`
- `crates/vibra-conformance/tests/it/coverage/m4.rs`
- `crates/vibra-conformance/tests/it/differential.rs`
- `crates/vibra-workspace/tests/it/slice_fields.rs`
- `docs/roadmap/v0.0.2/m4/steps/04-harness-seam.md`

### Stopped / notes for integrator

None stopped. Two brief-requested observations recorded above:
1. **A-03 decoder location**: `crates/vibra-schema` defines JSON schemas for CLI payloads (`run.json`, `test.json`, etc.) rather than a VIBON `@targetRun.v2` decoder, and `vibra-conformance` does not depend on `vibra-schema`. `vibra-host` (already a dependency of `vibra-conformance`) already provides `vibra_host::trace::decode` for `@auditTrace.v2` and `vibra_host::launch::TARGET_RUN_FORMAT`, and `vibra-syntax` (already a dependency) provides `vibra_syntax::decode` (`schema::read`). Decoding `@targetRun.v2` directly in `crates/vibra-conformance/src/observation.rs` therefore required zero new dependency edges.
2. **A-15 kept dev edges**: both `vibra-lower` and `vibra-build` genuinely require their `[dev-dependencies]` edge to `vibra-diagnostics` because their tests include `crates/vibra-ir/tests/it/fixtures.rs` via `#[path]`, which imports `vibra_diagnostics::ByteSpan`. Both edges were kept and documented per the brief.

## Group E

- **Worktree:** `.worktrees\m4-10e`
- **Branch:** `m4/10-fix-rebase-e`
- **Base commit:** `81b73203fd23412d57337373a9b0137a11d247b4`
- **Final commit:** `0d4d8aec`
- **Ledger (A-12):** 10-ledger.md

### Findings

| Finding | What changed (files) | Test name and file | Pre-fix failing command and output | Commit |
| --- | --- | --- | --- | --- |
| `A-01` | Added `ScalarOp::operand_classes` and `ScalarOp::result_class` (`crates/vibra-exec/src/lib.rs`); added `ValueClass`, `ExpectedClass`, `VerifyErrorKind::ClassMismatch`, forward class-mask tracking across `Copy`/`Move`/joins and inter-procedural direct-call/return/global fixed-point checks (`crates/vibra-exec/src/verify.rs`); updated `RULES` (`crates/vibra-exec/src/kinds.rs`), verifier test suites (`crates/vibra-exec/tests/it/main.rs`, `inst_kinds.rs`, `kinds.rs`, `fuzz.rs`), `vibra-codegen` scalar-op totality test (`crates/vibra-codegen/tests/it/totality.rs`); stored `Verified<'p>` inside `Evaluator<'p>` with `Evaluator::from_verified` (`crates/vibra-nexus-eval/src/lib.rs`, `tests/it/main.rs`); aligned I2 (`docs/roadmap/v0.0.2/m4/architecture.md`). | `v4_scalar_classes_are_checked_through_transfers_and_joins` (`crates/vibra-exec/tests/it/main.rs`), `v4_operand_counts_and_environments_agree` (`crates/vibra-exec/tests/it/main.rs`), `inst_kinds::the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule` (`crates/vibra-exec/tests/it/inst_kinds.rs`), `invalid_execution_ir_is_rejected_before_it_runs` (`crates/vibra-nexus-eval/tests/it/main.rs`). | `cargo test --locked --offline -p vibra-exec --all-features --test it v4_scalar_classes_are_checked_through_transfers_and_joins` → exit `101`: `thread 'v4_scalar_classes_are_checked_through_transfers_and_joins' panicked at crates\vibra-exec\tests\it\main.rs:472:5: I32 operand under Int(Add, I64) must be rejected`. | `0553db8f` |
| `A-02` | Updated I4 (`docs/roadmap/v0.0.2/m4/architecture.md`) and Q21 (`docs/roadmap/v0.0.2/m4/spec-questions.md`) to state that a kind is owed its verification rule, stepper arm, and generated code at the first gate after the step that makes it emittable (excluding the reserved `Intrinsic` placeholder at gate 09 until step 14 / gate 28). | Document-only fix (no test required). | N/A (document-only). | `a1867f35` |
| `A-09`, `N-01` | Recorded `has_else: bool` on `Site::Pattern` with `value: Box<Node>` (`crates/vibra-types/src/check/contract.rs`, `expr/guards.rs`), invoked `construction_pattern(..., true)` in the `let … else` branch when structurally refutable (`crates/vibra-types/src/check/expr.rs`), and emitted `@pattern.irrefutableLetElse` at the pattern span when rule 1 proves the pattern matches (`crates/vibra-types/src/check/contract/obligations.rs`). Added corpus case `conformance/cases/CONTRACT/V2-CONTRACT-constant-construction-ok-let-else/` (`case.toml`, `tree/project.vibon`, `tree/src/app/main.vib`), registered it in `conformance/rules.tsv`, and added it to `docs/roadmap/v0.0.2/m0/owners.md`. No existing corpus case or stdlib module relied on the defect (all 1,746 cases pass). | `V2-CONTRACT-constant-construction-ok-let-else` (`conformance/cases/CONTRACT/V2-CONTRACT-constant-construction-ok-let-else/case.toml`). | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` → exit `1`: `FAIL V2-CONTRACT-constant-construction-ok-let-else: verdict mismatch: expected refuted, got accepted` (`staticV2 conformance: 857 passed, 1 failed`). | `0f2e52f3`, `0d4d8aec` |
| `A-10`, `A-11` | Added ordered tasks and test-matrix rows to `docs/roadmap/v0.0.2/m4/steps/18-descriptor-admission.md` (removing `Inputs::entry_outcome`, `VibraProgram::entry_outcome`, `Admitted::entry_err_variant`, and launcher/test flag readers with the descriptor) and `docs/roadmap/v0.0.2/m4/steps/23-launcher.md` (replacing old 0/3/5/6 statuses, `@command.program-failed`, and stale comments/tests with one total `exit_status` category table and Q6 one-line stderr format; replacing the harness's unversioned `(record …)` and bare `origin:` ordinals in `harness.rs` and `tests/it/hygiene.rs` with one `@targetRun.v2` document and span records). No bridge code changed. | Document-only fix (tabled guide tasks; no test required). | N/A (document-only). | `39d6bf8a` |
| `A-12` | Wrote complete base-to-gate (`c6d5012c` → `81b73203`) removed-test ledger covering all 153 removed `#[test]` functions (9 across active native crates + 144 across the 5 deleted `-v1` crates) plus 1 removed assertion inside `determinism.rs:102`, outside the repository at 10-ledger.md. | Ledger artifact outside repository. | N/A (evidence ledger). | N/A (outside repo) |
| `A-13` | Restored the `> 10_000` exercised-vector size safeguard (`MIN_EXERCISED_VECTORS`) via `check_vector_coverage`, replaced silent `_ => continue` with explicit accounting for `(IntegerOp::DivChecked, Outcome::Err("overflow"))` across all four signed widths (distinguishing internal saturating `IntOp::Div` from 06:398 `divChecked` `overflow`), checked `min / -1` and `min % -1` for all four signed widths (`I8`, `I16`, `I32`, `I64`), added a negative size-safeguard test, and reworded the divisor comment as an operand precondition (`crates/vibra-nexus/src/arith.rs`). | `arith::tests::every_vector_of_the_plain_integer_operations_matches`, `arith::tests::the_exceptional_inputs_follow_the_specification`, `arith::tests::shrinking_to_one_vector_per_pair_fails_the_size_safeguard` (`crates/vibra-nexus/src/arith.rs`). | Pre-fix `arith.rs:219–317` had no vector count threshold (passing on 72 vectors, 1 per pair), skipped all 4 `DivChecked` `overflow` vectors via `_ => continue`, and checked only `I64` at `:355–366`. The new `shrinking_to_one_vector_per_pair_fails_the_size_safeguard` proves 72 vectors and any missing signed width fail `check_vector_coverage`. | `8e6a0b50` |
| `A-16` | Stated in `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md` why `auditTrace.redaction` is written `@none` (no redaction profile exists in this release) and why `failure.message` on a refused startup event is written as free human text (outside the contract per chapter 06, projected away by comparison). No chapter changes. | Document-only fix (no test required). | N/A (document-only). | `ccd991dd` |
| `A-18` | Rewrote section 1 of `docs/roadmap/v0.0.2/m4/architecture.md` to describe the present post-rebaseline tree (no `-v1` crates); scoped `docs/roadmap/v0.0.2/m4/steps/07-native-graph.md` task 1 invariant to manifests, lock file, and source; updated inaccurate rows in `docs/roadmap/v0.0.2/m4/steps/02-exec-vocabulary.md` (`NotAnIntegerType`, 29/9 `NEVER_FIRST` partition, print-only text form) and `docs/roadmap/v0.0.2/m4/steps/05-nexus-rebase.md` (store `vibra-native` vs. cell-read kinds, trap atoms vs. step-23 statuses); updated A-18's six stale names in `docs/roadmap/v0.0.2/m0/native-contract.md` (lines 38, 81, 346–347, 434, 439). | Document-only fix (no test required). | N/A (document-only). | `0d80e2cd` |
| `N-02` | Confirmed in checked IR that `isCode`'s `let ExitCode(value) be code endlet` lowers to a one-arm `Expr::Match` with `Pattern::Wrapper(_)`; distinguished `form::MATCH_ONE_ARM` (`"one-arm irrefutable match"`) from `form::MATCH` (`"Expr::Match"`, two or more arms or refutable pattern) in `crates/vibra-lower/src/lib.rs` (form list and `Expr::Match` arm in `open` only, untouched reachability walk) and its tests (`crates/vibra-lower/tests/it/main.rs`, `closed.rs`, `programs.rs`); updated the slice table and Risk 11 in `docs/roadmap/v0.0.2/m4/architecture.md` and task 3 + `ATK-native-refused-before-lowering` (keeping a two-arm `match`) in `docs/roadmap/v0.0.2/m4/steps/11-lower-core.md`. | `slice_irrefutable_let_is_a_one_arm_match_distinguished_from_multi_arm_match`, `nothing_lowers`, `unreachable_forms_do_not_refuse` (`crates/vibra-lower/tests/it/main.rs`), `closed::the_list_is_closed` (`crates/vibra-lower/tests/it/closed.rs`). | `cargo test --locked --offline -p vibra-lower --all-features --test it slice_irrefutable_let_is_a_one_arm_match_distinguished_from_multi_arm_match` → exit `101`: `assertion left != right failed: one-arm irrefutable match must be distinguished from a multi-arm match / left: "Expr::Match" / right: "Expr::Match"`. | `aee6e145` |
| `N-03` | Rewrote `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/tree/src/app/main.vib` so `readOnce` awaits `readDirect` whose body is `return await DirReadText.read(notes at)` (a tail `await` directly awaiting the host member inside an awaited procedure, staying wholly inside the slice table); hand-derived `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/target-run.vibon` before running any executor (computing `revision` from the chapter 05 SHA-256 preimage); updated `case.toml`, `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md`, and I10 in `docs/roadmap/v0.0.2/m4/architecture.md`. | `V2-RUNTIME-slice-tail-await` (`conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/case.toml`) and `slice_fields::atk_slice_computed_fields` (`crates/vibra-workspace/tests/it/slice_fields.rs`). | Pre-fix `V2-RUNTIME-slice-tail-await` had `readBoth` tail-awaiting `readOnce` (a source `proc`), so `readBoth`'s ordinal `3` never appeared as a `parent` on any `@host` event in `target-run.vibon` (only non-tail reads with `parent: 4u64` and `parent: 6u64` appeared). After the rewrite, `target-run.vibon` records `invocation: 5u64, parent: 4u64` and `invocation: 8u64, parent: 7u64` directly on the two `fs.readText` events and passed on the first run. | `1b7de2f9` |
| `N-05` | Fixed the three sentences in `docs/roadmap/v0.0.2/m4/steps/06-slice-fixture.md`: `V2-RUNTIME-slice-guard-refuses` (first `await` returns consequence 7 and `main` returns before the second `await`), `V2-RUNTIME-slice-file-missing` (`readOnce` handles `FsError.notFound()` and returns `ExitCode(3u8)` to `main`), and the unawaited-plan position (owned by step 17 `ATK-native-plan-build-inert` and step 24). | Document-only fix (no test required). | N/A (document-only). | `ccd991dd` |

### N-03 Invocation Ordinal and Parent Derivation (`V2-RUNTIME-slice-tail-await`)

Source: `conformance/cases/RUNTIME/V2-RUNTIME-slice-tail-await/tree/src/app/main.vib` (1,642 bytes, LF-only; `await DirReadText.read(notes at)` occupies bytes `808..840`).
Computed fields (before any run):
- `auditTrace.revision` = `"sha256:d387f1b810159854a5cca825379fea93c77cc7de67668d735b7ed93a910cdc7d"` (SHA-256 over `"vibraWorkspaceRevisionV2\0"` + 3 sorted `(kind, source_id, exact bytes)` records per `docs/spec/05-tooling.md:659-725`, `06-runtime.md:1483`).
- `policies` key and `@notes` `grant.policy` = `"sha256:7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f"` (`tree/project.vibon` unchanged; `03-effects.md:493-496`).
- All 7 stdlib `seed` digests unchanged (`02-type-system.md:169-178`).

Invocation table (all 8 invocations of the run):

| Ordinal | Started by | Parent | Trace event | Chapter sentence |
| --- | --- | --- | --- | --- |
| `1` | Startup recipe `@notes` (`@argumentPath index: 0u64 source: @args`) reading `env.readArgs` | absent | `events[1]` (`@host`, `phase: @startup`, `op: "env.readArgs"`, `invocation: 1u64`, `parent` absent, `origin` absent) | `06-runtime.md:1530-1531`: *"The startup reads of the recipes come first, in processing order, each an invocation with no parent"*; `06-runtime.md:1546-1547`: omits `origin`. |
| `2` | Launcher entering `proc main` | absent | none (source `proc`, not a host member) | `06-runtime.md:1531`: *"the launcher's run of the entry's plan is the next invocation"*. |
| `3` | First `let first be await plan endlet` in `main` (inv `2`), where `plan = readOnce(notes at true)` | `2` | none (source `proc`) | `06-runtime.md:174-175`: *"Building a plan does not run it… Each `await` is a new invocation"*; `06-runtime.md:1526-1533`: *"Every started `await` takes the next ordinal, in the order it starts, and is a child whose parent is the invocation whose body performed it"*. |
| `4` | `await readDirect(notes at)` inside first `readOnce` (inv `3`) | `3` | none (source `proc`) | `06-runtime.md:1526-1533` (same sentence). |
| `5` | **`return await DirReadText.read(notes at)`** inside first `readDirect` (inv `4`) — **tail `await` directly awaiting a host member** | **`4`** | `events[3]` (`@host`, `phase: @entry`, `op: "fs.readText"`, `invocation: 5u64`, `parent: 4u64`, `origin: {sourceId: "src/app/main.vib" start: 808u64 end: 840u64}`) | `06-runtime.md:242`, `06-runtime.md:1532-1533`, and `spec-questions.md` Q14: *"The parent of an invocation is the ordinal of the invocation whose body performed the `await`, read before the activation is replaced, so a tail `await` and a plain one record the same parent."* An executor that pops `readDirect` (inv `4`) before reading `parent` observes `readOnce` (`3`) and writes `parent: 3u64` instead of `4u64`. |
| `6` | Second `let second be await plan endlet` in `main` (inv `2`) | `2` | none (source `proc`) | `06-runtime.md:175`: *"A second explicit `await` is a separate invocation"*; `06-runtime.md:1526-1533`. |
| `7` | `await readDirect(notes at)` inside second `readOnce` (inv `6`) | `6` | none (source `proc`) | `06-runtime.md:1526-1533`. |
| `8` | **`return await DirReadText.read(notes at)`** inside second `readDirect` (inv `7`) — **tail `await` directly awaiting a host member** | **`7`** | `events[4]` (`@host`, `phase: @entry`, `op: "fs.readText"`, `invocation: 8u64`, `parent: 7u64`, `origin: {sourceId: "src/app/main.vib" start: 808u64 end: 840u64}`) | `06-runtime.md:242`, `06-runtime.md:1532-1533`, and Q14 (a buggy executor replacing `readDirect` first writes `parent: 6u64` instead of `7u64`). |

### Validation Results (at final commit `0d4d8aec`)

All commands ran in PowerShell in `.worktrees\m4-10e` with `$env:RUSTFLAGS='-D warnings'` (and `$env:RUSTDOCFLAGS='-D warnings'` for `cargo doc`):

| # | Command | Exit code | Pass / Fail counts |
| --- | --- | --- | --- |
| 1 | `cargo fmt --all --check` | `0` | clean |
| 2 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | `0` | 0 warnings, 0 errors |
| 3 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | `0` | `1746 passed, 0 failed, 0 unknown, 0 unavailable` (`readerV2`: 181, `staticV2`: 858, `interpreterV2`: 398, `toolingV2`: 309; `interpreter`: 360 matched, 0 pending, 0 failed) |
| 4 | `cargo test --locked --offline -p vibra-conformance --all-features` | `0` | `159 passed, 0 failed, 1 ignored` (unit 0, it 159 passed / 1 ignored, doc 0) |
| 5 | `cargo test --locked --offline -p vibra-exec --all-features` | `0` | `21 passed, 0 failed` (unit 0, it 21, doc 0) |
| 6 | `cargo test --locked --offline -p vibra-nexus --all-features` | `0` | `24 passed, 0 failed` (unit 24, doc 0) |
| 7 | `cargo test --locked --offline -p vibra-nexus-eval --all-features` | `0` | `14 passed, 0 failed` (unit 0, it 14, doc 0) |
| 8 | `cargo test --locked --offline -p vibra-codegen --all-features` | `0` | `19 passed, 0 failed` (unit 0, it 19, doc 0) |
| 9 | `cargo test --locked --offline -p vibra-lower --all-features` | `0` | `9 passed, 0 failed` (unit 3, it 6, doc 0) |
| 10 | `cargo test --locked --offline -p vibra-types --all-features` | `0` | `369 passed, 0 failed` (unit 287, it 82, doc 0) |
| 11 | `cargo test --locked --offline -p vibra-workspace --all-features --test it slice_fields` | `0` | `3 passed, 0 failed` (606 filtered out) |
| 12 | `$env:RUSTDOCFLAGS='-D warnings'; cargo doc --locked --offline --workspace --no-deps --all-features` | `0` | 0 warnings, 0 errors |
| 13 | `git diff --check v0.0.2/m4` | `0` | clean |

### Files Touched Outside Our List

None. Every modified and created file is inside the exact list assigned by `10-e.md`.

### Items Stopped On / Integrator Notes

- **Stopped on:** None. Every assigned finding was completed without contradiction.
- **Integrator note from A-12 (`10-ledger.md`):** In `vibra-nexus-eval/tests/it/main.rs:410`, `a_module_value_is_initialized_once_however_often_it_is_read` currently verifies pure once-only allocation (`live == 64` bytes) rather than a countable host side effect, because v0.0.2 module-value initializers are strictly pure (`docs/spec/03-effects.md` "Effect ceilings") and `Expr::Global` is outside the M4 slice. No step in 11–38 owns a separate counter-based global-initializer once-only test; flagged in `10-ledger.md` for the integrator.

## The ledger of removed tests

## M4 Step 10 — Removed-Test Ledger (Finding A-12)

Base commit: `c6d5012c` (before M4 steps 02, 05, 07)
Gate base commit: `81b73203fd23412d57337373a9b0137a11d247b4` (worktree `m4-10e`, branch `m4/10-fix-rebase-e`)

Scope: every `#[test]` function present at `c6d5012c` under `crates/vibra-exec`,
`crates/vibra-lower`, `crates/vibra-nexus`, `crates/vibra-nexus-eval`,
`crates/vibra-codegen`, `crates/vibra-nexus-bridge`, `crates/vibra-build`, and
the five deleted `-v1` crates (`vibra-diagnostics-v1`, `vibra-host-v1`,
`vibra-ir-v1`, `vibra-native-v1`, `vibra-syntax-v1`) that is absent at
`81b73203`, plus one assertion removed inside a retained test
(`crates/vibra-codegen/tests/it/determinism.rs:102`).

### Summary counts

| Crate | Removed `#[test]` count | Notes |
| --- | --- | --- |
| `vibra-exec` | 0 | No test function removed (all tests kept and expanded). |
| `vibra-build` | 0 | No test function removed (`the_lowerings_refusal_is_the_builds_and_nothing_is_written` added). |
| `vibra-lower` | 1 | Renamed in place (`every_form_is_named_through_the_constants`). |
| `vibra-nexus` | 1 | Renamed in place (`every_vector_of_the_plain_integer_operations_matches`); A-13 restores its >10,000 safeguard. |
| `vibra-nexus-eval` | 1 | Split between kept test + steps 21/30; see integrator note below on pure vs. effectful module-value initializers. |
| `vibra-codegen` | 3 (+1 assertion in `determinism.rs`) | 2 consolidated in `totality.rs`; 1 owned by steps 21/22/26; `determinism.rs` `entry_outcome` retired by 06/Q8, replacement owned by steps 18/26. |
| `vibra-nexus-bridge` | 3 | 1 renamed (`only_the_launcher_entry_reads_the_process`); 2 owned by steps 23/27 (with old v1 contracts retired). |
| `vibra-diagnostics-v1` | 27 | Crate deleted in step 07; covered by `vibra-diagnostics` or retired by v0.0.2 camelCase/fix-capability rules. |
| `vibra-host-v1` | 66 | Crate deleted in step 07; covered by `vibra-host` (M2) or retired with ambient `HostProvider`/`@host-world.v1`/`@audit-trace.v1`. |
| `vibra-ir-v1` | 16 | Crate deleted in step 07; covered by `vibra-ir` (M1/M2) or retired with registry major 1 / v1 S-expression encoding. |
| `vibra-native-v1` | 17 | Crate deleted in step 07; 14 identical in `vibra-native`, 1 renamed (`building_a_list_...`), 2 retired (`compare` / ordering native row moved to Vibra `Ordered` impls). |
| `vibra-syntax-v1` | 18 | Crate deleted in step 07; v1 S-expression reader retired by v0.0.2 keyword-led grammar (`01-source-language.md`), covered by `vibra-syntax` + readerV2 corpus. |
| **Total** | **153** (+1 assertion) | 9 in active native crates + 144 in the 5 deleted `-v1` crates. |

### Findings for the integrator (properties with no explicit owner in steps 11 to 38)

1. **Module-value initializer once-only observed via a countable side effect (`vibra-nexus-eval/tests/it/main.rs:340`, `a_module_value_is_initialized_once_however_often_it_is_read`):** In v0.0.2, module-value initializers are strictly pure (`03-effects.md` "Effect ceilings": a module `let` has no `performs` clause and cannot perform a host operation; `06-runtime.md` "Module-value initialization"). Thus a host-effecting module initializer is **retired by `03-effects.md`**, and the present test (`vibra-nexus-eval/tests/it/main.rs:410`) checks pure once-only allocation (`live == 64` bytes for one `Str` read twice at both quotas). No step in 11–38 adds a countable-effect global initializer test because module values are pure and outside the slice (`vibra-lower` refuses `Expr::Global` in M4). If the integrator wants an execution-IR-level counter proving a pure global initializer executes at most once at quota 1 and unbounded (beyond the live-bytes check), no step in 11–38 currently owns that test.
2. **Ambient-read scan on `vibra-nexus-bridge/src/harness.rs`:** `only_the_launcher_entry_and_the_harness_read_the_process` was narrowed to `only_the_launcher_entry_reads_the_process` (now scanning `harness.rs` too while harness does not read stdin). Step 23 (`ATK-native-bridge-no-ambient`) re-establishes the boundary once `harness.rs` reads a world from stdin under the `harness` feature.

---

### Part 1: Active native crates (9 removed tests + 1 removed assertion)

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition (present test, owning M4 step, or retired) |
| --- | --- | --- | --- | --- |
| `vibra-codegen` | `crates/vibra-codegen/tests/it/object_shape.rs` | `the_host_symbols_are_deduplicated_in_first_use_order` | `host_symbols(&program)` deduplicates `io.stdout-text` / `io.stdin-text` in first-use order and the emitted descriptor carries those symbols. | **M4 steps 21, 22, 26** (`Program::host_symbols`, `Host` codegen, `ATK-native-symbols-equal`). First-use order is **retired** by Q22/Q25 (`06-runtime.md#registry-versioning`): required symbols are sorted by UTF-8 bytes. |
| `vibra-codegen` | `crates/vibra-codegen/tests/it/totality.rs` | `every_instruction_the_stepper_runs_is_generated` | Every instruction variant the stepper runs emits an object on all targets. | Present test: `totality::every_kind_emits_or_is_rejected_by_name` and `totality::the_kind_lists_nest` in `crates/vibra-codegen/tests/it/totality.rs` (step 02). |
| `vibra-codegen` | `crates/vibra-codegen/tests/it/totality.rs` | `every_terminator_the_stepper_runs_is_generated` | Every terminator variant the stepper runs emits an object on all targets. | Present test: `totality::every_kind_emits_or_is_rejected_by_name` and `totality::the_kind_lists_nest` in `crates/vibra-codegen/tests/it/totality.rs` (step 02). |
| `vibra-codegen` | `crates/vibra-codegen/tests/it/determinism.rs` *(assertion inside retained test `the_inputs_reach_the_object_and_only_they_and_the_program_and_target_do`)* | *(lines 94–102: `entry_outcome` mutation changes emitted object bytes)* | Changing `Inputs::entry_outcome` changes emitted object bytes. | `Inputs::entry_outcome` (guessed error-variant flag) is **retired** (`06-runtime.md#native-execution`, Q8). Replacement descriptor metadata determinism (`Inputs` with launch record, origin table, digest, entry params) is owned by **M4 steps 18 and 26** (`18-descriptor-admission.md` "the object is deterministic", `ATK-native-object-deterministic`). |
| `vibra-lower` | `crates/vibra-lower/src/lib.rs` | `every_not_lowered_site_names_its_form_through_the_constants` | No literal `NotLowered("...")` bypasses `form::*` constants and `form::ALL` has no duplicates. | Present test: `tests::every_form_is_named_through_the_constants` in `crates/vibra-lower/src/lib.rs:590`. |
| `vibra-nexus` | `crates/vibra-nexus/src/arith.rs` | `every_vector_of_the_unchecked_integer_family_matches` | All >10,000 shared integer vectors match `arith::apply` across all 8 integer widths and operations. | Present test: `arith::tests::every_vector_of_the_plain_integer_operations_matches` and `arith::tests::shrinking_to_one_vector_per_pair_fails_the_size_safeguard` in `crates/vibra-nexus/src/arith.rs` (step 05 + step 10 A-13). |
| `vibra-nexus-eval` | `crates/vibra-nexus-eval/tests/it/main.rs` | `the_demo_tail_calls_indirectly_performs_one_host_operation_and_traps_with_its_origin` | `demo(1000, true)` performs 1,000 indirect tail calls, one `io.stdout-text` host call producing one audit event, and traps at origin 2. | Tail calls + trap origin replaced by `the_demo_tail_calls_indirectly_and_traps_with_its_origin` (`crates/vibra-nexus-eval/tests/it/main.rs:334`). Host call + audit event owned by **M4 steps 21 and 30**. (Effectful module-value initializer once-only is **retired** by `03-effects.md`; see integrator note above.) |
| `vibra-nexus-bridge` | `crates/vibra-nexus-bridge/tests/it/exit_codes.rs` | `the_system_profile_completes_over_process_arguments` | `launch_system` runs with ambient `SystemProvider` arguments and exits 0 with empty stderr. | Ambient process arguments without a recipe are **retired** (`06-runtime.md#native-execution` "Profiles", Q2). System-profile launch with embedded recipes is owned by **M4 steps 23 and 27** (`ATK-native-exit-status-table`, `the first executable`, `ATK-native-system-ignores-environment`). |
| `vibra-nexus-bridge` | `crates/vibra-nexus-bridge/tests/it/hygiene.rs` | `the_harness_writes_one_observation_document_in_a_host_world` | `launch_harness` in `@host-world.v1` at quotas `UNBOUNDED` and `1` writes one unversioned `(record ...)` line with `@audit-trace.v1` and exits 0; malformed world `"((("` exits 2 with empty stdout. | `@host-world.v1`, `@audit-trace.v1`, unversioned `(record ...)`, and exit status 2 are **retired** (Q7, Q9). Replaced in part by `hygiene::the_harness_writes_one_observation_document` (`crates/vibra-nexus-bridge/tests/it/hygiene.rs:170`); `@targetRun.v2` world observation and malformed-world exit status 1000 with empty stdout are owned by **M4 step 23** (`the harness document`, `the harness's own failure`). |
| `vibra-nexus-bridge` | `crates/vibra-nexus-bridge/tests/it/hygiene.rs` | `only_the_launcher_entry_and_the_harness_read_the_process` | No file in `vibra-nexus-bridge/src` other than `entry.rs` and `harness.rs` contains ambient OS/env/fs/time/io calls. | Present test: `hygiene::only_the_launcher_entry_reads_the_process` (`crates/vibra-nexus-bridge/tests/it/hygiene.rs`) + **M4 step 23** (`ATK-native-bridge-no-ambient`). |

---

### Part 2: Deleted `-v1` crates (144 removed tests)

#### `vibra-diagnostics-v1` (27 tests)

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition |
| --- | --- | --- | --- | --- |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/diagnostic.rs` | `a_diagnostic_keeps_its_code_span_and_message` | `Diagnostic` preserves code, span, and message fields. | Present test: `diagnostic::tests::a_diagnostic_keeps_its_code_span_and_message` in `crates/vibra-diagnostics/src/diagnostic.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/diagnostic.rs` | `the_level_comes_from_the_registry_and_cannot_be_set` | `Diagnostic::level()` is fixed by the closed registry entry. | Present test: `diagnostic::tests::the_level_comes_from_the_registry_and_cannot_be_set` in `crates/vibra-diagnostics/src/diagnostic.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/diagnostic.rs` | `only_style_argument_order_is_registered_as_safely_fixable` | Only v1 `@style.argument-order` carried `@safe` fix capability. | **Retired** (`07-diagnostics-and-conformance.md` registry: v0.0.2 `@safe` fix codes are `@effect.duplicateRoot` and `@module.missingRequiredImport`, tested in `crates/vibra-diagnostics/src/registry.rs` and M3 step 32). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/diagnostic.rs` | `diagnostics_compare_by_value` | Structural `PartialEq`/`Eq` on `Diagnostic`. | Present test: `diagnostic::tests::diagnostics_compare_by_value` in `crates/vibra-diagnostics/src/diagnostic.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `the_registry_has_every_code_in_the_specification_table` | Registry entries match the specification table. | Present test: `registry::tests::the_registry_has_every_code_in_the_specification_table` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `every_code_spelling_is_unique` | No two diagnostic codes share an atom spelling. | Present test: `registry::tests::every_code_spelling_is_unique` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `every_code_is_spelled_as_an_atom_of_two_kebab_components` | v1 diagnostic atoms used kebab-case components. | **Retired** (`00-charter.md`, `07-diagnostics-and-conformance.md`: v0.0.2 codes are camelCase atoms, checked in `crates/vibra-diagnostics/src/registry.rs`). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `every_code_domain_matches_the_first_component_of_its_spelling` | Domain enum matches atom prefix. | Present test: `registry::tests::every_code_domain_matches_the_first_component_of_its_spelling` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `every_code_has_a_nonempty_summary` | Every registry code has a non-empty summary string. | Present test: `registry::tests::every_code_has_a_nonempty_summary` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `unmatched_delimiter_summary_covers_lists_and_quoted_leaves` | v1 S-expression delimiter summary wording. | **Retired** (`01-source-language.md`: v0.0.2 uses keyword-led forms and typed closers, not S-expression lists). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `exactly_two_codes_are_warnings` | v1 registry had exactly two warning codes. | **Retired** (`07-diagnostics-and-conformance.md` v0.0.2 registry table; fixed levels checked in `crates/vibra-diagnostics/src/registry.rs` and `crates/vibra-conformance/tests/it/diagnostic_registry.rs`). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `levels_the_specification_states_in_prose_match_the_registry` | v1 prose level checks matched v1 registry. | Present test: `diagnostic_registry::*` in `crates/vibra-conformance/tests/it/diagnostic_registry.rs` (checks active chapter 07 table). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `only_a_code_with_a_safe_fix_advertises_one` | Only safe-fixable codes advertise `@safe`. | Present test: `crates/vibra-diagnostics/src/registry.rs` + `crates/vibra-conformance/tests/it/diagnostic_registry.rs` (checks v0.0.2 fix capabilities). |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `a_code_round_trips_through_its_atom_spelling` | `DiagnosticCode` round-trips through `as_str()`/`parse()`. | Present test: `registry::tests::a_code_round_trips_through_its_atom_spelling` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `an_unregistered_code_does_not_parse` | Unknown atom spellings fail to parse as `DiagnosticCode`. | Present test: `registry::tests::an_unregistered_code_does_not_parse` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `levels_and_capabilities_serialize_as_their_atoms` | Levels and fix capabilities format as `@...` atoms. | Present test: `registry::tests::levels_and_capabilities_serialize_as_their_atoms` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/registry.rs` | `a_code_displays_as_its_atom` | `Display` formats `DiagnosticCode` as its atom. | Present test: `registry::tests::a_code_displays_as_its_atom` in `crates/vibra-diagnostics/src/registry.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `a_span_reports_its_bounds_and_length` | `ByteSpan` start, end, and len. | Present test: `span::tests::a_span_reports_its_bounds_and_length` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `an_empty_span_covers_nothing` | Empty `ByteSpan` reports `is_empty()` and zero length. | Present test: `span::tests::an_empty_span_covers_nothing` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `joining_covers_both_operands_in_either_order` | `ByteSpan::join` is symmetric. | Present test: `span::tests::joining_covers_both_operands_in_either_order` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `joining_disjoint_spans_covers_the_gap_between_them` | `ByteSpan::join` spans the convex hull. | Present test: `span::tests::joining_disjoint_spans_covers_the_gap_between_them` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `text_returns_the_covered_source` | `ByteSpan::text` slices valid UTF-8 source text. | Present test: `span::tests::text_returns_the_covered_source` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `text_refuses_a_span_that_leaves_the_document` | Out-of-bounds `ByteSpan::text` returns `None`. | Present test: `span::tests::text_refuses_a_span_that_leaves_the_document` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `text_refuses_a_span_that_splits_a_scalar` | Mid-UTF-8-codepoint `ByteSpan::text` returns `None`. | Present test: `span::tests::text_refuses_a_span_that_splits_a_scalar` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `an_inverted_range_becomes_empty_rather_than_panicking` | Inverted start > end normalizes to empty span. | Present test: `span::tests::an_inverted_range_becomes_empty_rather_than_panicking` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `a_span_converts_into_a_range` | `Range<usize>` conversion of `ByteSpan`. | Present test: `span::tests::a_span_converts_into_a_range` in `crates/vibra-diagnostics/src/span.rs`. |
| `vibra-diagnostics-v1` | `crates/vibra-diagnostics-v1/src/span.rs` | `debug_output_is_compact` | `Debug` format of `ByteSpan` is `start..end`. | Present test: `span::tests::debug_output_is_compact` in `crates/vibra-diagnostics/src/span.rs`. |

#### `vibra-host-v1` (66 tests)

All 66 tests of `vibra-host-v1` tested the retired v1 ambient `HostProvider`, kebab-case registry-major-1 operations, S-expression `@host-world.v1`, and `@audit-trace.v1` (`docs/roadmap/v0.0.2/m0/native-contract.md` §3, `03-effects.md`, `06-runtime.md`). Their v2 scoped-grant equivalents live in `crates/vibra-host/src/` and `crates/vibra-host/tests/it/` (M2 steps 13, 16, 17, 30, 31, 33).

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition |
| --- | --- | --- | --- | --- |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `the_event_of_the_chapter_example_is_built_from_the_call` | `@audit-trace.v1` event built from v1 `HostCall`. | **Retired** (`@audit-trace.v1` replaced by `@auditTrace.v2`, `06-runtime.md#audit-trace`); v2 covered by `crates/vibra-host/tests/it/` (M2 step 17). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `events_of_every_argument_and_result_shape` | v1 event serialization across all v1 arg/result shapes. | **Retired** (`@audit-trace.v1`); v2 covered by `crates/vibra-host` trace tests (M2 step 17). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `an_event_of_an_unknown_kind_is_preserved_as_opaque_data` | Unknown event kind kept opaque in `@audit-trace.v1`. | Replaced by opaque-event preservation tests in `crates/vibra-host/src/trace.rs` / `tests/it/` (M2 step 17). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `a_trace_is_the_record_of_its_events_and_keeps_unknown_kinds` | `@audit-trace.v1` list encoding and opaque events. | Replaced by `@auditTrace.v2` trace tests in `crates/vibra-host` (M2 step 17). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `every_row_reads_into_the_call_of_its_symbol` | All 17 v1 kebab-case host symbols decode into `HostCall`. | **Retired** (registry major 1 kebab-case symbols without grants); v2 major-2 host dispatch covered in `crates/vibra-host` (M2 step 20). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `reading_a_call_rejects_an_unknown_symbol_arity_and_a_wrong_value` | `HostCall::read` rejects unknown symbol, wrong arity, wrong type. | Replaced by broker argument validation tests in `crates/vibra-host` (M2 step 20). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `a_reply_is_built_children_first_in_the_backends_own_values` | v1 `HostValues` builder builds replies bottom-up. | **Retired** (`HostValues` removed in M0 native contract §3; `vibra-nexus` builds replies via `ReplyShape` in **M4 step 21**). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `every_provider_error_is_a_variant_of_the_registry_enum_in_order` | v1 provider error enum variants match v1 registry order. | Replaced by v2 `HostErrorCase` / `FsError` / `IoError` / `EnvError` / `TimeError` / `RandomError` tests in `crates/vibra-host` and `crates/vibra-ir` (M2 steps 02, 20). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `a_call_performed_on_a_world_gives_the_event_and_the_value_from_one_reply` | v1 `perform` returns reply and `@audit-trace.v1` event together. | Replaced by broker `host` + `commit` separation tests in `crates/vibra-host` (`ATK-trace-uncommitted-no-event`, `ATK-trace-commit-once`, M2 step 17) and **M4 step 21** (`ATK-native-commit-after-advance`). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/audit_events.rs` | `every_row_performs_on_the_default_world` | All 17 v1 rows execute against default `@host-world.v1`. | Replaced by `@hostWorld.v2` world-driver tests in `crates/vibra-host` (M2 steps 16, 20). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `the_system_environment_is_the_process_environment` | v1 ambient `SystemProvider` reads process env vars. | **Retired** (ambient `SystemProvider`, Q2); scoped `SystemDriver` env tests live in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `the_system_arguments_are_verbatim_ordered_and_may_be_large` | v1 `SystemProvider` returns args verbatim in order. | Replaced by `SystemDriver` args tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `a_non_unicode_argument_is_not_unicode` | Non-UTF-8 arg returns `EnvError.notUnicode`. | Replaced by `SystemDriver` non-Unicode tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `the_world_clock_is_constant_wall_and_stepped_monotonic` | World wall clock constant, monotonic clock steps per read. | Replaced by `WorldDriver` clock tests in `crates/vibra-host` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `the_system_clocks_are_sane_and_the_monotonic_clock_never_decreases` | System wall clock and monotonic non-decreasing behavior. | Replaced by `SystemDriver` clock tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/env_clock_random.rs` | `random_counts_of_zero_and_one_mebibyte_and_the_system_generator` | Random reads of 0 and 1 MiB on world and system generators. | Replaced by `WorldDriver` and `SystemDriver` random tests in `crates/vibra-host` (M2 steps 16, 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `reads_of_files_in_both_providers_agree_including_non_ascii_and_the_empty_file` | World and system file reads agree (empty, non-ASCII). | Replaced by scoped `WorldDriver` / `SystemDriver` fs tests in `crates/vibra-host` and `crates/vibra-fs-scope` (M2 steps 13, 30, 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `entries_are_sorted_by_scalar_order_and_a_stat_has_a_size_only_for_a_file` | Directory listing scalar order and stat size rule. | Replaced by `crates/vibra-host` / `crates/vibra-fs-scope` directory and stat tests (M2 steps 13, 16, 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `every_error_variant_of_every_row_is_the_same_in_both_providers` | Error parity across world and system providers. | Replaced by `crates/vibra-host` driver parity tests (M2 steps 30, 33). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_write_creates_or_replaces_the_whole_file_and_a_failed_write_leaves_the_prior_contents` | Atomic write create/replace semantics. | Replaced by `crates/vibra-fs-scope` and `crates/vibra-host` write tests (M2 steps 13, 31; M3 steps 05, 06). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_four_mebibyte_file_and_a_path_of_a_thousand_components` | Large file and deep path handling. | Replaced by `crates/vibra-host` / `crates/vibra-fs-scope` scale tests (M2 steps 13, 16, 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_directory_of_ten_thousand_entries_lists_sorted_in_both_providers` | 10,000-entry directory listing sorted in both drivers. | Replaced by `crates/vibra-host` / `crates/vibra-fs-scope` listing tests (M2 steps 13, 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_name_that_is_not_unicode_is_invalid_text` | Non-UTF-8 directory entry yields `invalidText`. | Replaced by `crates/vibra-fs-scope` / `crates/vibra-host` tests (M2 step 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_device_is_the_other_kind_with_size_zero` | Special device stat reports `other` with size 0. | **Retired** (scoped directory grants open only regular files/directories under held-directory no-follow rules, `03-effects.md` / `06-runtime.md`; non-regular entries handled by `vibra-fs-scope`). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/fs_operations.rs` | `a_refusal_by_the_host_is_permission_denied` | OS refusal maps to `permissionDenied`. | Replaced by `crates/vibra-fs-scope` / `crates/vibra-host` OS error mapping tests (M2 step 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `the_default_world_is_the_record_with_only_a_format` | `@host-world.v1` minimal document decodes to default world. | Replaced by `@hostWorld.v2` decode tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `the_default_world_matches_the_runtime_chapter_field_for_field` | Default world matches chapter 06 defaults. | Replaced by `@hostWorld.v2` default tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_world_with_every_field_decodes_and_serves_each_root` | Full `@host-world.v1` decodes all 8 fields. | Replaced by `@hostWorld.v2` full-field tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `stdin_may_be_a_bytes_record_and_the_position_ends_after_any_call` | World `stdin` as bytes record; consumed on read. | Replaced by `@hostWorld.v2` stdin tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `output_operations_deliver_and_never_fail_in_a_world` | World stdout/stderr writes succeed and append. | Replaced by `@hostWorld.v2` stream tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `paths_resolve_from_the_root_without_links` | Virtual path normalization in world filesystem. | Replaced by `@hostWorld.v2` virtual path tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_nul_in_a_path_is_invalid_path` | NUL byte in path rejected as `invalidPath`. | Replaced by `RelativePath` invariant + `@hostWorld.v2` path validation in `crates/vibra-host` (M2 steps 16, 19). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `every_ancestor_of_a_listed_path_exists` | World implies parent directories for listed files. | Replaced by `@hostWorld.v2` directory implication tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `filesystem_errors_follow_the_registry_meanings` | World fs errors match chapter 06 meanings. | Replaced by `@hostWorld.v2` fs error tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `writes_create_or_replace_the_whole_file_and_never_create_parents` | World write creates/replaces without mkdir -p. | Replaced by `@hostWorld.v2` write tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `metadata_reports_kind_and_a_size_that_is_zero_for_non_files` | World stat reports kind and 0 size for directories. | Replaced by `@hostWorld.v2` stat tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `directory_entries_sort_by_unicode_scalar_order` | World directory entries sorted by Unicode scalar order. | Replaced by `@hostWorld.v2` listing tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_path_of_many_components_and_a_one_mebibyte_file` | Deep path and 1 MiB file in world. | Replaced by `@hostWorld.v2` tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `names_no_environment_can_hold_are_not_present` | Empty / `=` / NUL env names return `notFound`. | Replaced by `@hostWorld.v2` env tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_zero_step_keeps_the_monotonic_clock_constant` | World monotonic step 0 returns constant timestamp. | Replaced by `@hostWorld.v2` clock tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_monotonic_read_past_the_u64_range_is_unavailable` | Monotonic overflow returns `TimeError.unavailable`. | Replaced by `@hostWorld.v2` clock tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `the_clock_record_defaults_each_missing_field` | Partial `clock` record defaults omitted fields. | Replaced by `@hostWorld.v2` clock decode tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `splitmix64_vectors_for_seed_zero` | SplitMix64 reference vectors for seed 0. | Present test: `random::tests::splitmix64_vectors_for_seed_zero` in `crates/vibra-host/src/random.rs`. |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `splitmix64_vectors_for_a_second_seed` | SplitMix64 reference vectors for second seed. | Present test: `random::tests::splitmix64_vectors_for_a_second_seed` in `crates/vibra-host/src/random.rs`. |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `the_generator_state_continues_across_calls_and_discards_unused_bytes` | SplitMix64 call-boundary state progression. | Replaced by `crates/vibra-host/src/random.rs` and `world.rs` tests (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `the_world_has_a_generator_so_random_is_never_unavailable_for_small_counts` | World PRNG always serves small requests. | Replaced by `crates/vibra-host/src/world.rs` tests (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `each_provider_is_a_fresh_copy_and_shares_nothing` | Fresh world instances share no mutable state. | Replaced by `V2-RUNTIME-run-fresh-world` and `crates/vibra-host/src/world.rs` tests (M2 steps 16, 29). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_world_that_is_not_a_record_or_has_another_format_is_rejected` | Non-record or wrong `format` rejected with `@data.invalidShape` / `@data.invalidValue`. | Replaced by `@hostWorld.v2` decode negative tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `an_unknown_field_is_rejected` | Unknown field in world rejected. | Replaced by `@hostWorld.v2` decode negative tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_duplicate_key_or_field_is_rejected` | Duplicate key/field in world rejected. | Replaced by `@hostWorld.v2` / `vibra-syntax` data decode tests (M1 step 03, M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_wrong_value_kind_is_rejected` | Wrong field value type rejected. | Replaced by `@hostWorld.v2` decode negative tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_value_out_of_its_type_is_invalid_value` | Out-of-range integer rejected as `@data.invalidValue`. | Replaced by `@hostWorld.v2` decode negative tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `an_odd_dict_is_rejected` | v1 S-expression `(dict ...)` with odd item count rejected. | **Retired** (brace VIBON dicts use `key: value` pairs, `01-source-language.md`). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `a_path_that_is_both_a_file_and_a_directory_is_invalid_value` | Conflicting file/dir path rejected as `@data.invalidValue`. | Replaced by `@hostWorld.v2` validation tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `every_diagnostic_names_the_world_document` | World decode diagnostics carry source identity. | Replaced by `@hostWorld.v2` decode tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/host_world.rs` | `text_that_is_not_data_is_rejected_with_the_reader_diagnostics` | Syntax errors propagate reader diagnostics. | Replaced by `@hostWorld.v2` decode tests in `crates/vibra-host/src/world.rs` (M2 step 16). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `files_round_trip_and_directories_list_sorted` | Ambient `SystemProvider` file read/write/list. | **Retired** (ambient `SystemProvider` replaced by held-directory `SystemDriver` + `vibra-fs-scope`, `03-effects.md`, M2 steps 13, 30, 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `metadata_has_a_size_that_is_zero_for_non_files` | `SystemProvider` stat size rule. | Replaced by `SystemDriver` / `vibra-fs-scope` stat tests (M2 steps 30, 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `filesystem_errors_are_the_registry_errors` | `SystemProvider` fs errors match registry enum. | Replaced by `SystemDriver` / `vibra-fs-scope` error mapping tests (M2 steps 30, 31). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `environment_names_that_no_environment_can_hold_are_not_present` | Invalid env names return `notFound`. | Replaced by `SystemDriver` env tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `arguments_are_the_ones_the_provider_was_given_in_order` | `SystemProvider` returns injected args in order. | Replaced by `SystemDriver` args tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `the_wall_clock_is_after_2020_and_the_monotonic_clock_never_goes_back` | Real system clock sanity. | Replaced by `SystemDriver` clock tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `random_bytes_have_the_requested_length_and_differ_between_calls` | Real OS CSPRNG length and non-constancy. | Replaced by `SystemDriver` random tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `an_allocation_the_host_cannot_make_is_memory_exhaustion_not_an_error` | Unsatisfiable random allocation maps to memory exhaustion. | Replaced by broker reservation + memory-exhaustion tests in `crates/vibra-host` (M2 step 20, **M4 step 32** `ATK-native-exhaustion-kind`). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `a_capturing_provider_keeps_standard_output_and_error_apart_in_call_order` | Capturing stream driver separates stdout and stderr. | Replaced by `SystemDriver` capturing stream tests in `crates/vibra-host` (M2 step 30). |
| `vibra-host-v1` | `crates/vibra-host-v1/tests/it/system_provider.rs` | `an_inheriting_provider_captures_nothing` | Inheriting stream driver captures empty buffers. | Replaced by `SystemDriver` inheriting stream tests in `crates/vibra-host` (M2 step 30). |

#### `vibra-ir-v1` (16 tests)

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition |
| --- | --- | --- | --- | --- |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/boundary.rs` | `codes_round_trip` | Four v1 `TrapCode` numbers round-trip (`DivisionByZero`, `UnobservableFunction`, etc.). | **Retired** (`06-runtime.md#traps`: only two defect traps exist; wire numbers tested by `misuse::a_traps_number_has_one_definition` in `crates/vibra-nexus-bridge/tests/it/misuse.rs`). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/external/vectors.rs` | `the_table_holds_the_examples_the_specification_gives` | Shared intrinsic vectors include chapter 06 examples. | Present test: `crates/vibra-ir/src/external/vectors.rs` (M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/external/vectors.rs` | `every_integer_type_is_sampled_at_each_of_its_boundaries` | Every integer width sampled at min/max/0/1/-1 boundaries. | Present test: `crates/vibra-ir/src/external/vectors.rs` (M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/external/vectors.rs` | `a_row_has_vectors_exactly_when_the_number_char_text_and_bytes_rows_own_it` | Vector coverage matches intrinsic registry families. | Present test: `crates/vibra-ir/tests/it/registry.rs` (M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/external/vectors/numbers.rs` | `the_hand_written_text_agrees_with_the_standard_debug_format_and_the_chapter` | Float text formatting vectors agree with chapter 06. | Present test: `crates/vibra-ir/src/external/vectors.rs` + `crates/vibra-native/src/number.rs`. |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/external/vectors/numbers.rs` | `total_order_by_sign_and_magnitude_is_the_standard_total_order` | IEEE-754 totalOrder agreement. | Present test: `external::vectors::tests::total_order_by_sign_and_magnitude_is_the_standard_total_order` in `crates/vibra-ir/src/external/vectors.rs`. |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/observed.rs` | `iterative_encoding_matches_the_recursive_layout` | Iterative v1 S-expression `ObservedValue` encoding matches recursive layout. | **Retired** (v1 S-expression encoding replaced by `@value.v2` brace VIBON; iterative `@value.v2` encoding tested in `crates/vibra-ir/tests/it/encode.rs`, M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/src/observed.rs` | `a_value_nested_a_million_levels_deep_encodes_and_drops_on_a_small_stack` | Deeply nested `ObservedValue` encodes/drops iteratively on small stack. | Present test: iterative encoding/drop tests in `crates/vibra-ir/tests/it/encode.rs` (M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/externals.rs` | `registry_contains_only_the_reviewed_operations` | v1 `vibra_v1` intrinsic table closedness. | Replaced by v2 compiler intrinsic registry tests in `crates/vibra-ir/tests/it/registry.rs` (M1 step 12, M2 step 02). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/externals.rs` | `registry_signatures_are_exact_and_backend_neutral` | v1 intrinsic signatures exact and backend-neutral. | Replaced by `crates/vibra-ir/tests/it/registry.rs` (M1 step 12). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/host_registry_snapshot.rs` | `the_registry_has_the_seventeen_rows_of_the_runtime_chapter` | v1 major-1 host registry has 17 rows. | Replaced by major-2 host registry snapshot tests in `crates/vibra-ir/tests/it/registry.rs` (M2 step 02). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/host_registry_snapshot.rs` | `every_row_has_the_signature_the_chapter_writes` | v1 major-1 host row signatures (without grant parameter). | **Retired** (major 1); major-2 signatures with grant parameter tested in `crates/vibra-ir/tests/it/registry.rs` (M2 step 02). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/host_registry_snapshot.rs` | `owners_are_the_module_and_root_that_declare_the_operation` | v1 module-path effect root ownership. | **Retired** (module-path effect roots replaced by operation interfaces, `03-effects.md`, M0 native contract §1.9; v2 owners tested in `crates/vibra-ir/tests/it/registry.rs`). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/host_registry_snapshot.rs` | `no_row_returns_never_and_every_filesystem_path_parameter_is_spelled_at` | v1 host rows never return `Never` and spell path param `at`. | Replaced by major-2 host registry tests in `crates/vibra-ir/tests/it/registry.rs` (M2 step 02). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/host_registry_snapshot.rs` | `the_error_enums_are_closed_and_have_the_declared_variants` | v1 kebab-case host error enums closed. | **Retired** (kebab-case v1 errors replaced by camelCase + 4 broker cases); v2 closed error enums tested in `crates/vibra-ir/tests/it/registry.rs` (M2 step 02). |
| `vibra-ir-v1` | `crates/vibra-ir-v1/tests/it/nominal_types.rs` | `observed_values_render_the_canonical_value_encoding` | v1 S-expression canonical value encoding. | **Retired** (replaced by `@value.v2`); v2 tested in `crates/vibra-ir/tests/it/encode.rs` (M1 step 12). |

#### `vibra-native-v1` (17 tests)

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition |
| --- | --- | --- | --- | --- |
| `vibra-native-v1` | `crates/vibra-native-v1/src/lib.rs` | `concat_and_append_keep_the_order_of_their_units` | `concat` and `append` preserve unit order. | Present test: `tests::concat_and_append_keep_the_order_of_their_units` in `crates/vibra-native/src/lib.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/src/lib.rs` | `a_slice_is_none_when_start_exceeds_end_or_end_exceeds_the_length` | Invalid slice bounds return `None`. | Present test: `tests::a_slice_is_none_when_start_exceeds_end_or_end_exceeds_the_length` in `crates/vibra-native/src/lib.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/src/lib.rs` | `compare_is_lexicographic_and_a_proper_prefix_is_less` | v1 native `compare` helper on sequences. | **Retired** (`06-runtime.md#native-implementations`: ordering on `Str`/`Bytes` is a Vibra `Ordered` implementation rather than a native row in v0.0.2; tested by `V2-TYPE-INTERFACE-str-*` and `V2-TYPE-INTERFACE-bytes-members`). |
| `vibra-native-v1` | `crates/vibra-native-v1/src/lib.rs` | `utf8_agrees_with_the_standard_library_on_every_scalar_and_on_ill_formed_input` | UTF-8 encode/decode agrees with `std::str`. | Present test: `tests::utf8_agrees_with_the_standard_library_on_every_scalar_and_on_ill_formed_input` in `crates/vibra-native/src/lib.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/src/number.rs` | `every_nan_is_written_as_nan_whatever_its_sign_and_payload` | All NaN bit patterns render as `"nan"`. | Present test: `number::tests::every_nan_is_written_as_nan_whatever_its_sign_and_payload` in `crates/vibra-native/src/number.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/src/number.rs` | `the_float_grammar_has_a_digit_before_the_point_and_a_fraction_or_exponent` | Float text parsing grammar rules. | Present test: `number::tests::the_float_grammar_has_a_digit_before_the_point_and_a_fraction_or_exponent` in `crates/vibra-native/src/number.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/src/number.rs` | `integer_text_follows_the_grammar_and_the_type_range` | Integer text parsing grammar and range bounds. | Present test: `number::tests::integer_text_follows_the_grammar_and_the_type_range` in `crates/vibra-native/src/number.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `a_row_measures_with_no_destination_and_fills_the_one_it_is_given` | Two-phase measure/fill protocol on arena natives. | Present test: `arena_natives::a_row_measures_with_no_destination_and_fills_the_one_it_is_given` in `crates/vibra-native/tests/it/arena_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `a_partial_row_measures_minus_one_when_it_has_no_object` | Partial native row signals absent output with `-1`. | Present test: `arena_natives::a_partial_row_measures_minus_one_when_it_has_no_object` in `crates/vibra-native/tests/it/arena_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `a_native_that_orders_answers_minus_one_zero_or_one` | v1 native ordering row return codes `-1/0/1`. | **Retired** (`06-runtime.md#native-implementations`: ordering native rows retired; `Ordered` implemented in stdlib). |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `building_an_array_takes_one_dup_for_each_reference_it_copies` | Building an `Array` dups each copied reference cell once. | Present test: `arena_natives::building_a_list_takes_one_dup_for_each_reference_it_copies` in `crates/vibra-native/tests/it/arena_natives.rs` (`Array` renamed `List`). |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `an_operand_that_is_not_an_object_of_the_row_is_a_fault_and_never_a_read` | Wrong object kind faults without reading memory. | Present test: `arena_natives::an_operand_that_is_not_an_object_of_the_row_is_a_fault_and_never_a_read` in `crates/vibra-native/tests/it/arena_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/arena_natives.rs` | `every_row_of_the_table_is_implemented` | Every `NATIVE_ROWS` entry is implemented by `arena::call`. | Present test: `arena_natives::every_row_of_the_table_is_implemented` in `crates/vibra-native/tests/it/arena_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/number_natives.rs` | `an_integer_is_read_from_its_cell_by_its_type` | Integer cell decoding across all 8 widths. | Present test: `number_natives::an_integer_is_read_from_its_cell_by_its_type` in `crates/vibra-native/tests/it/number_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/number_natives.rs` | `a_float_is_read_from_its_cell_and_a_nan_of_any_sign_and_payload_is_nan` | Float cell decoding and NaN canonicalization. | Present test: `number_natives::a_float_is_read_from_its_cell_and_a_nan_of_any_sign_and_payload_is_nan` in `crates/vibra-native/tests/it/number_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/number_natives.rs` | `parse_writes_the_cell_of_the_type_and_answers_a_status` | Number parsing writes cell and returns status code. | Present test: `number_natives::parse_writes_the_cell_of_the_type_and_answers_a_status` in `crates/vibra-native/tests/it/number_natives.rs`. |
| `vibra-native-v1` | `crates/vibra-native-v1/tests/it/number_natives.rs` | `a_destination_outside_the_memory_or_missing_is_a_fault_and_never_a_write` | Out-of-bounds destination faults without writing. | Present test: `number_natives::a_destination_outside_the_memory_or_missing_is_a_fault_and_never_a_write` in `crates/vibra-native/tests/it/number_natives.rs`. |

#### `vibra-syntax-v1` (18 tests)

All 18 tests of `vibra-syntax-v1` tested the retired v1 S-expression source and S-expression VIBON reader. In v0.0.2, `01-source-language.md` replaces S-expressions with keyword-led forms, typed closers, and brace VIBON, covered by `crates/vibra-syntax` and the 181-case `readerV2` conformance suite (M1 steps 03–07).

| Crate | File (at `c6d5012c`) | Test | What it asserted | Disposition |
| --- | --- | --- | --- | --- |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/src/reader.rs` | `warning_only_document_remains_accepted` | Warning-only reader document remains accepted. | **Retired** (v1 S-expression reader); v2 diagnostic acceptance tested in `crates/vibra-syntax` and `readerV2` corpus. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/data.rs` | `valid_literals_and_containers_decode_as_one_data_value` | v1 S-expression VIBON literals/containers decode. | **Retired** (v1 S-expression data); brace VIBON covered by `crates/vibra-syntax` + `V2-SRC-READER-vibon-*`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/data.rs` | `trailing_trivia_does_not_invalidate_a_data_root` | Trailing comments/whitespace allowed after data root. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-vibon-comment`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/data.rs` | `dicts_reject_duplicate_keys_and_decode_in_source_order` | Duplicate dict keys rejected; entries keep source order. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-data-duplicate-key`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/data.rs` | `deeply_nested_data_decodes_without_using_the_host_stack` | Iterative decoding of deeply nested VIBON data. | Replaced by `crates/vibra-syntax` + `crates/vibra-conformance/tests/it/deep_nesting.rs`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/data.rs` | `closed_data_grammar_rejects_symbols_applications_and_odd_shapes` | Closed v1 VIBON grammar rejects non-data forms. | **Retired** (v1 S-expression data); closed brace VIBON grammar covered by `V2-SRC-READER-vibon-*`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/literals.rs` | `valid_character_matrix_decodes_names_hex_and_astral_scalars` | Character literal escapes and astral scalars. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-character`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/literals.rs` | `strings_decode_every_supported_escape_without_changing_raw_spelling` | Lossless string lexing and escape decoding. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-string-escape`, `V2-SRC-READER-golden-escape`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/literals.rs` | `numeric_literals_keep_exact_digits_bodies_and_all_supported_suffixes` | Numeric literal lexing and suffixes. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-numeric-suffix`, `V2-SRC-READER-golden-exponent`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/literals.rs` | `booleans_void_and_numeric_candidates_are_classified_before_names` | Literal keyword precedence over identifiers. | Replaced by `crates/vibra-syntax` + `V2-SRC-EXPR-literals`, `V2-SRC-READER-vibon-literals`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/names.rs` | `valid_names_expose_category_value_segments_and_raw_spelling` | v1 name/atom segmentation and spelling. | **Retired** (v1 kebab-case names); v2 camelCase/PascalCase names covered by `crates/vibra-syntax` + `V2-SRC-DECL-use-plain`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/names.rs` | `malformed_names_report_complete_spans_and_keep_following_siblings` | Malformed name diagnostics and sibling recovery. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-name-invalid`, `V2-SRC-READER-recovery-then-valid`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/names.rs` | `literal_diagnostics_take_precedence_over_name_validation` | Invalid literal reported before name check. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-numeric-suffix`, `V2-SRC-READER-name-invalid`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/names.rs` | `data_documents_classify_symbols_labels_and_atoms` | v1 data token classification. | **Retired** (v1 S-expression data); brace VIBON covered by `V2-SRC-READER-vibon-identifier`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/reader.rs` | `lexer_preserves_utf8_tokens_trivia_and_half_open_byte_spans` | Lossless UTF-8 tokenization, trivia, and byte spans. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-comments-kept`, `V2-SRC-READER-crlf`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/reader.rs` | `parser_handles_deeply_nested_lists_without_recursive_construction` | Iterative parsing of deeply nested lists. | Replaced by `crates/vibra-syntax` + `crates/vibra-conformance/tests/it/deep_nesting.rs`. |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/reader.rs` | `empty_root_is_composite_and_has_no_leaf_text` | Empty document produces composite module CST node. | Replaced by `crates/vibra-syntax` reader unit tests (M1 step 03–04). |
| `vibra-syntax-v1` | `crates/vibra-syntax-v1/tests/it/reader.rs` | `extension_selects_mode_without_content_sniffing_or_fallback` | `.vib` vs `.vibon` mode dispatch by extension only. | Replaced by `crates/vibra-syntax` + `V2-SRC-READER-data-extension`. |

## The tail-await case, derived again

GPT-6.3-astra (high) · `m4/10-fix-rebase` · `1858c8765df44d14ba26126d5c92735374f4313b`

**Pass.** The rewritten case directly exposes both tail-await parents. Every field matches.

### Independent derivation

Inputs are [main.vib], [project.vibon], [world.vibon] and the [embedded manifest]. Line references use [01], [02], [03], [04], [05], [06] and [07].

The argument at index zero selects the existing directory `/notes` (04:504–518, 536–557, 06:1184–1189). The constant name `a.txt` passes `fs.validNames`, so the construction yields `ok` and the pattern on line 61 is irrefutable (03:527–546, 06:367–371, 02:1322–1323, 1391–1394, 1403–1409). The policy permits a read one level below the root with that suffix. The fake file holds UTF-8 `hello` (03:513–523, 559–562, 06:1029–1035, 1212–1235, 1405–1407, 1433–1439). Both invocations see `wanted = true`, return zero on `ok` and pass the `passed` guard. Substitution of `0u8` discharges the bare guard of `finished`. Its exit predicate accepts the candidate (02:1322–1333, 1362, 1379–1389).

#### Invocation order

| Ordinal | Parent | Start | Controlling sentence in [06-runtime.md] |
|---|---|---|---|
| 1 | absent | Recipe reads arguments | 1530–1531 puts startup reads first, each without a parent. |
| 2 | none, launcher | `main` | 1531–1532 gives the next invocation to the entry plan. No body awaited it. |
| 3, 6 | 2, 2 | `main` lines 63, 67 → `readOnce` | 172–180 makes construction inert and each await fresh. 1526–1533 counts starts even without events and assigns the awaiting body as parent. |
| 4, 7 | 3, 6 | `readOnce` line 50 → `readDirect` | 1526–1533 counts source procedures the same way. The initializer is non-tail under 239. |
| 5, 8 | 4, 7 | `readDirect` line 41 → host | 236–242, 250–254 require replacement. 1516–1517 assigns the ordinal of the body that performed the await. |

#### Field derivation

`D` is `{provider: @hostWorld.v2 version: "0.0.2"}`. For each declaration X below, `E(X)` is `{path: X seed: S(X)}` and `T(X)` is `{kind: @declared path: X seed: S(X) arguments: []}` using the full path. `OK(A,B,v)` is `{kind: @enum typeInfo: T(Result) variant: @ok payload: {value: v}}` with Result’s arguments set to `[A B]`. These encodings follow 06:694–717, 841–856. Event indices are zero-based. All ordinals, roots and span offsets are U64.

| Fields | Derived value | Rule |
|---|---|---|
| format, result, applicationCode, trap | `@targetRun.v2`, `@command.ok`, `0u8`, omitted | 07:914–921, 06:1752–1758, 05:487 |
| stdout, stderr | Each `{kind: @bytes values: []}`. No writes. | 07:917–918, 06:850 |
| startup | `[{binding: @args status: @released} {binding: @notes status: @released}]` with neither failure. Reverse release adds no event. | 04:536–545, 06:1725–1730, 07:923–926 |
| auditTrace.format, revision, target, drivers, policies, redaction | `@auditTrace.v2`, R, `@app`, `[D]`, `[H: P]`, `@none` since no profile applies | 06:1482–1488, 1655–1657 |
| Grant A | `{issuedBy: {kind: @binding leaf: @args} policy: "" rights: [E(EnvReadArgs)] root: 1u64}` | 04:462–466, 471–475, 499, 06:1553–1575 |
| Grant N | `{issuedBy: {kind: @binding leaf: @notes} policy: H rights: [E(DirReadText)] root: 2u64}`. Neither grant has limits. | 04:462–475, 494, 06:1553–1575 |
| events[0] | `kind @startup`, binding `@args`, provider `@host.env.args`, status `@acquired`, grant A, no failure | 04:555–557, 06:1496–1511 |
| events[1] | `kind @host`, invocation 1, phase `@startup`, op `"env.readArgs"`, driver D, grant A, args `[]`, no parent or source await origin. Result `OK({kind: @list arguments: [T(Str)]}, T(EnvError), {kind: @list values: ["/notes"]})` | 04:504–509, 06:990, 1184–1189, 1515–1524, 1538–1549 |
| events[2] | `kind @startup`, binding `@notes`, provider `@host.fs.directory`, status `@acquired`, grant N, no failure | 04:553–557, 06:1496–1511, 1687–1689 |
| events[3], events[4] | Each `kind @host`, (invocation, parent) respectively (5,4), (8,7), phase `@entry`, op `"fs.readText"`, driver D, origin O, grant N, args `[{kind: @wrapper typeInfo: T(RelativePath) value: {kind: @list values: ["a.txt"]}}]`, result `OK(T(Str), T(FsError), "hello")` | 06:984, 1515–1524, 1661–1665 |
| O | `{sourceId: "src/app/main.vib" start: 808u64 end: 840u64}`. The first 40 lines occupy 797 bytes. Skip 11 bytes of indentation and `return `, then take all 32 bytes of `await DirReadText.read(notes at)` through `)`. | 01:275–276, 04:315–316, 06:1538–1551, 07:585–587 |

#### SHA-256 preimages

Each digest below carries the `sha256:` prefix. Let F(x) be the big-endian U64 byte length followed by x. Strings use UTF-8. I used PowerShell and .NET SHA-256 independently of the executors.

**R** (05:659–681, 691–726, 04:152–179, 745–764) hashes `vibraWorkspaceRevisionV2`, NUL, big-endian U64 3, then the following triples in order, framing each component with F.

| Kind | Identifier | Bytes |
|---|---|---|
| project | project.vibon | 584 raw bytes |
| source | src/app/main.vib | 1,642 raw bytes |
| toolchain | @toolchain | 242 canonical bytes below |

The canonical manifest occupies 5,878 bytes. Its digest fills `stdlib` in the following record. The runtime world is excluded.

```vibon
{format: @toolchain.v2 version: "0.0.2" grammar: "sourceV2" checker: "staticV2" stdlib: "sha256:b0a01b9ed7965e19c20623df7700a40bbbfc397bcd89afbb80d432f9e27df3f7" drivers: "systemV2" policy: "scopePolicyV1" registry: {major: 2u32 minor: 0u32}}
```

**H** hashes just the 166 canonical bytes of P without a newline. The single rule and singleton action set are already normalized (03:469–496, 04:152–177).

```vibon
{format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: ".txt"}}}
```

**S(X)** hashes `vibraDeclarationIdentityV2`, NUL, then F of each of `std`, `0.0.2`, module atom including @, empty owner, kind atom, final name (02:164–182, 04:790–805).

| Input | Digest after prefix |
|---|---|
| R (2,634 bytes) | `d387f1b810159854a5cca825379fea93c77cc7de67668d735b7ed93a910cdc7d` |
| H | `7c5a3b882cc9519c712c1bc358509980e5278c00c8e146869f454cbaf61d2b2f` |
| @std.env.EnvReadArgs @interface | `c7078803dbb632d6b3d6092a5e49a96a44a0e6458e4c66066fb623c8b8932225` |
| @std.fs.DirReadText @interface | `8897f166e8e6cae760591755300dac9bfe1b910c81790ec00a4041396593e0e1` |
| @std.result.Result @type | `b138394632da413ed9cb78cdc2c9b874f324077f447ccd5f5c9e455a066af761` |
| @std.str.Str @type | `29dc059689d38a6e1e8b843c7c518b7bfe2d16d9f596ef242d758b9b970b1d8a` |
| @std.env.EnvError @type | `084f02af7bed4bd7416097401e712b15c2a20f8b881e306a6ca34fb7ce5b233a` |
| @std.fs.FsError @type | `3e8b6b5b4fbe27aed319b3a7f6a80a87a36fc79b644bc3c2f737c21e5f5bda41` |
| @std.fs.RelativePath @type | `bbbe2bb2ef56a95ab0c02d2ae05ee06e2d32c6aed9156b63cfc8eca39071b734` |

### Comparison

I expanded the derivation and compared it with [target-run.vibon] after recording the derivation. All 713 tokens matched in sequence ignoring layout, including every string and integer suffix.

| Lines | Fields compared | Verdict |
|---|---|---|
| 2–8 | format, result, applicationCode, both streams’ kind and values, both startup bindings and statuses, absent failures and trap | All match |
| 9–17 | trace format, revision, target, driver provider and version, policy key and every nested policy field, redaction, event order | All match |
| 18–24, 35–41 | Both startup kinds, bindings, providers, statuses, grants and omitted failures | All match |
| 25–34, 42–53, 54–65 | Each host kind, invocation, parent, phase, op, driver, origin and grant, including startup omissions and both complete spans | All match |
| 23, 31, 40, 50, 62 | Every issuedBy kind and leaf, policy, rights path and seed, omitted limits and root | All match |
| 32–33, 51–52, 63–64 | All args and results, including kinds, paths, seeds, type arguments, wrapper and list values, variants and payloads | All match |

### Four answers

**(a) Yes.** [The slice] covers the literals, variables, sequences, bindings, returns, single-case and wrapper patterns, fallback branches, list and declared constructions, direct functions, static equality, `u8.equal`, `fs.validNames`, procedure plans, plain and tail awaits, host member, guards and grant parameters. No outside form.

**(b) Yes, if replacement loses the awaiting ordinal.** Looking up the surviving caller gives `auditTrace.events[3].parent = 3u64` and `events[4].parent = 6u64` instead of 4 and 7 (lines 45 and 57). Reading a preserved ordinal later is indistinguishable. The case tests the recorded value.

**(c) Yes.** [case.toml:5], [step 06:149] and [I10:469] describe this chain accurately. Both awaits in main are ordinary. The tail await is inside readDirect. This exercises [Q14’s ruling] with a different placement from its example.

**(d) Yes.** `cargo test --locked --offline -p vibra-workspace --all-features --test it slice_fields` exited 0. Three passed, zero failed, 606 filtered out. [slice_fields.rs:35] includes this case. Lines 175–192, 218–424 and 501–574 check the revision, 16 seed occurrences, four policy hash occurrences and two empty policies. SHA-256 independently checks DirReadText and the policy. The execution tests at lines 675–713 run reads-twice. This command does not execute tail-await.

**Findings** — none.
