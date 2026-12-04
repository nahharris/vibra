# The fixes of the review of the edit lane

This document is the evidence of [step 26](../steps/26-fix-edits.md). It
maps each finding of the [review of the edit lane](review-edits.md), which
read the code of `72654686`, to the integrator's ruling, the rows that show
the fix, how each row was seen failing, and the commit that holds the fix.
The fixes start from `7d744e26`; "the start head" below is that commit. A
row seen failing on the start head was run with the sources of
`crates/vibra-syntax/src` and `crates/vibra-workspace/src` of the start head
and the cases and tests of the step. Each sentence a ruling adds to
chapter 05 has a row of the [specification batch](../spec-batch.md) citing
"step 25 review".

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
