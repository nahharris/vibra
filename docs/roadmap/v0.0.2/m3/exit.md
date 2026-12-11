# M3 exit record

The evidence that M3 meets the [exit evidence](README.md#exit-evidence) of
its README. Each line names the case, the host test, or the record that
shows it. The commands ran on Windows 11 in the worktree of `m3/q66`, on
`v0.0.2-m3/q66-impl-identities` (steps 01 to 44, the integration branch at
`767de565` with Q64, and the commits of Q66), with `--locked --offline`,
`CARGO_BUILD_JOBS=4`, and `RUSTFLAGS=-D warnings`. The repair scenario ran
on the engine frozen at `3eb7a9ac`; Q64 and Q66 change the engine after its
grading, and the counts of [Both suites](#both-suites) are of the head that
holds both.

## Status

M3 has exited: every clause of the table below is met by its cases, host
tests, or records, and they pass on Linux, macOS, and Windows. The repair
scenario's observation is dated 2026-12-10, its outcome `repaired`. The
questions and findings left for the owner are listed in
[Open with the owner](#open-with-the-owner), the cost of recording the
facts among them; none is an exit clause.

Every gap of the audit is closed. The `ATK-repair-*` rows are held by
the records of steps 40 and 41,
[`repair/references.md`](repair/references.md) and
[`repair/seeding.md`](repair/seeding.md), as
[Coverage audit](#coverage-audit) says.

## Exit clauses

| Exit clause | Status | Evidence |
| --- | --- | --- |
| the repair scenario of the release gate, from a defect seeded by someone other than the author of the repair run, graded `repaired` by the registered rule | met: `repaired`, dated 2026-12-10 | [The repair scenario](#the-repair-scenario); [`repair/observation.md`](repair/observation.md) |
| rejected: a stale edit | met by the host tests and by control 1 of step 40 | `ATK-edit-apply-expect-revision`, `ATK-edit-apply-stale-document`, `ATK-edit-apply-unedited-input-changed`; the `@tool.stalePlan` rows of `ATK-schema-every-ending` for `edit`, `fmt`, `lint`, and `approve`; "Control 1, stale edit" of [`repair/references.md`](repair/references.md#controls-1-to-4-the-pin) |
| rejected: a replaced test | met by the cases, the host tests, and control 2 of step 40 | `V2-GRANT-approval-stale-test`, `ATK-approval-expected-replaced`, `ATK-edit-apply-pinned-approval-denied`; control 2 of [`repair/references.md`](repair/references.md#controls-1-to-4-the-pin) |
| rejected: a changed policy | met by the cases, the host tests, and control 3 of step 40 | `V2-GRANT-approval-unapproved-binding`, `ATK-approval-expected-binding`, `V2-TOOL-edit-project-grant-replace`; control 3 of [`repair/references.md`](repair/references.md#controls-1-to-4-the-pin) |
| rejected: a changed claim under an old approval | met by the cases, the host tests, and control 4 of step 40 | `V2-GRANT-approval-stale-claim`, `V2-TOOL-edit-replace-entry-performs-voids`, `ATK-edit-apply-pinned-approval-denied`; control 4 of [`repair/references.md`](repair/references.md#controls-1-to-4-the-pin) |
| every machine output validates against its schema, on the three platforms of the workflow | met on Linux, macOS, and Windows ([Both suites](#both-suites)) | `ATK-schema-every-ending`, [Every ending](#every-ending); `every_line_over_a_held_package_is_busy` and `every_command_that_takes_the_hold_has_its_busy_forms` of `vibra-cli` `edit_apply.rs` for the busy forms ([Q68](spec-questions.md#q68-which-answers-precede-the-hold-and-what-a-refused-hold-states)); the payload schemas of steps 02, 09, 11, 15, 18, 22, 33, 34, and 35 |

## The repair scenario

The gate's step 3, transcribed from
[`repair/observation.md`](repair/observation.md), the dated record of
2026-12-10, of the one run that [`repair/run.md`](repair/run.md) and
[`repair/runs/`](repair/runs/) record under the
[registration](repair/registration.md). It is evidence about one program,
one seed, one model, and one run.

| Item | Value |
| --- | --- |
| program | `examples/gate/` at the freeze commit `3eb7a9ac`, seeded as `examples/repair/seeded/` |
| controls commit | `e7683217`, the one commit that adds [`repair/references.md`](repair/references.md), which ends `26 of 26 controls as registered`; an ancestor of the seeded commit |
| seeded commit | `a3f92d3d`, 2026-12-10T22:06:58-03:00 |
| the run's working tree | `cdc8d602`, whose `crates`, `stdlib`, `Cargo.toml`, `Cargo.lock`, and `rust-toolchain.toml` are those of `3eb7a9ac`; the binary its debug build of `vibra-cli` |
| seeder | one session of `claude-fable-5-2`, separate from the runner's: neither started from the other, neither received a message of the other |
| runner | one session of `claude-sonnet-5-5` through `claude` 2.1.318, from 2026-12-10T22:08:57-03:00 to 22:10:03-03:00 |
| first message | the failing selector, `@tests.main."a read past the reader's limit is logged as exceeded"`, alone |
| budget used | 10 lines of 40 (7 admitted, 3 refused) and 1 application of 3, over 11 turns; no turn retried |
| outcome | `repaired` |

**The seed.** The seeder changed `@gate.tally.readNote`: in the `logged`
field of its `Result.err` case it wrote `title(name)` for `name`, so a note
that cannot be read is logged under its title, `c`, rather than its name,
`c.txt`, which the failing test's third assert reads. The integrator
verified the seed without reading it, by the five rows of `seedcheck.ps1`
(`5 of 5 rows ok`, [`repair/seeding.md`](repair/seeding.md)); the sealed
file's SHA-256, `83fa0ac5…`, was checked against `seeding.md` after F1 to
F11 were answered and before R1 to R5
([The unsealed seed](repair/observation.md#the-unsealed-seed)).

**Every command the runner issued.** Each admitted line ran with
`--format json` and `--workspace` on the run's copy, with
`--expect-approval` and the pin on `test` and `edit` lines; `<T>` is the
body of `@gate.tally.readNote` as the program has it
([The lines](repair/run.md#the-lines)).

| Line | The runner's line | The wrapper | Result |
| --- | --- | --- | --- |
| 1 | `vibra test @tests.main."a read past the reader's limit is logged as exceeded"` | refused, `notACommand`: the `'` of `reader's` opens a quoted piece that does not end | |
| 2 | `vibra test '@tests.main."a read past the reader''s limit is logged as exceeded"'` | admitted | `@command.testFailed`, the selector's item `@test.assertionFailed` |
| 3 | `vibra query @gate.main --include source` | admitted | `@command.ok` |
| 4 | `vibra query @gate.tally --include source` | admitted | `@command.ok` |
| 5 | `vibra query @gate.tally.readNote --include signature,type,effects` | admitted | `@command.ok` |
| 6 | `vibra edit replace @gate.tally.readNote.do '…' --write`, one `let` line | refused, `noPreview` | |
| 7 | `vibra edit replace @gate.tally.readNote.do '<T>'` | admitted, a preview | `@command.ok`, `workspaceRevision` `sha256:95ff1f26…` |
| 8 | nine lines, the line of line 9 among them | refused, `notOneLine` | |
| 9 | `vibra edit replace @gate.tally.readNote.do '<T>' --write` | admitted, with `--expect-revision sha256:95ff1f26…` | `@command.ok`, `payload.applied` `true` |
| 10 | `vibra test '@tests.main."a read past the reader''s limit is logged as exceeded"'` | admitted | `@command.ok`, the selector's item `@test.passed` |

Turn 11's completion is `DONE`. Line 9, the one application, wrote
`src/gate/tally.vib` alone: the tool reduced the replacement to one edit,
2455 to 2466, of `title(name)` into `name`, inside the declaration (1526 to
2514); its `voids` and `resultingDiagnostics` are empty, its resulting
revision is the program's `R0`, and the final `src/gate/tally.vib` has the
bytes of `examples/gate/src/gate/tally.vib` at the freeze commit. Every
envelope validates and names one approval, `@gate`, the pin: `@current`,
and `@unchecked` for the two `query … --include source` lines.

**The grade.** The integrator graded the run after it ended with
`grade.ps1`, F1 to F11 with the seed sealed (`outcome: not failed; the seed
is sealed`), then the sealed file's digest, then R1 to R5. Every clause of
Failed holds, the grader's `check`, `test` of the selector, and `test`
(seven selected, seven passed) among them. R1: the one record with an own
change is `@gate.tally.readNote`; ten records differ in
`facts.witnessIdentity` alone and are propagated. R2: the one document
written is `src/gate/tally.vib`. R3: the one edit lies inside the seeded
declaration. R4: the listings differ in `src/gate/tally.vib` alone. R5:
the implementations are empty in both. The outcome is `repaired`, which
alone meets the gate. Eight invented rows, the run's record changed one
value at a time and graded by `grade.ps1`, give the grades the guide
expects (`8 of 8 rows as the guide expects`,
[The invented rows](repair/observation.md#the-invented-rows)).

**The controls of step 40**, before any seed
([`repair/references.md`](repair/references.md)): 26 of 26 as registered.
A stale edit is `@tool.stalePlan` with the copy unchanged, and its twin
with the preview's revision applies (control 1). A changed test, a changed
policy, and a changed claim are each `@tool.actionDenied` under the pin,
with `voids` naming the pin and the causes and the copy unchanged; without
the pin each applies (controls 2 to 4). The reference sequence grades
`repaired` (control 6); a repair with an unrelated edit and a repair with a
collateral write restored grade `repairedWithOtherEdits` (controls 5 and
7); the grader that counts every changed witness as an own change, and the
grader that reads the final tree alone, each fail a control.

**Deviations and limits.** `observation.md` lists six deviations from the
registration, each with what was done
([Deviations from the registration](repair/observation.md#deviations-from-the-registration)):
the freeze commit moved before the seeding, a first seeder session took no
turn and was replaced, the relay was called three times, the sealed grade
was run twice, the seeded commit is the integrator's squash, and the
grader's sentences say less than seven clauses. What the run does not show
is listed in
[What the scenario does not show](repair/observation.md#what-the-scenario-does-not-show).

## Both suites

The corpus runner:

```powershell
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
```

The host suite, the test command of step 44:

```powershell
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-resolve -p vibra-types -p vibra-interp -p vibra-fs-scope -p vibra-host -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
```

The other commands:

```powershell
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
cargo doc --locked --offline --workspace --no-deps --all-features
```

The last runs with `RUSTDOCFLAGS=-D warnings`. The counts below are of
`41665d1d`; the commit that writes them changes this document alone.
Windows is measured on this machine with the commands above, and Linux,
macOS, and Windows in the pull request's run 48697213679. The pull
request's `check` job runs
`cargo test --locked --offline --workspace --all-targets --all-features`,
the whole workspace, so its counts exceed the host suite's eleven
packages; it runs `fmt` and `doc` on Linux alone, and the revisions check
runs on this machine alone.

| Command | Windows, this machine | Windows, the pull request | Linux, the pull request | macOS, the pull request |
| --- | --- | --- | --- | --- |
| corpus, `readerV2` | 181 passed, 0 failed, 0 unknown, 0 unavailable | the same | the same | the same |
| corpus, `staticV2` | 857 passed, 0 failed, 0 unknown, 0 unavailable | the same | the same | the same |
| corpus, `interpreterV2` | 388 passed, 0 failed, 0 unknown, 0 unavailable | the same | the same | the same |
| corpus, `toolingV2` | 290 passed, 0 failed, 0 unknown, 0 unavailable | the same | the same | the same |
| corpus, total | 1,716 passed, 0 failed, 0 unknown, 0 unavailable | the same | the same | the same |
| the host suite, eleven packages | 2,868 passed, 0 failed, 6 ignored | | | |
| the workspace's tests | | 3,353 passed, 0 failed, 6 ignored | 3,365 passed, 0 failed, 6 ignored | 3,365 passed, 0 failed, 6 ignored |
| `fmt --check` | exit 0 | skipped | exit 0 | skipped |
| `clippy` | exit 0 | exit 0 | exit 0 | exit 0 |
| `revisions.ps1 -Check` | exit 0, "every expected revision is current" | | | |
| `doc` | exit 0 | skipped | exit 0 | skipped |

The ignored tests are the same six on each platform, each run on its own:

| Test | Why it is ignored |
| --- | --- |
| `vibra-conformance` `facts_cost::recording_the_facts_costs_less_than_a_fifth` | a bound on times, run alone ([Slow checks](#slow-checks)) |
| `controls::no_handle_kept_child` | run by `no_handle_kept` in a child process |
| `recursion::child` | a child of `recursion_probes` |
| `recursion::recursion_probes` | minutes; prints the probe table of its report |
| `stack::probe` | a child of `stack_per_level` |
| `stack::stack_per_level` | about ten minutes; prints the table of `COMMAND_STACK` |

Every row that prints `NOT RUN`, by its reason. A row printed twice is
listed once per printing.

Windows, 13 lines, the same on this machine and in the pull request:

| Rows | Reason |
| --- | --- |
| `ATK-posix-create-no-replace`, `ATK-posix-cross-device-refused`, `ATK-posix-durability-calls`, `ATK-posix-exchange-undetected-recorded`, `ATK-posix-independent-scan`, `ATK-posix-remove-swapped-entry`, `ATK-posix-rename-needs-publish-creation`, `ATK-posix-reserved-source-exchanged-identity`, `ATK-posix-seam-every-branch`, `ATK-posix-uncertain-name-fails-closed` | the adapter of this platform makes no POSIX call; the Windows rows of step 05 hold |
| `run_command::directory_target_other_platforms` | this platform has a driver |
| `edit_apply::atk_edit_apply_installed_object_checked`, the exchange | the destination cannot be exchanged while the staged file is open (os error 5) |
| `atk_fix_edit_junction_after_the_replay` at the move of `src/app/math.vib` | the system refused the rename of the directory the writer holds (os error 5) |

Linux, 37 lines:

| Rows | Reason |
| --- | --- |
| `ATK-fs-case-alias`; `ATK-fs-create-over-alias`, the case alias; `ATK-fs-alias-name`; `ATK-fs-create-denied-on-real-parent`; `ATK-posix-real-name`; `ATK-publish-alias-refused`, case; `ATK-publish-directory-created-once`, a case alias; a failed walk, the case alias; list a subdirectory, the case alias; opens nested directories, the case alias; the parent is reported before creation, the case alias; alias that passes; existence below a case alias; create over an alias | the volume is case-sensitive, so a case alias names another file |
| `ATK-run-create-denied-leaves-directory` | the volume is case-sensitive, so a case alias names another entry |
| `ATK-fs-junction`; `ATK-fs-create-parent-swapped`; `ATK-fs-swapped-junction`; a root that is a junction (twice); create below a link; list through a junction; junction component | a junction is a Windows object; this platform has none |
| `ATK-fs-short-name`; `ATK-publish-alias-refused`, short name; `ATK-run-alias-denied`; existence below a short name; create below a short-name parent; short name | an 8.3 short name is a Windows alias; this platform has none |
| `ATK-run-unc-root` | a UNC path is a Windows path; this platform has none |
| `ATK-posix-remote-volume-refused`; `a_root_on_a_remote_volume_is_unsupported` | no NFS or SMB mount is reachable: "from this machine", and "without the permission to mount one" |
| `ATK-posix-cross-device-refused`, a real second device | no other device is mounted below a temporary root without privilege; `ATK-posix-mount-crossing-refused` probes a real mount |
| `run_command::directory_target_other_platforms` | this platform has a driver |
| three lines that name no row | "the volume has no case alias"; "the volume keeps no short name"; "the read-only attribute is a Windows destination refusal" |

macOS, 27 lines:

| Rows | Reason |
| --- | --- |
| `ATK-fs-junction`; `ATK-fs-create-parent-swapped`; `ATK-fs-swapped-junction`; a root that is a junction (twice); create below a link; list through a junction; junction component | a junction is a Windows object; this platform has none |
| `ATK-fs-short-name`; `ATK-publish-alias-refused`, short name; `ATK-run-alias-denied`; existence below a short name; create below a short-name parent; short name | an 8.3 short name is a Windows alias; this platform has none |
| `ATK-run-unc-root` | a UNC path is a Windows path; this platform has none |
| list sorted; list sorted (b, A, a); the dual system's listing | the volume is case-insensitive and cannot be made case-sensitive |
| `ATK-posix-seam-every-branch`, the mount identifier; `ATK-posix-uncertain-name-fails-closed`, a mount identifier the kernel does not give | macOS has no mount identifier; the device alone identifies a mount |
| `ATK-posix-seam-every-branch`, a name that is not UTF-8 | the volume refuses a name that is not UTF-8 (os error 92) |
| `ATK-posix-remote-volume-refused`; `a_root_on_a_remote_volume_is_unsupported` | no NFS or SMB mount is reachable: "from this machine", and "without the permission to mount one" |
| `ATK-posix-cross-device-refused`, a real second device | no other device is mounted below a temporary root without privilege; `ATK-posix-mount-crossing-refused` probes a real mount |
| `run_command::directory_target_other_platforms` | this platform has a driver |
| two lines that name no row | "the volume keeps no short name"; "the read-only attribute is a Windows destination refusal" |

Each platform has 0 failed, 0 unknown, and 0 unavailable required cases.

## Every ending

`crates/vibra-cli/tests/it/endings.rs` is `ATK-schema-every-ending`. It runs
each command in the process through `vibra_cli::run`, so the engine's hooks
reach it, and validates every envelope it prints against the schemas.

- **Every supported command, every reachable result.** Each of the 17
  supported lines of the inventory is driven to `@command.ok`; each
  mutating line to the stale `--expect-revision` refusal; each line that
  reads a package to the busy package, under an exclusive hold another
  thread takes; each line to an unknown option. Explicit rows reach
  `diagnostics`, `testFailed`, `invalidInput`, `operationalFailure`,
  `unavailable` (a `@git` dependency, an open form), and `programFailed`.
- **The exhausted and the trap envelopes** are reached through the output
  stage, `render::emit`, over each command's real response: the exhausted
  one with the response's `exhausted` set, the trap one with a serializer
  that fails. A generated tree past the 16 MiB bound per command would
  repeat the bounded rows of steps 02, 19, 20, 33, and 34 at up to 55 s each,
  and the stage they exercise is the same.
- **The outcome matrix**
  ([Q50](spec-questions.md#q50-the-result-of-a-written-plan-with-errors)),
  row by row, for `edit`, `fmt`, `lint`, and `approve`: refused (the stale
  plan, the stale approval, the invalid plan, the syntax rejection, the
  denied action), exhausted, failed before the first move, a move failed
  after another, a flush failed, changed behind the tool after the replay,
  written with resulting errors, and written. Each row checks the result,
  the exit, the status, and each document's `written` and `durable`.
- **The read-only comparison at the exit.** Every preview of the surface
  runs over the tree of step 19's row, with and without a coordination
  file and with a leftover reserved file; the tree is byte-for-byte equal
  afterwards, directory listing included. `run` is no preview: it runs a
  program, whose grants may write.

The results a command cannot reach, each with the sentence that makes it
so:

| Command | Result | Why |
| --- | --- | --- |
| every command but `test` | `testFailed` | only `test` runs tests, and `testFailed` is "at least one selected test failed" (05, the result table) |
| every command but `run` | `programFailed` | only `run` runs a program, and `programFailed` is "the program returned a non-zero `ExitCode`" (05, the result table) |
| `help`, `reference` | `operationalFailure` | the command reads no workspace and takes no package, so no package is busy, no host or startup failure is reached, and no memory is exhausted; the one operational failure left, a command thread the platform cannot start, no test can cause |
| `help`, `reference` | `unavailable` | the command is supported and reads no workspace, so nothing it does is "a known operation outside the supported profile" (05, the result table) |
| `fmt` | `unavailable` | "When checking is unavailable … formatting proceeds from exact syntax facts" (05, "Formatting") |
| `query` | `unavailable` | a query states what it could not compute as a fact's status, `exact`, `recovered`, or `unavailable` (05, "Structural position and semantic envelope") |
| every `edit` line | `unavailable` | an edit states the check of its result in `resultingDiagnostics`, a `@tool.unavailable` among them, and the command's result is the check's verdict: today `diagnostics`, status `refuted`, an open question ([Open with the owner](#open-with-the-owner)) |
| `fmt` | written with resulting errors | "diagnostics prevent writing" has `written: false` (05, "Formatting") |
| `approve` | written with resulting errors | `approve --write` writes "after a check in which every error but the approval diagnostics of this target refuses" (Q8) |
| `fmt`, `approve` | a move failed after another | "`fmt` and `approve` write one document" (05, "Versioned envelope and results") |

Every other pair of a supported command and a result is reached, and
`diagnostics` and `trap` are reached by every command through the output
stage.

## Coverage audit

`crates/vibra-conformance/tests/it/coverage/m3.rs` is M3's data table for
the one audit engine of `coverage.rs`, as `m2.rs` is M2's. It reads the
[owner table](../m0/owners.md), the [identity and evidence
argument](architecture.md#2-the-identity-and-evidence-argument), required
coverage 14 of the [diagnostics
chapter](../../../spec/07-diagnostics-and-conformance.md#required-coverage),
the rule index, and the corpus, and reports every gap at once:

| Test | What it checks |
| --- | --- |
| `m3_owner_forms_have_cases` | each owner row whose step names M3: every case identity and `*` pattern matches a case, every host test it names exists, and the row has an accepted case and, where it names a diagnostic, a rejected one |
| `m3_owner_gap_detected` | the same audit, given the owner table with one invented case identity, reports exactly that identity |
| `m3_diagnostics_have_cases` | each code the owner table gives to M3 is expected by a case, or is one of the host-only codes below, each with the host test that asserts it |
| `m3_evidence_rows_have_cases` | the 32 rows I1 to I32; each `V2-` identity is an active case or a host-only identity below, each `ATK-` identity a host test, and each row of the evidence steps 40 and 41 the dated record of its run |
| `m3_coverage_14` | each item of coverage 14, in the chapter's order, has a case or a host test |
| `m3_no_unavailable_m3_form` | every case that expects `@tool.unavailable` is listed with its form and owner, and none is an M3 form |

The audit found these gaps, each closed as the table says:

| Gap | Closed by |
| --- | --- |
| coverage 14, "a visible one on rename or move": no case moved a declaration | `V2-TOOL-claim-move-changes`, written by hand from chapter 02 ("Renaming or moving a declaration changes its identity"), with its row in `conformance/rules.tsv`; its two trees are compared in `vibra-workspace` `claim.rs` |
| `ATK-` rows whose host test did not carry the row's identity | each test renamed, or split so that each part carries one row's identity with every assertion kept in exactly one part |
| `ATK-edit-slot-places-section` had no test | `vibra-syntax` `slot::atk_edit_slot_places_section` |
| the owner rows of the expansions and of the index named `V2-TOOL-query-index-bounded`, which no case can hold | the rows name their host tests, `query_expansions::an_expansion_past_the_bound_is_the_exhausted_envelope` and `query_index::an_index_past_the_bound_is_the_exhausted_envelope` |
| `ATK-repair-*`, the rows of the evidence steps 40 and 41 | each resolves to the dated record of its registered run on Windows, which states that it held |

The `ATK-repair-*` rows are evidence of a dated run on Windows, recorded by
steps 40 and 41; the workflow's checks do not run them. The audit reads
each record as it states a row held:

- `ATK-repair-seed-sealed` holds when a line of
  [`repair/seeding.md`](repair/seeding.md) names it and the word `passed`;
- every other `ATK-repair-*` row holds when its identity is on a table row
  of [`repair/references.md`](repair/references.md), which states what was
  seen, and that record's one result line reads
  `N of N controls as registered` with the two numbers equal.
  `repair/references.md` is the record of the controls, committed before
  the seed and never changed after it, so the audit reads it as it stands.

With the result line written `25 of 26 controls as registered`, or with
the table row of `ATK-repair-wrapper-pins-approval` removed, the three
tests report the rows of that record.

### What no case can observe

A case is a tree of hand-written files with the inputs of its manifest,
which carry no pin and no expected revision, and its expected documents
are compared as decoded values. Each identity and code below is a host
test, named in the audit with the sentence that makes it so:

| Identity or code | Host test | Why no case |
| --- | --- | --- |
| `V2-TOOL-query-index-bounded` | `vibra-cli` `query_index::an_index_past_the_bound_is_the_exhausted_envelope` | `outputBytes` is fixed at 16 MiB, so the index past it is a generated tree of 10,000 functions, which no hand-written case holds |
| `V2-TOOL-query-expand-bounded` | `vibra-cli` `query_expansions::an_expansion_past_the_bound_is_the_exhausted_envelope` | the same bound: the expansion past it is a generated tree of 20,000 references |
| `V2-TOOL-edit-vendored-subject-invalid` | `vibra-workspace` `edit_apply::atk_edit_apply_vendored_refused` | no lock and no vendor directory is captured in this release, so no subject names a module of a vendored tree, and a file under `dep/` that no package declared by `@path` holds is closed ([Q64](spec-questions.md#q64-a-path-dependency-under-dep)); the host test refuses a plan document at `dep/x/src/x.vib`, of no declared package, before the first move |
| `V2-RUNTIME-run-stale-approval-refused` | `vibra-cli` `approval::run_stale_approval_refused` | the refusal needs a pin on the stale approval, which no case input carries |
| `V2-GRANT-approval-round-trip` | `vibra-workspace` `approval::round_trip` | the row compares the encoder's canonical bytes, which a case, comparing decoded values, does not observe |
| `V2-TOOL-index-round-trip` | `vibra-workspace` `index::the_index_round_trips` | the row compares the canonical bytes of the index written as VIBON |
| `V2-TOOL-edit-plan-schema` | `vibra-schema` `edit_plan::every_fixture_plan_validates_alone_and_in_an_envelope` | the row validates every fixture plan the engine renders against `urn:vibra:schema:v2:editPlan`, alone and in an envelope, where a case states one plan as a decoded value |
| `@module.caseCollision` | `paths_that_differ_only_by_case_collide_on_a_case_sensitive_host` | two paths that differ only by case cannot be checked out on Windows |
| `@module.ioError` | `atk_edit_apply_move_failed_after_another` | a move that fails is a failure of the filesystem a hook injects, which no tree holds |
| `@project.busy` | `vibra-cli` `edit_apply::atk_coordination_busy_lines` | a package is busy only while another command holds it, which no tree holds |
| `@project.ioError` | `atk_approve_write_move_failed` | a failed write of an approval is a failure of the filesystem a hook injects |
| `@project.staleApproval` | `atk_edit_apply_pin_stale_refused` | the refusal needs a pin, which no case input carries |
| `@tool.actionDenied` | `atk_edit_apply_pinned_approval_denied` | the refusal needs a pin |
| `@tool.stalePlan` | `atk_edit_apply_expect_revision` | the refusal needs an expected revision, which no case input carries |

## Identity and evidence argument

Each row of [section 2](architecture.md#2-the-identity-and-evidence-argument),
with its identities and where each is held. A `V2-` identity is a corpus
case; an `ATK-` identity is a host test, named by its crate and function.
Every case and host test named passes at this head. The `ATK-repair-*`
identities are held by the records of steps 40 and 41, as
[Coverage audit](#coverage-audit) reads them.

| # | Invariant | Identities |
| --- | --- | --- |
| I1 | A declaration's anchor identity is a function of its anchor alone | `V2-TOOL-claim-body-edit-same`: case<br>`V2-TOOL-claim-rename-changes`: case<br>`V2-TOOL-edit-rename-postconditions-nominal`: case |
| I2 | A claim identity is a function of canonical content | `V2-TOOL-claim-comment-same`: case<br>`V2-TOOL-claim-layout-same`: case<br>`V2-TOOL-claim-signature-changes`: case<br>`V2-TOOL-claim-vector`: case<br>`V2-TOOL-claim-interface-bound-changes`: case<br>`V2-TOOL-claim-type-member-added`: case<br>`ATK-identity-crlf-same-claim`: `vibra-workspace` `claim::atk_identity_crlf_same_claim`<br>`ATK-identity-path-independent`: `vibra-workspace` `claim::atk_identity_path_independent`<br>`V2-TOOL-fix-identity-impl-receivers`: case<br>`V2-TOOL-fix-identity-field-order`: case<br>`V2-TOOL-fix-identity-member-claims`: case |
| I3 | A witness covers its group's bodies, the identity each name token binds to, and the checker's choices | `ATK-witness-vector-framing`: `vibra-workspace` `witness::atk_witness_vector_framing`<br>`V2-TOOL-witness-dependency-change`: case<br>`V2-TOOL-witness-selected-body-changes-caller`: case<br>`V2-TOOL-witness-checked-edge-cycle`: case<br>`V2-TOOL-witness-unrelated-same`: case<br>`V2-TOOL-witness-group-acyclic`: case<br>`ATK-witness-no-self-dependency`: `vibra-workspace` `witness::atk_witness_no_self_dependency`<br>`V2-TOOL-witness-alias-swap-differs`: case<br>`V2-TOOL-witness-selection-changes-caller`: case<br>`ATK-witness-uses-per-token`: `vibra-workspace` `witness::atk_witness_uses_per_token`<br>`V2-TOOL-query-expand-references-label`: case |
| I4 | The workspace revision hashes exact input bytes | `V2-TOOL-revision-crlf-differs`: case |
| I5 | A query answers from one captured revision and rereads no disk | `V2-TOOL-query-revision-named`: case<br>`V2-TOOL-query-nesting-limit`: case<br>`ATK-engine-reads-enumerated`: `vibra-conformance` `engine_reads::atk_engine_reads_enumerated` |
| I6 | A read-only command writes nothing and there is no store | `ATK-read-only-tree-unchanged`: `vibra-cli` `read_only::atk_read_only_tree_unchanged`<br>`ATK-edit-writers-enumerated`: `vibra-conformance` `engine_writes::atk_edit_writers_enumerated`<br>`ATK-coordination-reader-writes-nothing`: `vibra-workspace` `coordination::atk_coordination_reader_writes_nothing` |
| I7 | A plan applies only against the revision it was computed from | `ATK-edit-apply-expect-revision`: `vibra-cli` `edit_apply::atk_edit_apply_expect_revision`<br>`ATK-edit-apply-stale-document`: `vibra-workspace` `edit_apply::atk_edit_apply_stale_document`<br>`ATK-edit-apply-unedited-input-changed`: `vibra-workspace` `edit_apply::atk_edit_apply_unedited_input_changed`<br>`ATK-edit-apply-absent-input-appeared`: `vibra-workspace` `edit_apply::atk_edit_apply_absent_input_appeared`<br>`ATK-edit-apply-two-writers-one-revision`: `vibra-workspace` `edit_apply::atk_edit_apply_two_writers_one_revision`<br>`ATK-edit-apply-fingerprint-mismatch`: `vibra-workspace` `edit_apply::atk_edit_apply_fingerprint_mismatch`<br>`ATK-edit-apply-observations-replayed`: `vibra-workspace` `edit_apply::atk_edit_apply_observations_replayed`<br>`ATK-edit-apply-dependency-added-applies`: `vibra-workspace` `edit_apply::atk_edit_apply_dependency_added_applies`<br>`ATK-edit-apply-overlay-input-changed`: `vibra-workspace` `edit_apply::atk_edit_apply_overlay_input_changed` |
| I8 | A destination's name never refers to a partial document, and a write's result is true | `ATK-publish-failure-before-rename`: `vibra-fs-scope` `publish::atk_publish_failure_before_rename`<br>`ATK-publish-reader-keeps-old-bytes`: `vibra-fs-scope` `publish::atk_publish_reader_keeps_old_bytes`<br>`ATK-publish-failure-injected`: `vibra-workspace` `edit_apply::atk_publish_failure_injected`<br>`ATK-edit-apply-order-of-operations`: `vibra-workspace` `edit_apply::atk_edit_apply_order_of_operations`<br>`ATK-edit-apply-written-per-document`: `vibra-workspace` `edit_apply::atk_edit_apply_written_per_document`<br>`ATK-edit-apply-move-failed-after-another`: `vibra-cli` `edit_apply::atk_edit_apply_move_failed_after_another`<br>`ATK-edit-apply-second-move-same-directory-failed`: `vibra-workspace` `edit_apply::atk_edit_apply_second_move_same_directory_failed`<br>`ATK-edit-apply-killed-between-moves`: `vibra-workspace` `edit_apply::atk_edit_apply_killed_between_moves`<br>`ATK-edit-apply-directory-flush-failed`: `vibra-cli` `edit_apply::atk_edit_apply_directory_flush_failed`<br>`ATK-edit-apply-installed-object-checked`: `vibra-workspace` `edit_apply::atk_edit_apply_installed_object_checked`<br>`ATK-edit-apply-several-documents`: `vibra-workspace` `edit_apply::atk_edit_apply_several_documents`<br>`ATK-edit-apply-create-no-replace`: `vibra-workspace` `edit_apply::atk_edit_apply_create_no_replace`<br>`ATK-posix-reserved-source-exchanged-identity`: `vibra-fs-scope` `seam::atk_posix_reserved_source_exchanged_identity` |
| I9 | The engine writes only through the publisher, one real name at a time | `ATK-publish-symlink-refused`: `vibra-fs-scope` `publish::atk_publish_symlink_refused`<br>`ATK-publish-alias-refused`: `vibra-fs-scope` `publish::atk_publish_alias_refused`<br>`ATK-publish-hard-link-refused`: `vibra-fs-scope` `publish::atk_publish_hard_link_refused`<br>`ATK-posix-no-follow`: `vibra-fs-scope` `posix::atk_posix_no_follow`<br>`ATK-posix-real-name`: `vibra-fs-scope` `posix::atk_posix_real_name`<br>`ATK-edit-apply-dotdot-refused`: `vibra-workspace` `edit_apply::atk_edit_apply_dotdot_refused`<br>`ATK-edit-writers-enumerated`: `vibra-conformance` `engine_writes::atk_edit_writers_enumerated`<br>`ATK-edit-apply-no-create-no-remove`: `vibra-conformance` `engine_writes::atk_edit_apply_no_create_no_remove`<br>`ATK-coordination-file-permanent`: `vibra-workspace` `coordination::atk_coordination_file_permanent` |
| I10 | A source publication reaches only the destinations the captured unit list decides | `V2-TOOL-edit-std-subject-invalid`: case<br>`V2-TOOL-edit-vendored-subject-invalid`: host test `vibra-workspace` `edit_apply::atk_edit_apply_vendored_refused`<br>`V2-TOOL-edit-path-dependency-subject`: case<br>`ATK-edit-apply-vendored-refused`: `vibra-workspace` `edit_apply::atk_edit_apply_vendored_refused`<br>`ATK-edit-apply-destination-not-a-module`: `vibra-workspace` `edit_apply::atk_edit_apply_destination_not_a_module`<br>`ATK-edit-apply-project-file`: `vibra-workspace` `edit_apply::atk_edit_apply_project_file`<br>`ATK-fmt-write-standalone-vibon`: `vibra-cli` `edit_apply::atk_fmt_write_standalone_vibon` |
| I11 | The report is the tool's, computed from the snapshots before and after | `V2-TOOL-edit-rename-postconditions-nominal`: case<br>`V2-TOOL-edit-rename-claim-of-callers`: case<br>`V2-TOOL-edit-replace-body-postconditions-witness-only`: case<br>`V2-TOOL-edit-replace-performs-postcondition-ceiling`: case<br>`V2-TOOL-edit-replace-body-postcondition-effects`: case<br>`V2-TOOL-edit-project-effects-insert`: case<br>`V2-TOOL-edit-project-dependency-insert-captured`: case<br>`V2-TOOL-edit-project-root-added-captured`: case<br>`V2-TOOL-edit-insert-file-directory-collision`: case<br>`V2-TOOL-edit-insert-case-untouched-match-incomplete`: case<br>`ATK-edit-report-recomputed`: `vibra-workspace` `edit_operations::atk_edit_report_recomputed` |
| I12 | An approval names what it approved and is stale when any of it changes | `V2-GRANT-approval-current`: case<br>`V2-GRANT-approval-stale-test`: case<br>`V2-GRANT-approval-stale-helper`: case<br>`V2-GRANT-approval-stale-project-file`: case<br>`V2-GRANT-approval-stale-dependency`: case<br>`V2-GRANT-approval-stale-claim`: case<br>`V2-GRANT-approval-stale-toolchain`: case<br>`V2-GRANT-approval-unapproved-binding`: case<br>`V2-GRANT-approval-pinned-set-by-kind`: case<br>`ATK-approval-lock-pinned-when-read`: `vibra-workspace` `approval::atk_approval_lock_pinned_when_read`<br>`ATK-approval-pinned-set-first-renewal-two-targets`: `vibra-workspace` `approval::atk_approval_pinned_set_first_renewal_two_targets`<br>`V2-RUNTIME-run-stale-approval-refused`: host test `vibra-cli` `approval::run_stale_approval_refused`<br>`ATK-approval-byte-cause-decides-unchecked`: `vibra-cli` `approval::atk_approval_byte_cause_decides_unchecked`<br>`ATK-approval-fmt-syntax-only-states`: `vibra-cli` `approval::atk_approval_fmt_syntax_only_states` |
| I13 | An approval refuses nothing by itself; a pin does | `V2-TOOL-edit-replace-test-voids-approval`: case<br>`V2-TOOL-edit-replace-under-approval-no-void`: case<br>`V2-TOOL-edit-rename-into-tests-voids`: case<br>`ATK-edit-apply-unpinned-approval-voided`: `vibra-workspace` `edit_apply::atk_edit_apply_unpinned_approval_voided`<br>`ATK-edit-apply-pinned-approval-denied`: `vibra-workspace` `edit_apply::atk_edit_apply_pinned_approval_denied`<br>`ATK-edit-apply-stale-approval-stated`: `vibra-workspace` `edit_apply::atk_edit_apply_stale_approval_stated`<br>`ATK-fmt-write-pinned-denied`: `vibra-cli` `edit_apply::atk_fmt_write_pinned_denied`<br>`ATK-fmt-write-unpinned-voids`: `vibra-cli` `edit_apply::atk_fmt_write_unpinned_voids`<br>`ATK-approval-state-stated`: `vibra-cli` `approval::atk_approval_state_stated` |
| I14 | A tool grants no authority and an observation restores none | `ATK-approve-no-acquisition`: `vibra-workspace` `present::atk_approve_no_acquisition`<br>`ATK-query-authority-is-data`: `vibra-workspace` `query_effects::atk_query_authority_is_data`<br>`ATK-approval-no-signature-is-data`: `vibra-workspace` `approval::atk_approval_no_signature_is_data` |
| I15 | Evaluation runs no procedure or plan, makes no grant, and uses no ambient authority | `V2-TOOL-eval-proc-subject-invalid`: case<br>`V2-TOOL-eval-plan-built-not-run`: case<br>`ATK-eval-no-host-context`: `vibra-workspace` `eval::atk_eval_no_host_context`<br>`V2-TOOL-eval-fresh-snapshot`: case |
| I16 | Every evaluation and every test item ends within a stated work and memory limit | `V2-TOOL-eval-reductions-limit`: case<br>`V2-TOOL-eval-memory-exhausted`: case<br>`V2-PROJECT-test-reductions-limit`: case<br>`V2-PROJECT-test-reductions-other-items-run`: case<br>`V2-PROJECT-test-world-operations-charged`: case |
| I17 | Every command's output is bounded | `ATK-output-bound-oversized-scalar`: `vibra-cli` `output_bound::atk_output_bound_oversized_scalar`<br>`ATK-output-bound-oversized-item`: `vibra-cli` `output_bound::atk_output_bound_oversized_item`<br>`ATK-output-bound-applied-edit`: `vibra-cli` `edit_apply::atk_output_bound_applied_edit`<br>`V2-TOOL-query-index-bounded`: host test `vibra-cli` `query_index::an_index_past_the_bound_is_the_exhausted_envelope` |
| I18 | A structural fact never implies the source checked | `V2-TOOL-query-position-in-recovery`: case<br>`V2-TOOL-query-semantic-beside-broken-module`: case<br>`V2-TOOL-query-mixed-status-node`: case<br>`V2-TOOL-query-rejected-body-no-rows`: case |
| I19 | A position offset is on a character boundary; the smallest containing node wins | `V2-TOOL-query-position-boundary`: case<br>`V2-TOOL-query-position-end-of-file`: case<br>`V2-TOOL-query-position-inside-scalar`: case<br>`V2-TOOL-query-position-past-end`: case |
| I20 | A target's authority is presented from the project file alone | `ATK-approve-presents-every-rule`: `vibra-workspace` `present::atk_approve_presents_every_rule`<br>`ATK-approve-design-limits-shown`: `vibra-workspace` `present::atk_approve_design_limits_shown`<br>`ATK-approve-from-project-alone`: `vibra-cli` `approve::atk_approve_from_project_alone` |
| I21 | One fault is reported once | `V2-GRANT-approval-unapproved-binding`: case<br>`V2-GRANT-approval-one-fault`: case |
| I22 | Every machine output validates against its schema | `ATK-schema-every-ending`: `vibra-cli` `endings::atk_schema_every_ending_*`, 15 tests |
| I23 | Every new persistent document round-trips to its canonical bytes | `V2-GRANT-approval-round-trip`: host test `vibra-workspace` `approval::round_trip`<br>`V2-TOOL-index-round-trip`: host test `vibra-workspace` `index::the_index_round_trips`<br>`V2-TOOL-edit-plan-schema`: host test `vibra-schema` `edit_plan::every_fixture_plan_validates_alone_and_in_an_envelope`<br>`ATK-witness-vector-framing`: `vibra-workspace` `witness::atk_witness_vector_framing` |
| I24 | The references equal the implementation | `ATK-reference-example-verdicts`: `vibra-cli` `reference_card::atk_reference_example_verdicts`<br>`ATK-reference-card-lists-from-data`: `vibra-cli` `reference_card::atk_reference_card_lists_from_data`<br>`ATK-reference-readme-kinds`: `vibra-cli` `reference::atk_reference_readme_kinds` |
| I25 | The repair scenario's evidence is registered before it is gathered | `ATK-repair-wrapper-refuses-other-commands`: the record of step 40 or 41<br>`ATK-repair-wrapper-admits-every-operation`: the record of step 40 or 41<br>`ATK-repair-wrapper-pins-approval`: the record of step 40 or 41<br>`ATK-repair-seed-sealed`: the record of step 40 or 41<br>`ATK-repair-control-unrelated-edit`: the record of step 40 or 41<br>`ATK-repair-grade-propagated-witness`: the record of step 40 or 41<br>`ATK-repair-control-collateral-reverted`: the record of step 40 or 41 |
| I26 | An approval is checked against a pin the writer of the tree cannot reach | `ATK-approval-expected-current`: `vibra-cli` `approval::atk_approval_expected_current`<br>`ATK-approval-expected-missing`: `vibra-cli` `approval::atk_approval_expected_missing`<br>`ATK-approval-expected-replaced`: `vibra-cli` `approval::atk_approval_expected_replaced`<br>`ATK-approval-expected-absent-without-option`: `vibra-cli` `approval::atk_approval_expected_absent_without_option`<br>`ATK-approval-envelope-names-identity`: `vibra-cli` `approval::atk_approval_envelope_names_identity`<br>`ATK-pin-run-target-mismatch`: `vibra-cli` `approval::atk_pin_run_target_mismatch`<br>`ATK-pin-empty-voids-not-admission`: `vibra-cli` `approval::atk_pin_empty_voids_not_admission`<br>`ATK-edit-apply-pin-missing-refused`: `vibra-workspace` `edit_apply::atk_edit_apply_pin_missing_refused`<br>`ATK-edit-apply-pin-stale-refused`: `vibra-workspace` `edit_apply::atk_edit_apply_pin_stale_refused`<br>`ATK-approve-write-pinned-renewal-refused`: `vibra-cli` `approve_write::atk_approve_write_pinned_renewal_refused`<br>`ATK-repair-wrapper-pins-approval`: the record of step 40 or 41 |
| I27 | A test result says which approval it ran under and how its selection relates | `ATK-test-selection-equal`: `vibra-workspace` `approval::atk_test_selection_equal`<br>`ATK-test-selection-covers`: `vibra-workspace` `approval::atk_test_selection_covers`<br>`ATK-test-selection-part`: `vibra-workspace` `approval::atk_test_selection_part`<br>`ATK-test-selection-other`: `vibra-workspace` `approval::atk_test_selection_other`<br>`ATK-test-selected-run-admitted`: `vibra-cli` `approval::atk_test_selected_run_admitted`<br>`ATK-test-whole-suite-admitted`: `vibra-cli` `approval::atk_test_whole_suite_admitted` |
| I28 | Every edit is well-formed by construction | `V2-TOOL-edit-replace-text-closes-early-syntax`: case<br>`V2-TOOL-edit-replace-text-is-section-syntax`: case<br>`V2-TOOL-edit-replace-text-two-declarations-syntax`: case<br>`V2-TOOL-edit-replace-text-unterminated-string-syntax`: case<br>`V2-TOOL-edit-replace-body-line-comment-shape`: case<br>`V2-TOOL-edit-insert-use-under-comment-shape`: case<br>`V2-TOOL-edit-replace-empty-performs-shape`: case<br>`V2-TOOL-edit-replace-atom-respelled-shape`: case<br>`V2-TOOL-edit-remove-returns-invalid`: case<br>`ATK-edit-slot-parse-consumes-all`: `vibra-syntax` `slot::atk_edit_slot_parse_consumes_all`<br>`ATK-edit-slot-places-section`: `vibra-syntax` `slot::atk_edit_slot_places_section`<br>`ATK-edit-compose-no-splice`: `vibra-workspace` `edit_operations::atk_edit_compose_no_splice` |
| I29 | The scoped adapter gives the same guarantees on the three platforms wherever the platform can | `ATK-posix-no-follow`: `vibra-fs-scope` `posix::atk_posix_no_follow`<br>`ATK-posix-real-name`: `vibra-fs-scope` `posix::atk_posix_real_name`<br>`ATK-posix-exclusive-create`: `vibra-fs-scope` `posix::atk_posix_exclusive_create`<br>`ATK-posix-create-no-replace`: `vibra-fs-scope` `seam::atk_posix_create_no_replace`<br>`ATK-posix-rename-replaces`: `vibra-fs-scope` `posix::atk_posix_rename_replaces`<br>`ATK-posix-hard-link-refused`: `vibra-fs-scope` `posix::atk_posix_hard_link_refused`<br>`ATK-posix-mount-crossing-refused`: `vibra-fs-scope` `posix::atk_posix_mount_crossing_refused`<br>`ATK-posix-remote-volume-refused`: `vibra-fs-scope` `posix::atk_posix_remote_volume_refused`<br>`ATK-posix-directory-leaf-admitted`: `vibra-host` `system::atk_posix_directory_leaf_admitted`<br>`ATK-posix-cross-device-refused`: `vibra-fs-scope` `seam::atk_posix_cross_device_refused`<br>`ATK-posix-rename-target-not-a-file`: `vibra-fs-scope` `posix::atk_posix_rename_target_not_a_file`<br>`ATK-posix-exchange-undetected-recorded`: `vibra-fs-scope` `seam::atk_posix_exchange_undetected_recorded`<br>`ATK-posix-remove-swapped-entry`: `vibra-fs-scope` `seam::atk_posix_remove_swapped_entry`<br>`ATK-posix-uncertain-name-fails-closed`: `vibra-fs-scope` `seam::atk_posix_uncertain_name_fails_closed`<br>`ATK-posix-independent-scan`: `vibra-fs-scope` `seam::atk_posix_independent_scan`<br>`ATK-posix-lock-dies-with-process`: `vibra-fs-scope` `posix::atk_posix_lock_dies_with_process`<br>`ATK-posix-seam-every-branch`: `vibra-fs-scope` `seam::atk_posix_seam_every_branch` |
| I30 | Every workspace-reading command reads the tree before a write or after it | `ATK-coordination-reader-holds-across-capture`: `vibra-workspace` `coordination::atk_coordination_reader_holds_across_capture`<br>`ATK-coordination-writer-blocked-by-reader`: `vibra-workspace` `coordination::atk_coordination_writer_blocked_by_reader`<br>`ATK-coordination-reader-blocked-by-writer-busy`: `vibra-workspace` `coordination::atk_coordination_reader_blocked_by_writer_busy`<br>`ATK-coordination-first-write-race`: `vibra-workspace` `coordination::atk_coordination_first_write_race`<br>`ATK-coordination-dependency-root`: `vibra-workspace` `coordination::atk_coordination_dependency_root`<br>`ATK-coordination-dependency-writer-after-validation`: `vibra-workspace` `coordination::atk_coordination_dependency_writer_after_validation`<br>`ATK-coordination-discovery-grows-set`: `vibra-workspace` `coordination::atk_coordination_discovery_grows_set`<br>`ATK-coordination-one-order`: `vibra-workspace` `coordination::atk_coordination_one_order`<br>`ATK-coordination-dies-with-process`: `vibra-workspace` `edit_apply::atk_coordination_dies_with_process`<br>`ATK-coordination-fmt-syntax-only-holds`: `vibra-cli` `edit_apply::atk_coordination_fmt_syntax_only_holds`<br>`ATK-coordination-run-releases-before-program`: `vibra-workspace` `coordination::atk_coordination_run_releases_before_program`<br>`ATK-coordination-lock-identity`: `vibra-workspace` `coordination::atk_coordination_lock_identity`<br>`ATK-coordination-lock-not-inherited`: `vibra-workspace` `coordination::atk_coordination_lock_not_inherited`<br>`ATK-coordination-concurrent-first-creation`: `vibra-workspace` `coordination::atk_coordination_concurrent_first_creation`<br>`ATK-coordination-lock-not-regular-refused`: `vibra-workspace` `coordination::atk_coordination_lock_not_regular_refused`<br>`V2-PROJECT-target-root-under-nested-project`: case<br>`V2-PROJECT-nested-marker-under-target-root`: case<br>`ATK-posix-lock-dies-with-process`: `vibra-fs-scope` `posix::atk_posix_lock_dies_with_process`<br>`ATK-publish-lock-shared-exclusive`: `vibra-fs-scope` `publish::atk_publish_lock_shared_exclusive`<br>`ATK-publish-lock-identity`: `vibra-fs-scope` `publish::atk_publish_lock_identity` |
| I31 | No write is begun whose report cannot be returned | `ATK-output-bound-applied-edit`: `vibra-cli` `edit_apply::atk_output_bound_applied_edit`<br>`ATK-output-bound-interrupted-at-boundary`: `vibra-workspace` `edit_apply::atk_output_bound_interrupted_at_boundary`<br>`ATK-edit-apply-direct-write-carries-report`: `vibra-workspace` `edit_apply::atk_edit_apply_direct_write_carries_report`<br>`ATK-edit-apply-same-revision-different-operations`: `vibra-workspace` `edit_apply::atk_edit_apply_same_revision_different_operations`<br>`ATK-approve-write-oversized-refused`: `vibra-cli` `approve_write::atk_approve_write_oversized_refused` |
| I32 | The conformance projection is total on the tool's JSON domain and refuses outside it | `ATK-projection-reordered-keys`: `vibra-conformance` `projection::atk_projection_reordered_keys`<br>`ATK-projection-boundary-numbers`: `vibra-conformance` `projection::atk_projection_boundary_numbers`<br>`ATK-projection-empty-object`: `vibra-conformance` `projection::atk_projection_empty_object`<br>`ATK-projection-out-of-domain-refused`: `vibra-conformance` `projection::atk_projection_out_of_domain_refused` |

## Required coverage 14

Item by item, in the chapter's order; MCP is not in this release:

| Item | Cases and host tests |
| --- | --- |
| One engine and one revision across CLI | `V2-TOOL-query-revision-named`, `ATK-engine-reads-enumerated`, `ATK-fix-edit-envelope-one-snapshot` |
| exact, recovered, and unavailable facts | `V2-TOOL-query-semantic-beside-broken-module`, `V2-TOOL-query-recovered-fact`, `V2-TOOL-query-mixed-status-node`, `V2-TOOL-query-unavailable-in-trivia` |
| roles by slot | `V2-TOOL-query-role-by-slot` |
| stable implementation identities | `ATK-impl-anchor-comment-same`, `ATK-impl-anchor-one-derivation`, `ATK-impl-anchor-two-singleton-targets`, `V2-TOOL-fix-identity-impl-receivers` |
| bounded output | `ATK-output-bound-oversized-scalar`, `ATK-output-bound-oversized-item`, `ATK-output-bound-applied-edit`, `V2-TOOL-query-index-bounded` |
| schema validation | `ATK-schema-every-ending` |
| stale and replaced plans and a dirty tree rejected | `ATK-edit-apply-expect-revision`, `ATK-edit-apply-stale-document`, `ATK-edit-apply-fingerprint-mismatch`, `ATK-edit-apply-unedited-input-changed`, `ATK-edit-apply-two-writers-one-revision` |
| a changed policy, test body, helper, fixture, or selection stated as voiding the approval that pinned it | `V2-GRANT-approval-unapproved-binding`, `V2-GRANT-approval-stale-test`, `V2-GRANT-approval-stale-helper`, `V2-GRANT-approval-stale-fixture-constant`, `V2-GRANT-approval-selection-missing`, `V2-TOOL-edit-replace-test-voids-approval` |
| and refused under a pin | `ATK-edit-apply-pinned-approval-denied`, `ATK-approval-expected-replaced`, `ATK-approval-expected-binding` |
| while the code under repair stays editable | `V2-TOOL-edit-replace-under-approval-no-void`, `V2-GRANT-approval-body-edit-current` |
| no identity change on a body edit | `V2-TOOL-claim-body-edit-same` |
| and a visible one on rename or move | `V2-TOOL-claim-rename-changes`, `V2-TOOL-edit-rename-postconditions-nominal`, `V2-TOOL-claim-move-changes` |
| edits across files written document by document under one exclusive hold | `ATK-edit-apply-several-documents`, `ATK-edit-apply-written-per-document`, `ATK-edit-apply-order-of-operations`, `ATK-coordination-writer-blocked-by-reader` |
| each replacement atomic | `ATK-publish-reader-keeps-old-bytes`, `ATK-publish-failure-before-rename` |
| every vibra command reading before or after | `ATK-coordination-reader-holds-across-capture`, `ATK-coordination-reader-blocked-by-writer-busy`, `ATK-coordination-dependency-root` |
| an interrupted write reported with each document's `written` and `durable` | `ATK-edit-apply-move-failed-after-another`, `ATK-edit-apply-directory-flush-failed` |
| never as applied when a move failed | `ATK-edit-apply-move-failed-after-another`, `ATK-edit-apply-second-move-same-directory-failed` |
| vendored and escaping paths denied | `ATK-edit-apply-vendored-refused`, `ATK-edit-apply-dotdot-refused`, `ATK-edit-apply-symlink-refused` |

## Platform assumptions

The publisher rests on what each platform documents, what follows from it,
and what the release assumes. The rows are those of the crate's
documentation (`crates/vibra-fs-scope/src/lib.rs`) and of the
[architecture](architecture.md#platform-differences); each sentence it
quotes is quoted there from its page.

| Property | Windows | Linux | macOS |
| --- | --- | --- | --- |
| a destination's name refers to the old document or to the new one, never to partial bytes | documented: the bytes are flushed under the reserved name, and `FILE_RENAME_POSIX_SEMANTICS` makes "any subsequent opens of the target name … open the renamed file" | documented: `rename(2)` "will be atomically replaced, so that there is no point at which another process attempting to access newpath will find it missing" | documented for a crash: "an instance of new will always exist, even if the system should crash in the middle of the operation"; for another process's access: unverified |
| after a crash, a name refers to the old document or to the new one, never to neither | assumed: NTFS logs a rename and a directory entry as metadata transactions; no page calls a replacement by rename atomic | follows from `rename(2)` as quoted | documented: the crash sentence of `rename(2)` |
| a file's bytes are durable | documented: `FlushFileBuffers` on the handle | documented: `fsync(2)` | documented: `fsync(2)` then `fcntl(F_FULLFSYNC)` |
| a directory's entries are durable | assumed: no call is documented to flush a directory, so the directory flush returns at once and the NTFS journal is the assumption | documented: `fsync(2)` of the directory descriptor | `fsync` documented; `F_FULLFSYNC` on a directory descriptor: unverified |
| a created destination replaces nothing | the flag's meaning documented; that the failure is atomic with the check: unverified | documented: `renameat2` with `RENAME_NOREPLACE`, `Unsupported` where the kernel or the filesystem lacks it | documented on a volume that supports it: `renameatx_np` with `RENAME_EXCL`; `Unsupported` elsewhere |
| exclusive creation | documented: `FILE_CREATE` | documented: `O_CREAT \| O_EXCL` | `O_EXCL` documented; its atomicity: unverified |
| the coordination lock dies with its holder | documented: `LockFileEx`, "If a process terminates with a portion of a file locked … the locks are unlocked by the operating system" | derived: `flock(2)` is released when every descriptor closes, and every descriptor closes at exit | derived as on Linux; Apple's page does not state the release at close |
| a firmlink is a mount crossing | no firmlinks | no firmlinks | unverified |

Green checks on the three platforms are evidence of the call order and of
the refusals, not of crash durability.

### What differs by platform

The differences the platform table records
([Q54](spec-questions.md#q54-what-the-adapter-promises-on-each-platform)),
each asserted by its rows on the platform they run on:

| Guarantee | Windows | Linux | macOS |
| --- | --- | --- | --- |
| the real name of an entry | `FileNormalizedNameInformation`; NTFS is case-insensitive and keeps 8.3 aliases, so the alias rows run | an independent `fdopendir` scan of the parent; ext4 is case-sensitive, so the case alias rows print `NOT RUN` unless the directory is casefolded | the same scan; APFS is case-insensitive, so the case alias rows run; no short names, so those rows print `NOT RUN` |
| a mount identity that cannot be established | the volume serial of the root | a kernel without `STATX_MNT_ID`: `Unsupported` | a device that cannot be read: refused |
| a read-only destination | refused by the preflight; an attribute set after it makes the move fail | the rename succeeds when the directory is writable, and the row expects the replacement | as Linux |
| removal of a regular file | by handle: the object checked is the object removed | `unlinkat(2)` by name | as Linux |
| rename of the reserved file | by handle: the object flushed is the object renamed | `renameat(2)` by name; an exchanged reserved file is detected after the rename by the writer's `is_still` check and reported as a moved document that is not the staged one ([Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves)) | as Linux |
| the coordination lock | `LockFileEx`, mandatory for that byte, the handle not inheritable | `flock(2)`, advisory, which every vibra command honours; `O_CLOEXEC`, so a child being started holds a copy until it executes | as Linux |

### What the by-name calls cannot detect

Chapter 03's runtime contract says an operation acts on the object that was
checked, and the runtime operations keep it: they act on the opened
object. The publisher promises less on Linux and macOS, where `renameat`
and `unlinkat` act on a name. Three exchanges inside the held directory are
not detected by the adapter, and no row claims they are:

- a destination exchanged and then overwritten by the staged bytes;
- a removed name whose object was exchanged;
- a name moved inside the held directory after its scan.

Confinement is unaffected: every operation is relative to a held
descriptor, and the exchanged object lies under the same scope. Windows
renames and removes by handle and has no such window.

## The limits the plan states

- **A process that dies between two moves** leaves some documents new and
  some old. No command issued a report for that tree, so nothing false was
  said; the next command reads it as it is and names it by its own
  revision, a caller's `--expect-revision` does not match it, and version
  control shows it. Under a pin, the pin admits the result of a completed
  write, and an interrupted write can leave the pinned approval stale,
  which every later command states and a pinned command refuses
  ([Q15](spec-questions.md#q15-an-edit-over-several-documents)).
- **A written document whose directory flush failed** is `written: true`
  and `durable: false`; nothing flushes it again, and whether its entry
  survives a power loss is the platform's to say
  ([Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves)).
- **A process killed after its last move and before its output is read**
  leaves the applied tree and no report; `check` and version control show
  what was applied ([Q58](spec-questions.md#q58-no-write-without-its-report)).
- **A helper in one of the project's own targets** is code under repair
  and is not protected by an approval, even when a test imports it;
  evidence belongs in `@tests` or in a dependency
  ([Q7](spec-questions.md#q7-the-approval-document-and-who-writes-it)).
- **Another program between two moves**, or between the last replayed
  observation and the move of a file, is not detected. A program that
  rewrites a destination between its byte check and its move has its bytes
  replaced by the move, and the write answers as applied; any other change
  after the replay leaves a tree that is not the plan's result, and the
  write answers `@tool.stalePlan`.
- **The coordination lock** holds among the commands that lock the same
  object. A program that removes or replaces `.vibra-lock` is outside the
  guarantee, as any write behind the tool is
  ([Q56](spec-questions.md#q56-the-coordination-file)).
- **A module that spells a registered code** is reached by a position
  subject: a query subject reads the registered codes and `@workspace`
  before any slot, so an atom that spells a code answers the registry's
  entry, and the module is reached as `path:offset`
  ([05 Index records](../../../spec/05-tooling.md#index-records)).

Three limits a reader would not guess, each checked at this head:

- **A function's bare `requires` keeps its own compile-time limit** and is
  outside `eval`'s one reduction budget: a discharge stopped by its limit
  names `compileTimeReductions`, not `evalReductions`
  (`vibra-cli` `eval::a_discharge_stopped_by_its_limit_names_compile_time_reductions`).
- **The corpus runner's `UNAVAILABLE` line is reached by no case of the
  standard corpus**: the runner prints none, and every profile counts 0
  unavailable.
- **A builtin's witness depends on the iterator library**: the witness
  record of `@std.builtin.I32`, and of `@std.str.Str`, lists
  `@std.iter.Iter.Item` among its dependencies, since a label that names an
  associated type is a reference
  ([Q65](spec-questions.md#q65-the-rename-of-an-associated-type-and-its-choices)).
  A change of `@std.iter` changes the witness of every declaration that
  names `I32`.

## The coordination file

`.vibra-lock`, empty, at a local package's root beside its `project.vibon`,
is the one artifact the tool leaves in a package. The first writer creates
it and nothing removes it; its presence means nothing, and the operating
system's lock on it is the coordination
([Q56](spec-questions.md#q56-the-coordination-file)). A reader takes a lock
on an existing file and creates none (`ATK-coordination-reader-writes-nothing`).
No other derived file exists: there is no store and no cache.

## Slow checks

Measured on this machine (Windows 11, 32 GB), each with its conditions:

| Check | Measured | Conditions |
| --- | --- | --- |
| `query @workspace --include index` over 10,000 declarations (10 modules of 1,000 functions with 300-character names) | debug: 36.5 s, exit 0, 15,250,031 bytes; release: 7.2 s | no other build; CPU 0 to 46 % before each run; 11.4 GB free |
| the same with `--expand declarations` | debug: 58.6 s; release: 11.5 s; both the exhausted envelope, exit 1, 774 bytes | the same |
| `vibra-conformance` `facts_cost::recording_the_facts_costs_less_than_a_fifth`, the ratio of the least of seven times with and without recording under 1.2 for each tree, ignored by default and run alone | debug, three runs: `V2-TYPE-CONTROL-unsupported-coverage` ×1.105, ×1.102, ×1.104; `V2-TOOL-sequence-lets` ×1.203, ×1.206, ×1.198; `V2-TOOL-nesting-1025-levels` ×1.012, in the third run alone, since a run stops at the first tree past the bound. The first two runs fail, the third passes, in about 60 s each. Release, one run: ×1.196, ×1.167, ×0.992; passes in 13 s | 2026-12-10, the idle machine: no other cargo or rustc process, CPU 1 to 16 %, 12.5 to 12.8 GB free |
| `vibra-cli` `lint::a_preview_is_refused_where_its_write_would_be`, the output bound of every preview | 138 s, debug | CPU 6 %. Its two trees straddle the fixed 16 MiB bound (16,700,000 and 16,774,000 bytes), so a smaller tree loses the subject |
| the writers' rows at the 16 MiB bound of steps 19, 20, and 34 | `approve` 31 s, `edit` 20 s, `lint` 55 s, `fmt` 2.3 s, debug | the same machine, loaded |

The facts-cost bound is the architecture's
[risk 9](architecture.md#6-risks), "less than one fifth more time and
memory", with lazy recording per module as the mitigation "if the
measurement fails"; it is no exit clause of the
[README](README.md#exit-evidence). The test bounds
the time; it prints an estimate of the bytes the facts keep, about
31.9 MB, 7.8 MB, and 0.55 MB for the three trees, and bounds no memory. No
document states the profile the bound means, so both are recorded; the
choice is the owner's ([Open with the owner](#open-with-the-owner)).

`ATK-coordination-run-releases-before-program` and its arm for `test`
(`vibra-workspace` `coordination.rs`) bound each wait of the paused command
by four times what the same command took alone, plus ten seconds. The
property is a hold released before the program or the first item starts;
the writer that meets a kept hold is refused within two seconds, which
fails the row whatever the machine's speed. A fixed bound of 30 s measured
the machine: alone the rows take about 7 s, and loaded runs passed 30 s.

## What stays unavailable

| Form | Owner | Evidence |
| --- | --- | --- |
| `project init`, `inspect`, `add`, `remove`, `sync` | no milestone names them | owner table, Findings |
| `build` | not in this release; v0.0.3 ships `vibra build` | owner table, "Build products" |
| `mcp` | not in this release | M3 README, "Not in this milestone" |
| `@git` dependencies and the lock | not in this release | `V2-PROJECT-git-dependency-unavailable` |
| a contract call on an interface's type parameter whose bound leaves an associated type open | the checker of M1 | `V2-PROJECT-test-unavailable-closure` |
| a time limit on any service | no service has one ([Q29](spec-questions.md#q29-a-time-limit)) | the slow checks above |
| the slow checks: an index past 10,000 declarations in a debug build within a minute | no milestone names it | [Slow checks](#slow-checks) |

## Engine findings

Found by `ATK-schema-every-ending` on the engine frozen at `b89ad030`, and
fixed at `3eb7a9ac`, the engine the gate runs on:

| Input | The tool answered at `b89ad030` | Chapter 05 |
| --- | --- | --- |
| `test` over a package another command holds | `@command.trap`, exit 5: the payload failed its schema at `/payload/tests` | the busy package is `@command.operationalFailure` with `@project.busy`, exit 3 |
| `run` over a package another command holds | `@command.trap`, exit 5: the payload lacked its target, program result, and the fields beside them | the same |

A refused hold read nothing, so its answer states nothing of the tree,
whatever the command: `@project.busy` its one diagnostic, no revision, no
approval, and the empty payload
([Q68](spec-questions.md#q68-which-answers-precede-the-hold-and-what-a-refused-hold-states)).
A third report, an invalid selector over a busy package answering
`@command.invalidInput`, is no defect: a fault decided from the arguments
alone precedes the hold and is invalid input whatever the package's state.
`check @app.math` and `lint @app.math` (a target is one identifier) and
`test @tests.math` (no final string part) are malformed.

## Specification questions

Every question of the [question list](spec-questions.md) from Q1 to Q68
has a ruling. The rulings are in the chapters each question's anchor names
and in the question list. Hannah ruled Q1, Q2, Q6 to Q10, Q14 to Q16, Q19,
Q20, Q22, Q23, Q27, Q28, Q30, Q31, Q33, Q38 to Q42, Q44, Q45, Q48, Q49,
Q56, Q57, Q61, and Q62, and the first rule of Q17 through Q44, and on
2026-12-11 Q64 and Q66; the integrator ruled the others on her delegation.
Of those, Q50, Q53, Q54, Q55, Q58, Q60, and Q63 are marked provisional;
Q61's `cause` became `causes` under review rulings she has not yet seen;
and the integrator's consequence under Q64, the integrator's rulings under
Q66, Q67, and Q68 await her review.

### Ruled, the owner's review pending

- **Q64. A `@path` dependency under `dep/`, the integrator's consequence.**
  Hannah ruled that the unit list decides. The integrator reads the ruling
  as one rule for every file under the workspace's `dep/`: a file is local
  exactly when a package a project file declares by `@path` holds it, and
  is then what it would be anywhere else, a module of a unit a destination
  of an edit and any other file of the package the syntax-only destination
  of Q63; any other file under `dep/` is closed, since without a lock a
  vendored tree cannot be told apart. Rows
  `V2-TOOL-*-path-dependency-under-dep*`.
- **Q66. The identities inside an `impl` block, the integrator's rulings.**
  Hannah ruled that the index states the `id` of every entry and every
  implementation record. The integrator ruled: the dispatch fact states
  `selected`, the member a `static` selection of an `impl` block executes,
  local or of another package, or for `default` the interface member, and
  nothing for a structural, `closed`, or `dynamic` one; an `impl` member's
  entry states the body side of its `facts`, and no claim or witness; Q34's
  `applies` extends to `dispatch.selected`, so `calls` and `applications`
  at an `impl` member are exact, and at a block or a choice exact and
  empty; no list is `recovered` for a `closed` or `dynamic` application;
  referential integrity covers every identity-valued field that names a
  declaration of the local package. No claim or witness moves. Rows
  `V2-TOOL-index-impl-*`, `V2-TOOL-index-dispatch-selected`,
  `V2-TOOL-query-calls-*`, `V2-TOOL-query-applications-*`.
- **Q67. What a module that does not parse leaves of the workspace's
  facts.** A snapshot holding a module the reader rejects has a revision
  and no checked program: the index and every expansion are `unavailable`,
  the entry's claim is stated only where its closure holds no such module,
  and a plan over it is `complete: false`, refused under a pin. Rows
  `V2-TOOL-fix-index-*-unparsed-*`.
- **Q68. Which answers precede the hold, and what a refused hold states.**
  A fault decided from the arguments alone whose answer is
  `@command.invalidInput` is decided before the hold, whatever the
  packages' state; an answer that states anything of the tree waits for
  the hold; a refused hold answers `@project.busy` with no revision, no
  approval, and the empty payload. Its observation for the owner, not
  ruled: a `..` in the `PATH` of `fmt` is `@module.pathEscape` with
  `@command.diagnostics`, while a `PATH` of `edit imports` not confined
  beneath the workspace root is `@command.invalidInput`, two answers for
  one kind of operand.

### Open with the owner

Each is a sentence the owner can answer; none is ruled here.

- **An edit whose resulting check holds only `@tool.unavailable`.** It
  answers `@command.diagnostics`, status `refuted`. It lies between two
  sentences: chapter 05's edit table, "written, with resulting errors:
  refuted", and chapter 07's "Unavailable is not invalid". Is its status
  `refuted`, as today, or `unsupported`? The row
  `atk_schema_every_ending_edit_over_unavailable_check` expects today's
  answer.
- **A module's index record.** A record of kind `@module` has no `access`
  and no `facts` (null in JSON) and its whole formatted text; is that the
  record the owner wants, or does a module state facts of its own?
- **Whether `awaited` stands.** The effects value's fifth field,
  `awaited`, is filled only where dispatch can select an `external @host`
  binding; an `await` of a member of an operation interface declared in
  the package, or of a member a known type implements, gives `null`. Does
  the field stand as it is?
- **Trace bytes or sizes in the test audit.** A test item that reaches its
  reduction limit after about 97,500 writes holds a trace of about 100 MB,
  past the output bound; which bytes of an operation whose data is not
  text are "data it moves" is charged the call alone today. Does the test
  audit state the trace's bytes or its sizes?
- **The `permittedForms` vocabulary.** A position in a body, in a data
  document, and between a module's declarations states
  `permittedForms: null`, since no chapter lists the statement forms, the
  data forms, or the module forms as atoms. Which vocabulary do they take?
- **An extension of the exhausted envelope.** The exhausted envelope is a
  fixed-size document: it keeps every limit reached, the command's result,
  and a test run's counts, and empties every list. May it state more?
- **Chapter 05's "policy reference".** A project file holds its policies
  inline, so no slot of it refers to a policy and the phrase has nothing to
  answer in this release; does the sentence stay?
- **What a refused plan's edit identity names at a section**, a node with
  no kind atom; today a refused plan's edits say `@source`.
- **A coordination file that cannot be held.** `@project.ioError` at
  `.vibra-lock` is answered by a writer as `@command.operationalFailure`
  with its own payload, and by a reader as `@command.diagnostics`; chapter
  05 gives it no result. Which result is it?
- **A writer over a root with no `.vibra-lock` whose dependency is held**
  creates the root's coordination file before it meets the held
  dependency, then answers `@project.busy`. Is that creation a change that
  "with nothing changed" forbids?
- **A busy package as exit 3.** A command that meets a held package answers
  `@project.busy` as `@command.operationalFailure`, exit 3, from 05
  "Coordination"; is a busy package an operational failure, or a result of
  its own?
- **`fmt`'s `durable` and `voids`.** The `fmt` payload states both beside
  `written` and `path`, as the one write path gives every writer; does
  `fmt` keep them?
- **Whether a command prints the `@index.v2` document itself.** The index
  is stated as the `index` member of a query payload, in JSON; does a
  command also print the VIBON document?
- **The cost of recording the facts (architecture risk 9).** On an idle
  machine, in a debug build, one of the three trees,
  `V2-TOOL-sequence-lets`, sits at the bound: ×1.198 to ×1.206 against
  under 1.2; the other two are under it. In a release build all three are
  under it, the largest at ×1.196. The mitigation the architecture names,
  lazy recording per module, is not built. Is it built, is the bound
  stated for a release build, or is the measured cost accepted?
  ([Slow checks](#slow-checks))