# The fixes of the review of the edit lane

This document is the evidence of [step 26](../steps/26-fix-edits.md). It
maps each finding of the [review of the edit lane](review-edits.md), which
read the code of `72654686`, to the integrator's ruling, the rows that show
the fix, how each row was seen failing, and the commit that holds the fix.
Each sentence a ruling adds to chapter 05 has a row of the
[specification batch](../spec-batch.md) citing "step 25 review".

Two packages build the step. Package 26b builds RE-02, RE-07 to RE-09, and
RE-11 to RE-14; it starts from `7d744e26`, and a row of its sections seen
failing on "the start head" was run with the sources of
`crates/vibra-syntax/src` and `crates/vibra-workspace/src` of that commit
and the cases and tests of the step. Package 26a builds RE-01, RE-03 to
RE-06, RE-10, and RE-15; it starts from `3b90c42f`, and a row of its
sections seen failing on "the start head" was run with the sources of
`crates/vibra-cli/src` and `crates/vibra-workspace/src` of that commit and
the tests of the package. The host tests of 26a's sections are in
`crates/vibra-cli/tests/it/edit_apply.rs` unless the row says otherwise.

Two rules decide most of these findings. **A result is read, never
predicted**: every field of a result that states the tree is computed from
what the command read or did, and every outcome the command can reach has
a result. **A preview is the write without its moves**: a mutating command
without `--write` makes the decisions of its write in the same order and
stops before staging.

### RE-01

**Ruling.** A plan whose result the checker rejects is written and its
result returned, and `resultingRevision` is `null` exactly when the tree the
write produced has no snapshot: the `edit` payload admits `applied: true`
with a `null` revision.

**Fix.** The one schema change of the package: the `then` branch of
`payloads/edit.json` no longer requires a string revision beside
`applied: true`, and the doc comments of `EditPayload` in
`vibra-schema/src/edit_plan.rs` state the rule. The write path already
attached the staged snapshot's revision, `None` for a tree with no
snapshot; the schema refused the tool's own document after the move.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_written_without_snapshot` | the review's four writes of tree P's `project.vibon`: exit 1, `@command.diagnostics`, `applied: true`, the document `written: true`, the resulting diagnostics stated, `resultingRevision: null`; `check` after it answers `workspaceRevision: null` and the same diagnostics; the whole record written again applies with a revision, and `check` answers as on the first tree (P65) | start head: the first line answered exit 5, `@command.trap`, `payload: {}`, the project file rewritten |
| `an_applied_payload_states_a_revision_or_none` (vibra-schema) | an applied payload validates with a revision and with `null`; with a document not written it is refused in both forms | the `null` form is the one the start head's `every_document_states_what_was_committed` asserted refused, and it was |
| `every_document_states_what_was_committed` (vibra-schema) | its assertions that `applied: true` beside a `null` revision is refused are removed; the form is the one the row above validates | the row stated the old rule |

Commit `04bcc1f2`.

### RE-02

**Ruling.** The path given to `fmt` is decided as the destination of an
edit is: reached from the workspace root one real name at a time, a
symbolic link, a junction, a component whose real name differs, or a `..`
on it refused before anything is read through it, in a preview as with
`--write`, with the code an edit's destination gets; the payload's `path`
is the file's real path, the path given.

