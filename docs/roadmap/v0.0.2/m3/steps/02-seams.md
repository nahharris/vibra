# Step 02: seams

Kind: infrastructure. Every file two M3 steps would otherwise share gains
its seam here, before any feature lands: module files, dispatch arms that
answer unavailable, payload variants and schema files, hooks that record
nothing, the one `FileTree` the capture reads through with the record of
every observation it made, the acquisition loop of the coordination holds
around discovery, the pin admission and approval-state hooks, the query
dispatcher, the slot module, the operation table with a test of its
dispatch, case operations and manifest keys with the VIBON projection over
the tool's JSON domain, the output bound with its exhausted envelope and
the `fits` check, the choice hooks at the checker's dispatch and bound
sites. No observable behaviour changes except the `help`
inventory's `operations` of `eval`, `edit`, and `reference`, which the new
case operations fix, the envelope's `approvals` field, empty until step 14,
and three rules that live in files only this step owns: the reserved unit
name `workspace`, which the resolver of step 09 needs; the layout read
from the captured files, under which a directory that holds no module is no
part of the layout, which the write path of step 19 needs; and the rule
that a target root, and any directory walked beneath one, lies in no other
package's directory, which the locks of step 19 need (Q56).
Depends on: 01.
Crates: `vibra-workspace`, `vibra-types`, `vibra-syntax`, `vibra-fmt`,
`vibra-cli`, `vibra-schema`, `vibra-conformance`.

## Prerequisites

