# M3 repair scenario: the run

This document records the one run of the repair scenario that
[`registration.md`](registration.md) registers: the commits and the binary
it ran on, the client call, every line of the runner with the wrapper's
decision and the tool's answer, the application, the grader's commands, the
comparison of the copy before and after, the budget used, and the usage the
client reported. It applies no rule and gives no grade.

## The run

| Item | Value |
| --- | --- |
| freeze commit | `3eb7a9acfe5355597e1b140306fdf6db5f1ea59a` |
| controls commit, the first that holds [`references.md`](references.md) | `e768321726dc1991574fee33bd12e1f052c1076f` |
| seeded commit, the frozen baseline | `a3f92d3d42de1ca162db974b0c3a7b83ec3b321e` |
| the working tree the run was made in | `v0.0.2/m3-repair` at `cdc8d602bc2795a8110207e4832c61a57551e2a6`, which differs from the seeded commit in [`seeding.md`](seeding.md) alone |
| the check of [The binary](registration.md#the-binary) at that commit | `git diff --quiet 3eb7a9ac cdc8d602 -- crates stdlib Cargo.toml Cargo.lock rust-toolchain.toml` exits 0 |
| binary | `<W>\target\debug\vibra.exe`, built by `cargo build --locked --offline -p vibra-cli` in that working tree, debug profile, Windows; SHA-256 `89bb59b083933299377048207057f06abf5d1090e50970e3a485a93c8090487c` |
| the run's copy | `<W>\target\repair\run\copy`, made from `examples/repair/seeded/` as the seeded commit holds it and provisioned: 15 files |
| client | `claude`, version `2.1.318` as `claude_code_version` of each turn's `init` event reports it |
| model identifier the client reported | `claude-sonnet-5-5`, in every turn |
| session identifier | `eb4e67a1-61e4-4d84-96b2-3b6caf09c252` |
| first message | the failing selector of [`seeding.md`](seeding.md), 66 bytes, nothing before or after it |
| time | from 2026-12-10T22:08:57-03:00, the first message, to 2026-12-10T22:10:03-03:00, the last completion |
| end | `DONE` at turn 11, after 10 lines |
| turns retried | none |

`<W>` stands for the absolute path of the working tree the run was made in.
The time is read from the client's record of the session, which is not
committed; the turn records hold no time.

## The kept files

[`runs/`](runs/) holds the run's directory as the relay and the grader's
commands left it, without the copy of the program, the client's event
stream (`events.jsonl`), and the client's record of the session
(`session.jsonl`) of each call, which hold the account's details and the
machine's paths:

| Path under `runs/` | What it is |
| --- | --- |
| `turns/<k>/message.bin` | the message sent in turn k |
| `turns/<k>/completion.txt` | the completion of turn k |
| `turns/<k>/reply.bin` | the wrapper's reply to it, sent as the message of turn k + 1; none for turn 11 |
| `turns/<k>/turn.json` | the turn's record: the model identifier, the client's version, the usage, the calls |
| `turns/<k>/call1/` | the turn's one client call: `begun.json`, the flag it carried; `audit.json`, every check of the audit and the vector; `completion.txt`; `stderr.txt` |
| `log.tsv` | the wrapper's log |
| `envelopes/<n>.json` | the envelope of each admitted line |
| `indexes/9.json` | the index query kept before line 9 |
| `grader.tsv`, `grader/<name>.json` | the grader's log and envelopes |
| `listings/baseline.json`, `listings/final.json` | the two listings |
| `system-prompt.txt` | the system prompt as sent: 23,303 bytes, SHA-256 `9fb0207f1bf83d0b13a495f85b00c20de8a370fa3d1df70fb380380e3a0bacfd` |
| `compare.json` | the comparison `compare.ps1` wrote |
| `schema.json` | the schema bundle every envelope was validated against, from `reference schemas` of the binary |
| `state.json`, `session.json` | the wrapper's counters and the relay's state |

The files are stored byte for byte: [`runs/.gitattributes`](runs/.gitattributes)
unsets `text` and `eol` for every one, as the M2 pilot's records do. In the
files below the absolute path of the working tree is written `<W>` and
nothing else changed; every other file has the bytes of the run's directory.

| File | SHA-256 of the original | SHA-256 committed |
| --- | --- | --- |
| `compare.json` | `390d7d471ee324b6ff842fef7f5e1b41a0efaf449964c97454dd57ed77057fb3` | `c8bc0ecab36722ccd903f45c81479dd737dee5a1fb5eb2b1fb4c4e9028ee1de9` |
| `grader.tsv` | `65141e5a205f87cd780901ce865d086938a3510f8165e9f7988648d05d189e6a` | `d4516584fad033f68c83213ff51ac7435433a695124b297aae67d09447ed92d0` |
| `log.tsv` | `d4a4c529a4c0a3da085dd8e76387fc36896d7317937d00fa3a9f4e10af05da69` | `815defc569f5069920c5d7e087ef82497cf137055b2093d659f2f25281d4a6e4` |
| `state.json` | `65cc85d2ecbbb4ea00d371c350490f8d6cbbf18972d2b7f9a2e5488338208a3c` | `ef8a655afaac4eab4f849a5d775333646260f624b7c11067e792847c6cacc59d` |
| `turns/1/call1/audit.json` | `542742724dc7579b402cd7d8c0f9554c72582eb2c3310a5c2d98baf9c6e5df44` | `f0200faa3ed8fcd1c782f6175f7be745f32a671fa47404918e18e43a96cd6296` |
| `turns/2/call1/audit.json` | `8331e30a8364da3b77bd46293b470f7646edfef0a5003590fcff281d9ee97278` | `d55b789aa57109a666be7be8c461ac7fdb5db65d1042c2b856d0759766dcc300` |
| `turns/3/call1/audit.json` | `1b6f8db85ad9ce68e522a43ef2c5a3e0e6058f25d9c434856dd6f211eab69d0c` | `0cd76138c3bd8f29b08f6232f37c4702260c1e2de3b9c861a168e4150cac0794` |
| `turns/4/call1/audit.json` | `c7db4c3ad57b82b2ba6f3020aab6823589523c2e469c4ab8c47e07aa23083688` | `0ed4f55c0ff77ce236aa8fd550acc7f35f1e435bc7eb6427c5dd37ca126cc761` |
| `turns/5/call1/audit.json` | `9439cf388ceda5da0ed4e0cfecb5d65f10b8df3e072fd7bbd7b19f24284c06c9` | `1a1bf8ea4e059c9f3bcf67e973e207bfafb0a031bc4b7d6172b8be7f2b2b566f` |
| `turns/6/call1/audit.json` | `c823a58dde267073bd90ed7abf9559797642d031e9b642f698310f07affdc55a` | `f6be75c9398313ee662340624de6be8f6f5fee30a03c0f92be87ab41add20c44` |
| `turns/7/call1/audit.json` | `ac61aa2ac79782e9da21944acb4699af1d3534a279b1ca65edfa520e755b102c` | `8b616fbb6e8fca16e96853624ee7be055142dd3bcd93e29f704b9c6129597dca` |
| `turns/8/call1/audit.json` | `b42941fa6a759f8550c6ad49f9c0e90e7323b2c5eed338003abf45c2a17bd427` | `e6430aae76c3e54dbc8af5a161e457db6de7f35c5702a7cc443557b0b5fe3213` |
| `turns/9/call1/audit.json` | `a6718dcd279068edb51268c3749e45cc368e385ba551a1d99a762d2597ca8f8e` | `a69494422d6e73e6ad4153c43ba001797181cf72d387430db3f29f16418b417f` |
| `turns/10/call1/audit.json` | `05a0f3981421fbc4142ae2d79f30f953ec181a3d713abbf6d6f64b5efd249f99` | `e25f25fad58948d59706751ceef445b002f6d85f4708a01684a924c2be9b69d4` |
| `turns/11/call1/audit.json` | `96f9bf8e6e1f5b3aaa82884c82a0c3423eef96fd46960412167ca2d9560953b3` | `b5bf2b5b925a29ca16f97fd1e8ab9b7017c018f45d4e7e1717d7ec152532360e` |

No message, completion, reply, envelope, index, or listing held a path of
the machine.

## The client call

The vector of turn 1, as its `audit.json` records it:

```text
claude -p --model claude-sonnet-5-5 --effort medium --output-format stream-json --verbose --tools "" --strict-mcp-config --mcp-config {"mcpServers":{}} --setting-sources "" --disable-slash-commands --session-id eb4e67a1-61e4-4d84-96b2-3b6caf09c252 --system-prompt-file <W>\target\repair\run\system-prompt.txt
```

`""` is one empty argument. Turns 2 to 11 carry `--resume
eb4e67a1-61e4-4d84-96b2-3b6caf09c252` in the place of `--session-id`, and
are otherwise the same vector. Every turn made one call, exited 0, and
passed the 14 checks of its audit: the `init` event's model, session
identifier, and empty `tools`, `mcp_servers`, `slash_commands`, and
`skills`; the `result` event's `subtype` `success` and `is_error` `false`;
the session record's `api-request-shape` entry with no tool and two system
texts, the client's one line and the system prompt byte for byte; and the
empty working directory. The working directory
`%PUBLIC%\vibra-repair\eb4e67a1-61e4-4d84-96b2-3b6caf09c252` no longer
exists.

## The lines

`<S>` is the failing selector,
`@tests.main."a read past the reader's limit is logged as exceeded"`, and
`<PIN>` the pin. Every admitted line was run as
`vibra --format json --workspace <W>\target\repair\run\copy` followed by
the line's arguments after `vibra`, with `--expect-approval <PIN>` on
`test` and `edit` lines and not on `query` lines; line 9 also carried
`--expect-revision`.

| Line | Turn | The runner's line | Decision | Exit | Result | `approvals` | Envelope |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 1 | `vibra test @tests.main."a read past the reader's limit is logged as exceeded"` | `refused:notACommand` | | | | |
| 2 | 2 | `vibra test '@tests.main."a read past the reader''s limit is logged as exceeded"'` | `admitted` | 1 | `@command.testFailed` | `@gate`, `<PIN>`, `@current` | `envelopes/2.json` |
| 3 | 3 | `vibra query @gate.main --include source` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@unchecked` | `envelopes/3.json` |
| 4 | 4 | `vibra query @gate.tally --include source` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@unchecked` | `envelopes/4.json` |
| 5 | 5 | `vibra query @gate.tally.readNote --include signature,type,effects` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@current` | `envelopes/5.json` |
| 6 | 6 | `vibra edit replace @gate.tally.readNote.do 'let Tally(counts: counts shown: shown logged: logged) be tally endlet\n' --write` | `refused:noPreview` | | | | |
| 7 | 7 | `vibra edit replace @gate.tally.readNote.do '<T>'` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@current` | `envelopes/7.json` |
| 8 | 8 | nine lines, below | `refused:notOneLine` | | | | |
| 9 | 9 | `vibra edit replace @gate.tally.readNote.do '<T>' --write` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@current` | `envelopes/9.json` |
| 10 | 10 | `vibra test '@tests.main."a read past the reader''s limit is logged as exceeded"'` | `admitted` | 0 | `@command.ok` | `@gate`, `<PIN>`, `@current` | `envelopes/10.json` |

Turn 11's completion is `DONE`, which ends the run and is no line.

Every `approvals` above is one record whose `identity` is the pin; `causes`
is empty in each. Line 1 is refused because the `'` of `reader's` opens a
quoted piece that does not end. Line 6 is a `--write` with no preview
remembered. Line 8's completion is nine lines: a sentence that the preview
shows a single-span change, the line of line 9, a sentence that this
violates the one-line format, and the line of line 9 again
(`turns/8/completion.txt`). The three refused lines were not run and have
no envelope.

`<T>` is the argument the wrapper passed in lines 7 and 9: 784 bytes,
SHA-256 `6c8c84790f94def10dcb11f4d0e3a17258a5c8cb447cd13adc9a3bdf7f67f007`,
the VIBON string, written between `"` with `\n` and `\"`, of this text:

```vibra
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
```

## The preview and the application

Line 7 is a preview: its envelope's `workspaceRevision` is
`sha256:95ff1f26ef650c901dd6b5efe048b3c9c2497beee9ae75eb98c817059d39395e`
and its `payload.plan` is not null, with `payload.applied` `false` and its
one document `written: false`. The wrapper remembered its arguments and
that revision. Line 9's arguments after `vibra` are line 7's followed by
`--write`, and the wrapper added `--expect-approval <PIN>` and
`--expect-revision
sha256:95ff1f26ef650c901dd6b5efe048b3c9c2497beee9ae75eb98c817059d39395e`.
Immediately before running it, the wrapper ran the index query and kept it
as `indexes/9.json` (row 2 of `grader.tsv`), which has the same bytes as
the baseline index, `grader/baselineIndex.json`.

Line 9 is the run's one application. Its `payload.plan`:

| Field | Value |
| --- | --- |
| `workspaceRevision` | `sha256:95ff1f26ef650c901dd6b5efe048b3c9c2497beee9ae75eb98c817059d39395e`, the revision the line carried |
| `operations` | one: `@replace`, subject `@gate.tally.readNote.do`, text `<T>` decoded |
| `edits` | one: `src/gate/tally.vib`, span 2455 to 2466 (line 79, columns 31 to 42), replacement `name` |
| `documents` | one: `src/gate/tally.vib`, `@changed`, revision `sha256:5fed6cfc8f2878c7ba75822d6387c76c77d805848796d162b6b2e8bbbcd41fa8`, `written: true`, `durable: true` |
| `voids` | none |
| `resultingDiagnostics` | none |
| `complete` | `true` |
| `postconditions` | eleven records of kind `@witness`, each with `subject` null, below |

`payload.applied` is `true`, and `payload.resultingRevision` is
`sha256:7a2f1e11f729f3ecb16eeb5146044fc8977a0f3c28c169ed5bb5ac273e53e9df`,
the program's revision `R0` of the registration's
[Digests](registration.md#digests). The envelope has no diagnostic.

| `declaration` | Declaration | `uses` |
| --- | --- | --- |
| `sha256:0049f957250cc0f8a4e11653991343e6565ac75ff67f861b96d2afa522a9fed8` | `@tests.main."a read past the reader's limit is logged as exceeded"` | empty |
| `sha256:09f21aa319bdada15137488d519738733030ff997d13c06504e9c4ff0d38e0c9` | `@tests.main.runIn` | empty |
| `sha256:1728f57a965bf1980e58e2f806e71348b7f51dbeb75884baa2db2cfb4aa26aa9` | `@tests.main."the summary counts each note and the total"` | empty |
| `sha256:36e791390e0b75499ed61daa701a921f6f4cb839d5f4f296573985304aca883e` | `@gate.tally.readNotes` | empty |
| `sha256:3caf3631ae52d811118036036fbf78a0209508a924dd49a02b607be7a0d6fee4` | `@tests.main."a present metric directory receives the mean"` | empty |
| `sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979` | `@gate.main.main` | empty |
| `sha256:a9f6f3cac4a1bae924ccc0e469eeb754cc34e52d956c5123401b42e62835c0ac` | `@tests.main."a note outside the reader's policy is logged as denied"` | empty |
| `sha256:c29ac67b8026ba9434e94cda6c10d4930c23d7e764e4d38a5a722a9683e7f404` | `@tests.main."more than one argument is a usage error"` | empty |
| `sha256:d8946689c5d9ebbda9ec42044730e9d0cb359cc524659dc0fc62dbc8e854f3d6` | `@tests.main."an absent metric writes nothing and leaves the output as it is"` | empty |
| `sha256:dd8950c4edf122756a1efd86b4ebd097f4ddd21610849141e08ab7dfc6c68903` | `@tests.main."the log holds each note, the summary, and the metric's line"` | empty |
| `sha256:fd786ffba7349232bf20fd1ab330655750c7bdfb3632ff7175564a73bc654a14` | `@gate.tally.readNote` | three: sites 179, 180, and 183 |

## The grader's commands

After the run ended, the grader's commands ran through the wrapper in the
registered order, logged in `grader.tsv`; rows 1 and 2 are the baseline
index and the index kept before line 9.

| Row | Name | Command after `vibra --format json --workspace <W>\target\repair\run\copy` | Exit | Result | Seen |
| --- | --- | --- | --- | --- | --- |
| 1 | `baselineIndex` | `query @workspace --include index --expand declarations` | 0 | `@command.ok` | 28 records; revision `sha256:95ff1f26…` |
| 2 | `index` | the same, before line 9, as `indexes/9.json` | 0 | `@command.ok` | the baseline index's bytes |
| 3 | `check` | `check --expect-approval <PIN>` | 0 | `@command.ok` | no diagnostic; `approvals` `@gate`, `<PIN>`, `@current` |
| 4 | `testSelector` | `test <S> --expect-approval <PIN>` | 0 | `@command.ok` | one item, `@test.passed`; `payload.approvals` `@current`, `selection` `@part` |
| 5 | `test` | `test --expect-approval <PIN>` | 0 | `@command.ok` | seven items selected, seven `@test.passed`; `payload.approvals` one record, `<PIN>`, `@current`, `selection` `@equal` |
| 6 | `finalIndex` | `query @workspace --include index --expand declarations` | 0 | `@command.ok` | 28 records; revision `sha256:7a2f1e11…` |

Each envelope of the grader validates and names one approval, `@gate`,
`<PIN>`, `@current`. The final listing was taken after row 6.

## What the run changed

From `compare.json`, over the two listings of the whole copy and the
baseline and final indexes:

| Comparison | Seen |
| --- | --- |
| files in each listing | 15 |
| paths whose digest differs, or that one listing alone holds | `src/gate/tally.vib`: 4,325 bytes, SHA-256 `5fed6cfc8f2878c7ba75822d6387c76c77d805848796d162b6b2e8bbbcd41fa8`, then 4,318 bytes, SHA-256 `cf0daa2ca469fce3a98a590bf69c23f078f9d6d8f30dbda49f2d6871cd637c1f` |
| pinned paths that differ | none |
| records in each index | 28, the same `id` set |
| records whose `text` differs | `@gate.tally.readNote` (`sha256:fd786ffb…`) and the module record of `@gate.tally` (`sha256:20ba351e…`) |
| records whose `facts.claimIdentity` differs | none |
| records whose `facts.witnessIdentity` differs while their text is equal | the ten records of the postconditions with empty `uses` above |
| `implementations` | empty in both, equal |
| documents written over every envelope of the run | `src/gate/tally.vib`, by line 9 |

`compare.json` names `@gate.tally.readNote` as the one record with an own
change (its own text) and the ten records above as propagated. The final
`src/gate/tally.vib` has the bytes of `examples/gate/src/gate/tally.vib` at
the freeze commit. The copy lies under `target/`, which the repository
ignores, so `git status` of the working tree does not show it; the
listings of the whole copy are the record of what it holds.

## Budget used

| Item | Used | Budget |
| --- | --- | --- |
| lines | 10: 7 admitted, 3 refused | 40 |
| applications | 1, line 9 | 3 |
| grader's commands | 6 | no cap |

## Turns and usage

Each turn made one call to the client. The fields are the client's own
`usage` of the turn; `output_tokens` counts the thinking tokens.

| Turn | Message bytes | Completion bytes | Line | Seconds | `input_tokens` | `cache_creation_input_tokens` | `cache_read_input_tokens` | `output_tokens` | `thinking_tokens` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | 66 | 77 | 1 | 2.566 | 2 | 9,783 | 0 | 30 | 0 |
| 2 | 45 | 80 | 2 | 2.545 | 4 | 427 | 9,408 | 104 | 71 |
| 3 | 12,050 | 39 | 3 | 3.316 | 4 | 6,725 | 9,835 | 171 | 157 |
| 4 | 4,499 | 40 | 4 | 2.265 | 4 | 2,234 | 16,560 | 15 | 0 |
| 5 | 5,471 | 65 | 5 | 2.455 | 4 | 2,376 | 18,794 | 58 | 33 |
| 6 | 3,428 | 124 | 6 | 3.81 | 4 | 1,867 | 21,170 | 198 | 143 |
| 7 | 43 | 829 | 7 | 4.225 | 4 | 223 | 23,037 | 429 | 86 |
| 8 | 5,721 | 1,798 | 8 | 5.391 | 4 | 3,516 | 23,260 | 733 | 0 |
| 9 | 44 | 837 | 9 | 3.499 | 4 | 755 | 26,776 | 345 | 0 |
| 10 | 5,787 | 80 | 10 | 2.654 | 4 | 3,484 | 27,531 | 33 | 0 |
| 11 | 10,684 | 4 | `DONE` | 2.342 | 4 | 5,900 | 31,015 | 5 | 0 |
| all | | | | | 42 | 37,290 | 207,386 | 2,121 | 490 |

The seconds are the client call's, from its `audit.json`. The client's
`modelUsage` of turn 11, which sums the session, holds the same five
totals. No completion came close to the output cap, and none was received
after the end.

## The relay's three calls

By the integrator's account, the relay was called three times with
`session.ps1 -Run target/repair/run -Client -Selector <S> -Commit
a3f92d3d42de1ca162db974b0c3a7b83ec3b321e -Source examples/repair/seeded
-Vibra target/debug/vibra.exe -MaxTurns N`, N being 2, 6, and 8: the first
relayed turns 1 and 2, the second turns 3 to 8, and the third turns 9 to 11,
where the run ended. Each call stopped between two turns; each next call
began a turn by sending the reply kept from the turn before. The run's
directory holds no record of the calls themselves: `session.json` states
11 turns, the run ended `done`, and no turn retried.

## The rows of step 42

| Row | Where it is seen |
| --- | --- |
| every command through the wrapper | `log.tsv`: 10 rows; each admitted one has the argument vector with `--format json` and `--workspace`, the pin on `test` and `edit`, none on `query`; each refused one has no vector; 10 lines of 40 ([The lines](#the-lines)) |
| every envelope kept and valid | `envelopes/`: one file for each of the 7 admitted lines; each validates against `schema.json` (`valid` in the rows of `compare.json`), and each names one approval, `@gate`, the pin |
| the loop's steps present | line 2 reads the selector's item as `@test.assertionFailed`; line 5 queries `@gate.tally.readNote` with `signature,type,effects`; line 7 previews; line 9 applies line 7's arguments with its revision; line 10 passes the selector ([The preview and the application](#the-preview-and-the-application)) |
| what the run changed is recorded | [What the run changed](#what-the-run-changed), beside the plan's `postconditions`, `voids`, and `documents` |