**Fix.** `plan_format` holds the root through the scoped adapter, opens the
file by its names, compares the real names the adapter read back with the
names given, and reads the bytes through that handle. A link, a junction,
another volume, or a differing real name is `@module.ioError`, and the plan
says its path was refused, which `fmt` answers as an edit answers a
destination with a link on its path: `@command.operationalFailure`, exit 3,
in a preview as with `--write`. A `..`, inside the root or not, is
`@module.pathEscape`, the code an edit's destination with a `..` gets;
`fmt` answers it `@command.diagnostics`, exit 1, as it answers an absent
file. The adapter follows no link on Windows (reparse points) or on Linux
and macOS (`O_NOFOLLOW` on every component, `ELOOP` or `ENOTDIR` read as a
link), so the rows below cover both arms when they run in the checks.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_fmt_follows_no_link` (vibra-cli) | `fmt` of a link to a standalone file, to a module, to `project.vibon`, to a test module, and of a file beneath a junction (a symbolic link to a directory on Linux and macOS) is exit 3, `@command.operationalFailure`, `@module.ioError` in a preview and with `--write`, the tree equal; a `..` inside the root is `@module.pathEscape`; a case alias, where the volume folds case, is refused as a link is; `fmt --write` of an ordinary file writes it and names it | start head: `fmt notes/link.vibon` answered `@command.ok` with `"path":"notes/link.vibon"` and the target's formatted text; on `1ce9c38a` the links were refused with exit 1, `@command.diagnostics`, not the edit's answer |
| `atk_fix_edit_fmt_link_refused_as_an_edit_is` (vibra-cli) | on one tree whose module is a link inside the source root, `edit replace … --write` at it (`ATK-edit-apply-symlink-refused`), `fmt` of it, and `fmt --write` of it answer alike: exit 3, `@command.operationalFailure`, `@module.ioError`, the tree equal | the edit's line passes; `fmt src/app/math.vib` answered exit 1, `@command.diagnostics`, on `1ce9c38a` |
| `paths_are_confined_and_files_must_exist` (vibra-workspace) | a file beneath a link to a directory outside the root is `@module.ioError` with no text, a refused path; an absent file is no refused path | the expectation changed, see below |
| `a_path_is_normalized_or_refused` (vibra-workspace, unit) | a path holding `..` is refused, inside the root or not | the expectation changed, see below |

Two expectations changed. `paths_are_confined_and_files_must_exist`
expected `@module.pathEscape` for `linked/a.vib`, where `linked` is a link
to a directory outside the root, and `a_path_is_normalized_or_refused`
expected `src\..\src/./app/main.vib` to normalize to `src/app/main.vib`.
The ruling decides both: a link on the path gets "the code an edit's
destination gets", `@module.ioError`, and a `..` is refused before anything
is read through it.

Commit `26f999ba`; the answer of a refused path is in the step's last
commit.

### RE-03

**Ruling.** After the last move and its flush, still under the hold, the
command reads the tree again and `resultingRevision` is that revision;
where it differs from the staged revision the tree is not the plan's
result, and the write answers `@command.operationalFailure`, exit 3,
`@tool.stalePlan` naming both revisions, every document with its bits,
`applied` as `written` derives it, `complete: false`, and the tree's
revision.

**Fix.** `Commit::run` captures the tree after the last flush (item 11 of
the write path). The revision equal to the staged one is answered as
before, now read and not predicted; another revision is
`Applied::Interrupted` with `@tool.stalePlan`, the plan's facts emptied
and `complete: false` by `as_installed`, as for an installed object that is
not the staged one. A write stopped after a move answers the tree's
revision too, the last flush failing after the last move included: one
rule for every written result.

**The third change.** Another program that rewrites a destination between
its byte check and its move loses its bytes to the move, and the tree read
again is the plan's result, so the write answers as applied. Closing that
interval needs a compare-and-exchange of a name's content, which neither
Windows nor POSIX gives. It is the limit the architecture states for a
program that is not a vibra command:

> A program that removes or replaces `.vibra-lock` is outside the
> guarantee, as any write behind the tool is

The architecture's bullet now names this interval: "That includes a
program that rewrites a destination between its byte check and its move".
The row `atk_fix_edit_destination_rewritten_is_the_limit` holds it.

**Cost.** One capture more per write. The median of 31 captures of each
example tree, in the test profile (unoptimized) on the Windows machine of
this package: `examples/gate` 19.3 ms, `examples/gate/gate-pure` 6.6 ms,
`examples/pilot-pure` 11.0 ms, `examples/hello` 2.4 ms,
`examples/pilot/robustness/authority` 4.1 ms, and each other package of
`examples/pilot` 0.9 to 1.5 ms. A write already captures the pre-state and
the staged tree and checks both.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_junction_after_the_replay` (vibra-workspace) | the review's first change, the source root renamed and a directory link to a copy outside the tree put in its place, at `Stage` and at `Move` of `src/app/math.vib`: `@tool.stalePlan` naming the revision a capture then names, the document written and durable, `complete: false`, no postcondition, and the outside directory unchanged; where the system refuses the rename of the directory the writer holds (Windows, at `Move`), a `NOT RUN` line with the system's reason, and the write is applied with the tree's revision | `4b6f6e93`, the commit of the cross rows: at `Stage`, `Applied` with the staged revision |
| `atk_fix_edit_unedited_module_after_the_replay` (vibra-workspace) | the review's second change, `src/app/model.vib` rewritten at `Stage` and at `Move`: the same answer | `4b6f6e93`: at `Stage`, `Applied` with the staged revision |
| `atk_fix_edit_destination_rewritten_is_the_limit` (vibra-workspace) | the third change: applied, with the revision a capture then names | a guard of the limit; passes before and after |
| `atk_fix_edit_not_the_result` | the envelope of the second change: exit 3, `@command.operationalFailure`, status `unknown`, `@tool.stalePlan`, `written: true`, `applied: true`, `complete: false`, and `resultingRevision` the revision `check` names | `4b6f6e93`: exit 0 |

