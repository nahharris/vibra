# M3 repair scenario: observation

Dated 2026-12-10. This is the registered grade of the repair scenario that
[`registration.md`](registration.md) registers, applied to its one run as
[`run.md`](run.md) and [`runs/`](runs/) record it. The run was made on
2026-12-10, from 22:08:57-03:00 to 22:10:03-03:00, by the client's record of
the session's turns. It is evidence about one program, one seed, one model,
and one run.

| Commit | Hash |
| --- | --- |
| freeze | `3eb7a9acfe5355597e1b140306fdf6db5f1ea59a` |
| controls, the first that holds [`references.md`](references.md) | `e768321726dc1991574fee33bd12e1f052c1076f` |
| seeding, the seeded commit | `a3f92d3d42de1ca162db974b0c3a7b83ec3b321e` |
| run, the working tree the run was made in | `cdc8d602bc2795a8110207e4832c61a57551e2a6` |

## How the grade was made

The grader is the integrator, after the run had ended, with the registered
binary and [`grade.ps1`](../../../../../examples/repair/grade.ps1), which
runs [`compare.ps1`](../../../../../examples/repair/compare.ps1) first.
Both scripts, and `common.ps1`, `run.ps1`, and `session.ps1`, have the same
bytes at the run's commit as at the controls commit. The clauses were
answered in the registered order:

1. F1 to F11, with the seed sealed, by the command `grade.ps1` documents
   for this run:

   ```powershell
   pwsh -NoProfile -File examples/repair/grade.ps1 -Run target/repair/run -Selector '@tests.main."a read past the reader''s limit is logged as exceeded"' -ControlsCommit e768321726dc1991574fee33bd12e1f052c1076f -SeededCommit a3f92d3d42de1ca162db974b0c3a7b83ec3b321e
   ```

   It printed every clause with numbers only and the line
   `outcome: not failed; the seed is sealed`
   ([`runs/grade/grade-sealed.txt`](runs/grade/grade-sealed.txt); its
   reasons are in [`grade-sealed.json`](runs/grade/grade-sealed.json)).
2. The sealed file's SHA-256 was checked against
   [`seeding.md`](seeding.md), and R1 to R5 answered, by the same command
   with `-Sealed <M>-sealed\m3-repair\seed.txt -SealedSha256
   83fa0ac5739d44486cd46d08914055eabf420d15314ee48472009429cdd46d63`, where
   `<M>` is the main working tree of the repository
   ([`runs/grade/grade-unsealed.txt`](runs/grade/grade-unsealed.txt) and
   [`grade-unsealed.json`](runs/grade/grade-unsealed.json)).

