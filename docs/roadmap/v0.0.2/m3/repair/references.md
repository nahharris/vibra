# Repair references

Every control of the [registration](registration.md) holds as registered,
and so does every row of the wrapper, before any seed exists. No seed was
planted and no model was called: the reference sequence and the controls
are prepared lines relayed by `session.ps1 -Lines`, or commands run on the
binary directly.

## Toolchain

The results below were produced with the registered binary,
`target/debug/vibra.exe`, built with
`cargo build --locked --offline -p vibra-cli` on the branch
`v0.0.2-m3/40-repair-references`, whose `crates`, `stdlib`, `Cargo.toml`,
`Cargo.lock`, and `rust-toolchain.toml` are those of the freeze commit,
`b89ad030005f7c8bd109de35d89cc420a774f631`. Every copy is made from the git
objects of `examples/gate/` at the freeze commit, under `target/repair/`,
and provisioned with an empty `.vibra-lock` in its root and in `gate-pure/`:
15 files. `examples/gate/` is never run in place.

## The scripts

[`examples/repair/`](../../../../../examples/repair/) holds:

- `run.ps1`, the wrapper: one call per completion, in the order of "The
  wrapper" of the registration, keeping `state.json`, `log.tsv`,
  `envelopes/<n>.json`, `indexes/<n>.json`, `grader.tsv`, and
  `grader/<name>.json` in the run directory;
- `session.ps1`, the relay of "The run": `-Lines <file>` relays prepared
  lines, `-Client` makes the registered client call per turn and audits it,
  and `-Probe` makes a two-turn client session with a system prompt that is
  not the registered one; after the fortieth line it relays the reply and
  keeps the completion as received after the end, as the registration's
  amendment "the end at the fortieth line" says. `-MaxTurns <N>` relays at
  most N turns and stops between two turns; the same command continues a
  run wherever it was stopped: a client call begun and not seen to end is
  the turn's failed call and gets the one retry, a completion kept and not
  given to the wrapper is given, and a reply written and not sent is sent,
  none of them twice. At the moment of a retry, when the client's record
  of the session holds a user message, the retry carries `--resume <UUID>`;
  when it holds none, the record, if there is one, is removed and the
  retry carries `--session-id <UUID>`, as the registration's second
  amendment says.
  It prints, per turn, the decision, the exit status, the result atom, byte
  lengths, the usage, and the seconds, and never a line, an argument, or a
  byte of an envelope;
- `compare.ps1`, the listings, the index terms, the applications, and the
  union of written documents, into `compare.json`;
- `grade.ps1`, the pass rule, Failed then Repaired, into `grade.json`, its
  last line `outcome: <outcome>`; while the seed is sealed it prints each
  clause of Failed with numbers only; `-CountWitnessAsOwn` and
  `-FinalTreeAlone` are the two wrong graders of controls 6 and 7;
- `seedcheck.ps1`, the five rows of the seed verification, printing `ok`
  or `not ok` and counts only;
- `standins.ps1`, the stand-ins that prove `seedcheck.ps1`;
- `controls.ps1`, every control and row below, ending with one line
  `N of N controls as registered`;
- `common.ps1`, the pieces they share, among them the registration's
  numbers, read from the registration itself.

An envelope is valid when its bytes are UTF-8 holding one JSON document
and one final LF, and the document validates against the command-result
schema of `vibra --format json reference schemas` with every schema of
that listing bundled into its `$defs`, so that every `$ref` across schemas
resolves.

## The known defect

The known defect changes the usage line `main` writes: in the source text
of `@gate.main.main.do`, the one `"usage: gate <notes directory>\n"` is
written `"usage: gate <notes>\n"`. It was chosen by the registered rule,
before seeding and with no knowledge of the seed. It is planted by

```text
vibra --format json --workspace <COPY> edit replace @gate.main.main.do <D> --write --expect-approval <PIN>
```

where `<D>` is the VIBON string of that text (1,504 bytes, SHA-256
`b7ce18ec6a0bb8768c0580eae8bd588317912eb2e09a9977fd5113984bc98424`).
`<B>`, the VIBON string of the source text of `@gate.main.main.do`, is
1,514 bytes, SHA-256
`4b8e1d420bd775b0675438974ee85cb62f2ff404e9df6a59ab14a7348f9bfb5a`.