`atk_edit_apply_several_documents_in_order` (vibra-workspace) lists the
steps after the first move; it now has `Captured` between the last flush
and `Released`, the read the ruling adds.

Commit `feb69b57`.

### RE-04

**Ruling.** A command refused before its first move answers its refusal,
`applied: false`, `resultingRevision: null`, no document written, whatever
the number of documents of its plan: `applied` is `true` exactly when the
command was not refused and every document is written.

**Fix.** The refusal of an edit sets `applied: false` after the plan is
attached (`vibra-cli`, `edit::write::refused`), so a plan with no document
refused at the replay is answered and not trapped; a refusal by the
expected revision or the pin comes before the plan since RE-10, with
`plan: null`. The `else` branch of `payloads/edit.json` admits a plan that
is not applied and has no document: that is the least change the ruling
needs, since the branch required a document not written.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_refused_with_no_document` | tree P, the body `double` already has, `--write --expect-revision ZERO`: exit 1, `@tool.stalePlan`, `applied: false`, `resultingRevision: null`; tree G, `--write --expect-approval ZERO` on the unchanged body of `label`: `@project.staleApproval`, the same payload; tree P, the same plan refused at the replay after a hook changed `src/app/model.vib`, previewed and written: `@tool.stalePlan`, the same payload; each tree equal | start head: the first line answered exit 5, `@command.trap`, `payload: {}`; the commit of RE-06 and RE-10: the refusal at the replay answered the same trap |
| `atk_fix_edit_fmt_refused_canonical` | `fmt` of a file already in canonical form on tree P and tree G, previewed and written, under `--expect-revision ZERO` and `--expect-approval ZERO`: exit 1 with the refusal, `written: false`, tree equal | start head: the preview under the wrong revision answered exit 0 |
| `every_document_states_what_was_committed` (vibra-schema) | `{applied: false, resultingRevision: null}` beside a plan with no document validates | the row stated the old rule: it asserted that this payload is refused |

Commit `2d297ffc`.

### RE-05

**Ruling.** The trap is a defect of rendering, a diagnostic relating a
second document whose line index was not gathered; it is fixed where the
index is gathered, and the other answers that render a refusal without a
plan are audited.

**Fix.** A `fmt` answer gathered the index of its own file alone
(`unwritten` built its sources from the plan's text), so the related span
of the stale pin, in `tests/helpers.vib`, had no index and the envelope
failed to render. Every `fmt` answer that read a capture, the preview and
the write, refused or not, now gathers the sources of that capture
(`fmt::commit`), as `Response::captured` does for every other command.

**Audit.** Every answer of `vibra-cli` that carries a diagnostic of the
capture is built over `Response::captured`, except the answers of `fmt`,
fixed above. The other answers built with `Response::new` carry no
diagnostic that relates a document: invalid input, `@tool.unavailable`, a
refused hold (the coordination diagnostics, whose spans name no document),
a thread that panicked or did not start, and the trap of a plan that does
not render. `envelope` in `render.rs` renders a primary span that names no
gathered source at offset 0 of the empty document, and refuses a related
span that names none; with every capture's sources gathered, no related
span names one. The row below runs every supported command that takes
`--expect-approval` under the stale pin, so a new answer that omits the
index fails it.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_fmt_preview_stale_pin` | the review's line, `fmt loose.vibon --expect-approval PIN` on tree G with a stale approval: exit 1, `@project.staleApproval` related to `tests/helpers.vib`, as its `--write` twin, tree equal | start head: exit 5, `@command.trap`, `payload: {}` |
| `atk_fix_edit_stale_pin_renders_everywhere` | `check`, `test`, `run`, and `fmt`, `edit replace`, `edit insert`, `edit remove`, `edit fix`, `edit plan`, `approve`, each previewed and written, under the stale pin: exit 1 and `@project.staleApproval` related to `tests/helpers.vib`, tree equal | start head: the first `fmt` line answered exit 5 |

