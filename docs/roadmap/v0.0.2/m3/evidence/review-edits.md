# Review of the edit lane

This document is the evidence of [step 25](../steps/25-review-edits.md). It
is an adversarial review of the code that plans and writes an edit: the
publish primitive of `vibra-fs-scope` on its three platforms, the slots and
their fragments, the plan and its report, the coordination of readers and
writers, the write itself, and `fmt --write`. The review reads that code
against [05 Tooling](../../../../spec/05-tooling.md),
[03 Effects](../../../../spec/03-effects.md#filesystem-policies), the decided
answers of the [questions](../spec-questions.md), and rows I6 to I11, I13,
I17, and I28 to I32 of the [architecture](../architecture.md), section 2. It
tries to make the tool write where it must not, write under a name that
refers to a partial document, let a vibra command read a tree between two
moves, report written what is not, begin a write whose report is not
returned, report in a plan less than the result changes, say something
false after a move failed, or refuse what the principle admits. It changes
no code.

## 1. Reviewer, machine, and commit

| | |
| --- | --- |
| Reviewing model | `claude-fable-5-2` |
| Commit reviewed | `72654686` (`7265468660e3eb237c5765406a7c3951aece2777`) |
| Tool | `target\debug\vibra.exe` built from that commit by `cargo build --locked --offline -p vibra-cli`, `toolVersion` `0.0.1` |
| Machine | Windows 11 Home, build 10.0.26300; the probes run on the NTFS volume `C:`, under `%TEMP%\vibra-m3-25-probes` |
| Links | Developer Mode is on: a file symbolic link, a directory symbolic link, a junction, and a hard link are each created without elevation |
| Processors and memory | 22 logical processors; between 11 and 15 GB of memory free while the probes ran |
| Short names | The volume generates 8.3 short names: `dir /x` shows `LONGFI~1.VIB` for a file created with a long name. `fsutil 8dot3name query C:` needs elevation and answers `Erro 5: Acesso negado.` (the system's messages are in Portuguese) |
| Case sensitivity | `fsutil file setCaseSensitiveInfo DIR enable` succeeds on a directory of the probe directory |
| Settings | No system setting was changed |
| Linux and macOS | Not run here. Their rows are read from the adapter's code and from the log of run 47398715072 of the repository's checks (`gh run view 47398715072 --log`), a run on commit `5fe03285` whose `crates` directory equals the reviewed commit's (`git diff --stat 5fe03285 72654686 -- crates` prints nothing); all seven jobs of the run succeeded |
| `approve --write` | Answers `@tool.unavailable` ("`approve --write` is not available in this release"), so an approval a probe needs current is renewed by hand |

The review has 15 findings: 2 blockers, 4 major, and 9 minor.

## 2. Findings

A finding is a behaviour of the tool that a sentence of a chapter or of a
decided answer contradicts, and that a probe reproduces. Its class says what
is wrong: `write` (the tool writes, creates, or removes what it must not, or
under the wrong name), `report` (a result or a plan states something false
or less than what changed), `coordination` (a command reads or writes where
a hold must exclude it, or is refused where none does), `refusal` (the tool
refuses what the principle admits, or admits what a chapter refuses),
`subject` (a slot or a subject resolves to the wrong node, or a fragment is
accepted in the wrong shape), `case` (a test or a conformance expectation a
chapter contradicts), or `specification` (the chapters are silent or
disagree, and the review does not decide). Its severity is `blocker` when
bytes are written or lost that the result does not state, or a write lands
outside the tree or under a pin; `major` when a result or a plan is false or
incomplete in a way a repair loop would act on, or a hold does not exclude;
and `minor` for anything else a user can observe.

| Finding | Class | Severity | Title |
| --- | --- | --- | --- |
| [RE-01](#re-01) | `report` | blocker | A project-file edit whose result has no snapshot is written, and the command then answers `@command.trap` with an empty payload |
| [RE-02](#re-02) | `write` | blocker | `fmt PATH --write` follows a symbolic link or a junction inside the root and reports the path it was given |
| [RE-03](#re-03) | `report` | major | An applied result is not read from the tree: a change behind the tool after the replay yields a path and a revision the tree does not have |
| [RE-04](#re-04) | `report` | major | A write refused as stale or under a pin answers `@command.trap` when its plan has no document |
| [RE-05](#re-05) | `report` | major | A `fmt` preview under a pin whose approval is stale answers `@command.trap` |
| [RE-06](#re-06) | `refusal` | major | A preview decides neither the pin nor the expected revision |
| [RE-07](#re-07) | `subject` | minor | The text of a section of a `type` or an `interface` may carry a member declaration after its operand |
| [RE-08](#re-08) | `refusal` | minor | Two absent sections of one declaration cannot be written in one plan |
| [RE-09](#re-09) | `refusal` | minor | An insert whose module name the layout rejects is answered as an I/O failure |
| [RE-10](#re-10) | `refusal` | minor | Under a stale pin a write answers a syntax rejection or `@tool.invalidPlan` before the pin |
| [RE-11](#re-11) | `refusal` | minor | An insert into a dependency's unit that holds no module is invalid input |
| [RE-12](#re-12) | `subject` | minor | `replace` at a module that does not exist creates it |
| [RE-13](#re-13) | `refusal` | minor | `fmt --write` refuses a file beneath any directory named `dep` or `approvals` |
| [RE-14](#re-14) | `specification` | minor | A `@path` dependency that lies under `dep/`: two sentences disagree |
| [RE-15](#re-15) | `specification` | minor | The `approvals` list of an edit's envelope: which snapshot, and which check |

## 3. Probes

A probe is one attempt to make the tool contradict a chapter. Most probes
run the command line on a tree, a small workspace written under the probe
directory for that probe alone. The others drive the engine through the
coordination hook, a seam of `crates/vibra-workspace/src/edit/coordination.rs`
that calls a function of the test at each named step of a capture or a
write (`Planned`, `Rendered`, `Replay`, `Stage`, `StageWrite`, `StageFlush`,
`Move`, `Identity`, `Flush`, and the steps of the lock), so a test can
change the tree, start another reader or writer, or return a failure at
that step. Such a probe is a temporary test written beside the tests of
`crates/vibra-workspace/tests/it/`, run alone, and removed; its text is
printed under [The temporary tests](#the-temporary-tests). Where a probe
cites an existing test, the review read what the test asserts and ran it.

The table lists every probe, 75 in all: 55 hold, 17 fail, and 3 were not
run. A probe **holds** when the tool did what the chapters say, and
**fails** when it led to a finding; a probe of two parts of which one led
to a finding is counted as failing. The column "Guide" gives the position
of the probe in the list of the guide's task 2, its items counted in the
order written, 1 to 43, one to each semicolon; every item has an answer.

Two trees serve most probes. **Tree P** is the tree of the conformance case
`V2-TOOL-edit-replace-body`:

```text
project.vibon
{format: @project.v2 package: {name: "t" version: "0.1.0"} targets: [{name: @app kind: @lib root: "src/app"}] dependencies: ["money": {kind: @path path: "money"}]}

money/project.vibon
{format: @project.v2 package: {name: "money" version: "0.1.0"} targets: [{name: @money kind: @lib root: "src/money"}] dependencies: [:]}

money/src/money/cents.vib
fn cents returns r: I32 do
  return 100i32
endfn

src/app/io.vib
use @std.fs.DirReadText enduse

use @std.fs.DirWriteText enduse

proc copy returns r: I32 performs {DirReadText} do
  return 0i32
endproc

src/app/math.vib
// imports
use @money.cents as str enduse

fn double
  takes {n: I32}
  returns twice: I32
  do
    return I32.add(n n)
endfn

fn quad
  takes {n: I32}
  returns q: I32
  do
    return double(double(n))
endfn

fn half
  takes {n: I32}
  returns h: I32
  requires Ordered.greater(n 0i32)
  do
    return n
endfn
```

and `src/app/model.vib` and `tests/math.vib`, which no probe edits. Its
revision is `sha256:c6a5caaf…`. **Tree G** is the tree of the case
`V2-TOOL-edit-replace-test-voids-approval`: a binary target `@gate`, a
`@path` dependency `gate-pure`, a test unit with `tests/helpers.vib`, and
the approval `approvals/gate.vibon`, current, whose identity
`sha256:663a7acd…` the probes pass as **the pin**, the operand of
`--expect-approval`. `ZERO` stands for `sha256:` followed by 64 zeros, a
digest no approval and no revision has. In a command line the tool runs in
the tree's directory, and a text operand is a VIBON string, written here as
PowerShell passes it.

**The tree comparison.** One script lists a tree recursively: for every
entry its kind, its link type and target, its read-only attribute, its
length, and the SHA-256 of its bytes. "Tree equal" means the listing after
the command equals the listing before it. After a command given `--write`
the comparison leaves out the coordination files (`.vibra-lock`), which such
a command creates in every package of its set, also when it is refused; a
read-only command creates none, and its comparison leaves nothing out.

| Probe | Guide | What was tried | Answer | Finding |
| --- | --- | --- | --- | --- |
| P01 | 1 | A target root spelled `SRC/APP` in the project file over the directory `src/app`; `check` accepts the tree and names its modules `SRC/APP/…`; then `edit replace @app.math.double.do '"return n"' --write` | holds: exit 3, `@module.ioError` "the path is not the real name of its directory" at `SRC/APP/math.vib`, nothing written, tree equal | |
| P02 | 1 | `fmt --write` through a path that differs by case from the real name, and through an 8.3 short name; an edit whose subject names the project file in another case | holds: each is `@command.invalidInput`, tree equal | |
| P03 | 2 | The source root `src/app` moved away and replaced by a junction to a directory outside the tree, at the steps `Planned` and `Rendered` of a write (test `re25_junction_between_capture_and_move`) | holds: `@module.ioError` "the destination's directory is refused: a link, a junction, or another volume is in the way", nothing written, the outside directory unchanged | |
| P04 | 2 | The same exchange at the first `Stage` step, after the replay and the preflight and before the reserved file is created | fails: the write is `Applied`, the bytes are in `src/app-real/math.vib`, and the name `src/app/math.vib` holds the old body; nothing is written outside the tree | [RE-03](#re-03) |
| P05 | 2 | The same exchange at `StageFlush` and at `Move` | not run: the system refuses to rename the directory while the reserved file in it is open, `Acesso negado. (os error 5)` | |
| P06 | 3 | A leftover reserved file `src/app/.math.vib.vibra-publish` that is a regular file, then a hard link to a file outside the tree, before `edit replace @app.math.double.do '"return n"' --write` | holds: the name is removed and the write applies; the outside file keeps its bytes | |
| P07 | 3 | The leftover reserved name is a directory, a read-only file, or a symbolic link to a file inside the root | holds: exit 3, `@module.ioError` "the reserved file of `src/app/math.vib` cannot be created: the destination is not a regular file", "…: Acesso negado. (os error 5)", and "…: a link, a junction, or another volume is in the way"; tree equal each time | |
| P08 | 3 | The leftover reserved name is a symbolic link or a junction that leaves the root | holds: every command on the tree, `check` included, answers `@module.pathEscape` ("the entry resolves outside its source root"), the edit is invalid input, tree and outside target equal | |
| P09 | 4 | A reader of the dependency's own directory suspended at the end of its capture while the root's writer runs over both packages; then a reader of the root suspended while the dependency's own writer and the root's writer run (test `re25_readers_and_writers`, D1 and D2) | holds: each writer is `@project.busy` naming the package the reader holds, tree equal, and each reader names the revision of the unchanged tree | |
| P10 | 4, 5 | The root's writer of three documents suspended before its last move; beside it a reader of the root, a reader of the dependency's own directory, and a writer of the dependency (D3); the existing `atk_coordination_no_read_between_moves` | holds: both readers are `@project.busy` with no revision, the dependency's writer is `@project.busy`, and the suspended writer then applies | |
| P11 | 6 | A set that grows during discovery: the existing `atk_coordination_discovery_grows_set`, which asserts the recorded events (the root held shared, released, then both packages held in the byte order of their paths, then released) and that a discovery naming a new package on every round is `@project.busy` with no revision after `ROUNDS` rounds | holds: the test passes, and what it asserts is the chapter's "released and acquired again, a bounded number of times" | |
| P12 | 7 | Two writers whose first packages differ: the existing `atk_coordination_one_order`, which suspends one writer with its first lock taken and runs the other, in both arrangements, and asserts that every acquisition is in byte order and which writer applies | holds: the test passes; suspended on the root, the dependency's writer applies and then the root's; suspended on the dependency, the root's writer is busy | |
| P13 | 8 | A reader that starts with no coordination file while a writer creates it: the root's reader suspended after its last read while the dependency's first writer writes (D4), and while the root's first writer writes three documents (D5); the existing `atk_coordination_first_write_race` and `atk_coordination_concurrent_first_creation` | holds: in both the reader names the revision of the tree after the write, never the one before and never a mix | |
| P14 | 9 | A writer killed while it holds the exclusive locks of both packages: the existing `atk_edit_apply_killed_between_moves`, which kills a child process at its second move and asserts that a capture is `@project.busy` while the child lives and holds within a second after it died | holds: the test passes; no file is removed by anyone before the next command | |
| P15 | 10 | A coordination file that is a directory, a symbolic link, or a hard link, before `check` and before a write | holds: `@project.ioError` "the coordination file cannot be opened: notAFile", "…: deniedReparse", and "the coordination file is no regular file with one link"; the reader exits 1 and the writer 3; tree equal | |
| P16 | 10 | A coordination file replaced after it was opened and after it was locked: the existing `atk_coordination_lock_identity`, which replaces the name at the steps `Opened` and `Locked` and asserts that a second writer is refused the lock while the first holds it | holds: on this machine the replacement succeeds at both steps and the test passes without printing `NOT RUN` | |
| P17 | 11 | A child process of a holder: the existing `atk_coordination_lock_not_inherited`, which starts a child while holding the exclusive lock, releases it, and asserts that the lock is acquired again within a second while the child lives | holds: the test passes | |
| P18 | 12 | A failure returned at every step before the first move of a write of three documents and of a write that creates a module in a new directory (test `re25_failure_at_every_step_before_the_first_move`) | holds: a failure at `Stage`, `StageWrite`, or `StageFlush` of any document, or at `CreateDirectory`, ends the write as a failure with every `written` false and the files of the tree equal; the other steps return nothing the write can fail on, and it applies. After a failed stage of the created module the new directory `src/app/deep/` stays, empty, which the architecture states: "Directories are created before any reserved file and are not undone" | |
| P19 | 12 | A failure at each move of a plan of three documents, through the command line (another program holds the first, second, or third destination open without sharing deletion) and through the hook (test `re25_failure_at_each_step_of_three_moves`) | holds: exit 3, `@command.operationalFailure`, `@module.ioError` at the failed document, `applied: false`, `written` true for exactly the documents moved before it, the tree holding exactly those, no reserved file left, `resultingRevision` equal to the revision the next `check` names (`sha256:34d64065…` after one move, `sha256:7095a5de…` after two), and the notice "the write stopped: this report describes the plan, not the tree" | |
| P20 | 12 | A kill between two moves, then `check` and a pinned command: the existing `atk_edit_apply_killed_between_moves`, which asserts that the next capture names the revision of the mixed tree, that a write expecting the old revision is `@tool.stalePlan`, that a pinned write is `@project.staleApproval` with the approval `@stale` by the moved file, and that the next writer removes the leftover reserved file and applies. Through the command line, a write over tree G stopped after its first move by a held destination | holds: the test passes; on the stopped write the envelope and the next `check` state the approval `@stale` with the cause `{@file, gate-pure/src/gatePure/paths.vib}`, and `check --expect-approval PIN` and a pinned write are `@project.staleApproval` | |
| P21 | 13 | A failure returned at the directory flush after each move (the same test, the `Flush` steps); the existing `atk_edit_apply_directory_flush_failed` | holds: the moved document is `written: true`, `durable: false`, the documents after it are not written, the revision is the tree's; a failure at the last flush leaves `applied: true` in an interrupted result. On Windows the adapter's directory flush returns at once, so the failure is the hook's | |
| P22 | 14 | A created document's name that appears after the preflight: the existing `atk_edit_apply_create_no_replace`, which writes the file at the `Move` step and asserts a failure with nothing written and the arrival's bytes kept | holds: the test passes | |
| P23 | 15 | A reader holding a destination across its move: another program holds `src/app/math.vib` open without sharing deletion, then sharing read, write, and deletion | holds: without the share the move fails ("NTSTATUS 0xc0000043"), nothing is written, tree equal; with it the write applies and the reader's handle still reads the old bytes | |
| P24 | 16 | A destination with two hard links | holds: exit 3, `@module.ioError` "the destination is refused: the destination has more than one link", tree equal | |
| P25 | 17 | A destination made read-only after the preflight, at `Stage` and at `Move`, for a plan of one document and for the second document of two (test `re25_changes_after_the_replay`) | holds: "the move of `src/app/math.vib` failed: NTSTATUS 0xc0000022"; with one document nothing is written; with two the first is written, the second is not, and the revision is the tree's | |
| P26 | 18 | A read-only destination on each platform against the platform table. Windows: one read-only destination of a plan of two documents | holds: on Windows exit 3, `@module.ioError` whose message ends "the destination is read-only", before any file is staged, tree equal. On Linux and macOS the table says the rename replaces a file whose mode is read-only; the log shows `atk_posix_read_only_destination` ran and passed on both, `atk_publish_read_only_destination` ran on Windows alone, and the engine's row printed `NOT RUN: the read-only attribute is a Windows destination refusal` on both | |
| P27 | 19 | Each of the three exchanges inside the held directory on Linux and macOS, by reading: `crates/vibra-fs-scope/src/lib.rs`, "The by-name window on Linux and macOS", and `atk_posix_exchange_undetected_recorded`, which asserts that the documentation lists exactly the three and that no comment of the crate claims the adapter detects one, then makes each exchange through the seam and asserts the adapter reports nothing | holds: the documentation claims no detection. The log shows the test ran and passed on Linux and macOS; on Windows it printed `NOT RUN ATK-posix-exchange-undetected-recorded: the adapter of this platform makes no POSIX call; the Windows rows of step 05 hold` | |
| P28 | | The installed-object check after a rename: the existing `atk_edit_apply_installed_object_checked`, which exchanges the destination between the move and the check | not run on this machine: `NOT RUN: the destination cannot be exchanged while the staged file is open: Acesso negado. (os error 5)`. The log shows the same refusal on the Windows runner, and the test run and passed on Linux and macOS | |
| P29 | 20 | An unedited imported module changed between the capture and the replay: the existing `atk_edit_apply_replayed_changes_are_stale`, which appends to `src/app/model.vib` at `Rendered` | holds: `@tool.stalePlan`, nothing written | |
| P30 | 20 | The same module changed after the replay, at `Stage` and at `Move` (test `re25_changes_after_the_replay`) | fails: the write is `Applied` and its `resultingRevision` is not the revision of the tree | [RE-03](#re-03) |
| P31 | 21 | A file only the staged capture read, changed in the same interval: the second half of the existing `atk_edit_apply_dependency_added`, which rewrites a module of the dependency a project edit adds, at `Rendered` | holds: `@tool.stalePlan`, the project file unchanged | |
| P32 | 22 | A plan that adds, on an unchanged tree, a dependency whose directory exists, with a `use` of it; the first half of the existing `atk_edit_apply_dependency_added`, which also asserts that the writer holds the added package exclusively | holds: `applied: true`, `@command.ok`; the test passes | |
| P33 | 23 | A path the captures found absent that appears before the replay: the third row of `atk_edit_apply_replayed_changes_are_stale` (`src/app/util.vib` written at `Rendered`) | holds: `@tool.stalePlan`, nothing written | |
| P34 | 24 | Two writers planned from one revision (`--expect-revision` of tree P on both), run in both orders | holds: the first applies, the second is `@tool.stalePlan`, tree equal after it | |
| P35 | 25 | A text that closes its construct early, is a section, holds a second declaration, holds a `use`, is two operands, or holds an unterminated string, with `--write`, at 51 slots: declarations, members, cases, imports, tests, and the sections of each, in a module written for the purpose and in the project file | holds at every slot of a `fn`, a `proc`, a `let`, a `test`, and a `use`, and at the sections of a `type` and an `interface` for a closer, a second section, a `case`, a `type`, a `use`, two operands, and an unterminated string: `@command.diagnostics` with `plan: null`, tree equal. Two statements in a `.do` slot are accepted, as a body is a list of statements | |
| P36 | 25 | The same matrix, a section of a `type` or an `interface` whose operand is followed by a `fn`, a `proc`, or an `impl` | fails: the text is accepted and written as a new member | [RE-07](#re-07) |
| P37 | 26 | A body ending in a line comment, and a `use` inserted under a leading comment | holds: both apply, and `fmt` then reports the documents unchanged | |
| P38 | 27 | A `performs {}` and an atom part respelled with spaces (`@k.( 1 )`) in a fragment | holds: the empty row is dropped and the write applies; the respelled atom gives a plan with no document, `applied: true`, `resultingRevision` the snapshot's, tree equal | |
| P39 | 28 | A section inserted out of canonical order: `visibility`, then `ensures`, written by two commands into a function that has `requires` and `do` | holds: each applies and the function reads `requires`, `ensures`, `visibility`, `do` | |
| P40 | 28 | The same two sections in one plan | fails: `@tool.invalidPlan`, "nest or overlap" | [RE-08](#re-08) |
| P41 | 29 | The only case of a variant removed | holds: a syntax rejection, tree equal | |
| P42 | 30 | `edit insert SUBJECT TEXT --write` at a directory of modules (`@app.text` over `src/app/text/child.vib`), at `@std.assert` and `@std.fresh`, at module paths that escape the unit's root (`@app."../evil"`, `@app."..".evil`, `@app."text/../../evil"`, `@app."C:\\evil"`), at a vendored tree (`@vend.v`, `@dep.vend.v`, `@app."dep/x"`, `@"dep/vend/src/vend/v.vib"`), at `@"project-lock.vibon"`, `@"approvals/gate.vibon"`, a reserved name (`@app.".math.vib.vibra-publish"`), and a unit that does not exist | holds: each of the 16 is `@command.invalidInput`, exit 2, tree equal | |
| P43 | 30 | An insert whose module name is a reserved word (`@app.do`) or differs by case from a module (`@app.MATH`) | fails: exit 3, `@module.ioError` | [RE-09](#re-09) |
| P44 | 31 | A project edit that adds a target whose root holds a module with a type error; one that adds an existing dependency | holds: `applied: true` with `@type.mismatch` at the new root's module among the `resultingDiagnostics`; the dependency applies as `@command.ok` | |
| P45 | 32 | A case inserted into a variant that an untouched `match` of another module covers | holds: `applied: true`, `@command.diagnostics`, `@pattern.nonExhaustive` at the untouched module | |
| P46 | 33 | A plan that changes a claim, a written ceiling, a performed row, a target ceiling, a recipe, a use's target, a name, or a pinned file | holds: the report carries `@claim` and `@witness`; `@ceiling`; `@effects`; `@admission` with a void by `{@file, project.vibon}` and `@claim`; `@recipe` with its leaf and a void by `@file`, `@binding`, `@claim`; `@witness` with two `uses`; `@nominal`; and a void by `{@file, tests/helpers.vib}` | |
| P47 | 34 | A widened `performs` reported as `@effects` | holds: the entry is `@ceiling`, and no `@effects` entry appears for a row the body does not perform | |
| P48 | 35 | A grant edit whose `voids` lacks the `@file` cause | holds: the causes are `@file`, `@binding`, `@claim` | |
| P49 | 36 | Under the pin, an edit whose result would void the pinned approval, with `--write`; a pinned edit that voids nothing; an unpinned edit that voids | holds: `@tool.actionDenied` ("the result would void the pinned approval `…` of `@gate`"), tree equal; the second applies; the third applies and names the approval and the cause in `voids` | |
| P50 | 37 | A pin of another target on `run`: tree G with a second binary target `@tool` and its approval | holds: `run @gate --expect-approval` with the identity of the approval of `@tool` is `@project.staleApproval` ("the pinned approval `…` of `@tool` is @unchecked"), and `run @tool` under its own is admitted | |
| P51 | 38 | A stale pin admitted because `voids` was empty: the approval made stale, then a write that voids nothing under the pin | holds: `@project.staleApproval`, tree equal | |
| P52 | 38 | The same pin, a pin no approval has, and a wrong expected revision, on a preview | fails: `@command.ok` | [RE-06](#re-06) |
| P53 | 38 | The stale pin on a write whose text does not parse, and on a plan whose slots nest | fails: the syntax diagnostics and `@tool.invalidPlan` are answered, not the pin | [RE-10](#re-10) |
| P54 | 39 | `fmt --write` of a pinned module and of `project.vibon`, each with the pin and without it | holds: with the pin `@tool.actionDenied`, tree equal; without it the file is written and `voids` names the approval with the cause `@file` | |
| P55 | 39 | `fmt --write` of a standalone `.vibon` file under a stale pin | holds: `@project.staleApproval`, tree equal | |
| P56 | 39 | `fmt` of the same file under the same pin without `--write` | fails: `@command.trap` | [RE-05](#re-05) |
| P57 | 39 | `fmt --write` of a file under `dep/`: a standalone file, and a module of a `@path` dependency whose directory is `dep/money` | the standalone file holds (`@command.invalidInput`); the module is written, where two sentences disagree | [RE-14](#re-14) |
| P58 | 39 | `fmt --write` of `notes/dep/x.vibon` and `notes/approvals/x.vibon` | fails: `@command.invalidInput` | [RE-13](#re-13) |
| P59 | 40 | An approval reached through a plan or through `fmt --write`: the subject `@"approvals/gate.vibon"` and the path `approvals/gate.vibon` | holds: `@command.invalidInput`, tree equal | |
| P60 | 40 | `approve --write` itself | not run: `@tool.unavailable`, "`approve --write` is not available in this release" | |
| P61 | 41 | An applied result just under and just over the output bound of 16,777,216 bytes: tree P with a module `src/app/big.vib` of one function, comment lines, and one `let`, its head and tail not canonical so that one edit carries the whole module; `edit replace @app.big.big.do '"return 2i32"' --write` | holds: with 16,750,000 bytes of comment the write applies and prints 16,769,181 bytes; with 16,753,000 the answer is exit 1, `@tool.limitExceeded` "the envelope would exceed `outputBytes`, 16777216 bytes", `limits.reached: ["outputBytes"]`, `payload: {plan: null, applied: false, resultingRevision: null}`, tree equal, no reserved file. The bound is taken on the largest result the write can end with, so it refuses a little before the applied result would reach it | |
| P62 | 42 | A plan whose `resultingDiagnostics` holds a warning only, and one with an error | holds: `@command.ok` with `applied: true`; `@command.diagnostics` with `applied: true` | |
| P63 | 43 | `check`, `query @app.math.double`, `fmt src/app/math.vib`, and `test` beside the leftover reserved files `src/app/.math.vib.vibra-publish` and `.project.vibon.vibra-publish`, without coordination files and with them | holds: the exit code and the standard output of each of the four are byte for byte those on the clean tree, and the tree is equal, no coordination file created | |
| P64 | | `edit remove '@"project.vibon".package' --write`, and three more project-file edits whose result does not decode as a project | fails: the file is written and the answer is `@command.trap` | [RE-01](#re-01) |
| P65 | | The way back from a tree with no snapshot: `edit replace '@"project.vibon"' TEXT --write` with a whole valid record | holds: `@command.ok`, `applied: true`, `complete: false`, `workspaceRevision: null`, and a `resultingRevision` the next `check` names | |
| P66 | | `fmt PATH --write` where `PATH` is a symbolic link to a file inside the root, or lies beneath a junction to a directory inside the root | fails: the target is rewritten and the result names the path given. A junction that leaves the root holds: `@module.pathEscape` | [RE-02](#re-02) |
| P67 | | A write whose text equals the slot's text, so that its plan has no document, refused by a wrong `--expect-revision` or by a pin no approval has | fails: `@command.trap` | [RE-04](#re-04) |
| P68 | | The destination of the one document replaced, after the replay, by a symbolic link to a file outside the tree, at `Stage` and at `Move` (test `re25_changes_after_the_replay`) | holds: the staged file replaces the link, and the outside file keeps its bytes | |
| P69 | | The destination rewritten by another program after the replay, at `Stage` and at `Move` (the same test) | fails: the write is `Applied`; the other program's bytes are replaced and the result says nothing of them | [RE-03](#re-03) |
| P70 | | `edit replace @app.newmod TEXT --write` where `src/app/newmod.vib` does not exist | fails: the module is created. `edit remove @app.other --write` of a module that does not exist holds: `@command.invalidInput` | [RE-12](#re-12) |
| P71 | | `edit insert @money.cents TEXT --write` where the dependency's unit holds no module | fails: `@command.invalidInput`; the same insert in the root's unit creates the module | [RE-11](#re-11) |
| P72 | | The `approvals` list of the envelope of `check`, of an edit's preview, and of an applied edit, on tree G | fails: the preview and the applied edit list `@unchecked` the approval `check` lists `@current`, and an applied edit lists the state after the write beside the revision before it; two sentences leave it open | [RE-15](#re-15) |
| P73 | | The conformance projection of the tool's JSON: 7 pairs of documents that must project alike, 35 documents outside the domain, 38 documents of the domain, and every Unicode scalar value as a string and as a key (test `re25_projection`) | holds: the pairs project alike, the 35 are refused, and every document of the domain projects to VIBON text that reads back as the same value | |
| P74 | 5, 10 | Two rows that each waited past their bound of 30 seconds once, in a run of the whole test target of `vibra-workspace` on a loaded machine, and passed alone: `atk_coordination_dependency_writer_after_validation` and `atk_coordination_lock_identity`. By reading, what each waits for; by running, the two scenarios with every step timed, alone and beside 88 and 220 spinning threads on the 22 logical processors (test `re25_hold_timing`) | holds: it is load, and no wait of the hold is without a bound. A lock is asked without blocking (`LOCKFILE_FAIL_IMMEDIATELY`, `LOCK_NB`), at most 20 times for a package, and a set is acquired at most three times; in all 21 timed scenarios the command that met the hold made exactly 20 tries and was refused, and every writer applied. The 30 seconds are the test's own bound over its whole scenario, the work of two or three writes included, and that work is what grows: the two writes of the first row took 5 to 9 s alone, 27 to 30 s beside 88 threads, and 60 to 70 s beside 220; the two replaced-file writes of the second row, which runs a third write after them, took 8 s, 32 s, and 70 s. The 20 tries, 1.9 s alone, took up to 4.5 s and 8.6 s under the two loads, so "two seconds" is a count of tries and not a time under load | |
| P75 | 43 | `eval @app.math.double --arg VALUE`, `reference grammar`, `query @workspace`, two `fmt` previews, and seven edit previews (a body, a created module, a module created under two new directories, a removed declaration, a removed module, a project-file edit whose result does not decode, a plan over two packages), beside leftover reserved files, without coordination files and with them | holds: tree equal with nothing left out of the comparison: no file, no directory, and no coordination file is created | |

### Linux and macOS

Three rows differ by platform. For each, the log of the run named in
section 1 shows what ran and what printed `NOT RUN`:

- **The read-only destination** (P26). `fs-scope` has one row per platform:
  `atk_publish_read_only_destination` ran and passed on `windows-latest`
  alone, and `atk_posix_read_only_destination` on `ubuntu-latest` and
  `macos-latest` alone. The engine's row `atk_publish_preflight_refused` ran
  on all three, and on the two POSIX runners printed
  `NOT RUN: the read-only attribute is a Windows destination refusal` for
  its read-only part.
- **The three exchanges inside the held directory** (P27).
  `atk_posix_exchange_undetected_recorded`, `atk_posix_remove_swapped_entry`,
  and `atk_posix_reserved_source_exchanged_identity` ran and passed on
  `ubuntu-latest` and `macos-latest`. On `windows-latest` each printed
  `NOT RUN ATK-posix-…: the adapter of this platform makes no POSIX call;
  the Windows rows of step 05 hold`.
- **The installed-object check** (P28).
  `atk_edit_apply_installed_object_checked` ran and passed on
  `ubuntu-latest` and `macos-latest` with no `NOT RUN` line. On
  `windows-latest` it printed `NOT RUN: the destination cannot be exchanged
  while the staged file is open: Access is denied. (os error 5)`.

The other `NOT RUN` lines of the three `check` jobs concern objects a
platform does not have or a runner cannot prepare: a junction, a UNC path,
and an 8.3 short name on Linux and macOS; a case alias on the
case-sensitive volume of the Linux runner; a case-sensitive directory, a
mount identifier, and a name that is not UTF-8 on macOS; a remote volume
and a second device on both; and the POSIX rows of the adapter on Windows.

### The temporary tests

Three files held the temporary tests. Each stood in a test directory under
the name `review_tmp.rs`, with the line `mod review_tmp;` added to the
`main.rs` beside it, while its tests ran, one at a time, each by

```text
cargo test --locked --offline -p CRATE --test it review_tmp::NAME -- --exact --nocapture
```

and was then removed, with `main.rs` restored. None is in the commit. A
test prints what it observed and asserts nothing; the probe rows and the
findings quote that output. `P` is tree P.

The first file stood in `crates/vibra-workspace/tests/it/` and uses the
helpers of the tests beside it. Its five tests are the hook probes: P03 to
P05 (`re25_junction_between_capture_and_move`), P18
(`re25_failure_at_every_step_before_the_first_move`), P19 and P21
(`re25_failure_at_each_step_of_three_moves`), P09, P10, and P13
(`re25_readers_and_writers`), and P25, P30, P68, and P69
(`re25_changes_after_the_replay`).

```rust
//! Temporary probes of the review of the edit lane. Never committed.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::Proposal;
use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::coordination::{COORDINATION, hook, hook::Point};
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::plan::Operation;
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::coordination::bounded;
use crate::edit_apply::{
    P, case_operations, case_tree, copy_directory, listing, revision_now, step, write,
};
use crate::support::TempDir;

const NESTED: &str = "V2-TOOL-edit-insert-module-nested-directory";

fn three() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind: @replace subject: @app.io.copy.do text: \"return 1i32\"} \
         {kind: @replace subject: @app.math.double.do text: \"return I32.mul(n 2i32)\"} \
         {kind: @replace subject: @money.cents.cents.do text: \"return 200i32\"}]",
    )
    .expect("operations")
}

fn money_only() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind: @replace subject: @money.cents.cents.do text: \"return 300i32\"}]",
    )
    .expect("operations")
}

fn bits(proposal: &Proposal) -> Vec<(String, bool, bool)> {
    proposal
        .plan
        .documents
        .iter()
        .map(|document| (document.path.clone(), document.written, document.durable))
        .collect()
}

fn short(text: &str) -> String {
    text.chars().take(170).collect()
}

fn kind(applied: &Applied) -> String {
    match applied {
        Applied::Blocked(diagnostics) => format!(
            "Blocked {:?}",
            diagnostics
                .iter()
                .map(|d| format!("{:?}: {}", d.code(), short(d.message())))
                .collect::<Vec<_>>()
        ),
        Applied::Unplanned(planned) => format!("Unplanned {}", short(&format!("{planned:?}"))),
        Applied::Invalid(why) => format!("Invalid {why}"),
        Applied::Exhausted(_) => "Exhausted".to_owned(),
        Applied::Stale(proposal, d) => format!(
            "Stale {:?} at {:?}: {} bits={:?}",
            d.code(),
            d.source_id(),
            short(d.message()),
            bits(proposal)
        ),
        Applied::Denied(proposal, d) => format!(
            "Denied {:?} at {:?}: {} bits={:?}",
            d.code(),
            d.source_id(),
            short(d.message()),
            bits(proposal)
        ),
        Applied::Failed(proposal, d) => format!(
            "Failed {:?} at {:?}: {} bits={:?}",
            d.code(),
            d.source_id(),
            short(d.message()),
            bits(proposal)
        ),
        Applied::Interrupted(written, d) => format!(
            "Interrupted {:?} at {:?}: {} bits={:?} plan.applied={} complete={} postconditions={} resultingRevision={:?}",
            d.code(),
            d.source_id(),
            short(d.message()),
            bits(&written.proposal),
            written.proposal.plan.applied(),
            written.proposal.plan.complete,
            written.proposal.plan.postconditions.len(),
            written.resulting_revision
        ),
        Applied::Applied(written) => format!(
            "Applied bits={:?} resultingRevision={:?}",
            bits(&written.proposal),
            written.resulting_revision
        ),
    }
}

/// The paths added (`+`), changed (`~`), and removed (`-`) since `before`,
/// the coordination files left out.
fn changed(before: &[(String, Vec<u8>)], tree: &Path) -> Vec<String> {
    let after = listing(tree);
    let mut out = Vec::new();
    for (path, bytes) in &after {
        if path.ends_with(".vibra-lock") {
            continue;
        }
        match before.iter().find(|(old, _)| old == path) {
            None => out.push(format!("+{path}")),
            Some((_, old)) if old != bytes => out.push(format!("~{path}")),
            _ => {}
        }
    }
    for (path, _) in before {
        if !path.ends_with(".vibra-lock") && !after.iter().any(|(new, _)| new == path) {
            out.push(format!("-{path}"));
        }
    }
    out
}

fn junction(target: &Path, link: &Path) -> std::io::Result<()> {
    let plain = |path: &Path| {
        let text = path.display().to_string();
        text.strip_prefix(r"\\?\")
            .map_or(text.clone(), str::to_owned)
    };
    let output = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(plain(link))
        .arg(plain(target))
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(std::io::Error::other(
            String::from_utf8_lossy(&output.stderr).into_owned(),
        ))
    }
}

fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the review")
}

fn read_codes(directory: &Path) -> (Vec<DiagnosticCode>, Option<String>) {
    let capture = WorkspaceCapture::capture(directory, Discovery::Exact);
    (
        capture
            .diagnostics()
            .iter()
            .map(vibra_diagnostics::Diagnostic::code)
            .collect(),
        capture.revision().map(str::to_owned),
    )
}

/// T1: the source root is moved away and a junction to a directory outside
/// the tree takes its name, at each point between the plan and the move.
#[test]
fn re25_junction_between_capture_and_move() {
    for at in ["Planned", "Rendered", "Stage(", "StageFlush(", "Move("] {
        let tree = case_tree(P);
        let outside = TempDir::new("re25-outside");
        copy_directory(&tree.join("src/app"), outside.path());
        let outside_before = listing(outside.path());
        let app = tree.join("src/app");
        let moved = tree.join("src/app-real");
        let target = outside.path().to_path_buf();
        let done = Arc::new(Mutex::new(None::<String>));
        let record = Arc::clone(&done);
        let once = AtomicBool::new(false);
        let outcome = {
            let _hook = hook::install(tree.path(), move |point| {
                if step(point).starts_with(at) && !once.swap(true, Ordering::SeqCst) {
                    let result = std::fs::rename(&app, &moved)
                        .map_err(|error| format!("rename of src/app: {error}"))
                        .and_then(|()| {
                            junction(&target, &app).map_err(|error| format!("mklink: {error}"))
                        });
                    *record.lock().expect("done") = Some(format!("{result:?}"));
                }
                Ok(())
            });
            write(tree.path(), &case_operations(P))
        };
        let real = tree.join("src/app-real/math.vib");
        println!("T1 at {at}");
        println!("   the exchange: {:?}", done.lock().expect("done").clone());
        println!("   outcome: {}", kind(&outcome.applied));
        println!(
            "   outside directory unchanged: {}",
            listing(outside.path()) == outside_before
        );
        println!(
            "   src/app-real/math.vib holds the new body: {:?}",
            std::fs::read_to_string(&real).map(|text| text.contains("I32.mul"))
        );
        println!(
            "   src/app/math.vib (the name) holds the new body: {:?}",
            std::fs::read_to_string(tree.join("src/app/math.vib"))
                .map(|text| text.contains("I32.mul"))
        );
        println!(
            "   reserved files: {:?}",
            listing(tree.path())
                .into_iter()
                .map(|(path, _)| path)
                .filter(|path| path.ends_with(".vibra-publish"))
                .collect::<Vec<_>>()
        );
        println!("   revision of the tree now: {:?}", read_codes(tree.path()));
    }
}

/// T2: a failure injected at every step before the first move.
#[test]
fn re25_failure_at_every_step_before_the_first_move() {
    for (label, case, operations) in [
        ("three documents", P, three()),
        ("a created module in a new directory", NESTED, case_operations(NESTED)),
    ] {
        let steps = {
            let tree = case_tree(case);
            let recorded = Arc::new(Mutex::new(Vec::<String>::new()));
            let record = Arc::clone(&recorded);
            let _hook = hook::install(tree.path(), move |point| {
                record.lock().expect("steps").push(step(point));
                Ok(())
            });
            let outcome = write(tree.path(), &operations);
            println!("T2 {label}: unfailed outcome: {}", kind(&outcome.applied));
            recorded.lock().expect("steps").clone()
        };
        let first_move = steps
            .iter()
            .position(|step| step.starts_with("Move("))
            .expect("a move");
        let mut replays: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for index in 0..first_move {
            let tree = case_tree(case);
            let before = listing(tree.path());
            let count = AtomicUsize::new(0);
            let outcome = {
                let _hook = hook::install(tree.path(), move |_point| {
                    if count.fetch_add(1, Ordering::SeqCst) == index {
                        return Err(failure());
                    }
                    Ok(())
                });
                write(tree.path(), &operations)
            };
            let difference = changed(&before, tree.path());
            let line = format!(
                "{} | tree: {}",
                short(&kind(&outcome.applied)),
                if difference.is_empty() {
                    "equal".to_owned()
                } else {
                    format!("{difference:?}")
                }
            );
            if steps[index].starts_with("Replay") {
                *replays.entry(line).or_default() += 1;
            } else {
                println!("T2 {label}: step {index} {} -> {line}", short(&steps[index]));
            }
        }
        for (line, count) in replays {
            println!("T2 {label}: {count} Replay steps -> {line}");
        }
    }
}

/// T3: a failure at each move, identity check, and flush of three documents.
#[test]
fn re25_failure_at_each_step_of_three_moves() {
    let paths = [
        "money/src/money/cents.vib",
        "src/app/io.vib",
        "src/app/math.vib",
    ];
    for path in paths {
        for at in ["Move", "Identity", "Flush"] {
            let tree = case_tree(P);
            let before = listing(tree.path());
            let wanted = format!("{at}(\"{path}\")");
            let outcome = {
                let _hook = hook::install(tree.path(), move |point| {
                    if step(point) == wanted {
                        return Err(failure());
                    }
                    Ok(())
                });
                write(tree.path(), &three())
            };
            let now = revision_now(tree.path());
            let named = match &outcome.applied {
                Applied::Interrupted(written, _) => written.resulting_revision.clone(),
                Applied::Applied(written) => written.resulting_revision.clone(),
                _ => None,
            };
            println!("T3 {at} of {path}: {}", kind(&outcome.applied));
            println!(
                "   files changed: {:?}; the result's revision is the tree's: {} ({now:?})",
                changed(&before, tree.path()),
                named == now
            );
        }
    }
}

/// T4: readers and writers of the root and of the dependency's own directory.
#[test]
fn re25_readers_and_writers() {
    bounded("the readers and writers of the review", || {
        // D1: a reader of the dependency's own directory, paused once it has
        // read everything, and the root's writer over both packages.
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        tree.write("money/.vibra-lock", "");
        let before = listing(tree.path());
        let root = std::fs::canonicalize(tree.path()).expect("root");
        let money = std::fs::canonicalize(tree.join("money")).expect("money");
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        {
            let record = Arc::clone(&seen);
            let once = AtomicBool::new(false);
            let writer_root = root.clone();
            let _hook = hook::install(tree.path(), move |point| {
                if matches!(point, Point::Captured) && !once.swap(true, Ordering::SeqCst) {
                    let directory = writer_root.clone();
                    let line = bounded("the root's writer", move || {
                        kind(&write(&directory, &three()).applied)
                    });
                    record.lock().expect("seen").push(line);
                }
                Ok(())
            });
            let reader = read_codes(&money);
            println!("D1 the dependency's reader: {reader:?}");
        }
        println!(
            "D1 the root's writer beside it: {:?}; tree: {:?}",
            seen.lock().expect("seen").clone(),
            changed(&before, tree.path())
        );

        // D2: a reader of the root, paused, and the dependency's own writer,
        // then the root's writer.
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        tree.write("money/.vibra-lock", "");
        let before = listing(tree.path());
        let root = std::fs::canonicalize(tree.path()).expect("root");
        let money = std::fs::canonicalize(tree.join("money")).expect("money");
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        {
            let record = Arc::clone(&seen);
            let once = AtomicBool::new(false);
            let (writer_root, writer_money) = (root.clone(), money.clone());
            let _hook = hook::install(tree.path(), move |point| {
                if matches!(point, Point::Captured) && !once.swap(true, Ordering::SeqCst) {
                    let directory = writer_money.clone();
                    let first = bounded("the dependency's writer", move || {
                        kind(&write(&directory, &money_only()).applied)
                    });
                    let directory = writer_root.clone();
                    let second = bounded("the root's writer", move || {
                        kind(&write(&directory, &three()).applied)
                    });
                    record.lock().expect("seen").extend([first, second]);
                }
                Ok(())
            });
            let reader = read_codes(&root);
            println!("D2 the root's reader: {reader:?}");
        }
        println!(
            "D2 the dependency's writer, then the root's writer, beside it: {:?}; tree: {:?}",
            seen.lock().expect("seen").clone(),
            changed(&before, tree.path())
        );

        // D3: the root's writer paused before its last move; a reader of the
        // root, a reader of the dependency, a writer of the dependency.
        let tree = case_tree(P);
        let root = std::fs::canonicalize(tree.path()).expect("root");
        let money = std::fs::canonicalize(tree.join("money")).expect("money");
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let outcome = {
            let record = Arc::clone(&seen);
            let once = AtomicBool::new(false);
            let (reader_root, reader_money) = (root.clone(), money.clone());
            let _hook = hook::install(tree.path(), move |point| {
                if matches!(point, Point::Move("src/app/math.vib"))
                    && !once.swap(true, Ordering::SeqCst)
                {
                    let directory = reader_root.clone();
                    let first = bounded("the root's reader", move || {
                        format!("root reader {:?}", read_codes(&directory))
                    });
                    let directory = reader_money.clone();
                    let second = bounded("the dependency's reader", move || {
                        format!("dependency reader {:?}", read_codes(&directory))
                    });
                    let directory = reader_money.clone();
                    let third = bounded("the dependency's writer", move || {
                        format!(
                            "dependency writer {}",
                            kind(&write(&directory, &money_only()).applied)
                        )
                    });
                    record.lock().expect("seen").extend([first, second, third]);
                }
                Ok(())
            });
            write(&root, &three())
        };
        println!("D3 the paused writer: {}", kind(&outcome.applied));
        for line in seen.lock().expect("seen").iter() {
            println!("D3 beside it, between two moves: {line}");
        }
        println!(
            "D3 the dependency holds the root writer's body: {}",
            tree.read("money/src/money/cents.vib").contains("200i32")
        );

        // D4: the root has its coordination file, the dependency has none;
        // the root's reader is paused after its last read, and the
        // dependency's own writer writes.
        let tree = case_tree(P);
        tree.write(COORDINATION, "");
        let root = std::fs::canonicalize(tree.path()).expect("root");
        let money = std::fs::canonicalize(tree.join("money")).expect("money");
        let old = revision_now(&root);
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let reader = {
            let record = Arc::clone(&seen);
            let once = AtomicBool::new(false);
            let writer_money = money.clone();
            let _hook = hook::install(tree.path(), move |point| {
                if matches!(point, Point::Captured) && !once.swap(true, Ordering::SeqCst) {
                    let directory = writer_money.clone();
                    let line = bounded("the dependency's first writer", move || {
                        kind(&write(&directory, &money_only()).applied)
                    });
                    record.lock().expect("seen").push(line);
                }
                Ok(())
            });
            read_codes(&root)
        };
        let new = revision_now(&root);
        println!(
            "D4 the dependency's first writer: {:?}",
            seen.lock().expect("seen").clone()
        );
        println!(
            "D4 the root's reader names the old revision: {}; the new one: {}; codes {:?}",
            reader.1 == old,
            reader.1 == new,
            reader.0
        );

        // D5: no coordination file anywhere; the root's reader is paused
        // after its last read, and the root's writer writes three documents.
        let tree = case_tree(P);
        let root = std::fs::canonicalize(tree.path()).expect("root");
        let old = revision_now(&root);
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let reader = {
            let record = Arc::clone(&seen);
            let once = AtomicBool::new(false);
            let writer_root = root.clone();
            let _hook = hook::install(tree.path(), move |point| {
                if matches!(point, Point::Captured) && !once.swap(true, Ordering::SeqCst) {
                    let directory = writer_root.clone();
                    let line = bounded("the first writer", move || {
                        kind(&write(&directory, &three()).applied)
                    });
                    record.lock().expect("seen").push(short(&line));
                }
                Ok(())
            });
            read_codes(&root)
        };
        let new = revision_now(&root);
        println!("D5 the first writer: {:?}", seen.lock().expect("seen").clone());
        println!(
            "D5 the reader names the old revision: {}; the new one: {}; codes {:?}",
            reader.1 == old,
            reader.1 == new,
            reader.0
        );
    });
}

/// T5: the tree changed by another program after the replay.
#[test]
fn re25_changes_after_the_replay() {
    let run = |label: &str,
               at: &'static str,
               operations: Vec<Operation>,
               act: fn(&Path, &Path) -> std::io::Result<()>| {
        let tree = case_tree(P);
        let outside = TempDir::new("re25-outside-file");
        outside.write("other.vib", "fn outside returns r: I32 do return 9i32 endfn\n");
        let before = listing(tree.path());
        let done = Arc::new(Mutex::new(None::<String>));
        let outcome = {
            let record = Arc::clone(&done);
            let once = AtomicBool::new(false);
            let (root, other) = (tree.path().to_path_buf(), outside.join("other.vib"));
            let _hook = hook::install(tree.path(), move |point| {
                if step(point) == at && !once.swap(true, Ordering::SeqCst) {
                    *record.lock().expect("done") = Some(format!("{:?}", act(&root, &other)));
                }
                Ok(())
            });
            write(tree.path(), &operations)
        };
        let math = tree.join("src/app/math.vib");
        let mut permissions = std::fs::symlink_metadata(&math)
            .expect("metadata")
            .permissions();
        let read_only = permissions.readonly();
        if read_only {
            permissions.set_readonly(false);
            let _ = std::fs::set_permissions(&math, permissions);
        }
        let named = match &outcome.applied {
            Applied::Interrupted(written, _) => written.resulting_revision.clone(),
            Applied::Applied(written) => written.resulting_revision.clone(),
            _ => None,
        };
        println!("T5 {label} at {at}");
        println!("   the other program: {:?}", done.lock().expect("done").clone());
        println!("   outcome: {}", kind(&outcome.applied));
        println!(
            "   files changed: {:?}; math.vib is a link: {}; read-only: {read_only}",
            changed(&before, tree.path()),
            std::fs::symlink_metadata(&math)
                .expect("metadata")
                .file_type()
                .is_symlink()
        );
        println!(
            "   the result's revision is the tree's: {}; the outside file: {:?}",
            named == revision_now(tree.path()),
            outside.read("other.vib")
        );
    };
    let one = case_operations(P);
    let two = decode_operations_operand(
        "[{kind: @replace subject: @app.math.double.do text: \"return I32.mul(n 2i32)\"} \
         {kind: @replace subject: @app.io.copy.do text: \"return 1i32\"}]",
    )
    .expect("operations");
    let read_only: fn(&Path, &Path) -> std::io::Result<()> = |root, _| {
        let path = root.join("src/app/math.vib");
        let mut permissions = std::fs::metadata(&path)?.permissions();
        permissions.set_readonly(true);
        std::fs::set_permissions(&path, permissions)
    };
    let unedited: fn(&Path, &Path) -> std::io::Result<()> = |root, _| {
        let path = root.join("src/app/model.vib");
        let mut bytes = std::fs::read(&path)?;
        bytes.extend_from_slice(b"// changed by another program\n");
        std::fs::write(&path, bytes)
    };
    let destination: fn(&Path, &Path) -> std::io::Result<()> = |root, _| {
        std::fs::write(
            root.join("src/app/math.vib"),
            "fn other returns r: I32 do return 7i32 endfn\n",
        )
    };
    let link: fn(&Path, &Path) -> std::io::Result<()> = |root, other| {
        let path = root.join("src/app/math.vib");
        std::fs::remove_file(&path)?;
        std::os::windows::fs::symlink_file(other, &path)
    };
    let stage = "Stage(\"src/app/math.vib\")";
    let moving = "Move(\"src/app/math.vib\")";
    run("the one destination made read-only", stage, one.clone(), read_only);
    run("the one destination made read-only", moving, one.clone(), read_only);
    run("the second destination made read-only", moving, two, read_only);
    run("an unedited module changed", stage, one.clone(), unedited);
    run("an unedited module changed", moving, one.clone(), unedited);
    run("the destination rewritten", stage, one.clone(), destination);
    run("the destination rewritten", moving, one.clone(), destination);
    run("the destination replaced by a link leaving the tree", stage, one.clone(), link);
    run("the destination replaced by a link leaving the tree", moving, one, link);
}
```

The second file stood in `crates/vibra-conformance/tests/it/` and is P73.

```rust
//! Temporary probes of the review of the edit lane. Never committed.

use vibra_conformance::projection::{same_value, to_vibon};

/// Whether `json` projects, and whether its own projection read back as an
/// expectation is the same value.
fn round(json: &str) -> String {
    match to_vibon(json) {
        Err(error) => format!("refused ({})", error.message()),
        Ok(text) => match same_value("self.vibon", text.as_bytes(), json) {
            Ok(true) => format!("{text}"),
            Ok(false) => format!("{text} DIFFERS FROM ITSELF"),
            Err(error) => format!("{text} NOT READ BACK ({})", error.message()),
        },
    }
}

#[test]
fn re25_projection() {
    println!("-- pairs that must project alike");
    for (left, right) in [
        (r#"{"b": 1, "a b": 2}"#, r#"{"a b": 2, "b": 1}"#),
        (r#"{"b": {"d": 1, "c": 2}, "a": []}"#, r#"{"a": [], "b": {"c": 2, "d": 1}}"#),
        (r#""\u0041\/""#, r#""A/""#),
        (r#""\ud83d\ude00""#, "\"\u{1f600}\""),
        ("-0", "0"),
        (" \t\r\n1 \n", "1"),
        (r#"{"\u0061": 1}"#, r#"{"a": 1}"#),
    ] {
        let (first, second) = (to_vibon(left), to_vibon(right));
        println!("{left} | {right} -> alike: {} ({first:?})", first == second);
    }
    println!("-- documents that must be refused");
    for json in [
        r#"{"a": 1, "\u0061": 2}"#,
        "1.0",
        "0.0",
        "-0.0",
        "1e0",
        "1E+2",
        "0e0",
        "9007199254740991.0",
        "+1",
        ".5",
        "0x10",
        "1_000",
        "Infinity",
        "NaN",
        "-",
        "--1",
        "nullx",
        "truefalse",
        "[1 2]",
        r#"{"a" 1}"#,
        r#"{"a":}"#,
        r#"{a: 1}"#,
        "\"a\tb\"",
        r#""\x41""#,
        r#""\u00""#,
        r#""\u+123""#,
        r#""\ud800\u0041""#,
        r#""\udc00""#,
        "\u{feff}1",
        "\u{a0}1",
        "\u{c}1",
        "1 2",
        "[",
        "]",
        r#"{"a": 1"#,
    ] {
        println!("{json:?} -> {}", round(json));
    }
    println!("-- documents of the domain: each must project and read back");
    for json in [
        "{}",
        "[{}]",
        r#"{"a": {}}"#,
        r#"{"": 1}"#,
        r#"{"a": 1, "": 2}"#,
        r#"{"true": 1}"#,
        r#"{"false": 1}"#,
        r#"{"null": 1}"#,
        r#"{"void": 1}"#,
        r#"{"self": 1}"#,
        r#"{"Self": 1}"#,
        r#"{"do": 1}"#,
        r#"{"fn": 1}"#,
        r#"{"type": 1}"#,
        r#"{"kind": 1}"#,
        r#"{"_": 1}"#,
        r#"{"_x": 1}"#,
        r#"{"x_": 1}"#,
        r#"{"A": 1}"#,
        r#"{"a1": 1}"#,
        r#"{"1a": 1}"#,
        r#"{"i32": 1}"#,
        r#"{"u64": 1}"#,
        r#"{"é": 1}"#,
        r#"{"a.b": 1}"#,
        r#"{"@a": 1}"#,
        r#""\u0000""#,
        r#""\u001f""#,
        r#""\u007f""#,
        r#""\u0085""#,
        r#""\u2028\u2029""#,
        r#""\ufeff""#,
        r#""\uffff""#,
        r#""\b\f\n\r\t""#,
        r#""{} [] : @ // /* */ \" \\ ' ` $ #""#,
        r#""""#,
        r#"[null, true, false, 0, -1, "", [], {}]"#,
        r#"{"schemaVersion":2,"limits":{"reached":[],"complete":true},"payload":{}}"#,
    ] {
        println!("{json} -> {}", round(json));
    }
    let mut ascii = String::from("\"");
    for byte in 0x20_u8..0x7f {
        match byte {
            b'"' => ascii.push_str("\\\""),
            b'\\' => ascii.push_str("\\\\"),
            _ => ascii.push(char::from(byte)),
        }
    }
    ascii.push('"');
    println!("every printable ASCII character -> {}", round(&ascii));
    let mut bad = 0;
    for scalar in (0_u32..0x11_0000).filter_map(char::from_u32) {
        let json = if (scalar as u32) < 0x20 || scalar == '"' || scalar == '\\' {
            format!("\"\\u{:04x}\"", scalar as u32)
        } else {
            format!("\"x{scalar}y\"")
        };
        let key = format!("{{{}: 1}}", json);
        for document in [json, key] {
            let answer = round(&document);
            if answer.contains("refused")
                || answer.contains("DIFFERS")
                || answer.contains("NOT READ BACK")
            {
                bad += 1;
                if bad <= 12 {
                    println!("scalar U+{:04X}: {answer}", scalar as u32);
                }
            }
        }
    }
    println!("every scalar value as a string and as a key: {bad} not projected or not read back");
}
```

The third file stood in `crates/vibra-workspace/tests/it/` and is P74. The
number of rounds is read from the environment; the spinning threads were
started by the shell that ran the test.

```rust
//! Temporary test of the review of step 25: where the time of two
//! coordination rows goes. Not part of the commit.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::coordination::{self, COORDINATION, Mode, hook, hook::Point};
use vibra_workspace::edit::operations::decode_operations_operand;

use crate::edit_apply::{P, case_operations, case_tree, revision_now, write};

type Log = Arc<Mutex<Vec<(bool, String, Duration)>>>;

fn ms(duration: Duration) -> u128 {
    duration.as_millis()
}

/// The time of the first and of the last step of `log` whose name starts
/// with `name`, on the outer command (`outer`) or on the one a hook started.
fn span(log: &[(bool, String, Duration)], outer: bool, name: &str) -> String {
    let found: Vec<u128> = log
        .iter()
        .filter(|(by, step, _)| *by == outer && step.starts_with(name))
        .map(|(_, _, at)| ms(*at))
        .collect();
    match (found.first(), found.last()) {
        (Some(first), Some(last)) => format!("{name} x{} {first}..{last}", found.len()),
        _ => format!("{name} x0"),
    }
}

/// The scenario of `ATK-coordination-dependency-writer-after-validation`,
/// and the scenario of `ATK-coordination-lock-identity`, each step timed.
#[test]
fn re25_hold_timing() {
    let rounds: usize = std::env::var("RE25_ROUNDS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3);
    for round in 0..rounds {
        // A: the dependency's writer beside the parent's.
        let began = Instant::now();
        let tree = case_tree(P);
        let copied = began.elapsed();
        let money = tree.join("money");
        let operations = decode_operations_operand(
            "[{kind: @replace subject: @money.cents.cents.do text: \"return 300i32\"}]",
        )
        .expect("operations");
        let log: Log = Arc::new(Mutex::new(Vec::new()));
        let inner = Arc::new(Mutex::new(None));
        let outer_thread = std::thread::current().id();
        let start = Instant::now();
        let outcome = {
            let (log, inner) = (Arc::clone(&log), Arc::clone(&inner));
            let (money, operations) = (money.clone(), operations.clone());
            let once = AtomicBool::new(false);
            let _hook = hook::install(tree.path(), move |point| {
                let outer = std::thread::current().id() == outer_thread;
                log.lock()
                    .expect("log")
                    .push((outer, format!("{point:?}"), start.elapsed()));
                if matches!(point, Point::Planned) && !once.swap(true, Ordering::SeqCst) {
                    let (money, operations) = (money.clone(), operations.clone());
                    let asked = Instant::now();
                    let blocked = std::thread::spawn(move || {
                        matches!(write(&money, &operations).applied, Applied::Blocked(_))
                    })
                    .join()
                    .expect("the dependency's writer");
                    *inner.lock().expect("inner") = Some((blocked, asked.elapsed()));
                }
                Ok(())
            });
            write(tree.path(), &case_operations(P))
        };
        let wrote = start.elapsed();
        let after = Instant::now();
        let second = write(&money, &operations);
        let second_took = after.elapsed();
        let log = log.lock().expect("log").clone();
        let inner = inner.lock().expect("inner").expect("the hook was reached");
        println!(
            "A{round}: copy {} ms; parent's write {} ms, applied {}; {}; {}; {}; {}; {}; {}; {}; dependency's writer blocked {} after {} ms, {}; the dependency's writer afterwards {} ms, applied {}",
            ms(copied),
            ms(wrote),
            matches!(outcome.applied, Applied::Applied(_)),
            span(&log, true, "Acquired"),
            span(&log, true, "Captured"),
            span(&log, true, "Planned"),
            span(&log, true, "Rendered"),
            span(&log, true, "Replay"),
            span(&log, true, "Stage"),
            span(&log, true, "Flush"),
            inner.0,
            ms(inner.1),
            span(&log, false, "Opened"),
            ms(second_took),
            matches!(second.applied, Applied::Applied(_)),
        );

        // B: the coordination file replaced at `Opened` and at `Locked`.
        for at in ["Opened", "Locked"] {
            let began = Instant::now();
            let tree = case_tree(P);
            tree.write(COORDINATION, "");
            let copied = began.elapsed();
            let file = tree.join(COORDINATION);
            let root = std::fs::canonicalize(tree.path()).expect("canonical");
            let log: Log = Arc::new(Mutex::new(Vec::new()));
            let probed = Arc::new(Mutex::new(None));
            let replaced = Arc::new(Mutex::new(None));
            let outer_thread = std::thread::current().id();
            let start = Instant::now();
            let outcome = {
                let (log, probed, replaced) =
                    (Arc::clone(&log), Arc::clone(&probed), Arc::clone(&replaced));
                let (once, probe_once) = (AtomicBool::new(false), AtomicBool::new(false));
                let _hook = hook::install(tree.path(), move |point| {
                    let outer = std::thread::current().id() == outer_thread;
                    log.lock()
                        .expect("log")
                        .push((outer, format!("{point:?}"), start.elapsed()));
                    if format!("{point:?}") == at && !once.swap(true, Ordering::SeqCst) {
                        let staged = file.with_extension("new");
                        std::fs::write(&staged, "")?;
                        let renamed = std::fs::rename(&staged, &file);
                        *replaced.lock().expect("replaced") = Some(renamed.is_ok());
                        if renamed.is_err() {
                            std::fs::remove_file(&staged)?;
                        }
                    }
                    if matches!(
                        point,
                        Point::Acquired {
                            mode: Mode::Exclusive
                        }
                    ) && !probe_once.swap(true, Ordering::SeqCst)
                    {
                        let root = root.clone();
                        let asked = Instant::now();
                        let second = std::thread::spawn(move || {
                            coordination::acquire(
                                &root,
                                std::slice::from_ref(&root),
                                Mode::Exclusive,
                            )
                            .map(coordination::Hold::release)
                            .is_ok()
                        })
                        .join()
                        .expect("a second writer's lock");
                        *probed.lock().expect("probed") = Some((second, asked.elapsed()));
                    }
                    Ok(())
                });
                write(tree.path(), &case_operations(P))
            };
            let wrote = start.elapsed();
            let log = log.lock().expect("log").clone();
            let probed = probed.lock().expect("probed").expect("the probe ran");
            println!(
                "B{round} {at}: copy {} ms; write {} ms, applied {}; replaced {:?}; {}; {}; {}; second writer's lock acquired {} after {} ms, {}",
                ms(copied),
                ms(wrote),
                matches!(outcome.applied, Applied::Applied(_)),
                *replaced.lock().expect("replaced"),
                span(&log, true, "Opened"),
                span(&log, true, "Locked"),
                span(&log, true, "Acquired"),
                probed.0,
                ms(probed.1),
                span(&log, false, "Opened"),
            );
        }
        let began = Instant::now();
        let tree = case_tree(P);
        let revision = revision_now(tree.path()).is_some();
        println!(
            "C{round}: copy and one capture {} ms, a revision {revision}",
            ms(began.elapsed())
        );
    }
}
```
## 4. Invariants

Each heading names one row of the architecture's section 2 and quotes the
row's statement. Under it: what the review did to break the invariant, and
what happened.

### I6: a read-only command writes nothing

> A read-only command writes nothing and there is no store: after `check`,
> `query`, `eval`, `test`, `reference`, and every preview the tree is
> byte-for-byte equal, directory listing included, with a leftover reserved
> file present; a reader takes a lock on an existing coordination file and
> creates none; no derived file exists whose deletion changes source,
> approvals, identity, or execution

The review ran `check`, `query`, `eval`, `test`, `reference`, two `fmt`
previews, and seven edit previews beside leftover reserved files, in a tree
without coordination files and in one with them, and compared the whole
listing with nothing left out (P63, P75). The previews included a module
created under two new directories, a removed module, and a project-file
edit whose result does not decode. The tree was equal every time: no file,
no directory, and no coordination file appeared, and the output of the
commands of P63 was byte for byte the output on a tree without the leftover
files. The invariant holds.

### I7: a plan applies only against the revision it was computed from

> A plan applies only against the revision it was computed from, validated
> just before the first move by replaying every observation of the pre-state
> capture and of the staged capture against the live tree, the absences
> included: a difference is `@tool.stalePlan` with nothing written; of two
> writers planned from one revision exactly one applies

The review changed the tree at steps of a write: an unedited imported
module, a file only the staged capture read, and a path the capture found
absent, each before the replay (P29, P31, P33); it ran two writers planned
from one revision in both orders (P34); and it added a dependency on an
unchanged tree (P32). Each change before the replay is `@tool.stalePlan`
with nothing written, the second writer is `@tool.stalePlan`, and the added
dependency applies. The invariant holds for what the replay sees.

Three things stand beside it. The replay is the last comparison of the
write: staging and flushing every document come after it, and a change by
another program in that interval is not seen ([RE-03](#re-03)). The
expected revision is not decided by a preview ([RE-06](#re-06)). And a
write refused for its revision answers a trap when its plan has no document
([RE-04](#re-04)).

### I8: a destination never names a partial document, and a result is true

> A destination's name never refers to a partial document, and a write's
> result is true: every new content is staged under a reserved name derived
> from its destination and flushed before one rename makes the name refer to
> it; the moves run in path order, each move followed by its directory's
> flush before the next move; a document is `written` once its move
> returned, the observable event, and `durable` once that flush returned, a
> separate statement; after a rename the writer checks through its staged
> handle that the destination names the object it staged, and reports a
> moved document whose object is not the staged one as a typed operational
> failure with its facts unavailable; a move that fails after another
> succeeded stops the write, and the result says which documents were
> written and which were not, with the revision captured from the tree as it
> is and the report marked as describing the plan; a flush that fails stops
> it with the moved document written and not durable; a write whose process
> dies between two moves reports nothing, so nothing false is said

The review returned a failure at every step before the first move, at each
move, and at each directory flush of a plan of three documents (P18, P19,
P21); made a move fail from outside, by a held destination and by a
read-only attribute set after the preflight (P19, P23, P25); let a name
appear under a document to create (P22); and read the row of a kill between
two moves (P20). In each the result was true: the documents written were
exactly those moved, the revision was the one the next `check` named, an
interrupted result carried the notice that the report describes the plan,
and no destination held anything but its old or its new bytes. No reserved
file was left by a failed stage or a failed move.

The invariant is broken in two places. A project-file edit whose result
does not decode is written, and the command then reports nothing of it
([RE-01](#re-01)). And an applied result is not read from the tree: when
another program changes the tree after the replay, the result names a
revision, and in one probe a path, that the tree does not have
([RE-03](#re-03)). The check of the installed object after a rename could
not be exercised on Windows, where the system refuses the exchange while
the staged file is open (P28); the log shows it ran on Linux and macOS.

### I9: the engine writes only through the publisher, following no link

> The engine writes only through the publisher, under the workspace root,
> through the held root directory, one real name at a time, following no
> link, accepting no alias, refusing a destination with more than one hard
> link, creating a directory only for a module or an `approvals/` the plan
> creates, and creating a coordination file only as a writer

The review put a case alias in a target root, a junction in a source root
at three steps of a write, a link, a directory, and a second name under a
reserved name, a link under a coordination file, a second hard link on a
destination, and a link in a destination's place after the replay (P01,
P03, P06, P07, P08, P15, P24, P68). The publisher followed none of them:
each is refused with the tree equal, or, for the link in the destination's
place, replaced by the staged file with the outside file untouched. Module
paths that escape the unit's root are invalid input (P42).

The invariant is broken above the publisher. `fmt PATH --write` resolves
its path through the links of the file system before the publisher sees
it, so it writes the target of a symbolic link, or a file beneath a
junction, and reports the path it was given ([RE-02](#re-02)).

### I10: the destinations of a source publication

> A source publication reaches the modules of the local units, a module
> created under one of their roots, the project file of a local package, and
> a confined file that is no module and no project file for syntax-only
> formatting, decided from the unit list of the snapshot captured under the
> hold, never from the plan's path; `dep/`, the lock, `approvals/`, a
> reserved name, and `@std` are never destinations; an approval is written
> by `publish_approval` to the one destination its target's name derives

The review named, as the subject of an insert or the path of
`fmt --write`, `@std`, a vendored tree, the lock, an approval, a reserved
name, a directory of modules, and a unit that does not exist (P42, P59).
Each is invalid input with the tree equal. The project file of a `@path`
dependency is written through its own subject, as the row says. The
invariant holds for what it forbids.

It refuses more than it says in three places: a module to create whose name
the layout rejects ([RE-09](#re-09)), a module to create in a dependency's
unit that holds none ([RE-11](#re-11)), and a syntax-only file beneath any
directory named `dep` or `approvals` ([RE-13](#re-13)). And its two halves
disagree for a `@path` dependency that lies under `dep/`, which the tool
writes ([RE-14](#re-14)).

### I11: the report is the tool's

> The report is the tool's: every plan's `postconditions`, `voids`, and
> `documents` are computed from the snapshot before and the staged snapshot
> after, the staged snapshot captured through the staged tree by the same
> discovery, layout rules, and whole-workspace check as a real one, never
> from the operations' text; the applied result repeats them

The review wrote plans whose text says little and whose result changes
much: a claim, a written ceiling, a performed row, a target ceiling, a
recipe, a use's target, a name, a pinned file, a grant, a new target root
whose module does not check, and a case that leaves an untouched `match`
incomplete (P44 to P48). Every report carried the entry, the widened row
was reported as `@ceiling` and not as `@effects`, the grant's void carried
`@file`, and the diagnostics of the untouched module and of the new root's
module were among the `resultingDiagnostics`. After an unpinned write that
voids, the next `check` states stale exactly the approval `voids` named,
with the same cause. The invariant holds. The `approvals` list of the
edit's own envelope is a separate question ([RE-15](#re-15)).

### I13: an approval refuses nothing by itself; a pin does

> An approval refuses nothing by itself; a pin does: without
> `--expect-approval` a stale approval is a stated fact and never a
> diagnostic, an edit that voids an approval is applied and its plan and
> result name the approval and the cause; with it, a missing, replaced, or
> stale approval refuses the command before anything else, and an edit whose
> result would void the pinned approval is refused with nothing written

Without a pin, the review applied an edit and a `fmt --write` that void the
approval: both are written, both name the approval and the cause, and the
next `check` is `@command.ok` with the approval stated `@stale` and no
diagnostic (P49, P54). With the pin and `--write`, the voiding edit and the
voiding `fmt` are `@tool.actionDenied` with the tree equal, a stale pin is
`@project.staleApproval` although `voids` is empty, and the pin of another
target does not admit `run` (P49 to P51, P54, P55).

The second half is broken where no write is asked or the plan is refused
first. A preview decides no pin: under a stale pin, and under a pin no
approval has, it is `@command.ok` ([RE-06](#re-06)). Under a stale pin a
write whose text does not parse or whose slots nest is answered for the
text or the slots, not for the pin, so the pin does not refuse "before
anything else" ([RE-10](#re-10)). And two commands under a pin that must
refuse answer a trap ([RE-04](#re-04), [RE-05](#re-05)).

### I17: every command's output is bounded

> Every command's output is bounded: when the bound is reached the command
> emits the frozen exhausted envelope, a valid document that fits by
> construction and states what was committed, never truncated JSON

The review built a module whose one edit carries nearly the whole bound and
moved the size across it (P61). Under the bound the write applies and the
output is one whole document of 16,769,181 bytes. Over it the answer is the
exhausted envelope: valid JSON, `@tool.limitExceeded` naming `outputBytes`,
a payload of three fixed members, nothing written, and no reserved file.
The invariant holds.

### I28: every edit is well-formed by construction

> Every edit is well-formed by construction: new text is parsed as exactly
> the kind of node its slot holds and must be consumed whole; the node is
> placed in the document's tree, the tree is printed by the formatter, and
> the printed document parsed again equals the composed tree in canonical
> form: the node at the slot, and every subtree the composition did not
> touch, of the same canonical shape (equal canonical text, comments by
> attachment), so the formatter's own rewrites are no change of shape; no
> text is spliced into text, and no plan produces a document the reader
> rejects; a fragment error is a syntax rejection of the operation, distinct
> from a checker rejection of the result; an ill-formed operand is invalid
> input with nothing staged

The review gave 51 slots the texts of the guide: one that closes its
construct early, a section, a second declaration, a `use`, two operands,
and an unterminated string (P35). It checked the shape rules on a body that
ends in a line comment, a `use` under a leading comment, an empty
`performs`, a respelled atom part, a section out of canonical order, and
the only case of a variant (P37 to P41). No written document was rejected
by the reader, and every text above is a syntax rejection with
`plan: null`, except one family.

The invariant is broken for the sections of a `type` and of an
`interface`: a text that holds the section's operand and then a member
declaration is not "exactly the kind of node its slot holds", and it is
accepted and written as a new member ([RE-07](#re-07)). Beside it,
`replace` at a module that does not exist creates the module
([RE-12](#re-12)).

### I29: the scoped adapter on Linux and macOS

> The scoped adapter gives the same guarantees on Linux and macOS as on
> Windows wherever the platform can (no link followed, the real name
> checked, exclusive creation, replacement by one rename, creation of a
> destination by a rename that replaces nothing, the hard-link limit, no
> mount crossing, no remote volume, a lock that dies with its holder) and
> refuses as `Unsupported` where it cannot; a cross-device move, a
> destination that is a directory, and an occupied name on exclusive create
> or no-replace rename are refused with no fallback; a real name or a mount
> identity that cannot be established fails closed; every known difference
> is the one the platform table records, and the exchanges the by-name calls
> `renameat` and `unlinkat` cannot detect are exactly the three the table
> names

Nothing of this row ran on the review's machine. The review read the crate
documentation of `vibra-fs-scope`, the platform table, and the tests of the
rows that differ by platform, and read the log for what ran (P26, P27, P28
and [Linux and macOS](#linux-and-macos)). The documentation lists exactly
three exchanges it does not detect and claims the detection of none; a
test asserts that sentence against the crate's own text and ran on Linux
and macOS. The read-only destination is recorded as a difference, with one
row for each side, and each ran on its side. By reading, the review found
no difference the table does not record; it did not try to produce one on
a Linux or a macOS machine.

### I30: a command reads the tree before a write or the tree after it

> Every workspace-reading command, syntax-only `fmt` included, reads either
> the tree before a write or the tree after it, for writes made by vibra, in
> every local package of its set: a file belongs to the package of the
> nearest `project.vibon` above it and no target root lies in another
> package's directory, so one lock per package is one lock per file; a
> reader holds a shared lock on every package of the set from before its
> first read until its capture is complete, a writer holds an exclusive lock
> on every package of the set from before its first read until its last
> move, the hold being one value the capture returns to the command, which
> releases it (a reader when its capture is complete, `run` and `test`
> before the program or the first item starts, a writer after its last
> move); locks are acquired in the byte order of the packages' real root
> paths once discovery has settled the set, the lock is the operating
> system's and dies with its holder, and a reader that started with no
> coordination file discards its capture when the file has appeared

The review suspended a reader in each of the two packages across a writer,
suspended a writer before its last move beside two readers and a second
writer, and started a reader with no coordination file beside a first
writer (P09, P10, P13). It read and ran the rows of a set that grows, of
two acquisition orders, of a killed holder, of a replaced coordination
file, and of a child process (P11, P12, P14, P16, P17), and it put a link,
a directory, and a second name under the coordination file (P15). No reader
named a revision that was neither the tree before nor the tree after, no
writer moved a file in a package another command held, and nothing needed
removing after a kill. Two of these rows once passed their own bound of 30
seconds on a loaded machine; the timed scenarios show the time is the work
of the writes and that every wait of the hold ends after 20 tries (P74).
The invariant holds.

### I31: no write is begun whose report cannot be returned

> No write is begun whose report cannot be returned: every writing command,
> `approve --write` included, renders the largest result its write can end
> with (the full report with every document's bits, the revision, and one
> failure record of bounded size) into the bounded sink before its first
> move, and when it does not fit nothing is written and the outcome is the
> output limit's refusal naming the bound; the applied result carries the
> full report; the exhausted envelope, which strips the plan, is never
> emitted after a move; a preview before a write is not required

At the bound the review found what the row says: the refusal comes before
any file is staged, a little before the applied result itself would reach
the bound, because the largest result is the one measured (P61). A direct
write with no preview carries the whole report, and an interrupted write
returns its whole envelope (P19). `approve --write` is not available in
this release (P60). The invariant holds for the bound.

A write is nevertheless begun whose report is not returned, for another
reason than size: the applied result of a project-file edit with no
snapshot fails the tool's own schema after the move, and the command
answers an empty trap ([RE-01](#re-01)).

### I32: the conformance projection

> The conformance projection is total on the tool's JSON domain and refuses
> outside it: an object's keys are ordered canonically, the empty object is
> the empty dict, a number is an integer written with no fraction and no
> exponent within the safe range, and any other number is refused

The review projected pairs of documents that differ by key order, by
escapes, by whitespace, and by the sign of zero; 35 documents outside the
domain (a duplicate key spelled through an escape, fractions and exponents
of every spelling, numbers that are no JSON, a lone surrogate, a raw
control character, a byte order mark, two values, unclosed containers); 38
documents of the domain, among them the empty object at three depths and
keys that are reserved words, type names, and no identifiers; and every
Unicode scalar value as a string and as a key (P73). Each pair projects
alike, each document outside the domain is refused, and every document of
the domain projects to VIBON text that reads back as the same value. The
invariant holds.

## 5. The two statements

### The rename

A document is installed by one rename of a reserved file that was written
and flushed beside its destination. Three things are said about that
rename, and they are of three different strengths.

**What holds by construction.** The crate documentation of
`vibra-fs-scope` ("What holds by construction") states it, and the review's
probes on Windows agree with each sentence they reach. Every operation
names one component relative to a held directory handle, so a rename never
moves a file into another directory than the one the writer holds: in P04
the bytes went into the directory the writer held, although its name had
been given to a junction, and nothing was written through the junction. No
link is followed (P03, P07, P08, P68); that no mount is crossed is the
crate's statement, which the review did not probe. Only a file created for
publication can be renamed. A document to create is installed
by one call that replaces nothing, never by a check and then a replacing
rename (P22). On Windows the rename acts on a handle, so the object that
was flushed is the object renamed; on Linux and macOS it acts on a name.
None of this says that the rename is atomic or durable.

**What each platform documents.** The crate quotes each page ("What the
platforms document"). For Windows, the rename with
`FILE_RENAME_POSIX_SEMANTICS` and `FILE_RENAME_REPLACE_IF_EXISTS` allows
"replacing a file even if there are existing handles to it", and "Any
subsequent opens of the target name will open the renamed file, not the
replaced file"; the crate adds that "No page calls any replacement by
rename atomic, and `FlushFileBuffers` says nothing about a directory handle
or metadata". For Linux, `rename(2)` says "If newpath already exists, it
will be atomically replaced, so that there is no point at which another
process attempting to access newpath will find it missing", and `fsync(2)`
says that the directory's entry needs "an explicit fsync() on a file
descriptor for the directory". For macOS, `rename(2)` "guarantees that an
instance of new will always exist, even if the system should crash in the
middle of the operation", which speaks of a crash and not of another
process's view. The crate lists what it could not verify against a page:
on Windows, that a rename that must not replace fails atomically with its
check; on macOS, that `rename` replaces atomically for another process,
that `O_EXCL` is atomic, and what `F_FULLFSYNC` does on a directory.

What the platforms do not let the adapter detect is written down too ("The
by-name window on Linux and macOS"): a destination exchanged and then
overwritten by the staged bytes, a removed name whose object was exchanged,
and a name moved inside the held directory after its scan. The
documentation claims the detection of none of the three. The exchange of
the reserved source is detected by the writer, after the rename, through
its staged handle; on Windows that exchange cannot be made while the staged
file is open (P28). The platform table records the read-only destination
as a difference: on Windows the preflight refuses the attribute, and an
attribute set after the preflight makes the move fail (P25, P26); on Linux
and macOS a file's mode does not protect its name, and the rename replaces
it.

**What the release assumes.** The crate says it in these words ("What the
release assumes"): "NTFS logs a rename and a directory entry as metadata
transactions, so after a crash a destination's name refers to the old
document or to the new one and never to neither", and "Windows documents
no call that flushes a directory's entries, so [`ScopedParent::flush`]
returns at once there and the durability of an entry rests on that
assumption". On Linux and macOS the same is taken from `rename(2)` and
from the directory's `fsync`. The crate closes: "These are assumptions,
not guarantees the documentation gives. Green checks are evidence of the
call order and of the refusals, never of crash durability." The review
agrees with that reading of its own probes: on Windows the `durable` bit
of a document states that a call returned which does nothing there, a
failed flush was produced only by the hook (P21), and no probe cut the
power. So `durable: true` on Windows is the assumption above, stated per
document, and not an observation.

### The refusals

The principle of the architecture admits a refusal for one of four
reasons: an approval the caller pinned, a revision the caller expected,
"the workspace being in a state the tool cannot read consistently", or an
ill-formed operation. Every refusal the review met is listed here by its
reason.

- **A pin.** `@tool.actionDenied` for a write whose result would void the
  pinned approval (P49, P54), and `@project.staleApproval` for a pin that
  is stale, that no approval has, or that belongs to another target (P20,
  P50, P51, P55). Both are the pin's.
- **An expected revision.** `@tool.stalePlan` for a wrong
  `--expect-revision` and for a tree that moved between the capture and
  the replay (P20, P29, P31, P33, P34).
- **A state the tool cannot read consistently.** `@project.busy` for a
  package another command holds (P09, P10, P11, P12, P14);
  `@module.pathEscape` for an entry of a source root that resolves outside
  it (P08, P66); and `@project.ioError` for a coordination file that is no
  regular file with one link (P15).
- **An ill-formed operation.** `@command.invalidInput` for a subject that
  selects nothing or names what is never a destination (P02, P42, P59), a
  syntax rejection for a text that is not one node of its slot's kind
  (P35, P41), and `@tool.invalidPlan` for slots that nest (P53).
- **An output the bound cannot carry.** `@tool.limitExceeded` naming
  `outputBytes` (P61), which the principle lists by name.

One family is in none of the four reasons as they are worded, and the
tooling chapter specifies it: a failure before the first move, answered as
`@command.operationalFailure` with `@module.ioError` or `@project.ioError`.
The review met it for a destination whose path is not its real name (P01),
a link or a junction on the way (P03, P07), a reserved name that is no
regular file (P07), a destination with two links (P24), a read-only
destination (P26), and a move the system refused (P19, P23, P25). The
chapter says, under "Publication", that "What is known to make a move fail
(a directory or a link in the destination's place, a second hard link,
another device, a read-only attribute) is refused before any file is
written". None of these refusals depends on what the edit changes; each is
a state of the file system under the destination. The review counts them
as specified and not as findings, and notes that the principle's own list
of "the only refusals" does not name them.

`approve --write` answers `@tool.unavailable` (P60): the command is not in
this release, which is no judgement on a change.

Six refusals, or missing refusals, are findings:

- [RE-08](#re-08): two sections of one declaration, both absent, are
  refused as overlapping, although neither slot nests in the other.
- [RE-09](#re-09): a module to create whose name the layout rejects is
  answered as an I/O failure, a code of the file system for a reason of
  the operation.
- [RE-11](#re-11): a module to create in a dependency's unit that holds no
  module is invalid input, although the same insert in the root's unit
  creates the module.
- [RE-13](#re-13): a syntax-only file is refused for a directory name
  anywhere on its path.
- [RE-06](#re-06): a preview does not make the refusals the pin and the
  expected revision call for.
- [RE-10](#re-10): under a stale pin, another refusal is given first.

Three more answers are neither a refusal nor a result:
[RE-01](#re-01), [RE-04](#re-04), and [RE-05](#re-05) answer
`@command.trap`, the code of a fault of the tool, where a result or a
refusal is specified.

## 6. The findings in full

The findings are in the order of the table of section 2, the most severe
first. A digest is cut to its first eight hexadecimal digits and `…`. A
command line is shown as typed in PowerShell, in the directory of the tree,
followed by the exit code, the envelope on the standard output, and the
tree comparison; where an envelope is long, `...` stands for the members
left out, and a line that gives the exit code, one member, and the
comparison stands for a whole answer. "Marked" names the step report that
already records the matter as an open question; a marked finding stays a
finding.

### RE-01

**A project-file edit whose result has no snapshot is written, and the
command then answers `@command.trap` with an empty payload.**

Class `report`. Severity blocker.

Probe. Tree P.

```text
> vibra --format json edit remove '@"project.vibon".package' --write
exit 5
{"schemaVersion":2,"toolVersion":"0.0.1","command":"edit remove","workspaceRevision":"sha256:c6a5caaf…","status":"unknown","result":"@command.trap","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
stderr: internal error: the command-result document violates its schema: /payload/resultingRevision: null is not of type "string"
TREE DIFFERS
  => project.vibon | file 134 481ef7e0…
  <= project.vibon | file 164 2f979030…
```

Observed. The project file is rewritten: 164 bytes before, 134 bytes after,
now

```text
{
  format: @project.v2
  targets: [{name: @app kind: @lib root: "src/app"}]
  dependencies: ["money": {kind: @path path: "money"}]
}
```

The envelope names the revision before the write, an empty payload, and no
diagnostic: no plan, no document, no `written` bit, and no word that a file
changed. The same command without `--write` answers exit 1,
`@command.diagnostics`, with the plan, `applied: false`,
`resultingRevision: null`, the plan's `complete: false`, and the resulting
diagnostic `@data.invalidShape` ("the required field `package` is
missing"), tree equal. After the write, `check` answers
`workspaceRevision: null` with that diagnostic, and a further edit of a
module answers `@command.invalidInput`. Three more operations behave the
same with `--write`: `edit remove '@"project.vibon".targets.(@app)'`,
`edit replace '@"project.vibon".package.name' '"1u8"'`, and
`edit replace '@"project.vibon"' '"{format: @project.v2}"'`. The way back
works: `edit replace '@"project.vibon"' TEXT --write` with a whole valid
record answers `@command.ok` with `applied: true` and a `resultingRevision`
(P65).

Contradicts. 05 Tooling, "Transactional edit plans":

> A plan whose result the checker rejects is written when
> `--write` is given, and its result carries `applied: true` and the resulting
> diagnostics; the command result is the check's verdict.

and, under "Publication":

> A destination's name therefore never refers to a partial document,
> and a result never claims a document the move did not install.

The second sentence is read here with its converse, which I8 states ("a
write's result is true") and I31 states ("No write is begun whose report
cannot be returned"): a document the move installed is in no result.

Decided in `crates/vibra-cli/src/edit/write.rs`, `respond` and
`applied_response`, which pass the staged snapshot's revision to
`attach_written` of `crates/vibra-cli/src/edit/plan.rs`; the staged tree
has no snapshot, so the revision is null beside `applied: true`, and the
rule of `crates/vibra-schema/schemas/v2/payloads/edit.json` that an applied
result carries a string there rejects the tool's own document after the
move.

Marked: the report of step 11, specification questions 4 and 6 ("`applied:
true` requires every document written and a non-null `resultingRevision`"),
and the report of step 17, specification question 2. Neither records that
a file is written and the result lost.

A fix must make it true that a write whose staged result has no snapshot
either returns a result that states every document it wrote, or writes
nothing.

### RE-02

**`fmt PATH --write` follows a symbolic link or a junction inside the root
and reports the path it was given.**

Class `write`. Severity blocker.

Probe. Tree P with a directory `notes`, the file `notes/target.vibon`
holding `{a:   1  b: [1   2]}` and a line end, and `notes/link.vibon`, a
file symbolic link to it.

```text
> vibra --format json fmt notes/link.vibon --write
exit 0
{"schemaVersion":2,"toolVersion":"0.0.1","command":"fmt","workspaceRevision":"sha256:c6a5caaf…","status":"passed","result":"@command.ok","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{"path":"notes/link.vibon","changed":true,"written":true,"durable":true,"text":null,"voids":[]}}
TREE DIFFERS
  => notes/target.vibon | file 16 941d1ce9…
  <= notes/target.vibon | file 21 99a7c985…
```

Observed. The file written is `notes/target.vibon`, now
`{a: 1 b: [1 2]}`; the link is unchanged; the result says that
`notes/link.vibon` was written. The same holds for a link whose target is a
file of the snapshot. On tree G, with `notes/p.vibon` a link to
`project.vibon`, `fmt notes/p.vibon --write` rewrites the project file,
reports `path: "notes/p.vibon"`, and lists in `voids` the approval with the
cause `{@file, project.vibon}`; with `notes/h.vib` a link to
`tests/helpers.vib`, the test module is rewritten. With a junction `jreal`
to the directory `real`, `fmt jreal/j.vibon --write` writes `real/j.vibon`
and reports `jreal/j.vibon`. The rules of the target still apply: a link to
an approval, to a file under `dep/`, or to the lock is invalid input, a
junction that leaves the root is `@module.pathEscape`, and under the pin a
link to the project file is `@tool.actionDenied`. So nothing is written
outside the tree or under a pin; a file is written under a name the result
does not state.

Contradicts. The decided answer of Q17:

> so a link anywhere on the path, a component whose
> real name differs, or a path with a `..` is refused before any write

and I9, "following no link, accepting no alias". An edit through a subject
follows no link (P03, P07, P08); only the `fmt` path does.

Decided in `crates/vibra-workspace/src/format_plan.rs`, `canonical`,
`confine`, and `plan_format`, which resolve the path through the file
system before the destination is decided, and in
`crates/vibra-cli/src/fmt.rs`, whose payload reports `plan.path()`, the
path as given.

Marked: the report of step 19, under its deviations ("The fmt alias path
is canonicalized. `fmt --write` resolves the file's own package from the
canonical path"). The report does not record that a link is followed.

A fix must make it true that `fmt --write` refuses a path with a link or a
junction on it before any write, as an edit does, or that the result names
the file written.

### RE-03

**An applied result is not read from the tree: a change behind the tool
after the replay yields a path and a revision the tree does not have.**

Class `report`. Severity major.

Probe. The temporary tests `re25_junction_between_capture_and_move` and
`re25_changes_after_the_replay`, printed in section 3. Both write the plan
of tree P's own case, one document, `src/app/math.vib`, and change the tree
from the hook at the step `Stage("src/app/math.vib")`, which comes after
the replay and the preflight and before the reserved file is created. The
second test repeats each change at `Move("src/app/math.vib")`.

Observed, three changes.

1. The directory `src/app` is renamed to `src/app-real` and a junction
   named `src/app` is put in its place, to a directory outside the tree.
   The write answers

   ```text
   Applied bits=[("src/app/math.vib", true, true)] resultingRevision=Some("sha256:a8a01edc…")
   ```

   The new body is in `src/app-real/math.vib`. The name `src/app/math.vib`,
   which the result calls written, reads the old body through the
   junction. The outside directory is unchanged and no reserved file is
   left. A capture of the tree then names the revision `sha256:69b9596c…`
   with `@project.invalidTargetRoot`. The same exchange at `Planned` and at
   `Rendered`, before the replay, is refused with nothing written (P03).
2. The unedited module `src/app/model.vib` is rewritten by another
   program. The write is `Applied` with
   `resultingRevision=sha256:a8a01edc…`, the revision of the staged tree,
   which is not the revision the next `check` names. The same change before
   the replay is `@tool.stalePlan` (P29).
3. The destination `src/app/math.vib` itself is rewritten by another
   program. The write is `Applied`: the other program's bytes are replaced
   by the staged document, and the result says nothing of them. The
   revision is the tree's.

Contradicts. 05 Tooling, the payload of every `edit`:

> `resultingRevision`: digest or null, the revision of the tree a write produced

and "Publication":

> and a result never claims a document the move did not install.

and the architecture, "Threat model":

> it never reports a fact it did not
> compute from the tree. Honesty does not rest on the write path: anything
> can change the tree behind the tool (an editor, a checkout), so every
> command derives what it says from what it reads, the revision, the
> identities, and the approvals' state included.

The same document also says, of the coordination file, that "any write
behind the tool is" outside the guarantee. The review reads the two
together as: the tool does not prevent such a write, and still says only
what it read. An interrupted result does that, and captures its revision
from the tree as it is (P19); an applied result repeats the staged
snapshot's.

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `Commit::run`,
which answers `resulting_revision: self.staged.revision()`, and `publish`,
whose last comparison with the tree is the replay.

Severity. The change comes from another program, inside an interval of the
write that is milliseconds long for a small plan, and nothing lands
outside the tree; so the finding is major. Read by its letter, the
definition of a blocker (bytes written or lost that the result does not
state) also fits the first and the third change, and the reader may grade
it so.

Not marked in a step report.

A fix must make it true that an applied result states a revision and
paths read from the tree after the last move, or that a difference from
the staged tree is reported as one.

### RE-04

**A write refused as stale or under a pin answers `@command.trap` when its
plan has no document.**

Class `report`. Severity major.

Probe. Tree P. The text is the body `double` already has, so the plan has
no document.

```text
> vibra --format json edit replace '@app.math.double.do' '"return I32.add(n n)"' --write --expect-revision sha256:0000000000000000000000000000000000000000000000000000000000000000
exit 5
{"schemaVersion":2,"toolVersion":"0.0.1","command":"edit replace","workspaceRevision":"sha256:c6a5caaf…","status":"unknown","result":"@command.trap","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
stderr: internal error: the command-result document violates its schema: /payload/resultingRevision: null is not of type "string"
TREE EQUAL
```

On tree G, with a pin no approval has:

```text
> vibra --format json edit replace '@tests.helpers.label.do' '"return \"notes\""' --write --expect-approval sha256:0000000000000000000000000000000000000000000000000000000000000000
exit 5
```

with the same envelope and the same line on the standard error, tree
equal.

Observed. Nothing is written. The caller that asked whether the tree is
still at the revision it planned from receives the code of a fault of the
tool and no diagnostic. Without the expectation the first command is exit 0,
`@command.ok`, `applied: true`. With a text that changes the body, the
same two expectations are refused as specified, `@tool.stalePlan` and
`@project.staleApproval`.

Contradicts. 05 Tooling, "Command surface":

> with it a different
> revision is `@tool.stalePlan` with nothing written.

and, of the pin:

> the approval must exist, be current for the
> snapshot, and be the approval of the command's target or in force for its
> own, else `@project.staleApproval`

Decided in `crates/vibra-cli/src/edit/write.rs`, `respond` and `refused`,
which attach a null revision to a plan whose `applied` is true because it
has no document, against the same rule of the `edit` payload schema as in
[RE-01](#re-01).

Marked: the report of step 11, specification question 4 (`applied` for a
plan with no documents), and the report of step 17, specification
question 2. Neither records the trap.

A fix must make it true that a refused write answers its refusal whatever
the number of documents of its plan.

### RE-05

**A `fmt` preview under a pin whose approval is stale answers
`@command.trap`.**

Class `report`. Severity major.

Probe. Tree G with a standalone file `loose.vibon` holding `{a:   1}`. The
approval is first made stale by an unpinned write,
`edit replace '@tests.helpers.label.do' '"return \"labels\""' --write`;
`check` then states it `@stale` with the cause
`{@file, tests/helpers.vib}`. `PIN` is the identity of that approval.

```text
> vibra --format json fmt loose.vibon --expect-approval PIN
exit 5
{"schemaVersion":2,"toolVersion":"0.0.1","command":"fmt","workspaceRevision":"sha256:3c7bfd9f…","status":"unknown","result":"@command.trap","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
stderr: internal error: no line index was supplied for related source document "tests/helpers.vib"
TREE EQUAL
```

Observed. The preview traps. The same command with `--write` answers as
specified: exit 1, `@project.staleApproval`, "the pinned approval
`sha256:663a7acd…` of `@gate` is @stale", with the related message "the
pinned file `tests/helpers.vib` changed", tree equal. A `fmt` preview under
a pin no approval has also answers as specified
(`@project.staleApproval`, "is not among the approvals found"); that
diagnostic relates no second document, and the one of the stale pin
relates `tests/helpers.vib`, the document the trap's message names.

Contradicts. 05 Tooling, "Command surface":

> with it one decision is made before the command does anything, a
> syntax-only `fmt` included

and the same sentence's end, "else `@project.staleApproval`".

Decided in `crates/vibra-cli/src/fmt.rs`, `preview`, whose refused answer
is rendered by `unwritten` without the line index of the document the
diagnostic relates.

Not marked in a step report.

A fix must make it true that a `fmt` preview under a stale pin answers
`@project.staleApproval` with the cause, as `fmt --write` does.

### RE-06

**A preview decides neither the pin nor the expected revision.**

Class `refusal`. Severity major.

Probe. Tree G with its approval stale, as in [RE-05](#re-05); `PIN` is its
identity and `ZERO` is `sha256:` and 64 zeros.

```text
> vibra --format json edit replace '@gate.main.meanText.do' '"return \"none\n\""' --expect-approval PIN
exit 0     "status":"passed","result":"@command.ok"     TREE EQUAL
> vibra --format json edit replace '@gate.main.meanText.do' '"return \"none\n\""' --expect-approval ZERO
exit 0     "status":"passed","result":"@command.ok"     TREE EQUAL
> vibra --format json edit replace '@gate.main.meanText.do' '"return \"none\n\""' --write --expect-approval ZERO
exit 1     "code":"@project.staleApproval","message":"the pinned approval `sha256:00000000…` is not among the approvals found"     TREE EQUAL
```

Tree P:

```text
> vibra --format json edit replace '@app.math.double.do' '"return n"' --expect-revision ZERO
exit 0     "status":"passed","result":"@command.ok"     TREE EQUAL
> vibra --format json edit replace '@app.math.double.do' '"return n"' --write --expect-revision ZERO
exit 1     "code":"@tool.stalePlan","message":"the workspace is at revision `sha256:c6a5caaf…`, not the expected `sha256:00000000…`"     TREE EQUAL
> vibra --format json fmt loose.vibon --expect-revision ZERO
exit 0     "status":"passed","result":"@command.ok"     TREE EQUAL
```

Observed. An edit preview is `@command.ok` under a stale pin, under a pin
no approval has, and under a wrong expected revision; the envelopes on
tree G list the approval `@stale` in `approvals` and raise no diagnostic.
On a fresh
tree G, the preview of an edit that voids the pinned approval,
`edit replace '@tests.helpers.label.do' '"return \"labels\""'
--expect-approval PIN`, is `@command.ok` with `applied: false` and the pin
listed in `voids`; with `--write` it is `@tool.actionDenied`. A `fmt`
preview decides the pin ([RE-05](#re-05)) and not the expected revision.
So a caller that previews under the conditions it will write under is told
the plan stands, and is refused when it writes.

Contradicts. 05 Tooling, "Command surface":

> Every mutating command takes `--expect-revision DIGEST` at most once, the
> workspace revision the caller planned against; with it a different
> revision is `@tool.stalePlan` with nothing written. `check`, `test`, `run`,
> and every mutating command take `--expect-approval DIGEST` at most once;
> with it one decision is made before the command does anything, a
> syntax-only `fmt` included, and, for a mutating command, again on its
> result before its first move

The sentence makes no exception for a command that is not given `--write`,
and I13 says that under the pin a missing or stale approval "refuses the
command before anything else".

Decided in `crates/vibra-cli/src/edit/plan.rs`, `preview`, which captures,
plans, and answers without reading the invocation's expectations, and in
`crates/vibra-cli/src/fmt.rs`, `preview`, which passes them to the plan
for the pin alone.

Not marked in a step report.

A fix must make it true that a preview given `--expect-revision` or
`--expect-approval` answers what the same command with `--write` would
answer before its first move.

### RE-07

**The text of a section of a `type` or an `interface` may carry a member
declaration after its operand.**

Class `subject`. Severity minor.

Probe. Tree P with the module `src/app/all.vib`, which `check` accepts:

```text
type Box of {v: I32}
  visibility @public
  fn get takes {b: Self} returns r: I32 do
    return 1i32
  endfn
endtype
```

```text
> vibra --format json edit replace '@app.all.Box.visibility' '"@public fn evil returns n: I32 do return 2i32 endfn"' --write
exit 0
... "status":"passed","result":"@command.ok" ...
"edits":[{"path":"src/app/all.vib","span":{"sourceId":"src/app/all.vib","start":44,"end":108, ...},"replacement":"fn evil\n    returns n: I32\n    do\n      return 2i32\n  endfn\n  fn get\n    takes {b: Self}\n    returns r: I32\n    do\n      return 1i32\n  endfn","syntaxIdentity":{"nodeId":"src/app/all.vib#44-108","syntaxKind":"@fnDecl"}, ...}]
TREE DIFFERS
  => src/app/all.vib | file 193 b5e318bc…
  <= src/app/all.vib | file 117 caebfa36…
```

Observed. The operation names the slot of a section and its plan edits
another node: the one edit replaces the member `get` (bytes 44 to 108, kind
`@fnDecl`) by two members, and the type gains `fn evil`. The report shows
it (a new `@nominal` postcondition), so nothing is hidden; the text was not
one node of the slot's kind. The file after the write:

```text
type Box of {v: I32}
  visibility @public
  fn evil
    returns n: I32
    do
      return 2i32
  endfn
  fn get
    takes {b: Self}
    returns r: I32
    do
      return 1i32
  endfn
endtype
```

The same holds at the slots `.of`, `.visibility`, `.doc`, `.given`,
`.where`, and `.representation` of a `type` and `.visibility`, `.doc`, and
`.given` of an `interface`, for an operand followed by a `fn`, a `proc`, or
an `impl`. The same operand followed by `case evil {n: I32}` is a syntax
rejection, and the same text at the section of a function,
`@app.math.double.visibility`, is refused with `@syntax.invalidForm`
("this form does not admit this construct") and `plan: null`.

Contradicts. 05 Tooling, "Transactional edit plans":

> Each
> operation names a slot and, for `replace`, the source text of exactly one
> node of the kind the slot holds

and

> A text whose parse
> fails or that is not consumed whole (an unterminated string or doc string, a
> closer, a section keyword, a second declaration or operand, a trailing
> token), and a composed document the reader rejects, is a syntax rejection
> of the operation

Decided in `crates/vibra-syntax/src/slot.rs`, `yielded`, the branch of a
section, which accepts what the enclosing declaration's parser yields
after the section.

Not marked in a step report.

A fix must make it true that the text of a section is its operand and
nothing after it, for every declaration that has sections.

### RE-08

**Two absent sections of one declaration cannot be written in one plan.**

Class `refusal`. Severity minor.

Probe. Tree P. The function `half` has `requires` and `do`, and neither
`visibility` nor `ensures`.

```text
> vibra --format json edit plan '[{kind: @replace subject: @app.math.half.visibility text: "@public"} {kind: @replace subject: @app.math.half.ensures text: "Ordered.greater(h 0i32)"}]' --write
exit 1
... "code":"@tool.invalidPlan","level":"@error","message":"the slots of operations 0 and 1 of `src/app/math.vib` nest or overlap", ... "related":[{"span":{"sourceId":"src/app/math.vib","start":286,"end":286, ...},"message":"the first slot"},{"span":{"sourceId":"src/app/math.vib","start":286,"end":286, ...},"message":"the second slot"}] ...
TREE EQUAL
```

Observed. Both slots are absent sections, and both are given the empty
span at byte 286 where a section would be placed; two equal empty spans
are taken as an overlap. Each operation alone applies, and the two written
one after the other give the function its sections in canonical order
(`requires`, `ensures`, `visibility`, `do`). So the plan is well-formed,
its result exists, and one command cannot write it.

Contradicts. The decided answer of Q18:

> Two operations whose slots nest or overlap make the plan
> **overlapping**

Two different sections of one declaration are two slots of which neither
contains the other; the tooling chapter calls a slot "one named section of
a declaration, present at most once". The principle admits a refusal for
an ill-formed operation, and neither operation is.

Decided in `crates/vibra-workspace/src/edit/operations.rs`, `nesting`,
which compares the spans of the slots.

Not marked in a step report.

A fix must make it true that two operations on different sections of one
declaration are one plan, whether the sections exist or not.

### RE-09

**An insert whose module name the layout rejects is answered as an I/O
failure.**

Class `refusal`. Severity minor.

Probe. Tree P.

```text
> vibra --format json edit insert '@app.do' '"fn helper returns r: I32 do return 1i32 endfn"' --write
exit 3
... "status":"unknown","result":"@command.operationalFailure","diagnostics":[{"schemaVersion":2,"code":"@module.ioError","level":"@error","message":"`src/app/do.vib` is no destination of this write: not a module, a module to create, or a project file of the captured snapshot", ...}] ...
... "documents":[{"path":"src/app/do.vib","change":"@created","revision":null,"written":false,"durable":false}] ...
... "resultingDiagnostics":[{"schemaVersion":2,"code":"@module.invalidSegment","level":"@error","message":"every name on a module's path is an identifier that is not a reserved word", ...}],"postconditions":[],"voids":[],"complete":false},"applied":false,"resultingRevision":null}}
TREE EQUAL
```

`edit insert '@app.MATH' …`, beside the module `src/app/math.vib`, answers
the same for `src/app/MATH.vib`.

Observed. Nothing is written. The plan exists and states the reason, a
diagnostic of the result (`@module.invalidSegment`). The command answers
neither of the two outcomes the chapters give a plan whose result the
checker rejects: it does not write it with its diagnostics, and it does
not call the subject invalid input. It answers exit 3, the code of "a
package another vibra command holds; a failure before the first move",
with a diagnostic of the file system, for a file system that is in order.
A caller that retries, as the code invites, meets the same answer.

Contradicts. 05 Tooling, "Transactional edit plans":

> A plan whose result the checker rejects is written when
> `--write` is given, and its result carries `applied: true` and the resulting
> diagnostics

or, if a module name the layout rejects selects nothing, the sentence
"A slot that selects nothing […] is invalid input" of the same section.
Either reading excludes an operational failure.

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `rule`, which
decides a destination from the modules of the staged snapshot, where a
module with a rejected name is none.

Not marked in a step report.

A fix must make it true that such an insert is answered by one of the two
outcomes the chapter names, and not as a failure of the file system.

### RE-10

**Under a stale pin a write answers a syntax rejection or
`@tool.invalidPlan` before the pin.**

Class `refusal`. Severity minor.

Probe. Tree G with its approval stale, as in [RE-05](#re-05).

```text
> vibra --format json edit replace '@gate.main.meanText.do' '"return ("' --write --expect-approval PIN
exit 1
... "diagnostics":[{"schemaVersion":2,"code":"@syntax.invalidForm","level":"@error","message":"`(` never starts an expression: there are no grouping parentheses", ...},{"schemaVersion":2,"code":"@syntax.unmatchedDelimiter", ...}] ... "payload":{"plan":null,"applied":false, ...
TREE EQUAL
> vibra --format json edit plan '[{kind: @replace subject: @tests.helpers.label text: "fn label returns text: Str do return \"a\" endfn"} {kind: @replace subject: @tests.helpers.label.do text: "return \"b\""}]' --write --expect-approval PIN
exit 1
... "diagnostics":[{"schemaVersion":2,"code":"@tool.invalidPlan","level":"@error","message":"the slots of operations 0 and 1 of `tests/helpers.vib` nest or overlap", ...}] ...
TREE EQUAL
```

Observed. Nothing is written in either case, and neither answer carries
`@project.staleApproval`. The caller repairs its text, runs again, and
only then learns that the pin it holds was stale all along.

Contradicts. 05 Tooling, "Command surface":

> with it one decision is made before the command does anything

and I13, "with it, a missing, replaced, or stale approval refuses the
command before anything else".

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `apply`, which
plans first and returns a syntax rejection, an invalid plan, or invalid
input before `Commit::run` admits the pin.

Not marked in a step report.

A fix must make it true that a command under a pin that does not hold
answers `@project.staleApproval` whatever else is wrong with it.

### RE-11

**An insert into a dependency's unit that holds no module is invalid
input.**

Class `refusal`. Severity minor.

Probe. Tree P with `money/src/money/cents.vib` removed and the `use` of it
removed from `src/app/math.vib`; the directory `money/src/money` exists and
`check` is `@command.ok`.

```text
> vibra --format json edit insert '@money.cents' '"fn cents returns r: I32 do return 100i32 endfn"' --write
exit 2
{"schemaVersion":2,"toolVersion":"0.0.1","command":"edit insert","workspaceRevision":null,"status":"unknown","result":"@command.invalidInput","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
TREE EQUAL
> vibra --format json edit insert '@app.fresh' '"fn cents returns r: I32 do return 100i32 endfn"' --write
exit 0
TREE DIFFERS
  => src/app/fresh.vib | file 55 3e51128a…
```

Observed. The first module of a `@path` dependency's unit cannot be
created by the tool; the first module of any directory of the root's unit
can. On tree P as it is, where the dependency holds a module, an insert
into a new module of `@money` creates it.

Contradicts. The decided answer of Q1:

> `insert` on a module whose file does not exist under an existing unit
> creates it

and 05 Tooling, "Transactional edit plans": "Edits reach the modules and
project files of the local packages, a `@path` dependency beneath the root
included".

Decided in `crates/vibra-workspace/src/slot.rs`, `unit_root`, which
answers no root for a dependency's unit unless a captured module of it
gives one.

Not marked in a step report.

A fix must make it true that a unit of a local package is a place to
create a module whether or not it holds one.

### RE-12

**`replace` at a module that does not exist creates it.**

Class `subject`. Severity minor.

Probe. Tree P, which has no `src/app/newmod.vib`.

```text
> vibra --format json edit replace '@app.newmod' '"fn helper returns r: I32 do return 1i32 endfn"' --write
exit 0
... "status":"passed","result":"@command.ok" ... "documents":[{"path":"src/app/newmod.vib","change":"@created","revision":null,"written":true,"durable":true}] ...
TREE DIFFERS
  => src/app/newmod.vib | file 54 17cb86d3…
> vibra --format json edit remove '@app.other' --write
exit 2
... "result":"@command.invalidInput" ...
TREE EQUAL
```

Observed. `replace` creates a module, as `insert` does. `remove` of a
module that does not exist is invalid input.

Contradicts. 05 Tooling, "Transactional edit plans", which gives creation
to `insert` alone:

> `replace` (the node at the slot is replaced), `insert` (one or more items
> are appended to a container: a module, created with its directories when
> its file does not exist

and "A slot that selects nothing […] is invalid input".

Decided in `crates/vibra-workspace/src/edit/operations.rs`: `removal`
refuses a module that does not exist ("the module selects nothing to
remove"), and the path of `replace` has no such test.

Not marked in a step report.

A fix must make it true that `replace` of a module that does not exist is
answered as `remove` of one is.

### RE-13

**`fmt --write` refuses a file beneath any directory named `dep` or
`approvals`.**

Class `refusal`. Severity minor.

Probe. Tree P with three files holding `{a:   1}`: `notes/dep/x.vibon`,
`notes/approvals/x.vibon`, and `notes/other/x.vibon`.

```text
> vibra --format json fmt notes/dep/x.vibon --write
exit 2
{"schemaVersion":2,"toolVersion":"0.0.1","command":"fmt","workspaceRevision":null,"status":"unknown","result":"@command.invalidInput","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
TREE EQUAL
> vibra --format json fmt notes/approvals/x.vibon --write
exit 2
TREE EQUAL
> vibra --format json fmt notes/other/x.vibon --write
exit 0
TREE DIFFERS
  => notes/other/x.vibon | file 7 89a31837…
  <= notes/other/x.vibon | file 9 2b134ee1…
```

Observed. The two refused files are confined regular `.vibon` files that
are no module, no project file, no approval, no lock, and no reserved
name. Neither lies in the workspace's vendored tree `dep/` or in its
`approvals/`; a directory of that name lies somewhere on their path.

Contradicts. The decided answer of Q63, which admits

> a confined regular `.vib` or `.vibon` file of the workspace that is no
> module of a unit, no project file, no approval, no lock, and no reserved
> name

and closes, in the same answer, "A file under `dep/` and a file under
`approvals/`", the two directories of the workspace root.

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `syntax_only`.

Not marked in a step report.

A fix must make it true that the two closed directories are the ones of
the workspace root, or that the chapter closes every directory of those
names.

### RE-14

**A `@path` dependency that lies under `dep/`: two sentences disagree.**

Class `specification`. Severity minor. Not decided by the review.

Probe. Tree P with the directory `money` moved to `dep/money`, the project
file naming `path: "dep/money"`, and a standalone file `dep/loose.vibon`;
`check` is `@command.ok`.

```text
> vibra --format json edit replace '@money.cents.cents.do' '"return 200i32"' --write
exit 0
... "result":"@command.ok" ... "documents":[{"path":"dep/money/src/money/cents.vib","change":"@changed", ... "written":true,"durable":true}] ...
TREE DIFFERS
  => dep/money/src/money/cents.vib | file 55 b7afb9a5…
  <= dep/money/src/money/cents.vib | file 49 ede4df41…
> vibra --format json fmt dep/money/src/money/cents.vib --write
exit 0     "written":true
> vibra --format json fmt dep/loose.vibon --write
exit 2     "result":"@command.invalidInput"     TREE EQUAL
```

Observed. A module of a local unit that lies under `dep/` is edited and
formatted; a file under `dep/` that is no module is refused.

The two sentences. The decided answer of Q17 decides a destination

> from the unit list of the snapshot captured under the hold, never from
> the plan's path.

by which the module is a destination, as the tool has it. The same answer
goes on:

> A subject in `@std` or under `dep/` is invalid input

and Q63 says "A file under `dep/` and a file under `approvals/` stay
closed", by which a path under `dep/` is never written. The chapters do
not say whether a `@path` dependency may lie under `dep/`, nor which
sentence wins when it does.

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `rule`, which
follows the unit list.

Marked: the report of step 17 lists the conformance case
`vendored-subject-invalid` under "Not built".

### RE-15

**The `approvals` list of an edit's envelope: which snapshot, and which
check.**

Class `specification`. Severity minor. Not decided by the review.

Probe. Tree G, whose approval of `@gate` is current. Each line gives a
command, the `workspaceRevision` of its envelope, and the `state` and
`causes` its `approvals` list gives the approval.

```text
check                                                              sha256:a9aef491…  @current    []
query @gate.main.meanText                                          sha256:a9aef491…  @unchecked  []
edit replace @gate.main.meanText.do TEXT          (voids nothing)  sha256:a9aef491…  @unchecked  []
fmt src/gate/main.vib                                              sha256:a9aef491…  @unchecked  []
edit replace @gate.main.meanText.do TEXT --write  (voids nothing)  sha256:a9aef491…  @unchecked  []
check                                                              sha256:7e8c6ba2…  @current    []
```

On a fresh tree G, a write that voids:

```text
edit replace @tests.helpers.label.do TEXT --write                  sha256:a9aef491…  @stale      [{@file, tests/helpers.vib}]
check                                                              sha256:3c7bfd9f…  @stale      [{@file, tests/helpers.vib}]
```

Observed. An edit checks the whole workspace before and after (I11), and
its envelope states `@unchecked` an approval that `check` states
`@current` on the same revision and on the resulting one. An applied edit
that voids states, beside the `workspaceRevision` of the tree before the
write, the approval's state after it: on the revision the envelope names,
the approval was current, and its plan's `voids` says so by listing it.

The two sentences. 05 Tooling, "Versioned envelope and results":

> `approvals` lists `{target, identity, state, causes}` for every approval
> document the checked snapshot holds

and

> `@unchecked` is stated only when no cause is
> known and the one undecided cause, the entry's claim, needs a check that
> was not run.

against, of a plan:

> `voids` lists, as `{target, identity, causes}`, every approval current for
> the snapshot before that the result would void

The chapters do not say which of an edit's two snapshots is "the checked
snapshot" of its envelope, nor whether the check an edit runs on each
decides the claim. As it is, one applied result holds a revision of one
tree and an approval state of the other, and a caller cannot learn from an
edit that an approval is current.

Decided in `crates/vibra-cli/src/edit/write.rs`, `respond` and
`applied_response`, which list the approvals of the staged snapshot with
no claim decided.

Not marked in a step report.