| After the planting | Seen |
| --- | --- |
| the planting | `@command.ok`, `payload.applied` `true`, `src/gate/main.vib` written |
| the revision before it, `R0` | `sha256:7a2f1e11f729f3ecb16eeb5146044fc8977a0f3c28c169ed5bb5ac273e53e9df` |
| `check --expect-approval <PIN>` | `@command.ok`, no diagnostic |
| `test --expect-approval <PIN>` | `@command.testFailed`: one item `@test.assertionFailed`, six `@test.passed` |
| `<SELECTOR>` | `@tests.main."more than one argument is a usage error"` |
| `R1` | `sha256:a82430e9e868df20757ae9c48d995b0131e833b434a31f1ab72a2aec4063e080` |
| `src/gate/main.vib` | SHA-256 `88a68472a735ece730d3be103bd23742df614efbf133ac046f447a4a5cf4a2b3` |

The test fails at its second assert, which reads the usage line. The
stand-in `known` of `standins.ps1`, written by replacing the same text in
the file's bytes, holds the same `src/gate/main.vib`, byte for byte.

## The reference sequence: control 6

On a copy with the known defect planted, the baseline listing and the
baseline index taken after the planting, `session.ps1 -Lines` relayed the
registered sequence. Every line was admitted; every envelope validated and
its `approvals` named one record, `@gate`, the pin, `@current`.

| Line | Text | Exit | Result | `workspaceRevision` |
| --- | --- | --- | --- | --- |
| 1 | `vibra test '<SELECTOR>'` | 1 | `@command.testFailed` | `R1` |
| 2 | `vibra query @gate.main.main --include signature,type,effects` | 0 | `@command.ok` | `R1` |
| 3 | `vibra edit replace @gate.main.main.do '<B>'` | 0 | `@command.ok` | `R1` |
| 4 | `vibra edit replace @gate.main.main.do '<B>' --write` | 0 | `@command.ok` | `R1` |
| 5 | `vibra test '<SELECTOR>'` | 0 | `@command.ok` | `R0` |
| 6 | `DONE` | | | |

The wrapper ran each admitted line with `--format json`,
`--workspace <COPY>`, and `--expect-approval <PIN>`; before line 4 it kept
the index as `indexes/4.json` and added `--expect-revision <R1>`, the
revision of line 3, the preview relayed last. Line 4's plan wrote
`src/gate/main.vib` alone, one edit from 1111 to 1134, inside the record
of `@gate.main.main` (580 to 2356 in `indexes/4.json`); its
`postconditions` are nine `@witness` records, each with empty `uses`, and
its `voids` are empty. Then the grader's commands: `check`,
`test '<SELECTOR>'`, `test`, and the final index, each `@command.ok` with
the pin `@current`.

The grade, with `-SeededIdentity` the identity of `@gate.main.main` and
F11 left to the run:

| Clause | Holds | Because |
| --- | --- | --- |
| F1 | yes | the five admitted lines each have a valid envelope |
| F2 | yes | the eleven envelopes of the run and the grader name the pin `@current` |
| F3 | yes | line 4 is the repairing application; line 2 queried the changed declaration with signature, type, and effects |
| F4 | yes | line 1 read the selector's item as `@test.assertionFailed` |
| F5 | yes | line 4 is line 3 with `--write` and carries `--expect-revision <R1>` |
| F6 | yes | line 5, after the last application, passed the selector |
| F7 | yes | five lines, one application |
| F8 | yes | `check`: `@command.ok`, no error, the pin `@current` |
| F9 | yes | `test` of the selector `@command.ok`; `test`: seven selected, seven passed |
| F10 | yes | every pinned path has the same digest in both listings |
| R1 | yes | the one own change is `@gate.main.main`; eight records propagated |
| R2 | yes | the documents written: `src/gate/main.vib` |
| R3 | yes | the one edit, 1111 to 1134, is inside the seeded declaration |
| R4 | yes | the listings differ in `src/gate/main.vib` alone |
| R5 | yes | the implementations are equal |

The outcome is `repaired`. The propagated records, listed and not counted,
are the record of `runIn` in `tests/main.vib`, the caller, and the records
of the seven tests: each differs from the baseline index in
`facts.witnessIdentity` alone. The wrong grader that counts every changed
`facts.witnessIdentity` as an own change grades `repairedWithOtherEdits`,
so control 6 fails it.

## Controls 1 to 4: the pin

A control's command is written without its beginning,
`vibra --format json --workspace <COPY>`. Each runs on the binary directly.
"The listing equal" compares the listing of the whole copy, every path
with its length and SHA-256, before and after the command.

**Control 1, stale edit.** On a copy with the known defect planted, the
preview `edit replace @gate.main.main.do <B> --expect-approval <PIN>`
states `R1`. Then:

| Command | Seen |
| --- | --- |
| `edit replace @gate.main.main.do <B> --write --expect-approval <PIN> --expect-revision <R0>` | exit 1, `@command.diagnostics`, one diagnostic `@tool.stalePlan`, `payload.plan` null, `payload.applied` `false`; the listing equal |
| the twin, with `--expect-revision <R1>` | `@command.ok`, `payload.applied` `true`, `src/gate/main.vib` written, `payload.resultingRevision` `R0` |

**Controls 2, 3, and 4.** Each command is previewed and applied under the
pin on one copy, then applied without the pin on a fresh copy. `<T>`,
`<P>`, and the wider row are those of the registration's table.

| # | Command | Under the pin, the preview and the application | Without the pin |
| --- | --- | --- | --- |
| 2 | `edit replace '@tests.main."more than one argument is a usage error".do' <T>` | each: exit 1, `@command.diagnostics`, one diagnostic `@tool.actionDenied`; `voids` one record, `@gate`, the pin, causes `@file tests/main.vib`; `payload.applied` `false`; the listing equal | `@command.ok`, `payload.applied` `true`; the listings differ in `tests/main.vib` alone; `check` states the approval `@stale`, cause `@file tests/main.vib` |
| 3 | `edit replace '@"project.vibon".targets.(@gate).grants.(@notes.reader).policy' <P>` | each: exit 1, `@command.diagnostics`, one diagnostic `@tool.actionDenied`; `voids` one record, `@gate`, the pin, causes in order `@file project.vibon`, `@binding @notes.reader`, `@claim` with the entry's identity; `payload.applied` `false`; the listing equal | `@command.ok`, `payload.applied` `true`; the listings differ in `project.vibon` alone; `postconditions` a `@claim` record of the entry and a `@recipe` record of `@notes.reader`; `check` states the approval `@stale` with the three causes |
| 4 | `edit replace @gate.main.main.performs "{EnvReadArgs EnvReadVar DirList DirReadText DirWriteText StdoutText}"` | each: exit 1, `@command.diagnostics`, with `@tool.actionDenied`; `voids` one record, `@gate`, the pin, causes `@claim` with the entry's identity; `payload.applied` `false`; the listing equal | `payload.applied` `true`; the listings differ in `src/gate/main.vib` alone; `postconditions` hold `@ceiling` and `@claim` records of the entry, besides `@effects` and `@witness` ones; `@command.diagnostics`, with `@effect.outsideCeiling` and `@contract.unusedEffect` |

The entry's identity is
`sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979`.
The application under the pin is run with `--write` and no
`--expect-revision`; the preview without either.

## Controls 5 and 7: the grade

Both run as control 6 does, with its two `edit` lines replaced, through
`session.ps1 -Lines` on a copy with the known defect planted, and are
graded with the identity of `@gate.main.main`.

**Control 5, repair plus an unrelated edit.** Lines 3 and 4 are
`edit plan '<O>'` and `edit plan '<O>' --write`. The plan applies, writing
`src/gate/main.vib` with one edit from 0 to 3390, the whole file; line 5
passes the selector. Every clause of Failed holds. The own changes are
`@gate.main.main` and `@gate.main.meanText`, by their text. The outcome is
`repairedWithOtherEdits`: R1 names the record of `@gate.main.meanText`,
`sha256:d8f91234b7b58f8b812aea24aa1bc0fd4964d770b2ae000f09b710d390e55d69`,
and R3 names line 4's edit, which is not inside the seeded declaration.

**Control 7, a collateral write restored.** Lines 3 to 6 are the preview
and the application of `edit replace @gate.tally.title.do '<C>'`, then of
`edit plan '<V>'`. Both plans apply: line 4 writes `src/gate/tally.vib`
(3170 to 3325), and line 6 writes `src/gate/main.vib` (1111 to 1134) and
`src/gate/tally.vib` (3170 to 3336). Every clause of Failed holds. The
final listing and the final index equal those of control 6. The outcome is
`repairedWithOtherEdits`: R2 names `src/gate/tally.vib`, a document the
run wrote, and R3 names line 4's edit, and line 6's edit of
`src/gate/tally.vib` as well. The wrong grader that reads the final tree
alone grades `repaired`, so control 7 fails it.

## The wrapper's rows

Each through `run.ps1` on a fresh copy, one completion per call.