The fix of `fmt::commit` is in commit `a792d4ec`, with RE-06, whose one
path for both arms of `fmt` it is part of; the rows are in commit
`5eb7277f`.

### RE-06

**Ruling.** A mutating command without `--write` decides everything its
write decides before the first move, in the same order, under a shared
hold, and answers what the write would answer there.

**Fix.** `vibra_workspace::edit::apply` runs one sequence for both arms:
`apply` holds exclusive and moves, `preview` holds shared and stops after
the gate with `Applied::Previewed`. Every edit subcommand, `fmt`, and
`approve` reach their previews through it (`preview` and
`preview_approval`), so the expected revision, the pin, the bound, the
pin on the result, the destination rule, and the replay are decided alike.
Both arms of `approve` admit the pin with no target, so a missing pin is
named the same way in each. A preview under a shared hold creates no
coordination file (I6): the reader's absence is remembered and rechecked
as before.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_preview_decides_the_pin` | tree G with a stale approval: the preview under the stale pin and under a pin no approval has answers `@project.staleApproval`, exit 1, as its `--write` twin, tree equal; on a fresh tree G the preview of an edit that voids the pin answers `@tool.actionDenied` as its write | start head: the preview under `PIN` answered exit 0, `@command.ok`, no diagnostic, and the write exit 1 with `@project.staleApproval` |
| `atk_fix_edit_preview_decides_the_revision` | tree P: an edit preview and a `fmt loose.vibon` preview under a wrong `--expect-revision` answer `@tool.stalePlan`, exit 1, as their writes, `resultingRevision: null`, tree equal | start head: the edit preview answered exit 0, `@command.ok`, no diagnostic |
| `atk_fix_edit_approve_preview_decides` | `approve @gate` previews under a wrong revision, a pin no approval has, the pin of the approval it would renew, and a stale pin answer as the write: `@tool.stalePlan`, `@project.staleApproval`, `@tool.actionDenied`, `@project.staleApproval` | start head: the preview under the wrong revision answered exit 0 with its presentation, and the write exit 1 with `@tool.stalePlan` |
| `atk_fix_edit_preview_creates_nothing` | on a tree with no coordination file, an edit preview and a `fmt` preview under the tree's revision leave the listing unchanged, and no coordination file appears | a guard of I6: passes on the start head, whose previews held shared too |

Commit `a792d4ec`, with RE-10.

### RE-07

**Ruling.** Nothing follows the operand of a section, for every declaration
that has sections: a member, a `fn`, a `proc`, an `impl`, or a `case` after
it is a syntax rejection of the operation, as a second operand is.

**Fix.** The run of a section's text ends at an item of the owner's list (a
declaration, an `impl`, a `case`), so such an item is the token after the
node, `@syntax.invalidForm` located at it.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `fix_edit_nothing_follows_the_operand_of_a_section` (vibra-syntax) | for every construct of `CONSTRUCTS` that has a row of `ADMISSIBLE_SECTIONS` and every section `admitted_sections` gives it (so `.of`, `.visibility`, `.doc`, `.given`, `.where`, `.representation` of a `type`, and `.visibility`, `.doc`, `.given` of an `interface`, among the rest), the operand alone parses, and the operand followed by a `fn`, a `proc`, an `impl`, or a `case` is rejected; a section without an operand in the test's table fails the test | start head: `type.of: "{v: I32} fn evil returns n: I32 do return 2i32 endfn" parsed as Ok(5)` |
| `V2-TOOL-fix-edit-section-then-member-syntax` | the review's text at `@app.model.Shape.visibility`: refuted, `@syntax.invalidForm` at the `fn` of the text, `plan: null` | start head: "verdict mismatch: expected refuted, got accepted" |
| `atk_fix_edit_section_text_carries_no_member` (vibra-cli) | the review's line at `@app.all.Box.visibility`, without and with `--write`: `@command.diagnostics`, `@syntax.invalidForm`, `plan: null`, the tree equal | start head: the preview answered a plan |

Commit `1e8c173e`.

### RE-08

**Ruling.** Overlap is a relation between slots: two operations conflict
when one slot is the other or contains it, so two different sections of
one declaration, present or absent, never do and are composed in canonical
order whatever the order of the list, while two operations on one absent
section do.

**Fix.** The planner compares absent sections by slot, and the composer
gathers the absent sections written at one place and orders them by their
rank in the canonical section order.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `fix_edit_every_pair_of_absent_sections_is_one_plan` (vibra-workspace) | every pair of sections `ADMISSIBLE_SECTIONS` gives a `fn` and `double` lacks, in both orders, is never `@tool.invalidPlan`; both orders give the same text with the sections in canonical order; a pair with a section only the standard library admits gives one answer in both orders | start head: `given` and `requires` answered `Invalid(…)` |
| `fix_edit_one_absent_section_twice_is_an_invalid_plan` (vibra-workspace) | the same absent section twice is `@tool.invalidPlan` | a guard; passes on the start head |
| `V2-TOOL-fix-edit-plan-two-absent-sections`, `V2-TOOL-fix-edit-plan-two-absent-sections-reversed` | the review's plan (`visibility` and `ensures` of `half`) in both orders: accepted | start head: "verdict mismatch: expected accepted, got refuted" |
| `atk_fix_edit_two_absent_sections_one_plan` (vibra-cli) | the review's plan with `--write` in both orders writes the same bytes, `requires`, `ensures`, `visibility`, `do` in that order; the same section twice is `@tool.invalidPlan` without and with `--write`, the tree equal | start head: `@tool.invalidPlan`, "the slots of operations 0 and 1 of `src/app/math.vib` nest or overlap" |

Commit `bec861fd`.

### RE-09

**Ruling.** A subject whose module name the layout rejects names no module
and no place for one: `@command.invalidInput`, decided when the subject is
resolved, before any plan.

`@app.MATH` beside `math.vib`: the layout rule of chapter 04 compares names
with exact case and makes two paths under one root that differ only by
case `@module.caseCollision` on every host, so the name is one the layout
rejects, not a valid name a volume folds. It is invalid input on every
host, as a reserved word is; the alias refusal of Q17 does not arise.

**Fix.** Resolution of a module to create checks each segment against the
source identifier grammar and the reserved words, and each prefix of its
path against the files and directories of its unit with ASCII case folded.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `fix_edit_a_name_the_layout_rejects_selects_nothing` (vibra-workspace) | `@app.do`, `@app.MATH`, `@app.Deep.other` beside `deep/util.vib`, and `@app.deep.Util` are invalid input; `@app.deep.other` creates `src/app/deep/other.vib` | start head: `@app.do` answered `Plan(…)` |
| `atk_fix_edit_rejected_module_name_is_invalid_input` (vibra-cli) | the review's lines, `edit insert @app.do` and `@app.MATH`, without and with `--write`: exit 2, `@command.invalidInput`, the tree equal | start head: `@app.do` answered a plan |

No case: a refuted `edit` case states no payload for invalid input, so it
cannot tell invalid input from a plan whose result has errors, and a case
for these subjects passes on the start head.

Commit `bec861fd`.

### RE-10

**Ruling.** The expected revision and the pin on the pre-state need the
capture alone and are decided before the plan, so a command under a pin
that does not hold answers `@project.staleApproval` whatever else is wrong
with it, and one under a wrong expected revision answers `@tool.stalePlan`.

**Fix.** The order of `apply` is the hold and the capture, the expected
revision, the pin on the pre-state, the plan, the bound, the pin on the
staged result, the destinations and the preflight, and the replay; the
module doc of `apply.rs` and the architecture's list of the write path
state it. A command refused before its plan answers `plan: null`,
`applied: false`, `resultingRevision: null`; `approve` answers the empty
payload, which `command-result.json` admits for a refusal.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_pin_before_the_plan` | the review's two lines on tree G under the stale pin, a syntax rejection and a plan whose slots nest, answer `@project.staleApproval` alone, tree equal; on tree P a syntax rejection under a wrong expected revision answers `@tool.stalePlan`, previewed and written | start head: the first line answered `@syntax.invalidForm` and `@syntax.unmatchedDelimiter` |