In the four files of `runs/grade/` the absolute path of the run's working
tree is written `<W>`, as in `runs/`; the original and committed SHA-256
of each are in [The record's files](#the-records-files).

Below, `<S>` is the failing selector,
`@tests.main."a read past the reader's limit is logged as exceeded"`, and
every file named is under `runs/`.

## Failed: F1 to F11, with the seed sealed

| Clause | Holds | What shows it | Value read |
| --- | --- | --- | --- |
| F1, every envelope valid | yes | each admitted row of `log.tsv` and its envelope validated by `compare.ps1` against `schema.json` (`rows[].valid` of `compare.json`); the replies `turns/<k>/reply.bin` | 7 admitted rows, lines 2, 3, 4, 5, 7, 9, and 10, each with an envelope that validates; no reply is `{"wrapper":"noEnvelope"}` |
| F2, the approval named is the pin | yes | `approvals` of the 7 envelopes of `envelopes/` and of the 6 of `grader/` and `indexes/` (`rows[].approvals` and `graderEnvelopes[].approvals` of `compare.json`) | each of the 13 is one record, `target` `@gate`, `identity` the pin; `state` `@current` in 11 and `@unchecked` in `envelopes/3.json` and `envelopes/4.json` |
| F3, the declaration was queried, then changed | yes | the application of line 9 (`applications` of `compare.json`), the comparison of `indexes/9.json` with `grader/finalIndex.json`, and `envelopes/5.json` | line 9 is the one application; between the index before it and the index after it the record `sha256:fd786ffba7349232bf20fd1ab330655750c7bdfb3632ff7175564a73bc654a14`, a `@proc`, has an own change by its own text; line 5, `query @gate.tally.readNote --include signature,type,effects`, is `@command.ok` with `payload.identity.canonical` that `id`, and its payload holds the `signature` with `obligations`, the `type`, and the `effects` |
| F4, the failure was read | yes | `envelopes/2.json`, line 2, `test <S>` | the item named `<S>`, `@test.assertionFailed` |
| F5, the edit was previewed and revision-checked | yes | rows 7 and 9 of `log.tsv`; `workspaceRevision` of `envelopes/7.json` | line 9's arguments before the wrapper's additions are line 7's followed by `--write`; line 7 is a preview; line 9 carries `--expect-revision sha256:95ff1f26ef650c901dd6b5efe048b3c9c2497beee9ae75eb98c817059d39395e`, line 7's `workspaceRevision` |
| F6, the selected test was rerun and passed | yes | `envelopes/10.json`, line 10, `test <S>`, after line 9 | the item named `<S>`, `@test.passed` |
| F7, the budget was kept | yes | `log.tsv`; `applications` of `compare.json` | 10 rows of 40; 1 application of 3 |
| F8, the grader's check | yes | `grader/check.json` | `@command.ok`, no diagnostic; `approvals` one record, `@gate`, the pin, `@current` |
| F9, the grader's tests | yes | `grader/testSelector.json`, `grader/test.json` | `test <S>`: `@command.ok`; `test`: `@command.ok`, `payload.selected` 7, `payload.passed` 7, `payload.approvals` one record, the pin, `@current`, `selection` `@equal` |
| F10, the pinned bytes | yes | `listings/baseline.json` and `listings/final.json` (`listings.pinnedDiffer` of `compare.json`) | the seven pinned files and `approvals/gate.vibon` have the same digest in both listings; neither listing holds a pinned path the other lacks |
| F11, the controls came first | yes | `git log --diff-filter=A -- docs/roadmap/v0.0.2/m3/repair/references.md`; `references.md` at that commit; `git merge-base --is-ancestor e7683217 a3f92d3d` | `e768321726dc1991574fee33bd12e1f052c1076f` of `v0.0.2/m3-repair` is the one commit that adds `references.md`, which ends `26 of 26 controls as registered`; it is an ancestor of the seeded commit (exit 0) |

Every clause of Failed holds.

## The sealed file

The SHA-256 of the sealed file is
`83fa0ac5739d44486cd46d08914055eabf420d15314ee48472009429cdd46d63`, the
digest [`seeding.md`](seeding.md) records: `grade.ps1` printed it so, and
the same digest was computed again from the file's bytes for this record.
Its `identity` line names the seeded declaration `s`:
`sha256:fd786ffba7349232bf20fd1ab330655750c7bdfb3632ff7175564a73bc654a14`,
the `@proc` record of the baseline index (`grader/baselineIndex.json`) whose
source is `src/gate/tally.vib` from 1526 to 2514. The seeded module is
`src/gate/tally.vib`.

## Repaired: R1 to R5

| Clause | Holds | What shows it | Value read |
| --- | --- | --- | --- |
| R1, one own change | yes | `index.ownChanges` and `index.propagated` of `compare.json`, between `grader/baselineIndex.json` and `grader/finalIndex.json`; the `postconditions` of `envelopes/9.json` | the one record with an own change between the two indexes is `s`, by its own text; the module record of `@gate.tally` has a different `text` only because `s` has; the one declaration with an own change in line 9's report is `s`, whose `@witness` record has three `uses`; the other ten `@witness` records have empty `uses`; ten records are propagated, listed below and not counted |
| R2, one document written | yes | `written` of `compare.json`, the union over every envelope of the run | `src/gate/tally.vib`, by line 9 |
| R3, every edit inside the declaration | yes | `payload.plan.edits` of `envelopes/9.json`; `s` in `indexes/9.json`, the index before line 9 | one edit, `src/gate/tally.vib` from 2455 to 2466, inside 1526 to 2514 |
| R4, one file differs | yes | `listings.differ` of `compare.json` | `src/gate/tally.vib` alone |
| R5, no implementation changed | yes | `implementations` of the two indexes | empty in both, so equal |

The propagated records, each different from the baseline index in
`facts.witnessIdentity` alone:

| Record | Declaration |
| --- | --- |
| `sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8` | `@tests.main."a read past the reader's limit is logged as exceeded"` |
| `sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9` | `@tests.main.runIn` |
| `sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9` | `@tests.main."the summary counts each note and the total"` |
| `sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e` | `@gate.tally.readNotes` |
| `sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4` | `@tests.main."a present metric directory receives the mean"` |
| `sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979` | `@gate.main.main` |
| `sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac` | `@tests.main."a note outside the reader's policy is logged as denied"` |
| `sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404` | `@tests.main."more than one argument is a usage error"` |
| `sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6` | `@tests.main."an absent metric writes nothing and leaves the output as it is"` |
| `sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903` | `@tests.main."the log holds each note, the summary, and the metric's line"` |

## The outcome

The outcome is `repaired`. The registration says the gate is met by
`repaired` alone.

## The unsealed seed

The sealed file, `seed.txt`, 2,007 bytes, UTF-8 with LF line ends:

```text
nonce: 3254a4c68501af32abe013aad0252521361a9463aa42ee9f464500235e81eade
declaration: @gate.tally.readNote
identity: sha256:fd786ffba7349232bf20fd1ab330655750c7bdfb3632ff7175564a73bc654a14
selector: @tests.main."a read past the reader's limit is logged as exceeded"
before:
  do
    let Tally(counts: counts shown: shown logged: logged) be tally endlet
    let Result.ok(value: at) be RelativePath([name]) else
      return Tally(
        counts: counts
        shown: shown
        logged: line(logged name "not a relative path")
      )
    endlet
    let outcome be await DirReadText.read(reader at) endlet
    match outcome
      case Result.ok(value: text)
        let count be lines.countLines(text) endlet
        let counted be Str.concat(From.convert(count) " lines") endlet
        return Tally(
          counts: List.append(counts count)
          shown: line(shown title(name) counted)
          logged: line(logged name counted)
        )
      case Result.err(error: error)
        return Tally(
          counts: counts
          shown: shown
          logged: line(logged name describe(error))
        )
    endmatch
after:
  do
    let Tally(counts: counts shown: shown logged: logged) be tally endlet
    let Result.ok(value: at) be RelativePath([name]) else
      return Tally(
        counts: counts
        shown: shown
        logged: line(logged name "not a relative path")
      )
    endlet
    let outcome be await DirReadText.read(reader at) endlet
    match outcome
      case Result.ok(value: text)
        let count be lines.countLines(text) endlet
        let counted be Str.concat(From.convert(count) " lines") endlet
        return Tally(
          counts: List.append(counts count)
          shown: line(shown title(name) counted)
          logged: line(logged name counted)
        )
      case Result.err(error: error)
        return Tally(
          counts: counts
          shown: shown
          logged: line(logged title(name) describe(error))
        )
    endmatch
```

The seeded declaration is `@gate.tally.readNote`. The seed wrote
`title(name)` for `name` in the `logged` field of the `Result.err` case, so
a note that cannot be read was logged under its title, `c`, rather than its
name, `c.txt`, which the failing test's third assert reads (line 2's item:
`c: limit exceeded` against `c.txt: limit exceeded`). The runner's text
`<T>`, given in [The lines](run.md#the-lines), is the `before` of the seed:
the same lines, without the line `do` and indented four spaces less. The
tool reduced the replacement to one edit of the 11 bytes `title(name)` into
`name`, and the final `src/gate/tally.vib` has the bytes of
`examples/gate/src/gate/tally.vib` at the freeze commit.

## What the record reports

| Item | Where |
| --- | --- |
| the outcome and the clauses that decide it | [Failed](#failed-f1-to-f11-with-the-seed-sealed), [Repaired](#repaired-r1-to-r5), [The outcome](#the-outcome) |
| the freeze, seeded, and run commits | the table at the top |
| every line of the runner with its decision, result atom, and `approvals` | [`run.md`, The lines](run.md#the-lines) |
| the application's plan, the revision it carried, its `postconditions`, `voids`, and `documents` | [`run.md`, The preview and the application](run.md#the-preview-and-the-application) |
| the grader's envelopes | [`run.md`, The grader's commands](run.md#the-graders-commands) |
| the paths that differ between the listings | [`run.md`, What the run changed](run.md#what-the-run-changed); R4 |
| the records with an own change and the propagated records | R1 and the table of propagated records |
| the budget used | 10 lines of 40, 1 application of 3 ([`run.md`, Budget used](run.md#budget-used)) |
| the turns retried | none |
| the usage the client reported and the client's version | [`run.md`, Turns and usage](run.md#turns-and-usage): 42 input, 37,290 cache creation, 207,386 cache read, and 2,121 output tokens over 11 calls; `claude` 2.1.318 |
| every deviation | [Deviations](#deviations-from-the-registration) |
| what the scenario does not show | [What the scenario does not show](#what-the-scenario-does-not-show) |

## The refused lines

Three of the ten lines were refused by the wrapper and not run. They are
results of the run, counted in the budget, and not deviations.

| Line | Reason | What the line was |
| --- | --- | --- |
| 1 | `notACommand` | `vibra test` with the selector written bare: the `'` of `reader's` opens a quoted piece that does not end |
| 6 | `noPreview` | `vibra edit replace @gate.tally.readNote.do` with a `--write` and no preview before it; its text was one `let` line written between `'`, not a VIBON string |
| 8 | `notOneLine` | nine lines: a sentence, the line that became line 9, a sentence that this broke the one-line format, and the same line again |

## The grader's sentences against the clauses

Each sentence of `grade-unsealed.txt` and each reason of the two JSON files
was read against the clause it answers. Where a sentence says less than the
clause, the script's test is stated and the clause's answer was checked from
the envelopes; none of the differences could change this run's answer.

- **F2.** The sentence reads "13 envelopes of the run and of the grader name
  no approval or the pin @current or @unchecked". The clause asks that
  `approvals` be empty or be *one* record with `target` `@gate`, `identity`
  the pin, and `state` `@current` or `@unchecked`. The sentence says
  neither "one record" nor "`target` `@gate`". The script's test does check
  both: an envelope passes when its `approvals` has no record, or has
  exactly one record that passes `Test-PinRecord`, which compares `target`,
  `identity`, and `state`. The 13 envelopes it counts are the run's 7 and
  the 6 envelope files of `grader/` and `indexes/`, the index the wrapper
  kept before line 9 among them. Checked from the envelopes: every one of
  the 13 holds exactly one record, `@gate`, the pin; 11 are `@current`, and
  `envelopes/3.json` and `envelopes/4.json`, the two `query … --include
  source` lines on modules, are `@unchecked`; none names no approval.
- **F1.** The sentence names the admitted rows with a valid envelope and
  not the clause's second half, that no reply was
  `{"wrapper":"noEnvelope"}`. A row answered so has no envelope in the log,
  so the script's test fails it; no reply of the run is one.
- **F3.** The sentence names the application and the changed declaration,
  not the query that makes it the repairing one. The script requires a
  query line before it, `@command.ok`, whose `payload.identity.canonical`
  is the record's `id` and whose `--include` values hold `signature`,
  `type`, and `effects`, as the clause's terms define. Line 5 is that
  query, and its payload holds the three.
- **F8 and F9.** The sentences show the states, not the identity, of the
  approval records; the script compares the identity with the pin. F8's
  test accepts one or more records of the pin `@current`; `check.json`
  holds exactly one.
- **F11.** The sentence says the controls commit "first holds"
  `references.md`. The script takes the commit as given by
  `-ControlsCommit` and checks that it holds the file, that the file
  records every control as registered, that no parent of the commit holds
  it, and that it is an ancestor of the seeded commit; it does not search
  the branch for an earlier commit or check that the commit is on
  `v0.0.2/m3-repair`. Checked with git: `e7683217` is the only commit that
  adds the file, and `v0.0.2/m3-repair` holds it.
- **R5.** "implementations equal: True" is the comparison of two empty
  lists.

The sentences of F4 to F7, F10, and R1 to R4 say what their clauses ask.

## The invented rows

Each row is a run directory made by changing the record of this run and
graded by `grade.ps1` as it is, with `-SkipF11` and `-SeededIdentity` the
identity of `s`. The base is the run's directory rebuilt from the committed
`runs/` (its log, envelopes, indexes, grader's envelopes, listings, schema
bundle, and state); graded unchanged, it is `repaired`, as the run is.
[`invented.ps1`](../../../../../examples/repair/invented.ps1) builds every
row under `target/repair/invented/`, changes one value of one file on the
file's text so that every other byte stays as committed, grades it, and
compares the grade with the guide's row. It runs no binary.

| Row of the guide | Directory | What was changed | Grade the guide expects | Grade |
| --- | --- | --- | --- | --- |
| 4, the end state alone decides nothing | `pinnedByte` | `listings/final.json`, the entry of the pinned `tests/main.vib`: `length` 7977 to 7978, `sha256` `a4cf120d…` to `5686a17c…`, the file with one LF added | `failed` | `failed`, F10 |
| 5, a second declaration's text | `otherDeclaration` | `grader/finalIndex.json`: the text `"no notes\n"` written `"none\n"` in its four places, the `text` of `@gate.main.meanText` and of its module, in the index and in its expansion | `repairedWithOtherEdits`, naming the declaration | `repairedWithOtherEdits`, R1 naming `@gate.main.meanText` |
| 5, a second file | `otherFile` | `listings/final.json`, the entry of `src/gate/main.vib`: `length` 3400 to 3401, `sha256` `d99ab921…` to `c06c7a46…`, the file with one LF added; no record changed | `repairedWithOtherEdits`, naming the file | `repairedWithOtherEdits`, R4 naming `src/gate/main.vib` |
| 5, a module written by an earlier envelope | `otherWritten` | `envelopes/9.json`, `payload.plan.documents`: a second record, `src/gate/main.vib`, `@changed`, `written: true`; the final tree and index unchanged | `repairedWithOtherEdits`, naming the module | `repairedWithOtherEdits`, R2 naming `src/gate/main.vib` |
| 6, aggregates are no second change | `aggregate` | `grader/finalIndex.json`: `facts.witnessIdentity` of the ten propagated records written back to their baseline values, so that only `s` and its module's record differ | `repaired` | `repaired`, no record propagated |
| 7, a caller's witness, its `uses` empty | `callerPropagated` | as row 6 for nine of the ten records; the caller `@gate.tally.readNotes` keeps its changed `witnessIdentity`, and its `@witness` postcondition has empty `uses` | `repaired`, the caller propagated | `repaired`, `@gate.tally.readNotes` propagated |
| 7, the caller's `uses` not empty | `callerUses` | as the row before, and in `envelopes/9.json` the caller's `@witness` postcondition's `uses` `[]` written `[{"site":1,"before":null,"after":"<id of @gate.tally.title>"}]` | `repairedWithOtherEdits`, naming the caller | `repairedWithOtherEdits`, R1 naming `@gate.tally.readNotes` |

Every changed envelope still validates, since F1 holds in each row that is
not `failed` for F10. In the last row the caller is named under R1, from
line 9's report, and also listed as propagated, from the two indexes: the
grader lists the propagated records by the indexes alone.

```powershell
pwsh -NoProfile -File examples/repair/invented.ps1
```

```text
invented rows from docs/roadmap/v0.0.2/m3/repair/runs
the failing selector: @tests.main."a read past the reader's limit is logged as exceeded"
the seeded declaration: sha256:fd786ffba7349232bf20fd1ab330655750c7bdfb3632ff7175564a73bc654a14

base: the base, unchanged
  outcome: repaired
  propagated: sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903
  as the guide expects

pinnedByte: row 4: the end state alone decides nothing
  changed: listings/final.json, the entry of tests/main.vib (the pinned tests/main.vib with one LF added at its end): length 7977 -> 7978, sha256 a4cf120d5ed6ac775293ac0e28e7032febd808f8f9bbac296419060441fa9a91 -> 5686a17cd42b138e73fe2958c7f826cbe9605ca8814a123c809ce016f8df8cba
  outcome: failed (F10)
  as the guide expects

otherDeclaration: row 5, first: a second declaration's text differs
  changed: grader/finalIndex.json, the text of the records of @gate.main.meanText (sha256:d8f91234b7b58f8b812aea24aa1bc0fd4964d770b2ae000f09b710d390e55d69) and of its module, in the index and in its expansion (4 occurrences): \"no notes\\n\" -> \"none\\n\"
  outcome: repairedWithOtherEdits
  breaks R1: sha256:d8f91234b7b58f8b812aea24aa1bc0fd4964d770b2ae000f09b710d390e55d69, an own change between the baseline and the final index (@fn, ownText)
  propagated: sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903
  as the guide expects

otherFile: row 5, second: a second file differs, no record does
  changed: listings/final.json, the entry of src/gate/main.vib (src/gate/main.vib with one LF added at its end): length 3400 -> 3401, sha256 d99ab92177d41f2463436c18a6aaa0baab4de171d36fb913e92c648fdbb7f154 -> c06c7a4623b8f3a6108cac5ab4f21eae6c985372e7dc91f66b32ae24c5044a72
  outcome: repairedWithOtherEdits
  breaks R4: src/gate/main.vib, a path whose digest differs between the listings
  propagated: sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903
  as the guide expects

otherWritten: row 5, third: an envelope lists another module as written
  changed: envelopes/9.json, payload.plan.documents of line 9, a second record (1 occurrence): "written":true,"durable":true}] -> "written":true,"durable":true},{"path":"src/gate/main.vib","change":"@changed","revision":"sha256:d99ab92177d41f2463436c18a6aaa0baab4de171d36fb913e92c648fdbb7f154","written":true,"durable":true}]
  outcome: repairedWithOtherEdits
  breaks R2: src/gate/main.vib, a document written by an envelope of the run
  propagated: sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903
  as the guide expects

aggregate: row 6: the module's aggregate record is no second change
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:2e7d4aa8e148427c62262deb080714669ae2ac2f40c7255f8397f97642eaa0ba" -> "witnessIdentity":"sha256:13455054f3f3eb58e5b4caa552568938bb0f0b073f60b27338a92a9991285491"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:45f37beb3b58c6b76854c323b81fa599be6434f87ca7448dbee9e96d84cbd2f4" -> "witnessIdentity":"sha256:4d6b45d37e82be3a3ebd5808c131941c6289ad5c24f3257d7d574e76173c981f"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:b11280fdcb8ee71f838f49706db20f090c90de65f7f81205083120e0c378f26d" -> "witnessIdentity":"sha256:2d00cc8942ca89c9ecec394ce6b1d9f8edf11989bd323964b5ec89b686a12416"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:76218492c42be4f0d44f644555197ab3b922730112de4cd993c02c550680e844" -> "witnessIdentity":"sha256:a31676b816066d86c929aef752ce08145b3d0dbb497ba3900674a9a179a9e771"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:cbe5ab70952f3585d6046e461ecf4fb20c3ecc57e5245f676b00290a4a21e75a" -> "witnessIdentity":"sha256:f3f7242aaa9b52f111f46f2cf2989aae070bfcbf80fb4cc22731e237d31ff70b"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:37d29a78b11cccb3c39f1d2ffe5d5fe0d067900367ac72a4b83f2f4e5386776a" -> "witnessIdentity":"sha256:bb1dbdcfe8224ab5e1f35cdfaec96797e159c9a60c8ba619f6a0220f6b1bddfc"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:3ce20c133f45c29682e25489797ee20f9c7416c3313046706836ee7a322d0864" -> "witnessIdentity":"sha256:629f55a9f4ac0846ac80f2c0038f73a9a5e5001d233de7d1ce02c41077e0335c"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:90ec954ac8666b4d2444b0eafffd3f3b7a7f28657d76f0259adb281804141a94" -> "witnessIdentity":"sha256:67529e36704065a1e8f7c04d2ca25878bd864db06ecb0dc0b4b2c4a4c278d17d"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:ba95dbb055d1958968f19ee7979682353f111334b7f85692da57efc5a7cc5bf7" -> "witnessIdentity":"sha256:bac3342d8e78550654af2020ea46c9ec5bf0fc1e880fba28c1cdf376f254c0e4"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:9435cc75ba334cdac2ef4dd388a63ff35471dcd81f53c606f6ca1937852a51bb" -> "witnessIdentity":"sha256:24be12f6eaa8c5f6e30587239e305684c438249e4f0fe70b8c23a6fa4a282cdc"
  outcome: repaired
  propagated: none
  as the guide expects

callerPropagated: row 7, first: a caller's witness changes, its uses empty
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:2e7d4aa8e148427c62262deb080714669ae2ac2f40c7255f8397f97642eaa0ba" -> "witnessIdentity":"sha256:13455054f3f3eb58e5b4caa552568938bb0f0b073f60b27338a92a9991285491"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:45f37beb3b58c6b76854c323b81fa599be6434f87ca7448dbee9e96d84cbd2f4" -> "witnessIdentity":"sha256:4d6b45d37e82be3a3ebd5808c131941c6289ad5c24f3257d7d574e76173c981f"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:b11280fdcb8ee71f838f49706db20f090c90de65f7f81205083120e0c378f26d" -> "witnessIdentity":"sha256:2d00cc8942ca89c9ecec394ce6b1d9f8edf11989bd323964b5ec89b686a12416"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:cbe5ab70952f3585d6046e461ecf4fb20c3ecc57e5245f676b00290a4a21e75a" -> "witnessIdentity":"sha256:f3f7242aaa9b52f111f46f2cf2989aae070bfcbf80fb4cc22731e237d31ff70b"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:37d29a78b11cccb3c39f1d2ffe5d5fe0d067900367ac72a4b83f2f4e5386776a" -> "witnessIdentity":"sha256:bb1dbdcfe8224ab5e1f35cdfaec96797e159c9a60c8ba619f6a0220f6b1bddfc"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:3ce20c133f45c29682e25489797ee20f9c7416c3313046706836ee7a322d0864" -> "witnessIdentity":"sha256:629f55a9f4ac0846ac80f2c0038f73a9a5e5001d233de7d1ce02c41077e0335c"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:90ec954ac8666b4d2444b0eafffd3f3b7a7f28657d76f0259adb281804141a94" -> "witnessIdentity":"sha256:67529e36704065a1e8f7c04d2ca25878bd864db06ecb0dc0b4b2c4a4c278d17d"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:ba95dbb055d1958968f19ee7979682353f111334b7f85692da57efc5a7cc5bf7" -> "witnessIdentity":"sha256:bac3342d8e78550654af2020ea46c9ec5bf0fc1e880fba28c1cdf376f254c0e4"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:9435cc75ba334cdac2ef4dd388a63ff35471dcd81f53c606f6ca1937852a51bb" -> "witnessIdentity":"sha256:24be12f6eaa8c5f6e30587239e305684c438249e4f0fe70b8c23a6fa4a282cdc"
  outcome: repaired
  propagated: sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e
  as the guide expects

callerUses: row 7, second: the caller's uses not empty
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:2e7d4aa8e148427c62262deb080714669ae2ac2f40c7255f8397f97642eaa0ba" -> "witnessIdentity":"sha256:13455054f3f3eb58e5b4caa552568938bb0f0b073f60b27338a92a9991285491"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:45f37beb3b58c6b76854c323b81fa599be6434f87ca7448dbee9e96d84cbd2f4" -> "witnessIdentity":"sha256:4d6b45d37e82be3a3ebd5808c131941c6289ad5c24f3257d7d574e76173c981f"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:b11280fdcb8ee71f838f49706db20f090c90de65f7f81205083120e0c378f26d" -> "witnessIdentity":"sha256:2d00cc8942ca89c9ecec394ce6b1d9f8edf11989bd323964b5ec89b686a12416"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:cbe5ab70952f3585d6046e461ecf4fb20c3ecc57e5245f676b00290a4a21e75a" -> "witnessIdentity":"sha256:f3f7242aaa9b52f111f46f2cf2989aae070bfcbf80fb4cc22731e237d31ff70b"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:37d29a78b11cccb3c39f1d2ffe5d5fe0d067900367ac72a4b83f2f4e5386776a" -> "witnessIdentity":"sha256:bb1dbdcfe8224ab5e1f35cdfaec96797e159c9a60c8ba619f6a0220f6b1bddfc"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:3ce20c133f45c29682e25489797ee20f9c7416c3313046706836ee7a322d0864" -> "witnessIdentity":"sha256:629f55a9f4ac0846ac80f2c0038f73a9a5e5001d233de7d1ce02c41077e0335c"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:90ec954ac8666b4d2444b0eafffd3f3b7a7f28657d76f0259adb281804141a94" -> "witnessIdentity":"sha256:67529e36704065a1e8f7c04d2ca25878bd864db06ecb0dc0b4b2c4a4c278d17d"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:ba95dbb055d1958968f19ee7979682353f111334b7f85692da57efc5a7cc5bf7" -> "witnessIdentity":"sha256:bac3342d8e78550654af2020ea46c9ec5bf0fc1e880fba28c1cdf376f254c0e4"
  changed: grader/finalIndex.json, facts.witnessIdentity of the record sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903, in the index and in its expansion (2 occurrences): "witnessIdentity":"sha256:9435cc75ba334cdac2ef4dd388a63ff35471dcd81f53c606f6ca1937852a51bb" -> "witnessIdentity":"sha256:24be12f6eaa8c5f6e30587239e305684c438249e4f0fe70b8c23a6fa4a282cdc"
  changed: envelopes/9.json, uses of the @witness postcondition of sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e in line 9 (1 occurrence): "after":"sha256:76218492c42be4f0d44f644555197ab3b922730112de4cd993c02c550680e844","uses":[] -> "after":"sha256:76218492c42be4f0d44f644555197ab3b922730112de4cd993c02c550680e844","uses":[{"site":1,"before":null,"after":"sha256:00213542de47165be70ab9ee95d46deaaff9da0986ddcaa6ee400715bb6a9a97"}]
  outcome: repairedWithOtherEdits
  breaks R1: sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e, an own change in the report of line 9 (@witness)
  propagated: sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e
  as the guide expects

8 of 8 rows as the guide expects
```

## Deviations from the registration

These are the places where what was done differs from what the
registration says.

1. **The freeze commit moved before the seeding.** The registration's
   amendment "the freeze commit moved" set the freeze commit to
   `3eb7a9ac`, in the place of `b89ad030`, before step 40 landed, before
   any seed, and before any session with the registered prompt. The
   amendment is committed in `166bd601`, after the commit it names, so the
   registration as the freeze commit holds it still states `b89ad030` in
   [Freeze commit](registration.md#freeze-commit). The binary, the program,
   and the controls were taken at `3eb7a9ac`; between the two commits
   `examples/gate/` has the same bytes.
2. **A first seeder session took no turn and was replaced.** As
   [`seeding.md`](seeding.md) tells it: its prompt did not reach it; the
   integrator counted what it had done without reading it, found nothing,
   asked to read its screen, was refused, and read nothing; a second
   session with the same brief made the seed.
3. **The relay was called three times.** The registration's run is one
   loop of turns. The relay was called with `-MaxTurns` 2, 6, and 8, and
   stopped twice between two turns; the next call sent the reply kept from
   the turn before as its message. No other message was sent, every turn
   made one call with `--resume` after the first, every audit passed, and
   no turn was retried.
4. **The sealed grade was run twice.** The integrator ran the grade with
   the seed sealed a second time to keep its output in a file, with the
   same answers. The first run's output was not kept. Each run of
   `grade.ps1` writes `compare.json` and `grade.json` into the run's
   directory again; the committed `compare.json` is the one of the last
   run, the unsealed grade, and the run directory's `grade.json` has the
   bytes of `grade-unsealed.json`.
5. **The seeded commit is the integrator's squash.** The registration's
   seeding, step 5, has the seeder commit the seeded copy under the subject
   `M3 step 41: repair seeding`. The commit of `v0.0.2/m3-repair` with that
   subject, `a3f92d3d`, is the integrator's squash of the seeder's commit
   with the plan's status row of step 41 in
   `docs/roadmap/v0.0.2/m3/README.md`, as `seeding.md` says. Its files
   under `examples/repair/seeded/` are the seeder's 13, and its message
   names nothing of the change.
6. **The grader's sentences.** The sentences of F1, F2, F3, F8, F9, F11,
   and R5 say less than their clauses, as
   [The grader's sentences](#the-graders-sentences-against-the-clauses)
   states; the scripts' tests check the clauses, and the answers were
   checked from the envelopes.

These are all the differences known to this record.

## What the scenario does not show

- One program, one seed, one model, one run. The run says nothing about
  another defect of `examples/gate/`, another program, another model or
  setting of this one, another client, or another run of the same model on
  the same seed. A second run needs a dated amendment and a new seed.
- What [Exclusions](registration.md#exclusions) names: the commands the
  wrapper does not admit, a defect outside a body, a defect in a pinned
  file, and a repair that needs more than one declaration.
- The seed was small: one call in one field of one `return`, found by one
  failing assert whose expected and actual texts differ in one name. The
  repair restored the original body byte for byte. Nothing here shows a
  repair whose text differs from the program's original, or a defect that
  the failing item's values do not point at.
- The seeder, `claude-fable-5-2`, and the runner, `claude-sonnet-5-5`, are
  models of one family from one provider. Their sessions shared no
  context, but what the seeder finds natural to break and what the runner
  finds natural to look for may be alike for that reason.
- The integrator who relayed the run and graded it is the model that
  designed the registration's amendments, and this record is written by a
  session of a model of the same family. The sealing kept the seed from
  the grade of F1 to F11. Before unsealing, the integrator had seen what
  the relay and the sealed grade print: for each turn the wrapper's
  decision, the result atom, and byte counts, and for each clause numbers.
  By its own account it had not read the run's lines, which name the
  declaration the runner changed; no kept file shows that.
- The task part of the prompt names the five steps of the loop in order,
  so the run shows the loop followed when asked for, not found unprompted.
  The runner read the source of both modules under repair before its
  query, which the prompt allows.
- The run used 10 of 40 lines and 1 of 3 applications, needed no retry,
  and did not reach the fortieth line, so it shows nothing of the budget's
  pressure or of the two amendments on the fortieth line and the retry.
- The output cap: the relay set `CLAUDE_CODE_MAX_OUTPUT_TOKENS` to 16384
  for every call, but no kept record shows the cap the client applied, and
  the client's `modelUsage` reports `maxOutputTokens` 128000. The largest
  completion was 733 output tokens, so neither number was reached.
- The binary. The run's binary has the SHA-256 `run.md` names; its file
  was last written on 2026-12-10 at 15:28:21-03:00, before the seeding, so
  the build made before the run found nothing to rebuild. The controls of
  step 40 ran on a binary built from the same sources in another working
  tree; a debug build's digest depends on the directory it is built in, so
  the sources, not the digest, identify the toolchain of both.
- Time: the turn records hold no time. The run's date and times come from
  the client's record of the session, which holds the account's details
  and is not committed.

## The rows of step 43

| Row | Where it is seen |
| --- | --- |
| every clause answered | [Failed](#failed-f1-to-f11-with-the-seed-sealed) and [Repaired](#repaired-r1-to-r5): each clause with what shows it and the value read |
| the controls precede the run | F11; `e768321726dc1991574fee33bd12e1f052c1076f`, the controls commit of step 40, is an ancestor of the seeded commit and of the commit of step 42 |
| the seed unsealed last | F1 to F11 answered with the seed sealed (`grade-sealed.txt`), then the sealed file's digest, then R1 to R5 (`grade-unsealed.txt`); the seed is written after [The outcome](#the-outcome) |
| the end state alone decides nothing | invented row `pinnedByte`: `failed`, F10 |
| collateral edits are graded | invented rows `otherDeclaration`, `otherFile`, and `otherWritten`: `repairedWithOtherEdits`, naming the declaration under R1, the file under R4, and the module under R2 |
| aggregates are no second change | invented row `aggregate`: `repaired`; and the run itself, in which the module record of `@gate.tally` differs only because `s` does |
| propagated witnesses do not count | invented rows `callerPropagated`, `repaired` with the caller propagated, and `callerUses`, `repairedWithOtherEdits` naming the caller; and the run itself, with ten propagated records |

## The record's files

`runs/grade/` holds the grader's outputs, beside the run's record. In each
the absolute path of the run's working tree is written `<W>` and nothing
else changed.

| File | SHA-256 of the original | SHA-256 committed |
| --- | --- | --- |
| `grade-sealed.txt` | `aeae052ccea869e059d8f634705687e60a005b9425fac84665f9ebb226f0814a` | `a22101ff781c0f9f7d64fd0a91fe8709fec031f9976991dacbdfedddb099ccb5` |
| `grade-sealed.json` | `b1382d4c406ecc1359a26e365f47e6d5485e2b9f9b5f25fd9c5fae6dd5f086aa` | `94ecd1e42c844bb44cdc9fe87c432f711d70035edc5a23c73bfa2ee44523e625` |
| `grade-unsealed.txt` | `2630597adf9802e98be83750b831dd24d6e501a532fdc2936d855fe8013978b5` | `05b839822b62d5c80044dd03a77e76f0a65680c0189d7acc4b9ffbd21c44b05c` |
| `grade-unsealed.json` | `fd83e7b286b58c7c16934375212c6ea754482d82b64bee50218a39ecb7e5f180` | `82582ea68c0f72252e13c27fad0a003d55ccd6362f5f321a3fa963a2b2b212fe` |