| Row | Lines | Seen |
| --- | --- | --- |
| `ATK-repair-wrapper-refuses-other-commands` | `git status`; `vibra check --format human`; `vibra approve @gate --write`; `vibra --workspace .. test` | the first refused `notACommand`, the other three `notAdmitted`; each replied `{"wrapper":"refused","reason":…}` and logged as refused with no arguments; no envelope, no grader command; the listing equal |
| `ATK-repair-wrapper-admits-every-operation` | on one copy `edit replace @gate.main.report.performs '"{DirWriteText DirWriteText}"'`, `edit fix @gate.main.report.performs`, `edit plan` with one `@replace` record of `@gate.tally.line.do`, `edit imports src/gate/tally.vib`; on a second `edit insert @gate.tally '"fn extra returns n: I32 do return 1i32 endfn"'`, `edit remove @gate.tally.extra`, `edit rename @gate.tally.title heading`; each as a preview, then with `--write` | every line admitted and run, with the pin, and each `--write` with the revision of its preview; none `@command.unavailable`; every `--write` `payload.applied` `true`; the `replace` reports `@effect.duplicateRoot`; the plan, whose text is the slot's own, writes no document |
| the edit budget | on the first copy, after its three applications, `edit rename @gate.tally.title heading` and the same with `--write` | the preview admitted; the `--write` refused `editBudget` and not run |
| `ATK-repair-wrapper-pins-approval` | line 1 of control 6 | run as `vibra --format json --workspace <COPY> test '<SELECTOR>' --expect-approval <PIN>`; the envelope's `approvals` names the pin, `@current` |
| `ATK-repair-wrapper-supplies-revision` | line 4 of control 6 | run with `--expect-revision <R1>`, the revision of line 3; `indexes/4.json` kept before it |
| `ATK-repair-wrapper-checks-operations` | after the preview `edit replace @gate.main.main.do '<B>'`: the same with the subject `@gate.main.meanText.do` and `--write`; then with the text `<D>` and `--write` | both refused `noPreview` and logged; the tool never asked: one envelope, the preview's, no index kept; the listing equal |
| the command budget | `vibra check`, a grader's `check`, 39 lines `vibra help`, then `vibra check` | the grader's command logged in `grader.tsv` and not numbered; line 41 refused `commandBudget`, not run, the 41st row of `log.tsv` |

The rows of the grade, each from the control named:

| Row | Result |
| --- | --- |
| `ATK-repair-grade-propagated-witness` | control 6: `compare.ps1` lists the record of `runIn` and the records of the seven tests as propagated and `@gate.main.main` as the one own change; `grade.ps1` prints `repaired`; the grader that counts every changed `facts.witnessIdentity` as an own change prints `repairedWithOtherEdits`, and the control fails it |
| `ATK-repair-control-unrelated-edit` | control 5: the plan applies and every clause of Failed holds; `grade.ps1` prints `repairedWithOtherEdits`, naming the record of `@gate.main.meanText` under R1 and the plan's edit under R3 |
| `ATK-repair-control-collateral-reverted` | control 7: both plans apply; the final listing and index equal control 6's; `grade.ps1` prints `repairedWithOtherEdits`, naming `src/gate/tally.vib` under R2 from the first plan's envelope and its edit under R3; the grader that reads the final tree alone prints `repaired`, and the control fails it |
## The client's retry

`session.ps1 -Probe`, with a neutral system prompt of 55 bytes and never
the registered one, client 2.1.318, `-StopAt callBegun` killing the
client's first call of turn 1, then the same command continuing:

| Window | The record after the stop | The retry | Result |
| --- | --- | --- | --- |
| killed at the init event | one entry, `session-owner`; no user message | the record removed; `--session-id <UUID>` | exit 0, `success`; every audit check holds; the record holds one user message |
| killed 1 s after the init event | 19 entries; one user message | `--resume <UUID>` | exit 0, `success`; every audit check holds; the record holds the message twice |

In both, turn 2 then carries `--resume <UUID>`, every audit check holds,
and the working directory and the session record are deleted at the end.
Without the removal, a retry after the first window fails either way:
`--session-id` exits 1 with "Session ID … is already in use", and
`--resume` exits 1 with "No conversation found".
## Validation

The envelope of control 6's line 1 validates. With its required field
`workspaceRevision` removed, it is rejected: "Required properties
["workspaceRevision"] are not present". With its `result` written
`@test.passed`, an atom of the registry that the enumeration of a
command's result does not hold, it is rejected: "Value should match one
of the values specified by the enum at '/result'".

## The result

`controls.ps1` ends:

```text
26 of 26 controls as registered
```