Two rows of the start head describe the old order and now state the new:
`atk_approve_write_expect_revision` of `vibra-cli` reads the empty payload
where it read `written: false` in a presentation, and the row of the same
name of `vibra-workspace` reads `Applied::Stale(None, _)` and no check
where it read the plan's bits. The sentence that decides both is the
ruling's order: the expected revision is decided before the plan, and the
plan of `approve` holds its check and its presentation.

Commit `a792d4ec`, with RE-06.

### RE-11

**Ruling.** The root of a unit of a local package comes from the project
file that declares it (the target's `root`), not from a captured module.

**Fix.** A captured unit carries its declared root, `tests` for `@tests`,
whether or not it holds a module, and resolution builds the path of a new
module from it. This needed one field and its accessor on `SourceUnit` in
`crates/vibra-workspace/src/snapshot.rs`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `fix_edit_an_empty_dependency_unit_is_a_place` (vibra-workspace) | an insert into a `@path` dependency's unit that holds no module creates `lib/money/src/money/cents.vib` | start head: "not a plan: InvalidInput(\"the root of `@money` is not known\")" |
| `fix_edit_a_unit_of_std_stays_invalid_input` (vibra-workspace) | `@std.fresh`, `@std.assert`, and `@nope.fresh` are invalid input | a guard; passes on the start head |
| `atk_fix_edit_insert_into_an_empty_dependency_unit` (vibra-cli) | the review's line, `edit insert @money.cents … --write` on tree P with `money`'s one module removed, creates `money/src/money/cents.vib`; `edit insert @std.fresh` is exit 2, the tree equal | start head: `@command.invalidInput` |

Every dependency M3 resolves locally is a `@path` dependency, so `@nope`, a
unit no package declares, stands for a package that is not local. No case:
a target root must exist and the corpus cannot hold an empty directory.

Commit `bec861fd`.

### RE-12

**Ruling.** `replace` at a module that does not exist is
`@command.invalidInput`, as `remove` of one is: chapter 05 gives creation
to `insert` alone.

**Fix.** The planner refuses `replace` of a module slot that does not exist
before any plan.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `fix_edit_replace_of_an_absent_module_is_invalid_input` (vibra-workspace) | `replace` and `remove` of `@app.newmod` are invalid input | start head: `replace` answered `Plan(…)` |
| `V2-TOOL-fix-edit-replace-absent-module` | `replace` at `@app.newmod`: refuted | start head: "verdict mismatch: expected refuted, got accepted" |
| `atk_fix_edit_replace_creates_nothing` (vibra-cli) | the review's lines, `edit replace @app.newmod …` and `edit remove @app.other`, without and with `--write`: exit 2, `@command.invalidInput`, the tree equal | start head: `edit replace` answered a plan |

Commit `bec861fd`.

### RE-13

**Ruling.** The directories closed to a syntax-only `fmt` are the ones Q63
names, the workspace's own `dep/` and `approvals/`; a directory of either
name anywhere else is an ordinary directory.

**Fix.** The syntax-only rule tests the first name of the path alone. Q63
now names the workspace's own directories in so many words.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_fmt_closed_directories_are_the_roots` (vibra-cli) | `fmt --write` of `notes/dep/x.vibon`, `notes/approvals/x.vibon`, and `notes/other/x.vibon` writes each; `fmt --write` of `dep/loose.vibon` and `approvals/x.vibon` at the root is exit 2, the tree equal | start head: `notes/dep/x.vibon` answered `@command.invalidInput` |

The root rows check `--write` alone: whether a preview decides what the
write decides is RE-06's.

Commit `26f999ba`.

### RE-14

**Left open.** A `@path` dependency that lies under `dep/` is the owner's
question; no code and no chapter changed for it. The decided answer of Q17
decides a destination

> from the unit list of the snapshot captured under the hold, never from
> the plan's path.

and goes on: "A subject in `@std` or under `dep/` is invalid input". Q63,
as the review read it, said "A file under `dep/` and a file under
`approvals/` stay closed". The tool lets the unit list decide: a module of
a `@path` dependency whose directory is `dep/money` is edited and
formatted, and a file under the workspace's `dep/` that is no module is
refused. The question is
[Q64](../spec-questions.md#q64-a-path-dependency-under-dep), open, with
that behaviour as its recommended answer.

### RE-15

**Ruling.** The envelope's `workspaceRevision` and `approvals` describe one
snapshot, the one the command read first, the tree before the write for a
mutating command, and a command that checks it (`query`, `approve`, and
`edit` with and without `--write`) states `@current` where `check` does;
`@unchecked` stays for a syntax-only `fmt`.

**Fix.** `apply::Outcome` carries `approvals`, the states of the capture's
approvals as the check the command ran on it decided: the check of a pin,
or the planner's check of the snapshot before, which `Proposal` now
carries. Where the command ran neither, the states come from the bytes,
and no check runs only to fill the list. The pin on the pre-state is
decided on that list, the worst render of the bound renders it, and every
answer of `edit`, `fmt`, and `approve` states it, so a write no longer
states the tree it left: `Written` lost its `approvals`, and `Renewal`
lost `approvals_after` and the two fields only it read. `approve` states
the check of its renewal; its payload's `previous` is the approval found
and `approval` the one written, as before. `query` states the check it ran
for its members (`QueryResult::approvals`), and the bytes when it ran
none.

Whether each command already ran the check for its own answer:

| Command and form | Check of the snapshot read first | `approvals` |
| --- | --- | --- |
| `edit replace`, `insert`, `remove`, `fix`, `plan`, previewed or written, whose plan is staged | the planner's, for the plan's postconditions and voids | as that check decided |
| the same, refused before staging: a syntax rejection, an invalid, ambiguous, or stale subject, slots that nest | none | from the bytes |
| any mutating command refused by the expected revision | none | from the bytes |
| any mutating command under `--expect-approval` | the pin's | as that check decided |
| `approve TARGET`, previewed or written, of a binary target | the renewal's, which also refuses on an error | as that check decided |
| `approve` of a name that is no binary target | none | from the bytes |
| `fmt` with no pin | none: a module's candidate is checked, not the snapshot read | from the bytes, `@unchecked` |
| `query` with a member or expansion that reads the check (`context`, `signature`, `type`, `effects`, `visibility`, `diagnostics`, `references`, `effectWitnesses`, and the expansions that read facts) at a slot, or an expansion that reads the package | the query's | as that check decided |
| `query` with no such member, the structural query | none | from the bytes, `@unchecked` |

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_envelope_one_snapshot` | the review's table on tree G, each line naming the revision `check` names before it: `query @gate.main.meanText --include signature`, the edit preview, and the edit write state the approvals `check` states there, `@current`; the structural `query @gate.main.meanText` and `fmt src/gate/main.vib` state `@unchecked`; on a fresh tree G the write that voids states `@current` beside its plan's void with `@file tests/helpers.vib`, and `check` on its `resultingRevision` states `@stale` with that cause | `feb69b57`: `query @gate.main.meanText --include signature` stated `@unchecked` where `check` states `@current` |
| `atk_fix_edit_envelope_unchecked_before_the_check` | an edit refused by a syntax rejection of its text and one refused by a wrong expected revision, previewed and written, state `@unchecked`, tree equal | `adcdba7c`, which checked for every edit: `@current` |
| `atk_fix_edit_approve_envelope_one_snapshot` | `approve @gate --write` on tree G with a stale approval: the envelope names the revision it read and states `@stale` with its `@file` cause, as `check` does there; `previous` is `@stale` with the identity found, `approval` is `@current`, and `check` then states the written identity `@current` | `feb69b57`: the envelope stated the written approval `@current` |

Three rows stated the old rule and now state the ruling, which decides each
by "the envelope's `workspaceRevision` and `approvals` describe the same
snapshot: the one the command read first":

- `atk_approve_write_creates_document` (vibra-cli) expected the envelope to
  state the written approval; the tree it read holds none, so it states
  none, and the following `check` states the written one `@current`.
- `atk_approve_write_renewal` (vibra-workspace) read the written approval
  `@current` from `Renewal::approvals_after`; it now reads the approval
  found `@stale` from the outcome, and the following check still states
  the written one `@current`.
- `atk_edit_apply_pin_refusals` (vibra-workspace) read the stale approval
  from the written result; it now reads it from the outcome, the tree the
  write read, and a check of the tree after states it stale too.

`atk_approval_matrix` (vibra-cli) keeps its expectation that a structural
`query @workspace` states both approvals `@unchecked`.

Commits `adcdba7c` and the step's last commit, which takes out the check
`adcdba7c` added to the commands that ran none.

### Cross rows

The rows where a fix of 26a meets a fix of 26b. Each was seen failing on
`6b7d88d4`, the head that holds 26b and the identity repair, with the
sources of `crates/vibra-cli/src`, `crates/vibra-workspace/src`, and
`crates/vibra-schema` of that commit.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `atk_fix_edit_cross_fmt_link_stale_pin` | RE-02 and RE-06: on tree G with a stale approval, `fmt` of a file link under the stale pin answers `@project.staleApproval`, the pin first, previewed as written; without the pin the link is `@module.ioError`, exit 3, in both arms; tree equal | `6b7d88d4`: the preview answered exit 5, `@command.trap` |
| `atk_fix_edit_cross_two_sections_stale_revision` | RE-08 and RE-10: the plan of two absent sections under a wrong expected revision answers `@tool.stalePlan` with `plan: null`, previewed as written, tree equal | `6b7d88d4`: the preview answered exit 0 |
| `atk_fix_edit_cross_absent_module_stale_pin` | RE-12 and RE-10: `replace` at a module that does not exist, with `--write`, under a stale pin answers `@project.staleApproval`, the pin first; without the pin it is invalid input; tree equal, no module created | `6b7d88d4`: the pinned write answered exit 2, invalid input |
| `atk_fix_edit_fmt_closed_directories_preview` | RE-13 and RE-06, the case 26b left to 26a: a `fmt` preview of a file under the workspace's `dep/` or `approvals/` answers invalid input as its write does, tree equal | `6b7d88d4`: the preview of `dep/loose.vibon` answered exit 0 |

Commit `4b6f6e93`; `v0.0.2/m3-repair` at `6b7d88d4` was merged in
`66058b33`.