- Read: [architecture](../architecture.md) "The seams of step 02" and
  "Boundary types"; [05 Command surface](../../../../spec/05-tooling.md#command-surface);
  [05 Versioned envelope and results](../../../../spec/05-tooling.md#versioned-envelope-and-results);
  [07 Case operations and inputs](../../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs);
  [04 Discovery and the source snapshot](../../../../spec/04-programs-and-packages.md#discovery-and-the-source-snapshot)
  (the reserved unit names, the collision);
  [questions](../spec-questions.md) Q14, Q28, Q30, Q31, Q33, Q40, Q48,
  Q51, Q52, Q56, Q60.
- The M2 seams: [m2 step 01](../../m2/steps/01-seams.md) and
  [m2 step 04](../../m2/steps/04-checker-effects-seam.md), whose shape this
  step repeats.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-cli/src/lib.rs:124` | `fn execute` | gains one arm per new command |
| `crates/vibra-cli/src/inventory.rs:68` | `const UNSUPPORTED: Line` | `supported` becomes a read of the command module's constant |
| `crates/vibra-cli/src/inventory.rs:254` | `pub static OPERATION_PROFILES` | gains `eval` and `edit` beside the `reference` of step 01 |
| `crates/vibra-cli/src/args.rs:130` | `pub fn parse` | the operands and options of the new commands, the two expectations |
| `crates/vibra-cli/src/render.rs:313` | `pub fn emit` | the counting sink and the exhausted envelope |
| `crates/vibra-cli/src/check.rs:172` | `pub fn run` | passes the expectations to the engine |
| `crates/vibra-cli/src/run.rs:50` | `pub fn run` | the same |
| `crates/vibra-cli/src/test.rs:50` | `pub fn run` | the same |
| `crates/vibra-schema/src/envelope.rs:199` | `pub enum Payload` | one variant per new payload |
| `crates/vibra-schema/src/envelope.rs:217` | `pub struct Envelope` | the `approvals` field |
| `crates/vibra-schema/src/validate.rs:260` | `pub fn validate_command_result` | loads the payload schemas by `$ref` |
| `crates/vibra-conformance/src/profile.rs:150` | `pub enum ConformanceOperation` | `Eval`, `Edit` |
| `crates/vibra-conformance/src/standard.rs:192` | `pub fn standard_dispatcher` | registers the three stub handlers |
| `crates/vibra-conformance/src/manifest.rs:113` | `pub struct CaseInputs` | `subject`, `include`, `expand`, `arguments`, `operations` keys |
| `crates/vibra-conformance/src/manifest.rs:171` | `pub struct CaseExpectations` | `query`, `index`, `eval`, `edit` |
| `crates/vibra-workspace/src/snapshot.rs:167` | `pub fn capture` | runs the acquisition loop around discovery and calls `approval::capture`; reads every file through the `FileTree` |
| `crates/vibra-workspace/src/snapshot.rs:188` | `match fs::read(&candidate.canonical) {` | a read that goes through the `FileTree` afterwards |
| `crates/vibra-workspace/src/snapshot.rs:465` | `pub(crate) fn is_reserved_unit(name: &str) -> bool {` | gains `workspace` beside `tests` and `std` |
| `crates/vibra-workspace/src/snapshot.rs:867` | `fn collision_faults(` | reads its directories from the captured files: a directory with no module beneath it is none |
| `crates/vibra-workspace/src/discovery.rs:92` | `fs::read(marker)` | the root package's `project.vibon`: read inside the hold the loop takes on the known set |
| `crates/vibra-workspace/src/dependencies.rs:228` | `/// `@project.reservedUnitName` and `@project.duplicateName` among the names` | where discovery enforces the reserved names, through `is_reserved_unit` |
| `crates/vibra-workspace/src/dependencies.rs:367` | `fs::read(&marker)` | a dependency's project file: the set grows here and the loop restarts with the larger set |
| `crates/vibra-workspace/src/semantic.rs:85` | `pub fn check_snapshot` | calls `approval::pin::admit` first and `approval::state` after the check |
| `crates/vibra-workspace/src/test_runner.rs:516` | `let (check, diagnostics) = match check_selection(snapshot, selector, &modules) {` | the path every test run takes; calls `approval::admit_test_run` after it |
| `crates/vibra-types/src/check/expr.rs:591` | `pub(crate) struct BodyChecker` | one call into `facts` where an expression's type is final, with the dispatch inputs |
| `crates/vibra-types/src/check/expr/dispatch.rs:1041` | `fn contract_target(` | the selection site: the target function and its binders are final here, before the checker keeps only a reference and an instantiation; one `record_choice` call |
| `crates/vibra-types/src/check/expr/dispatch.rs:425` | `fn select_one(` | the conformance solver, whose `Found::One` with a `Selected` view the goal loop of `evidence` accepts; one `record_choice` call per accepted goal, in that loop |
| `crates/vibra-types/src/check/expr/dispatch.rs:1180` | `pub(super) fn resolve_bounds(` | where a bound's evidence is finalized; it calls `evidence`, so the hook in the goal loop covers it |
| `crates/vibra-types/src/check/mod.rs:74` | `pub struct CheckResult` | `facts()` and `checked_edges()` return the empty tables; `finish_body` is called where a body's checking ends |
| `crates/vibra-conformance/tests/it/architecture_boundary.rs:23` | `const ARCHITECTURE` | the new arrow `vibra-workspace` → `vibra-fs-scope` |

Proposed: the modules listed under "Files owned", each empty or returning
its "not yet" value, with a doc comment naming the step that fills it.

## Files owned

- `crates/vibra-workspace/Cargo.toml`
- `crates/vibra-workspace/src/lib.rs`
- `crates/vibra-workspace/src/discovery.rs`
- `crates/vibra-workspace/src/dependencies.rs`
- `crates/vibra-workspace/src/snapshot.rs`
- `crates/vibra-workspace/src/tree.rs`
- `crates/vibra-workspace/src/semantic.rs`
- `crates/vibra-workspace/src/test_runner.rs`
- `crates/vibra-workspace/src/slot.rs`
- `crates/vibra-workspace/src/identity/mod.rs`
- `crates/vibra-workspace/src/identity/claim.rs`
- `crates/vibra-workspace/src/identity/witness.rs`
- `crates/vibra-workspace/src/approval.rs`
- `crates/vibra-workspace/src/approval/pin.rs`
- `crates/vibra-workspace/src/approve_write.rs`
- `crates/vibra-workspace/src/present.rs`
- `crates/vibra-workspace/src/eval.rs`
- `crates/vibra-workspace/src/query/mod.rs`
- `crates/vibra-workspace/src/query/subject.rs`
- `crates/vibra-workspace/src/query/structural.rs`
- `crates/vibra-workspace/src/query/semantic.rs`
- `crates/vibra-workspace/src/query/effects.rs`
- `crates/vibra-workspace/src/query/expansions.rs`
- `crates/vibra-workspace/src/query/index.rs`
- `crates/vibra-workspace/src/edit/mod.rs`
- `crates/vibra-workspace/src/edit/plan.rs`
- `crates/vibra-workspace/src/edit/staged.rs`
- `crates/vibra-workspace/src/edit/operations.rs`
- `crates/vibra-workspace/src/edit/coordination.rs`
- `crates/vibra-workspace/src/edit/apply.rs`
- `crates/vibra-workspace/src/edit/rename.rs`
- `crates/vibra-workspace/src/edit/imports.rs`
- `crates/vibra-workspace/src/edit/fix.rs`
- `crates/vibra-workspace/src/edit/lint.rs`
- `crates/vibra-workspace/tests/it/main.rs`
- `crates/vibra-types/src/check/facts.rs`
- `crates/vibra-types/src/check/mod.rs`
- `crates/vibra-types/src/check/expr.rs`
- `crates/vibra-types/src/check/expr/dispatch.rs`
- `crates/vibra-types/src/check/pattern.rs`
- `crates/vibra-types/src/check/declare.rs`
- `crates/vibra-types/src/check/tests.rs`
- `crates/vibra-syntax/src/lib.rs`
- `crates/vibra-syntax/src/position.rs`
- `crates/vibra-syntax/src/slot.rs`
- `crates/vibra-syntax/src/canonical.rs`
- `crates/vibra-syntax/tests/it/main.rs`
- `crates/vibra-fmt/src/lib.rs`
- `crates/vibra-fmt/src/fragment.rs`
- `crates/vibra-fmt/tests/it/main.rs`
- `crates/vibra-cli/src/lib.rs`
- `crates/vibra-cli/src/args.rs`
- `crates/vibra-cli/src/inventory.rs`
- `crates/vibra-cli/src/render.rs`
- `crates/vibra-cli/src/check.rs`
- `crates/vibra-cli/src/run.rs`
- `crates/vibra-cli/src/test.rs`
- `crates/vibra-cli/src/fmt.rs`
- `crates/vibra-cli/src/query.rs`
- `crates/vibra-cli/src/eval.rs`
- `crates/vibra-cli/src/edit/mod.rs`
- `crates/vibra-cli/src/edit/replace.rs`
- `crates/vibra-cli/src/edit/insert.rs`
- `crates/vibra-cli/src/edit/remove.rs`
- `crates/vibra-cli/src/edit/plan.rs`
- `crates/vibra-cli/src/edit/rename.rs`
- `crates/vibra-cli/src/edit/imports.rs`
- `crates/vibra-cli/src/edit/fix.rs`
- `crates/vibra-cli/src/edit/write.rs`
- `crates/vibra-cli/src/approve/mod.rs`
- `crates/vibra-cli/src/approve/write.rs`
- `crates/vibra-cli/src/lint.rs`
- `crates/vibra-cli/src/reference/mod.rs`
- `crates/vibra-cli/tests/it/main.rs`
- `crates/vibra-cli/tests/it/output_bound.rs`
- `crates/vibra-cli/tests/it/inventory.rs`
- `crates/vibra-cli/tests/it/unavailable.rs`
- `crates/vibra-schema/src/lib.rs`
- `crates/vibra-schema/src/envelope.rs`
- `crates/vibra-schema/src/validate.rs`
- `crates/vibra-schema/src/query_payload.rs`
- `crates/vibra-schema/src/eval_payload.rs`
- `crates/vibra-schema/src/edit_plan.rs`
- `crates/vibra-schema/src/approve_payload.rs`
- `crates/vibra-schema/src/lint_payload.rs`
- `crates/vibra-schema/src/reference_payload.rs`
- `crates/vibra-schema/src/index.rs`
- `crates/vibra-schema/schemas/v2/command-result.json`
- `crates/vibra-schema/schemas/v2/payloads/`
- `crates/vibra-schema/schemas/v2/query/`
- `crates/vibra-schema/tests/it/main.rs`
- `crates/vibra-schema/tests/it/command_result.rs`
- `crates/vibra-conformance/src/lib.rs`
- `crates/vibra-conformance/src/profile.rs`
- `crates/vibra-conformance/src/standard.rs`
- `crates/vibra-conformance/src/manifest.rs`
- `crates/vibra-conformance/src/projection.rs`
- `crates/vibra-conformance/src/query.rs`
- `crates/vibra-conformance/src/eval.rs`
- `crates/vibra-conformance/src/edit.rs`
- `crates/vibra-conformance/tests/it/main.rs`
- `crates/vibra-conformance/tests/it/manifest.rs`
- `crates/vibra-conformance/tests/it/projection.rs`
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`

## Ordered tasks

1. `vibra-workspace`: add the dependency `vibra-fs-scope`, the `mod` lines
   and the `pub use` of the boundary types' names as empty modules;
   `tree.rs` with the trait `FileTree` (`read`, `list`, `kind`,
   `observations`) and its one real implementation over the filesystem,
   which records every observation it makes (the digest of each file read,
   each directory listing, each kind asked, each path found absent) for the
   replay of [Q51](../spec-questions.md#q51-the-observations-a-capture-records-and-the-commit-replays);
   `discovery.rs`, `dependencies.rs`, and `snapshot.rs` take a
   `&dyn FileTree` and read through it and through nothing else, so a
   capture over another implementation (step 17's staged tree) sees exactly
   what this one sees; `capture` takes a `Mode` (`Shared`, `Exclusive`) and
   runs the acquisition loop of
   [Q56](../spec-questions.md#q56-the-coordination-file): `coordination::acquire(root, &known, mode)`
   before any read of the packages known so far (the invoked root), then
   discovery, and when discovery names a package not held (a `@path`
   dependency) `coordination::release` and the loop again with the larger
   set, at most `ROUNDS` times, then the busy outcome; `capture` returns
   the `Hold` beside the snapshot and never releases it after its last read:
   the caller owns it (every reading command in `vibra-cli` releases it
   when its capture is complete, `run.rs` and `test.rs` before the program
   or the first item starts; `edit::apply` and `write_approval` release it
   after their last move, step 19), so step 02 releases nothing step 19
   needs; `acquire` and `release` are no-ops until step 19 and the loop
   therefore runs once. In `snapshot.rs` `is_reserved_unit`
   gains `workspace`, so a target or dependency of that name is
   `@project.reservedUnitName` where `tests` and `std` are, and
   `collision_faults` reads its directories from the captured module files,
   so a directory that holds no module beneath it is no part of the layout
   and collides with nothing ([Q52](../spec-questions.md#q52-directories-a-plan-creates));
   in `discovery.rs` and `snapshot.rs` a target root that lies at or beneath
   a directory inside the project root holding another `project.vibon` is
   `@project.invalidTargetRoot` at the `root` value, related to that marker
   at offset 0, decided by one `kind` observation per ancestor between the
   project root and the target root before any source directory is listed,
   and a `project.vibon` entry in a directory walked beneath a target root
   is the same fault, decided when that directory is listed (the batch's
   chapter 04 row; [Q56](../spec-questions.md#q56-the-coordination-file));
   the call `approval::capture(tree)`, which lists `approvals/` through the
   same `FileTree` and whose result (no record) joins the revision
   records, so no module reads the filesystem beside the tree; in
   `semantic.rs` `check_snapshot` takes an
   `Expectations {revision, approval}`, calls `approval::pin::admit(..)`
   first (no pin, no refusal) and `approval::state(..)` after the check (no
   approval found), whose list joins the envelope; in `test_runner.rs`,
   after `check_selection`, the call `approval::admit_test_run(..)` whose
   result (no refusal, an empty list) joins the run, and `TestRun` carries
   the list; `slot.rs` empty, for step 09. Invariant: `cargo test -p
   vibra-workspace` passes unchanged but for the two rows below; the
   revision of `examples/hello` is unchanged; `git grep "std::fs::read"
   crates/vibra-workspace/src` shows `tree.rs` only.
2. `vibra-types`: `check/facts.rs` with `Fact<T>`, `NodeFact`,
   `CheckedEdge`, `ChoiceInputs`, `BodyVerdict`, and the recording
   functions as no-ops:
   `record_expr(node, inputs)` where `inputs` carries the expected and
   observed types, the identity, and the dispatch inputs (contract, member,
   receiver, selection, destination) when the node is an application;
   `record_pattern`; `record_header`; `finish_body(declaration, verdict)`
   called from `check/mod.rs` where a body's checking ends with its final
   verdict; and `record_choice(site, inputs)`, called from two sites of
   `check/expr/dispatch.rs` where a choice becomes final and before the
   checker drops what it chose with: in `contract_target`, once the target
   function and its binders are resolved, with the application span, the
   receiver, every interface and member type argument, the view
   (`Selected` with its implementation index, `Evidence`, `Public`), and the
   chosen function (the selected implementation member, the default, or a
   generated member); and in the goal loop of `evidence`, for each
   `Found::One` whose view is `Selected`, with the application span, the
   goal's receiver, interface, and arguments, the implementation index, and
   its full assignment (the conformance). `CheckResult::facts()` and
   `checked_edges()` return the empty tables. Invariant: no checker test
   changes; the shared files make no fact decision of their own; the inputs
   of `record_choice` hold the full instantiation and the chosen identity,
   so step 12 rebuilds nothing from the four node hooks.
3. `vibra-syntax::position`, `vibra-syntax::slot`,
   `vibra-syntax::canonical`, and `vibra-fmt::fragment`: empty modules with
   their `mod` lines. `edit::apply` holds the stubs `apply`,
   `publish_source`, and `publish_approval`, each returning
   `Applied::Failed` with a diagnostic naming the step, so that steps 19
   and 18 never share a file; `edit::coordination` holds `acquire` and
   `release` as no-ops; `approve_write` holds a stub. `edit::mod` holds the
   operation table: one entry per operation kind (`replace`, `insert`,
   `remove`, `rename`, `imports`, `fix`, `format`) to a planner in the
   kind's own module, each answering unavailable until its step, so the
   conformance handler and the CLI dispatch through the table and no later
   step edits them; a host test drives every kind through the handler and
   through the CLI and sees each kind's unavailable answer, so the generic
   dispatch is proven before any planner exists.
4. `vibra-cli`: the command modules, each `pub const SUPPORTED: bool =
   false` and `pub fn run(&Invocation) -> Response` answering
   `@command.unavailable`; `edit/` has one module per subcommand
   (`replace`, `insert`, `remove`, `plan`, `rename`, `imports`, `fix`) and
   `write.rs` for the common `--write` path; `approve/` has
   `mod.rs` and `write.rs`; `reference/mod.rs`; the `execute` arms;
   `inventory::Line.supported` read from the modules; `OPERATION_PROFILES`
   with `("eval", "interpreterV2")` and `("edit", "toolingV2")`; `args.rs`
   parses the operands of every new command, the option
   `--expect-revision DIGEST` on every mutating command, and the option
   `--expect-approval DIGEST` on `check`, `test`, `run`, and every
   mutating command, each at most once, into `Invocation` with
   `expectations()`; `check.rs`, `run.rs`, `test.rs`, and `fmt.rs` pass
   the expectations to the engine and change nothing else; a well-formed
   line of an unavailable command stays unavailable whatever its operands
   hold. Invariant: `help` lists the same support as before, and `edit`,
   `eval`, and `reference` list their operations.
5. `render.rs`: `OUTPUT_LIMIT` (16 MiB), the limit name `outputBytes`, a
   counting sink in `emit`, and `Envelope::exhausted()`: the envelope with
   status `unknown`, result `@command.diagnostics`, one
   `@tool.limitExceeded` with no location, `limits.reached:
   ["outputBytes"]`, `complete: false`, and the payload's `exhausted()`
   form, which every `Payload` variant defines (every list empty, every
   program-derived string empty or `null`, the commit fields kept); and
   `render::fits(envelope)`, which renders into a counting sink that keeps
   nothing and says whether the bound holds, for the writers of step 19.
   Invariant: the exhausted form of every payload renders under 4 KiB.
6. `vibra-schema`: the `Payload` variants `Query`, `Eval`, `Edit`,
   `Approve`, `Lint`, `Reference`, each a `Box` of an empty struct in its
   module; the envelope field `approvals` (a list of
   `{target, identity, state, causes}`, `[]` until step 14); the
   command-result schema split so each payload is
   one file under `schemas/v2/payloads/`, referenced by `$ref`;
   `payloads/query.json` with one optional member per include and
   expansion, each a `$ref` to its own file under `schemas/v2/query/`,
   every member's schema an empty object until its step; the existing five
   payload tests pass byte for byte on their documents with `approvals: []`
   added.
7. `vibra-workspace::query::mod`: the dispatcher table from each include
   and expansion name to a `MemberFn` in the member's own module, each
   answering `{status: "unavailable", value: null}`; `query` resolves the
   subject (step 09 fills it) and walks the table.
8. `vibra-conformance`: `ConformanceOperation::{Eval, Edit}` with their
   profiles and `as_str`; `CaseInputs` gains `subject`, `include`,
   `expand`, `arguments`, `operations`; `CaseExpectations` gains `query`,
   `index`, `eval`, `edit`; `projection::to_vibon(json)`, the VIBON
   projection of a JSON document of the tool's domain as
   [Q30](../spec-questions.md#q30-the-query-case-inputs-expectation-comparison)
   and [Q60](../spec-questions.md#q60-the-domain-of-the-vibon-projection)
   define it (keys sorted canonically, the empty object the empty dict,
   integers written with no fraction and no exponent mapped by value within
   the safe range, anything else refused), and the comparison of a projected
   result with an expectation file as decoded values; the `query`, `eval`,
   and `edit` handlers registered and answering unavailable; the
   architecture table's new arrow.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| help unchanged | positive | `vibra --format json help` | the same `supported` flags as after step 01; `eval` lists `["eval"]` and `interpreterV2`, every `edit` subcommand lists `["edit"]` and `toolingV2`, `reference` lists `["reference"]` and `toolingV2` | 05 Command payloads: `CommandCapability` |
| unavailable operands not validated | positive | `vibra --format json query nonsense --include bogus` | `@command.unavailable`, exit 4, no diagnostic | 05 Command surface: "A well-formed line of such a command is unavailable whatever its operands hold" |
| expect-revision parsed | positive | `vibra --format json edit imports src/app/main.vib --expect-revision sha256:00` | `@command.unavailable` (the command is not yet supported); the option is accepted by the grammar | Q14 |
| expect-revision repeated | negative | the same with the option twice | `@command.invalidInput`, exit 2 | 05 Command surface: "a repeated single option … are invalid input" |
| expect-approval parsed | positive | `vibra --format json check --expect-approval sha256:00` | `@command.ok` or `@command.diagnostics` as without the option: no approval exists yet to compare, and the hook answers nothing until step 14 | Q40 |
| expect-approval on a read-only query | negative | `vibra --format json query @workspace --expect-approval sha256:00` | `@command.invalidInput`: the option belongs to `check`, `test`, `run`, and the mutating commands | 05 Command surface: "An unknown command or option … are invalid input" |
| approvals field present | positive | every envelope of the existing CLI tests | `approvals: []` and the envelope validates | Q40 |
| one file tree | positive | `git grep -n "std::fs::read\|read_dir\|metadata(" crates/vibra-workspace/src` | `tree.rs` only; a capture over a recording `FileTree` lists every observation it made: one digest per file read, the approval documents included, one listing per directory listed, one kind per kind asked, and the absence of `project-lock.vibon` | the architecture, "The seams of step 02"; Q51 |
| acquisition loop silent | positive | `check` on a tree with a `@path` dependency under a hook that records `coordination::acquire` and `release` | `acquire` with the root alone before the root's `project.vibon` is read; `release` and `acquire` with both packages when discovery names the dependency; one `release` by the command after `capture` returned the hold, none inside `capture` after its last read; every call a no-op | Q56 |
| `V2-PROJECT-target-root-under-nested-project` | negative, `workspaceCheck` | a project whose target root is `nested/src/lib` while `nested/project.vibon` exists | `@project.invalidTargetRoot` at the `root` value, related to `nested/project.vibon` at offset 0, before any source directory is listed; with `nested` declared as a `@path` dependency and the root's target rooted elsewhere, accepted | 04: "a target root MUST NOT lie at or beneath a directory inside the project root that holds another `project.vibon`"; Q56 |
| `V2-PROJECT-nested-marker-under-target-root` | negative, `workspaceCheck` | a project with target root `src/app` and a file `src/app/sub/project.vibon` | `@project.invalidTargetRoot` at the `root` value, related to `src/app/sub/project.vibon`, decided when `src/app/sub/` is listed; no source byte beneath it is read | 04: "A `project.vibon` found in a directory walked beneath a target root is the same fault" |
| `V2-PROJECT-reserved-unit-workspace` | negative, `workspaceCheck` | a project with a target named `workspace` | `@project.reservedUnitName` at the name, as for `tests` | 04: "named `tests`, `std`, or `workspace` is `@project.reservedUnitName`" |
| `V2-PROJECT-unit-named-workspaces-admitted` | positive, `workspaceCheck` | a project with a target named `workspaces` and a dependency named `workspaceTools` | accepted: only the exact name is reserved | the same |
| `V2-PROJECT-empty-directory-no-collision` | positive, `workspaceCheck` | `src/app/text.vib` beside an empty directory `src/app/text/` | accepted, no `@module.fileDirectoryCollision`; the revision equals the tree's without the directory; with `src/app/text/child.vib` added the collision is reported at `text.vib` | 04: "beside a directory `text/` that holds a module"; Q52 |
| `ATK-output-bound-oversized-scalar` | negative | a test hook makes `fmt` preview a `text` of 17 MiB | the exhausted envelope: status `unknown`, `@tool.limitExceeded`, `limits.reached: ["outputBytes"]`, `complete: false`, `text: null`, `written: false`; the document written is under the bound and validates | 05: "the tool emits the exhausted envelope instead … It never emits truncated JSON" |
| `ATK-output-bound-oversized-item` | negative | a test hook makes `check` render one diagnostic whose message is 17 MiB | the exhausted envelope with `diagnostics` holding the one `@tool.limitExceeded` only, `obligations: []` | the same |
| exhausted forms fit | positive | `Payload::exhausted()` of every variant, in an envelope with every scalar at its longest fixed value | each renders under 4 KiB and validates | Q28 |
| payload schemas by reference | positive | every envelope of the existing CLI tests | validates against the split schema exactly as before | 05 Versioned envelope and results |
| query members by reference | positive | a query payload with every member present as an empty object | validates against `payloads/query.json` through the `$ref`s | Q33 |
| manifest keys | positive | a `case.toml` with `operation = "query"`, `subject`, `include`, `expand`, `expect.query` | decodes; `operation = "eval"` with `arguments` decodes under `interpreterV2`; `operation = "edit"` with `operations = "ops.vibon"` decodes under `toolingV2` | 07 Case operations and inputs; Q30, Q31 |
| manifest: wrong profile | negative | `operation = "eval"` with `profile = "toolingV2"` | rejected | 07 Conformance profiles: "a case manifest that names any other is malformed" |
| projection | positive | a table of JSON documents: an object of identifiers, an object with a `sha256:` key, a nested array, `2`, `-1`, `true`, `null`, a string `"@fn"` | the record, the dict, the list, `2u64`, `-1i64`, `true`, `@null`, the string, each as Q30's table says; a record and a dict whose keys spell alike compare unequal | 07 Case operations and inputs: the projection |
| `ATK-projection-reordered-keys` | positive | two serializations of one object, `{"b": 1, "a": 2}` and `{"a": 2, "b": 1}`, as a record and as a dict | both project to the same value, keys sorted by their UTF-8 bytes | 07: "sorted by the UTF-8 bytes of their keys"; Q60 |
| `ATK-projection-boundary-numbers` | positive | `0`, `9007199254740991`, `-1`, `-9007199254740991`, and `1E0` spelled as JSON allows | `0u64`, `9007199254740991u64`, `-1i64`, `-9007199254740991i64`; `1E0` is refused as outside the lexical domain (a spelling the tool never emits) | 07: "written as an integer with no fraction and no exponent"; Q60 |
| `ATK-projection-empty-object` | positive | a `query` envelope with no `--expand`, whose `expansions` member is `{}`; and `{}` nested in a dict value | each `{}` projects to the empty dict `[:]`, never to a record; the expectation `expansions: [:]` compares equal | 07: "any other object a dict from `Str`, the empty object included"; Q60; 04: "`{}` is the empty tuple" |
| `ATK-projection-out-of-domain-refused` | negative | `1.5`, `1e3`, `9007199254740992`, `-9007199254740992`, `18446744073709551615` | each refused; the handler reports the case malformed and compares nothing | 07: "any other number is outside the domain and refused" |
| projection compares as values | positive | an expectation file laid out over several lines with a comment, against the projected result | equal | 07: "A projected expectation is compared as decoded values" |
| operation table dispatch | positive | every operation kind driven through the `edit` handler and the CLI's `edit` arms | each answers unavailable through the table; a kind removed from the table fails the test | the architecture, "The seams of step 02" |
| `fits` | positive | an envelope of 15 MiB, then one of 17 MiB | `true`, then `false`; nothing is written to the output | Q58 |
| handlers unavailable | positive | a `query` case run through the runner | reported unavailable, not passed | 07: "A missing conformance handler is an unavailable observation, not a passing one" |
| facts hooks are silent | positive | `cargo test -p vibra-types` | passes unchanged; `CheckResult::facts()` and `checked_edges()` of any check are empty; a hook that records the `record_choice` inputs sees, for one application whose implementation's bound rests on two more implementations, one call from `contract_target` and three from the goal loop, each with a full instantiation | architecture, "The seams of step 02" |
| approval hooks are silent | positive | `cargo test -p vibra-workspace -p vibra-cli` | passes unchanged; the `examples/hello` revision pin is unchanged; `TestRun`'s list is empty | the same |
| architecture arrow | positive | `architecture_boundary::workspace_matches_the_declared_architecture` | passes with `vibra-fs-scope` under `vibra-workspace`; removing the table row fails it | roadmap, "Architecture boundary" |

## Diagnostics and schema changes

Codes: none new. Schema: the command-result schema is restructured into one
file per payload under `schemas/v2/payloads/`, the query payload into one
file per member under `schemas/v2/query/`; the envelope gains `approvals`
(Q40); no document changes meaning. The six new payload schemas are empty
objects until their steps.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-types -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; the corpus counts are those of the tree before this
step plus the five `V2-PROJECT-` rows above.

## Stays unavailable

Every M3 command: `query`, `eval`, `approve`, `lint`, `reference`, every
`edit` subcommand. The `query`, `eval`, and `edit` case operations.

## Excluded

Every behaviour; this step makes room.

## Completion evidence

- [ ] `git diff --stat` names every file of "Files owned" and no other.
- [ ] `git grep -n "SUPPORTED" crates/vibra-cli/src` shows one constant per
      command module and one read in `inventory.rs`.
- [ ] `git grep -n "facts::" crates/vibra-types/src/check` shows exactly
      six call sites, in `expr.rs`, `pattern.rs`, `declare.rs`, `mod.rs`,
      and two in `expr/dispatch.rs` (`contract_target` and the goal loop
      of `evidence`).
- [ ] `git grep -n "admit_test_run\|coordination::acquire\|coordination::release"`
      under `crates/vibra-workspace/src` shows one call of the first after
      `check_selection` and the acquisition loop of `capture` as the only
      caller of the other two.
- [ ] `conformance/rules.tsv` has one `active` row per `V2-PROJECT-` case
      of this step.
- [ ] The validation commands exit 0, and the corpus counts are unchanged.
