# Step 14: approvals

Kind: vertical. The `@approval.v2` document: captured into the snapshot as
`approval` revision records, decoded, and its state computed at every
command that takes a snapshot and on the path every test run takes, against
the entry's claim, the bindings' recipe identities, the pinned set (decided
by source kind), the selection, and the toolchain; the state of every
approval stated in the envelope as a fact; the one pin-admission function
that every command taking `--expect-approval` calls before anything and a
writer repeats on its result; the relation of a test run's selection
to the approved one; the computation of which approvals a staged snapshot
would void, which every plan reports. Writing one is step 20.
Depends on: 04, 08, 13.
Crates: `vibra-workspace`, `conformance/cases`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  as the batch leaves it (the `approval` record kind; the approval
  paragraph with the pinned set; the `@approval.v2` table; the
  `@toolchain.v2` table); [05 Versioned envelope and results](../../../../spec/05-tooling.md#versioned-envelope-and-results)
  (`approvals` with `state` and `causes`); [05 Command surface](../../../../spec/05-tooling.md#command-surface)
  (the `--expect-approval` bullet); [04 Schemas](../../../../spec/04-programs-and-packages.md#schemas);
  [04 Dependencies and lock](../../../../spec/04-programs-and-packages.md#dependencies-and-lock)
  (the lock is neither read nor required while every dependency is
  `@path`; a `@path` dependency is fingerprinted in every snapshot);
  [04 Test worlds and grants](../../../../spec/04-programs-and-packages.md#test-worlds-and-grants)
  (fixture data is source); [04 Targets](../../../../spec/04-programs-and-packages.md#targets)
  (a program may name the libraries of its own package);
  [07 Contract, effect and authority diagnostics](../../../../spec/07-diagnostics-and-conformance.md#contract-effect-and-authority-diagnostics)
  (`@grant.invalidBinding`, "unapproved"); [architecture](../architecture.md)
  "The principle", rows I12, I13, I14, I21, I26, I27;
  [questions](../spec-questions.md) Q6, Q7, Q9, Q10, Q11, Q40, Q43, Q49,
  Q59, Q61.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/snapshot.rs:466` | `pub fn revision_records` | the approval records join these |
| `crates/vibra-workspace/src/snapshot.rs:487` | `fn input_records(&self) -> Vec<RevisionRecord> {` | the records by kind the pinned set is decided from |
| `crates/vibra-workspace/src/revision.rs:26` | `pub enum RevisionKind` | `Project`, `Lock`, `Approval`, `Source`, `Dependency`, `Toolchain`: the kinds the rule names |
| `crates/vibra-workspace/src/project.rs:571` | `pub fn project_schema` | the model of a document schema |
| `crates/vibra-syntax/src/schema.rs:568` | `pub fn decode` | the typed decoder |
| `crates/vibra-workspace/src/binding.rs:264` | `pub fn check` | the binding check that yields the target's recipes and their identities |
| `crates/vibra-workspace/src/revision.rs:178` | `pub fn embedded_toolchain_record` | the toolchain digest |
| `crates/vibra-workspace/src/snapshot.rs:125` | `pub struct SourceUnit` | the units and their files: which are pinned |
| `crates/vibra-workspace/src/test_runner.rs:712` | `fn check_selection(` | the path every test run takes; the hook of step 02 follows it |
| `examples/gate/tests/main.vib:49` | `files: Dict(RelativePath Str)` | fixture data as a source constant of the `@tests` unit |

From steps 08 and 13: `identity::identities`. From step 04: the selector
atom. From step 02: the hooks `approval::capture`, `approval::state`,
`approval::pin::admit`, `admit_test_run`, and the envelope's and the test
run's `approvals` lists. Proposed: `approval::{Approval, approval_schema,
capture, pinned, state, voided, ApprovalStatus, State, Cause,
TestApproval, SelectionRelation, Voided}`; `approval::pin::{admit,
admit_result, Pinned}`.

## Files owned

- `crates/vibra-workspace/src/approval.rs`
- `crates/vibra-workspace/src/approval/pin.rs`
- `crates/vibra-workspace/tests/it/approval.rs`
- `crates/vibra-cli/tests/it/approval.rs`
- the case directories of the matrix below

## Ordered tasks

1. The schema of Q7 and its decoder; `Approval::identity()` is `sha256:`
   of the canonical bytes; `selection` is a list of selector atoms;
   `capture(tree)` lists, through the one `FileTree` of step 02 and through
   nothing else, so that the listing and each read are observations the
   commit replays (Q51), the entries of `approvals/` whose name ends
   `.vibon` and does not begin with `.`, in sorted order, and returns each
   as an `approval` record identified by its project-relative path; a file
   that is a link is `@project.ioError` at the document, a `.vibon` name
   that is not `<target>.vibon` for a target of the project is
   `@data.invalidValue` at the document, and every other entry is ignored.
   Invariant: the revision changes when an approval changes; capture writes
   nothing; `approval.rs` names no `std::fs` function.
2. `pinned(snapshot)`: the files an approval pins, as `{sourceId, digest}`
   sorted, decided by the kind of each record the snapshot read: every
   `Project`, `Dependency`, and `Lock` record, and every `Source` record of
   `@tests` and of a dependency unit; never a `Source` record of the root
   project's own targets, never an `Approval` record, never the `Toolchain`
   record. Invariant: one rule over `RevisionKind`, no list of paths; the
   digests are of the snapshot's bytes; a lock is pinned exactly when the
   snapshot read one.
3. `state(snapshot, check, identities)`, with the check and the identities
   optional: for each decoded approval, every cause that is independently
   known, in Q9's order, as the `causes` list: the target exists and its
   entry is `entry`; each `files[].digest` equals the file's bytes and the
   file set is `pinned(snapshot)` (cause `@file` with the source identity,
   one per file, known from the snapshot's bytes alone); each
   `bindings[].recipe` equals the recipe identity of the current plan, and
   no leaf of the plan is absent from the approval (cause `@binding` with
   the leaf, known from the project file's bytes alone); `claim` equals the
   entry's current claim (cause `@claim` with the entry, known only where
   the target was checked); each selector of `selection` names a declared
   test (cause `@selection` with the selector that names none, known from
   the test modules' names; a document that selects another declared test
   is another approval with another identity, current, and only a pin on the
   old identity sees the change); `toolchain` equals the embedded record's
   digest (cause `@toolchain`).
   The result is one `ApprovalStatus {target, identity, state, causes}` per
   approval: `@stale` with its causes when any is known, `@current` when
   every cause was decided and none fired, and `@unchecked` with no cause
   only when no cause is known and the one undecided cause, the claim,
   needs a check that was not run (a partial check that did not cover the
   target, a syntax-only `fmt`); it is the envelope's `approvals` list and
   raises no diagnostic. Invariant: digests are recomputed from the
   snapshot's bytes; a cause the bytes decide is never reported unchecked;
   a stale approval refuses nothing by itself; `state` is called by every
   command that takes a snapshot and by no other.
4. `pin::admit(expectations, found, target)`, the one decision, before a
   command does anything after its capture, every command given the pin
   included: with no pin, `Ok(None)`; with `--expect-approval D`, `D` must
   be among `found`, be `@current`, and be the approval of `target` when
   the command names one (`run TARGET`, `test` whose selector's module
   belongs to one target's acceptance) or in force for its own target
   otherwise; else one diagnostic, `@grant.invalidBinding` at the recipe
   when the causes hold `@binding`, related to the other causes, and
   `@project.staleApproval` related to each cause otherwise, with the
   related span the chapter gives each, and nothing else is reported or
   done. `pin::admit_result(pinned, after)`: the writer's second decision,
   on its staged result before its first move: `D` must be `@current`
   there, else `Err(@tool.actionDenied)` related to every cause. Invariant:
   an empty voiding list is never read as admission; the two functions are
   the only places that read `expectations.approval`; one fault gives one
   diagnostic.
5. `admit_test_run(snapshot, selector, expectations, states)`: `pin::admit`
   on the states of the runner's one check of every target and `@tests`,
   run once the snapshot is captured and before any test module is parsed,
   so a selected and a whole-suite run both state their approvals, a run
   that stops before its check states them as `check` does on the same
   tree, and both are refused under a stale or missing pin; for each
   approval, the relation of the run's selected set to the approval's
   `selection`: `@equal`, `@covers` (a superset), `@part` (a subset),
   `@other`. Invariant: the runner cannot run a test without this call.
6. `voided(before, after, check, identities)`: the approvals `@current` for
   the capture `before` that the staged snapshot `after` makes `@stale`,
   each with every known cause as the one `Cause` type of task 3 in Q9's
   order (`@file` with the source identity, `@binding` with the leaf,
   `@claim` with the entry, `@selection` with the selector atom,
   `@toolchain` with the digest), sorted by target: the `voids` every plan
   reports (Q10, Q49). With no check (an incomplete staged
   capture, Q45) it is `state` with the check absent, so the causes the
   bytes decide are kept. Invariant: `voided` is `state` run on the staged
   snapshot and nothing else, so a plan never reports a void that a `check`
   after applying it would not state.
7. The hooks of step 02 become real: capture, state, pin admission, and
   admit_test_run, with their lists joining every envelope and the run.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| an approval is stale when a pinned file or a pinned fact changes | a test module edited; a helper in another `@tests` module edited; a test module added; a test module removed; the project file edited (a comment too); a dependency's module edited; a dependency's project file edited; the lock edited where one is read; the entry's row; the entry's signature; a binding's policy; a binding's limits; a binding added; a selector that names no declared test; the toolchain; a walk fault in an approval or a dependency's project file, rendered at its true position; against: a body of the code under repair; a module of the code under repair added; a helper in a library target of the project's own package; the entry's result renamed |
| the pinned set is decided by kind | a project with `@path` dependencies only (no lock pinned); one with a Git dependency (the lock pinned); a first approval; a renewal; two targets; against: an approval record or the toolchain record in `files` (refused by the schema and never produced) |
| a stale approval is a fact, not a diagnostic, with every known cause | every command that takes a snapshot states it, a test run that stops before its check included; a byte cause under a partial check and under a syntax-only `fmt`; against: a pin, which makes it one diagnostic; a claim cause under a partial check that did not cover the target (unchecked) |
| the pin decides, once, before anything | the expected approval present and current; against: missing, replaced by a freshly written current one, stale, of another target than `run`'s; each also without the option |
| a test run is admitted | a selected run; the whole suite; against: either under a stale approval with the pin |
| `voided` is `state` on the staged snapshot | a staged change to a pinned file; to the entry's row; to a binding; against: a staged change to the code under repair (no void) |

## Test matrix

`workspaceCheck`, `staticV2`, unless stated. `A` is a tree of the release
program's shape, with its `@path` dependency, and `approvals/gate.vibon`
written by hand to match it. A `workspaceCheck` row that says "stated"
expects an accepted check with no diagnostic; the CLI host test
`ATK-approval-state-stated` runs every such tree and reads the envelope's
`approvals` for the state and cause the row names. A row that needs a
command-line option is a host test (`ATK-`) over the engine and the CLI.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-GRANT-approval-decode-example` | positive | the approval document of 05 decoded | round-trips to its canonical bytes; its identity is the SHA-256 of those bytes; `selection` holds atoms | 04 Schemas; 05: the `@approval.v2` example |
| `V2-GRANT-approval-decode-unknown-field` | negative | an approval with `signer: "x"` | `@data.invalidShape` at the field | 04 Schemas: "an unknown field" |
| `V2-GRANT-approval-decode-bad-format` | negative | `format: @approval.v1` | `@data.invalidValue` at `format` | 04 Schemas: "a `format` the reader does not implement" |
| `V2-GRANT-approval-round-trip` | positive | the same, laid out over several lines | identical canonical bytes | 07 Required coverage 15 |
| `V2-GRANT-approval-current` | positive | `A` | accepted, no diagnostic; stated `@current` with the document's identity | Q7, Q61 |
| `V2-GRANT-approval-absent-runs` | positive | `A` without `approvals/` | accepted; `approvals: []` | Q11 |
| `V2-GRANT-approval-stale-test` | positive | `A` with one byte changed in `tests/main.vib` | accepted, no diagnostic; stated `@stale`, `causes: [{kind: @file subject: "tests/main.vib"}]` | 05: the pinned set holds `@tests`; Q61: "a statement of fact and raises no diagnostic" |
| `V2-GRANT-approval-stale-helper` | positive | `A` with a helper `fn` of `tests/helpers.vib` changed, which no selected test names directly | stated `@stale` with that file as cause | 05: the `@tests` unit, whole |
| `V2-GRANT-approval-helper-in-own-target-not-pinned` | positive | `A` with a library target `@gateLib` of the project's own package that `tests/main.vib` imports; a helper `fn` in `src/gateLib/` changed | stated `@current`: the helper is code under repair, not pinned | 05: "a helper that lives in one of those targets is code under repair and is not protected even when a test imports it"; 04 Targets |
| `V2-GRANT-approval-stale-test-added` | positive | `A` with a new `tests/extra.vib` | stated `@stale`, cause the new file | 05: the pinned set is every `source` record of `@tests` |
| `V2-GRANT-approval-stale-fixture-constant` | positive | `A` with one byte of the `files` constant of `tests/main.vib` changed | stated `@stale` with the file as cause | 04: fixture data is a source constant |
| `V2-GRANT-approval-stale-project-file` | positive | `A` with a comment added to `project.vibon` | stated `@stale`, cause `project.vibon` | 05: the `project` record is pinned; Q7 |
| `V2-GRANT-approval-stale-dependency` | positive | `A` with a body of `gate-pure/src/gatePure/lines.vib` changed, then with its project file changed | stated `@stale` with that file as cause each time | 05: every `dependency` record and every `source` record of a dependency unit; Q7 |
| `V2-GRANT-approval-stale-claim` | positive | `A` with the entry's `performs` row changed | stated `@stale`, cause `{kind: @claim subject: <the entry>}` | 05: "An approval is stale when anything it pins changes" |
| `V2-GRANT-approval-stale-toolchain` | positive | `A` whose `toolchain` digest is another | stated `@stale`, cause `@toolchain` | 05: "the toolchain"; Q43 |
| `V2-GRANT-approval-unapproved-binding` | positive | `A` with the `@notes` policy's suffix changed | stated `@stale`, `causes: [{kind: @file subject: "project.vibon"}, {kind: @binding subject: "@notes.reader"}]`, both independently known, in Q9's order; under a pin (the ATK row below) one `@grant.invalidBinding` at the recipe, related to the file | 07: "a missing, extra, ill-typed, or unapproved grant binding"; Q9; Q61 |
| `V2-GRANT-approval-binding-added` | positive | `A` with a new leaf and parameter | stated `@stale`, `causes` with `@file` and `@binding` with the new leaf | the same |
| `V2-GRANT-approval-one-fault` | positive | `A` with the policy changed, which also changes the claim and the project file | `causes` lists `@file`, `@binding`, and `@claim`, each once; under a pin exactly one diagnostic, `@grant.invalidBinding` | 07: "One fault is reported once"; Q9 |
| `V2-GRANT-approval-body-edit-current` | positive | `A` with a body of `src/gate/tally.vib` changed | stated `@current`: the code under repair is not pinned | 05: "pinning every body would make repair impossible" |
| `V2-GRANT-approval-result-renamed-current` | positive | `A` with the entry's `returns code: ExitCode` renamed `returns status: ExitCode` | stated `@current`: no caller can name a result, so its name is in no claim, as a positional parameter's is not; a guard that names it would change the claim through `guards` | 05: "A result's name is in no claim" (step 14 report) |
| `V2-GRANT-approval-module-added-current` | positive | `A` with a new module under `src/gate/` | stated `@current` | 05: the modules of the project's own targets are not pinned |
| `V2-GRANT-approval-pinned-set-by-kind` | positive | `A` (dependencies all `@path`), with the host test reading `pinned(snapshot)` | the set is `project.vibon`, `gate-pure/project.vibon`, every module under `tests/` and under `gate-pure/`, and nothing else: no `src/gate/` module, no approval record, no toolchain record, no lock | 05: the pinned set by source kind; Q7 |
| `ATK-approval-lock-pinned-when-read` | positive | a tree with a `@git` dependency under `dep/` and a `project-lock.vibon` the capture reads; its approval | `pinned` holds the lock with its digest; one byte of the lock changed is stated `@stale` with the lock as cause; on `A`, which reads no lock, a `project-lock.vibon` dropped into the tree changes nothing | 04: "while every dependency is `@path`, `project-lock.vibon` is neither read nor required"; Q7: "pinned exactly when the snapshot reads it" |
| `ATK-approval-pinned-set-first-renewal-two-targets` | positive | the host test over `pinned` on `A` with no `approvals/`, then with `approvals/gate.vibon` present, then with a second binary target and `approvals/other.vibon` | the three sets are equal: an approval record never enters the set, so a first approval, a renewal, and a second target's approval pin the same files | Q7: "never an `approval` record, its own or another target's" |
| `V2-GRANT-approval-selection-missing` | positive | `A` whose `selection` names a test the module lacks | stated `@stale`, cause `@selection` | 05: "the selection" |
| `V2-GRANT-approval-two-targets-shared-tests` | positive | `A` with a second binary target and `approvals/other.vibon` over the same `@tests`; one test byte changed | two entries stated `@stale`, each with the file as cause; with no change both `@current` | 05: one document per target |
| `V2-GRANT-approval-case-collision` | negative | `A` with `tests/Main.vib` added beside `tests/main.vib` | the check fails at discovery with `@module.caseCollision`; `approvals: []` | 07: "two source paths that differ only by case" |
| `V2-GRANT-approval-wrong-target` | negative | `approvals/nope.vibon` | `@data.invalidValue` at the document's `target` | Q7 |
| `V2-GRANT-approval-ignored-entry` | positive | `A` with `approvals/.gate.vibon.vibra-publish` and `approvals/notes.txt` present | accepted; neither is a record | Q7: "every other entry is ignored" |
| `ATK-approval-decode-fault-position` | negative | `check` on the tree of `V2-GRANT-approval-decode-unknown-field` | the one `@data.invalidShape` in `approvals/gate.vibon` at offset 2122, rendered at line 27, column 3, from the document's own bytes, which the failed capture keeps | 07: a span's position is computed from its document; step 14 report |
| `ATK-approval-dependency-fault-position` | negative | `check` on `A` with `extra: 1u8` added as the sixth line of `gate-pure/project.vibon` | the one `@data.invalidShape` in `gate-pure/project.vibon`, rendered at line 6, column 3 | the same |
| `V2-RUNTIME-run-stale-approval-refused` | negative, `workspaceRun` | `A` with a stale test, run under a world with `--expect-approval` of the stale approval | `@command.diagnostics` with one `@project.staleApproval`, empty `startup`, no events | Q40; 05 Command payloads: a run whose check fails |
| `V2-RUNTIME-run-stale-approval-reported` | positive, `workspaceRun` | `A` with a stale test, run under a world without the option | the run proceeds; `approvals` states `@stale`; no diagnostic | Q10, Q11, Q61 |
| `ATK-approval-state-stated` | positive | the CLI over every `workspaceCheck` tree above that says "stated", with `check` | each envelope's `approvals` holds the state and cause the row names, and `diagnostics` holds no `@project.staleApproval` | Q61 |
| `ATK-approval-matrix` | positive | `check`, `check @gate` (partial), `test`, `run`, `approve @gate`, `eval`, `query @workspace`, `fmt tests/main.vib`, `lint`, `edit replace … ` (preview) on `A` with a stale approval of a second target whose cause is its claim; `test` on that tree with a test module that does not parse, and `test` and a selected `test` with a module past the nesting limit; and `help`, `reference grammar`, `query @type.mismatch`, a tree whose capture fails, a busy package | every command that takes a snapshot states both approvals; the partial check states the uncovered target's as `@unchecked`, since its one cause needs the check; a test run that stops before its check states both as `check` does on the same tree; the five that take no snapshot carry `approvals: []` with `workspaceRevision: null` | Q61: the matrix |
| `ATK-approval-test-parse-error-states` | positive | `test` on `A` with `tests/broken.vib` holding a string that reaches the end of the file, then `check` on the same tree | the run stops before its check with the two `@syntax.unmatchedDelimiter` and no item; its `approvals` equal `check`'s: `@stale`, cause `@file` `tests/broken.vib`; a selected run parses only its own module and does not stop | 05 "Tests and selection", 2; Q61 |
| `ATK-approval-test-limit-fault-states` | positive | `test` and a selected `test` on `A` with `src/gate/deep.vib` nested one level past the source nesting limit, then `check` on the same tree | each run stops before reading a test module with `@tool.limitExceeded` and no item; its `approvals` equal `check`'s: `@unchecked`, since no pinned byte changed and the claim needs the check the limit stops | 05 "Tests and selection", 2; Q61 |
| `ATK-approval-byte-cause-decides-unchecked` | positive | `A` with two targets, one pinned test byte changed; `check @other` (the partial check does not cover `@gate`), then `fmt notes.vibon` (syntax-only) | `@gate`'s approval is stated `@stale` with the cause `@file` by both commands, never `@unchecked`: the pinned digest is known from the bytes whatever was checked; with the byte restored and the entry's row changed instead, the partial check states `@unchecked` | Q61: "a cause the captured bytes decide … makes the approval `@stale` under a partial check and under a syntax-only `fmt` alike" |
| `ATK-approval-fmt-syntax-only-states` | positive | `fmt notes.vibon` on `A` current, then with a dependency module byte changed, then with the entry's claim changed | `@current`, then `@stale` with `@file`, then `@unchecked`: the syntax-only command states what the bytes decide and nothing a check would | Q61: "Say what syntax-only `fmt` states" |
| `ATK-approval-expected-current` | positive | `check --expect-approval <identity of A's approval>` on `A` | accepted; `approvals` states it `@current` | Q40 |
| `ATK-approval-expected-missing` | negative | the same option on `A` without `approvals/` | one `@project.staleApproval` with no location; `@command.diagnostics`; nothing else reported | Q40; Q9 |
| `ATK-approval-expected-replaced` | negative | the same option on `A` whose approval is a freshly written, current document of another selection | one `@project.staleApproval` at `format`; the fresh approval is stated but is not the pin | Q40: "a missing, replaced, or stale approval refuses the command before anything else" |
| `ATK-approval-expected-void` | negative | the same option on `A` with a stale test | one `@project.staleApproval`, the pin's, related to the file | Q40 |
| `ATK-approval-expected-binding` | negative | the same option on `A` with the `@notes` policy changed | one `@grant.invalidBinding` at the recipe and nothing else | Q9: a changed binding under a pin |
| `ATK-approval-expected-absent-without-option` | positive | `check`, `test`, `run` on `A` without `approvals/` and without the option; then with the replaced approval and without the option | each accepted; `approvals` is `[]`, then states the fresh document `@current` | Q11 |
| `ATK-approval-envelope-names-identity` | positive | `check`, `test`, `run` on `A` | each envelope's `approvals` is `[{target: "@gate", identity: "sha256:…", state: "@current", causes: []}]` with the identity equal to the file's SHA-256 | Q40 |
| `ATK-pin-run-target-mismatch` | negative | `A` with two binary targets `@gate` and `@other`, both approved and current; `run @other --expect-approval <@gate's identity>` | `@project.staleApproval`: `D` is not `@other`'s approval; `run @gate` with the same pin proceeds | Q40: "be the approval of the command's target" |
| `ATK-pin-empty-voids-not-admission` | negative | the host test calls `pin::admit` with a pin no approval has and an empty voiding list, then drives `fmt tests/main.vib --write --expect-approval <that digest>` | refused `@project.staleApproval`; nothing written; a hook that admits on an empty `voids` fails the test | Q40: "An empty list of voided approvals is never read as admission" |
| `ATK-run-pin-admits-snapshot` | positive | `run @gate --expect-approval D` on `A` where the program's `@logs` grant writes `logs/gate.log`, and separately a copy whose grant reaches `tests/fixture.txt` (a pinned file) | both runs are admitted and proceed; the envelope's `approvals` and `workspaceRevision` describe the starting snapshot; the human format says the program's effects followed its grants; a following `check` states the second copy's approval `@stale` | Q40: "the pin is admission of the snapshot the run starts from" |
| `ATK-test-selected-run-admitted` | negative | `test '@tests.main."…"' --expect-approval …` on `A` with a stale test | `@command.diagnostics` with the one `@project.staleApproval`; no item runs | 05: "Every selected test is checked before any runs"; Q40 |
| `ATK-test-whole-suite-admitted` | negative | `test --expect-approval …` with no selector on the same tree | the same refusal | the same |
| `ATK-test-stale-unpinned-runs` | positive | `test` on the same tree without the option | the items run; `approvals` states `@stale`; no diagnostic | Q10, Q11, Q61 |
| `ATK-test-selection-equal` | positive | `test` with the approval's one selector | `approvals[0].selection: "@equal"` | Q40 |
| `ATK-test-selection-covers` | positive | `test` with no selector on `A`, whose approval selects one of two tests | `"@covers"` | Q40 |
| `ATK-test-selection-part` | positive | an approval selecting two tests; `test` of one | `"@part"` | Q40 |
| `ATK-test-selection-other` | positive | `test` of a test the approval does not select | `"@other"` | Q40 |
| `ATK-approval-voided-matches-admit` | negative | the host test: `voided(before, staged)` for a staged tree of each voiding kind, compared with `state(staged)`; and with no check | one `voids` entry per approval `state` reports `@stale`, with the same `causes`; none for a staged change to the code under repair; with no check the `@file` and `@binding` causes stand and the `@claim` cause is absent; a hook that makes `voided` read the plan's paths instead fails the test | Q10, Q45, Q49; I13 |
| `ATK-approval-no-signature-is-data` | negative | the decoder given a document with a `signature` field | refused; the decoded type has no authority: the host test shows no function of `approval.rs` returns a grant or calls the broker | 06: "A world document describes inputs. It is not authority" |
| revision | positive | `A`, then with its approval changed | different revisions | 05: "Every admitted input contributes a record" |
| link | negative | `approvals/gate.vibon` a symbolic link | `@project.ioError` at the document | 04 Discovery: "A marker that is a symbolic link or junction is a project filesystem failure" |

## Diagnostics and schema changes

Codes: `@grant.invalidBinding` and `@project.staleApproval` (Q9, in the
registry since step 01), each only against a pin; `@data.invalidShape`,
`@data.invalidValue`, `@project.ioError`, `@module.caseCollision`. Schema:
`@approval.v2` (VIBON, no JSON form), decoded here for the first time, its
`selection` a list of atoms; the envelope's `approvals` (`{target, identity,
state, causes}`) and the test payload's `approvals` (Q40, Q61) are filled
for the first time.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. `revisions.ps1` must list `approvals/*.vibon` as
`approval` records; the step extends it only if step 09 has not.

## Stays unavailable

`approve`: no command presents or writes an approval until steps 18 and 20.

The Git half of `ATK-approval-lock-pinned-when-read`: no `@git` dependency
is captured in this release, so no lock is read. The half on `A`, a dropped
`project-lock.vibon` that changes nothing, is tested.

A test run that stops because the embedded standard library is defective:
the library is embedded and loaded once, so no tree or option makes it
fail. The run states its approvals before that return as before the
other two, so the rows above hold the rule.

## Excluded

The presentation and the writer (18, 20); the edit engine's use of `voided`
and `pin::admit_result` (17, 19).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] The report quotes `state`'s order of causes and its rule for
      `@unchecked`, `pinned`'s one match over `RevisionKind`,
      `pin::admit`'s three conditions, `voided`'s call of `state`, and
      `admit_test_run`'s call site, before the test modules are parsed.
- [ ] `git grep -n "expectations.approval" crates/vibra-workspace/src`
      shows `approval/pin.rs` only.
- [ ] The validation commands exit 0.
