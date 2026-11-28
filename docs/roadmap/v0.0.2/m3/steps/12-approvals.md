# Step 12: approvals

Kind: vertical. The `@approval.v2` document: captured into the snapshot as
`approval` revision records, decoded, and admitted at every `check` and on
the path every test run takes, against the entry's claim, the bindings'
recipe identities, every pinned file (every captured file except the
modules of the project's own targets), the selection, and the toolchain;
the document's identity; the pin `--expect-approval` checks against; what
is void and how it is reported; the approvals a result names and the
relation of a test run's selection to the approved one; the computation of
which approvals a staged snapshot would void, which every plan reports.
Writing one is step 18.
Depends on: 06, 11.
Crates: `vibra-workspace`, `conformance/cases`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  as the batch leaves it (the `approval` record kind; the approval
  paragraph; the `@approval.v2` table; the `@toolchain.v2` table);
  [04 Schemas](../../../../spec/04-programs-and-packages.md#schemas);
  [04 Dependencies and lock](../../../../spec/04-programs-and-packages.md#dependencies-and-lock)
  (the lock as the model of a project-level document; a `@path` dependency
  is fingerprinted in every snapshot);
  [04 Test worlds and grants](../../../../spec/04-programs-and-packages.md#test-worlds-and-grants)
  (fixture data is source);
  [07 Contract, effect and authority diagnostics](../../../../spec/07-diagnostics-and-conformance.md#contract-effect-and-authority-diagnostics)
  (`@grant.invalidBinding`, "unapproved"); [architecture](../architecture.md)
  "The principle", rows I12, I13, I14, I21, I26, I27;
  [questions](../spec-questions.md) Q6, Q7, Q9, Q10, Q11, Q40, Q43, Q49.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-workspace/src/snapshot.rs:300` | `pub fn revision_records` | the approval records join these |
| `crates/vibra-workspace/src/revision.rs:26` | `pub enum RevisionKind` | `Approval` exists |
| `crates/vibra-workspace/src/project.rs:568` | `pub fn project_schema` | the model of a document schema |
| `crates/vibra-syntax/src/schema.rs:510` | `pub fn decode` | the typed decoder |
| `crates/vibra-workspace/src/binding.rs:264` | `pub fn check` | the binding check that yields the target's recipes and their identities |
| `crates/vibra-workspace/src/revision.rs:178` | `pub fn embedded_toolchain_record` | the toolchain digest |
| `crates/vibra-workspace/src/snapshot.rs:110` | `pub struct SourceUnit` | the units and their files: which are pinned |
| `crates/vibra-workspace/src/test_runner.rs:665` | `fn check_selection(` | the path every test run takes; the hook of step 02 follows it |
| `examples/gate/tests/main.vib:49` | `files: Dict(RelativePath Str)` | fixture data as a source constant of the `@tests` unit |

From steps 06 and 11: `identity::identities`. From step 02: the hooks
`approval::capture`, `admit`, `admit_test_run`, and the envelope's and the
test run's `approvals` lists. Proposed: `approval::{Approval,
approval_schema, capture, admit, admit_test_run, voided, pinned,
ApprovalState, ApprovalInForce, TestApproval, SelectionRelation, Voided}`.

## Files owned

- `crates/vibra-workspace/src/approval.rs`
- `crates/vibra-workspace/tests/it/approval.rs`
- `crates/vibra-cli/tests/it/approval.rs`
- the case directories of the matrix below

## Ordered tasks

1. The schema of Q7 and its decoder; `Approval::identity()` is `sha256:`
   of the canonical bytes; `capture(root)` lists the entries of
   `approvals/` whose name ends `.vibon` and does not begin with `.`, in
   sorted order, and returns each as an `approval` record identified by
   its project-relative path; a file that is a link is `@project.ioError`
   at the document, a `.vibon` name that is not `<target>.vibon` for a
   target of the project is `@data.invalidValue` at the document, and
   every other entry is ignored. Invariant: the revision changes when an
   approval changes; capture writes nothing.
2. `pinned(snapshot)`: the files an approval pins, as `{sourceId, digest}`
   sorted: every file the snapshot captures except the modules of the
   root project's own targets: the modules of `@tests`, the project file,
   the lock when present, and every dependency's project file and modules.
   Invariant: one rule, no list; the digests are of the snapshot's bytes.
3. `admit(snapshot, check, identities, expectations)`, after the check.
   First the pin: with `expectations.approval` set, the approval with that
   identity must be in force (present, decoded, and current after the
   checks below), else one `@project.staleApproval` with the related span
   the chapter gives it and nothing else is reported. Then for each
   decoded approval, in this order, stopping at the first class that fires
   for one fault (Q9): the target exists and its entry is `entry`; each
   `bindings[].recipe` equals the recipe identity of the current plan,
   else `@grant.invalidBinding` at the recipe ("unapproved"), once per
   leaf, and a leaf of the plan absent from the approval likewise; each
   `files[].digest` equals the file's bytes and the file set is
   `pinned(snapshot)`, else `@project.staleApproval` related to the file;
   `selection` names tests that exist; `claim` equals the entry's current
   claim, else `@project.staleApproval` related to the entry; `toolchain`
   equals the embedded record's digest, else `@project.staleApproval`
   related to the field. The approvals that pass are the list in force,
   `{target, identity}` each, which the envelope carries. Invariant:
   digests are recomputed from the snapshot's bytes; a stale approval
   refuses nothing by itself, it is reported.
4. `admit_test_run(snapshot, selector, check, expectations)`: the same
   admission on the path that checks a selection, so a selected and a
   whole-suite run both report a stale approval and both are refused under
   a pin; for each approval in force, the relation of the run's selected
   set to the approval's `selection`: `@equal`, `@covers` (a superset),
   `@part` (a subset), `@other`. Invariant: the runner cannot run a test
   without this call.
5. `voided(before, after, identities)`: the approvals in force for the
   capture `before` that the staged snapshot `after` would void, each with
   its first cause in the order of task 3 (`@file` with the source
   identity, `@binding` with the leaf, `@claim` with the entry), sorted by
   target: the `voids` every plan reports (Q10, Q49). Invariant: `voided`
   is `admit` run on the staged snapshot and nothing else, so a plan never
   reports a void that a `check` after applying it would not report.
6. The hooks of step 02 become real: capture, admit, and admit_test_run,
   with their diagnostics joining `check`'s and the run's.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| an approval is void when a pinned file or a pinned fact changes | a test module edited; a helper in another `@tests` module edited; a test module added; a test module removed; the project file edited (a comment too); a dependency's module edited; a dependency's project file edited; the lock edited; the entry's row; the entry's signature; a binding's policy; a binding's limits; a binding added; the selection; the toolchain; against: a body of the code under repair; a module of the code under repair added |
| the pin decides | the expected approval present and current; against: missing, replaced by a freshly written current one, void; each also without the option |
| a test run is admitted | a selected run; the whole suite; against: either under a stale approval, with and without the pin |
| `voided` is `admit` on the staged snapshot | a staged change to a pinned file; to the entry's row; to a binding; against: a staged change to the code under repair (no void) |

## Test matrix

`workspaceCheck`, `staticV2`, unless stated. `A` is a tree of the release
program's shape, with its `@path` dependency, and `approvals/gate.vibon`
written by hand to match it. A row that needs a command-line option is a
host test (`ATK-`) over the engine and the CLI.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-GRANT-approval-decode-example` | positive | the approval document of 05 decoded | round-trips to its canonical bytes; its identity is the SHA-256 of those bytes | 04 Schemas; 05: the `@approval.v2` example |
| `V2-GRANT-approval-decode-unknown-field` | negative | an approval with `signer: "x"` | `@data.invalidShape` at the field | 04 Schemas: "an unknown field" |
| `V2-GRANT-approval-decode-bad-format` | negative | `format: @approval.v1` | `@data.invalidValue` at `format` | 04 Schemas: "a `format` the reader does not implement" |
| `V2-GRANT-approval-round-trip` | positive | the same, laid out over several lines | identical canonical bytes | 07 Required coverage 15 |
| `V2-GRANT-approval-current` | positive | `A` | accepted, no diagnostic; the check's approvals in force name `@gate` and the document's identity | Q7, Q40 |
| `V2-GRANT-approval-absent-runs` | positive | `A` without `approvals/` | accepted; no approval in force | Q11 |
| `V2-GRANT-approval-stale-test` | negative | `A` with one byte changed in `tests/main.vib` | one `@project.staleApproval` at `format`, related to the file at offset 0 | 05: "It pins … the `@tests` unit" |
| `V2-GRANT-approval-stale-helper` | negative | `A` with a helper `fn` of `tests/helpers.vib` changed, which no selected test names directly | one `@project.staleApproval` related to that file | 05: the `@tests` unit, whole |
| `V2-GRANT-approval-stale-test-added` | negative | `A` with a new `tests/extra.vib` | one `@project.staleApproval` | 05: "every file the snapshot captures except the modules of the project's own targets" |
| `V2-GRANT-approval-stale-fixture-constant` | negative | `A` with one byte of the `files` constant of `tests/main.vib` changed | one `@project.staleApproval` related to the file | 04: fixture data is a source constant |
| `V2-GRANT-approval-stale-project-file` | negative | `A` with a comment added to `project.vibon` | one `@project.staleApproval` related to `project.vibon` at offset 0 | 05: "the project file" is pinned; Q7 |
| `V2-GRANT-approval-stale-dependency` | negative | `A` with a body of `gate-pure/src/gatePure/lines.vib` changed, then with its project file changed | one `@project.staleApproval` related to that file each time | 05: "every dependency's files"; Q7 |
| `V2-GRANT-approval-stale-claim` | negative | `A` with the entry's `performs` row changed | one `@project.staleApproval`, related to the entry | 05: "An approval is void when anything it pins changes" |
| `V2-GRANT-approval-stale-selection` | negative | `A` whose `selection` names another valid test of the module | one `@project.staleApproval` related to the `selection` entry; the document's identity differs from the registered one | 05: "the selection" |
| `V2-GRANT-approval-stale-toolchain` | negative | `A` whose `toolchain` digest is another | one `@project.staleApproval`, related to the `toolchain` field | 05: "the toolchain"; Q43 |
| `V2-GRANT-approval-unapproved-binding` | negative | `A` with the `@notes` policy's suffix changed | one `@grant.invalidBinding` at the recipe; no `@project.staleApproval`, although the project file's digest changed too | 07: "a missing, extra, ill-typed, or unapproved grant binding"; Q9 |
| `V2-GRANT-approval-binding-added` | negative | `A` with a new leaf and parameter | one `@grant.invalidBinding` at the new recipe | the same |
| `V2-GRANT-approval-one-fault` | negative | `A` with the policy changed, which also changes the claim and the project file | exactly one diagnostic | 07: "One fault is reported once" |
| `V2-GRANT-approval-body-edit-current` | positive | `A` with a body of `src/gate/tally.vib` changed | accepted: the code under repair is not pinned | 05: "pinning every body would make repair impossible" |
| `V2-GRANT-approval-module-added-current` | positive | `A` with a new module under `src/gate/` | accepted | 05: the modules of the project's own targets are not pinned |
| `V2-GRANT-approval-selection-missing` | negative | `A` whose `selection` names a test the module lacks | one `@project.staleApproval` related to the `selection` entry | 05: "the selection" |
| `V2-GRANT-approval-two-targets-shared-tests` | negative | `A` with a second binary target and `approvals/other.vibon` over the same `@tests`; one test byte changed | two `@project.staleApproval`, one per approval, each related to the file; with no change both are in force | 05: one document per target; 07: "One fault is reported once" |
| `V2-GRANT-approval-case-collision` | negative | `A` with `tests/Main.vib` added beside `tests/main.vib` | the check fails at discovery with `@module.caseCollision`; no approval is admitted | 07: "two source paths that differ only by case" |
| `V2-GRANT-approval-wrong-target` | negative | `approvals/nope.vibon` | `@data.invalidValue` at the document's `target` | Q7 |
| `V2-GRANT-approval-ignored-entry` | positive | `A` with `approvals/.gate.vibon.vibra-publish` and `approvals/notes.txt` present | accepted; neither is a record | Q7: "every other entry is ignored" |
| `V2-RUNTIME-run-stale-approval-refused` | negative, `workspaceRun` | `A` with a stale test, run under a world with `--expect-approval` of the stale approval | `@command.diagnostics`, empty `startup`, no events | Q40; 05 Command payloads: a run whose check fails |
| `V2-RUNTIME-run-stale-approval-reported` | positive, `workspaceRun` | `A` with a stale test, run under a world without the option | the run proceeds; `@project.staleApproval` is in the envelope's diagnostics beside the run | Q10: an approval refuses nothing by itself; Q11 |
| `ATK-approval-expected-current` | positive | `check --expect-approval <identity of A's approval>` on `A` | accepted; `approvals` names it | Q40 |
| `ATK-approval-expected-missing` | negative | the same option on `A` without `approvals/` | one `@project.staleApproval` with no location; `@command.diagnostics`; nothing else reported | Q40; Q9 |
| `ATK-approval-expected-replaced` | negative | the same option on `A` whose approval is a freshly written, current document of another selection | one `@project.staleApproval` at `format`; the fresh approval is not in force for this command | Q40: "a missing, replaced, or void approval refuses the command before anything else" |
| `ATK-approval-expected-void` | negative | the same option on `A` with a stale test | one `@project.staleApproval`, the pin's, related to the file | Q40 |
| `ATK-approval-expected-absent-without-option` | positive | `check`, `test`, `run` on `A` without `approvals/` and without the option; then with the replaced approval and without the option | each accepted; `approvals` is `[]`, then names the fresh document | Q11 |
| `ATK-approval-envelope-names-identity` | positive | `check`, `test`, `run` on `A` | each envelope's `approvals` is `[{target: "@gate", identity: "sha256:…"}]` equal to the file's SHA-256 | Q40 |
| `ATK-test-selected-run-admitted` | negative | `test @tests.main::"…" --expect-approval …` on `A` with a stale test | `@command.diagnostics` with the one `@project.staleApproval`; no item runs | 05: "Every selected test is checked before any runs"; Q40 |
| `ATK-test-whole-suite-admitted` | negative | `test --expect-approval …` with no selector on the same tree | the same refusal | the same |
| `ATK-test-stale-unpinned-runs` | positive | `test` on the same tree without the option | the items run; `@project.staleApproval` is in `diagnostics`; `approvals` is `[]` | Q10, Q11 |
| `ATK-test-selection-equal` | positive | `test` with the approval's one selector | `approvals[0].selection: "@equal"` | Q40 |
| `ATK-test-selection-covers` | positive | `test` with no selector on `A`, whose approval selects one of two tests | `"@covers"` | Q40 |
| `ATK-test-selection-part` | positive | an approval selecting two tests; `test` of one | `"@part"` | Q40 |
| `ATK-test-selection-other` | positive | `test` of a test the approval does not select | `"@other"` | Q40 |
| `ATK-approval-voided-matches-admit` | negative | the host test: `voided(before, staged)` for a staged tree of each voiding kind, compared with `admit(staged)`'s diagnostics | one `voids` entry per approval `admit` reports stale or unapproved, with the same first cause; none for a staged change to the code under repair; a hook that makes `voided` read the plan's paths instead fails the test | Q10, Q49; I13 |
| `ATK-approval-no-signature-is-data` | negative | the decoder given a document with a `signature` field | refused; the decoded type has no authority: the host test shows no function of `approval.rs` returns a grant or calls the broker | 06: "A world document describes inputs. It is not authority" |
| revision | positive | `A`, then with its approval changed | different revisions | 05: "Every admitted input contributes a record" |
| link | negative | `approvals/gate.vibon` a symbolic link | `@project.ioError` at the document | 04 Discovery: "A marker that is a symbolic link or junction is a project filesystem failure" |

## Diagnostics and schema changes

Codes: `@grant.invalidBinding`, `@project.staleApproval` (Q9, in the
registry since step 01), `@data.invalidShape`, `@data.invalidValue`,
`@project.ioError`, `@module.caseCollision`. Schema: `@approval.v2` (VIBON,
no JSON form), decoded here for the first time; the envelope's `approvals`
and the test payload's `approvals` (Q40) are filled for the first time.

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
`approval` records; the step extends it only if step 07 has not.

## Stays unavailable

`approve`: no command presents or writes an approval until steps 16 and 18.

## Excluded

The presentation and the writer (16, 18); the edit engine's use of `voided`
(15, 17).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] Every row of "Positions" has its case; the report maps each.
- [ ] The report quotes `admit`'s order of checks, `pinned`'s one rule,
      `voided`'s call of `admit`, and `admit_test_run`'s call site after
      `check_selection`.
- [ ] The validation commands exit 0.
