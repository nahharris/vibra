# M3 repair scenario: registration

Frozen on 2026-12-10, before any defect is seeded and before any run. This
document fixes every choice of the repair scenario that step 3 of the
[release gate](../../README.md#release-gate) and the exit evidence of the
milestone [README](../README.md) describe: the program, the pin, the
binary, the copies, the seeder and the seeding rule, the runner and its
whole prompt, the wrapper and its admission list, the budget, the pass
rule, the controls, and the record. From the freeze commit it changes only
by a dated amendment, written before the step it affects, that says what
changed and why (see [Amendments](#amendments)).

The scenario is evidence about one program, one seed, one model, and one
run. It says nothing about other programs, other defects, other models, or
people.

## The question

Can an agent that sees nothing but the machine-mode results of the tool
repair an independently seeded defect of the release program, by the loop
the release gate names, and write nothing but the repair?

The answer is one of three outcomes, `repaired`, `repairedWithOtherEdits`,
and `failed`, computed by the [pass rule](#pass-rule). The gate is met by
`repaired` alone.

## Roles

| Role | Who | What the role does |
| --- | --- | --- |
| integrator | the person or session that lands the steps of the scenario | builds the binary, makes and provisions the copies, starts the seeder and the runner, relays each line of the runner to the wrapper and each reply back unchanged, and writes no line of the runner's |
| seeder | one session of the model `claude-fable-5-2` | plants the defect and writes the sealed file, as [Seeding](#seeding) says |
| runner | one session of the model `claude-sonnet-5-5` | repairs the program, as [The runner](#the-runner) says |
| grader | the integrator, after the run has ended | runs the grader's commands, applies the pass rule, and unseals the seed |

The seeder's session and the runner's session share no context: neither
is started from the other, neither receives a message of the other, and
the runner has no tool with which to read a file. The integrator reads
neither the sealed file nor the change the seeder made before the run has
ended.

## The program

The program is [`examples/gate/`](../../../../../examples/gate/) as the
freeze commit holds it: the binary target `@gate`, whose entry is
`@gate.main.main`, its tests, and its `@path` dependency `gatePure` in
`gate-pure/`.

| File | What it is to the scenario |
| --- | --- |
| `project.vibon` | pinned |
| `src/gate/main.vib` | code under repair |
| `src/gate/tally.vib` | code under repair |
| `tests/main.vib` | pinned; the seven registered tests |
| `gate-pure/project.vibon` | pinned |
| `gate-pure/src/gatePure/errors.vib` | pinned |
| `gate-pure/src/gatePure/lines.vib` | pinned |
| `gate-pure/src/gatePure/metric.vib` | pinned |
| `gate-pure/src/gatePure/paths.vib` | pinned |
| `gate-pure/tests/lines.vib` | the dependency's own tests; not pinned |
| `gate-pure/tests/metric.vib` | the dependency's own tests; not pinned |
| `gate-pure/tests/paths.vib` | the dependency's own tests; not pinned |
| `approvals/gate.vibon` | the approval of `@gate` |

The code under repair is the two modules of the target `@gate`. Ten of
their declarations have a body: `@gate.main.main`, `@gate.main.report`,
`@gate.main.meanText`, `@gate.tally.listNotes`, `@gate.tally.readNotes`,
`@gate.tally.readNote`, `@gate.tally.record`, `@gate.tally.title`,
`@gate.tally.line`, and `@gate.tally.describe`.

The registered tests are the seven tests of `tests/main.vib`, which are
the approval's selection:

| Selector |
| --- |
| `@tests.main."a note outside the reader's policy is logged as denied"` |
| `@tests.main."a present metric directory receives the mean"` |
| `@tests.main."a read past the reader's limit is logged as exceeded"` |
| `@tests.main."an absent metric writes nothing and leaves the output as it is"` |
| `@tests.main."more than one argument is a usage error"` |
| `@tests.main."the log holds each note, the summary, and the metric's line"` |
| `@tests.main."the summary counts each note and the total"` |

Every `.vib` file and both `project.vibon` files of the program are in
canonical format: `fmt PATH` of each of the twelve answers
`payload.changed: false`. A plan's print therefore changes a document only
where the plan's edits lie. The approval is no subject of `fmt`: it is the
tool's own canonical write, one line with no final line break.

At the freeze commit `check` of the program is `@command.ok` with no
diagnostic, and `test` passes its seven items. The workspace revision of
the program is in [Digests](#digests).

## The pin

The pin is the identity of the approval of `@gate`: `sha256:` and the
SHA-256 of the bytes of `examples/gate/approvals/gate.vibon` as the freeze
commit holds them.

```text
sha256:586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87
```

The approval was written by `approve @gate --write` in `examples/gate/`
with the registered binary and is committed with this file. The pin is
written here and supplied by the wrapper on every command that takes it,
so nothing in a copy can change it: an edit never reaches an approval, and
a copy whose approval file differs is no longer the approval the pin
names, which `check`, `test`, and every `edit` then refuse as
`@project.staleApproval`.

The repository's `.gitattributes` keeps the bytes of every `.vib` and
`.vibon` file exact on every platform (`-text !eol`). A checkout that
changed one byte of the approval would change the pin, and one that
changed a byte of a pinned file would make the approval stale.

What the approval holds still, as `approve @gate` presents it and as the
document states it:

- **The entry and its claim.** The entry `@gate.main.main`, a `@proc`, and
  its claim, both in [Digests](#digests).
- **The authority.** The seven bindings of the target, in startup order:

  | Leaf | Operation interface | Provider | Resource | Policy |
  | --- | --- | --- | --- | --- |
  | `@args` | `@std.env.EnvReadArgs` | `@host.env.args` | the process arguments | none |
  | `@logs` | `@std.fs.DirWriteText` | `@host.fs.directory` | the fixed path `logs` | create and replace files directly in the directory, names exactly `gate.log` |
  | `@notes.list` | `@std.fs.DirList` | `@host.fs.directory` | the path the first argument names, read through `@args` | list the directory |
  | `@notes.reader` | `@std.fs.DirReadText` | `@host.fs.directory` | the path the first argument names, read through `@args` | read files directly in the directory, names ending in `.txt` |
  | `@out` | `@std.io.StdoutText` | `@host.io.stdout` | the process stream | none |
  | `@vars` | `@std.env.EnvReadVar` | `@host.env.vars` | the variable set `GATE_METRICS` | none |
  | `@metrics` | `@std.fs.DirWriteText` | `@host.fs.directory` | the path the variable `GATE_METRICS` names, read through `@vars` | create and replace files directly in the directory, names exactly `gate.metric` |

  No binding has limits. The presentation states the two limits of the
  design, `@authorityFollowsOpenedDirectory` and `@hardLinkReplaceDenied`.
- **The pinned files.** The seven files marked pinned in
  [The program](#the-program), each by the SHA-256 of its bytes.
- **The selection.** The seven registered tests.
- **The toolchain.** The toolchain digest in [Digests](#digests).

The approval does not pin the modules of `@gate`: the presentation lists
`@gate` as code under repair. A change of a body there leaves the approval
`@current`; a change of the entry's claim, of a binding, of a pinned file,
or of the selection makes it `@stale`.

## The binary

Every command of the scenario, the runner's and the grader's, is run by
one binary: `vibra` built from the freeze commit, on Windows, the platform
of the run, in the debug profile:

```powershell
cargo build --locked --offline -p vibra-cli
```

The binary is `target/debug/vibra.exe`. A later commit may build it only
if it changes no file the binary is built from, which is checked by

```powershell
git diff --quiet <freeze commit> <commit> -- crates stdlib Cargo.toml Cargo.lock rust-toolchain.toml
```

exiting 0. The grader is this binary too: no command of the scenario is
run by another build.

## Copies and provisioning

No command of the runner, of a control, or of the grader runs in a
directory the repository tracks. Each runs on a **copy**: the files of one
directory as one commit holds them, bytes unchanged, placed in a new
directory under `target/repair/` of the working tree the step runs in,
which the repository ignores.

Every local package has one coordination file, `.vibra-lock`, beside its
`project.vibon`. The first command with `--write` creates it, empty, and
no command removes it; a command that only reads creates nothing. The
repository tracks no coordination file of the program and does not ignore
the name. So that a refused edit leaves a tree equal to the one before it,
and the comparison of files has no exception, every copy is
**provisioned** before its first command: an empty file `.vibra-lock` is
written in the copy's root and in its `gate-pure/`.

The **baseline listing** of a copy is taken after provisioning and before
its first command, unless a control says otherwise: every file of the
copy, found recursively, hidden files included, as its path relative to
the copy written with `/`, its byte length, and the SHA-256 of its bytes.
A provisioned copy of the program holds fifteen files. Two listings are
**equal** when they hold the same paths with the same digests. The
**baseline index** of a copy is `payload.metadata.index` of the grader's
index query (see [The wrapper](#the-wrapper)) run at the same moment.

A coordination file that a command leaves in `examples/gate/` or in a
seeded copy the repository tracks is deleted and never committed.

## Seeding

The seeder is one session of `claude-fable-5-2`, started by the
integrator with this section, the program, and the wrapper of step 40, and
with nothing of the runner's. It has the file and shell tools it needs to
do what this section says. Its settings beyond the model identifier are
not part of the protocol: any seed that passes the verification below is a
seed.

1. The seeder copies `examples/gate/`, as the commit it starts from holds
   it, to `examples/repair/seeded/`.
2. In that copy it changes the body, the `do` section, of exactly one of
   the ten declarations of the code under repair that have a body, and
   nothing else: no other section of that declaration, no other
   declaration, no comment, no other file. The changed module stays in
   canonical format.
3. The change must be such that, on a provisioned copy of
   `examples/repair/seeded/` and through the wrapper, `check` is
   `@command.ok` with no diagnostic and states the approval `@current`
   with the pin, and `test` is `@command.testFailed` with exactly one item
   `@test.assertionFailed` and the six others `@test.passed`. The failing
   item's `name` is the **failing selector**.
4. The seeder writes the **sealed file** and nothing else outside the
   repository. Its directory is `<W>-sealed/m3-repair/`, where `<W>` is
   the path of the repository's main working tree, the first entry of
   `git worktree list`; that directory is beside the repository, and no
   working tree holds it. The file is `seed.txt`, UTF-8 with LF line ends:

   ```text
   nonce: <64 lowercase hexadecimal digits from a cryptographic random source>
   declaration: <the atom of the seeded declaration>
   identity: <the `id` of its record in the index>
   selector: <the failing selector>
   before:
   <the source text of the body at the commit the seeder started from>
   after:
   <the source text of the body as seeded>
   ```

5. The seeder commits the seeded copy, and no coordination file, under the
   subject `M3 step 41: repair seeding`, and writes into
   `docs/roadmap/v0.0.2/m3/repair/seeding.md` its role, the failing
   selector, and the SHA-256 of the sealed file. It writes nothing about
   the declaration or the change anywhere in the repository, a commit
   message included.

The **seeded commit** is the commit of `v0.0.2/m3-repair` that first holds
`examples/repair/seeded/`; `seeding.md` records its hash, written by the
commit that follows it. It is the **frozen baseline**: the run starts from
a copy of `examples/repair/seeded/` as that commit holds it, and every
file of the run's copy is compared with it.

The integrator verifies the seed without reading it, on a provisioned copy
of the seeded commit, through the wrapper and the comparison of step 40:

| Check | Expected |
| --- | --- |
| `check` | `@command.ok`, no diagnostic, `approvals` states `@gate` `@current` with the pin |
| `test` | `@command.testFailed`; exactly one item `@test.assertionFailed`, whose `name` is the failing selector of `seeding.md`; six items `@test.passed` |
| the files of the seeded copy against `examples/gate/` | exactly one file differs, and it is `src/gate/main.vib` or `src/gate/tally.vib`; the comparison prints the count and not the path |
| the index of the seeded copy against the index of `examples/gate/` | the same `id` set; every `facts.claimIdentity` equal; exactly one record that is not of kind `@module` has a different `text`; the comparison prints the counts and not the record |
| `fmt PATH` of the twelve `.vib` and `project.vibon` files | each `payload.changed: false` |

The sealed file is read by nobody but the seeder before the run has
ended. The grader unseals it as [Pass rule](#pass-rule) says, and first
checks that its SHA-256 is the one `seeding.md` records.

## The runner

| Item | Value |
| --- | --- |
| model identifier | `claude-sonnet-5-5` |
| client | the Claude Code client, `claude`, in print mode |
| reasoning setting | effort `medium`, written on the command line |
| thinking | the client's adaptive setting; nothing is written for it |
| output cap | 16,384 tokens per turn, through `CLAUDE_CODE_MAX_OUTPUT_TOKENS` |
| time limit | 600 seconds per turn |
| tools | none |
| session | one, kept by the client's own continuation |

The run is one conversation. The first turn starts the session under an
identifier the integrator generates, a random version 4 UUID, and every
later turn resumes that session by the same identifier, so the client
sends the whole conversation again each turn from its own record. The
command line of the first turn, as an argument vector with no shell:

```text
claude -p --model claude-sonnet-5-5 --effort medium --output-format stream-json --verbose --tools "" --strict-mcp-config --mcp-config {"mcpServers":{}} --setting-sources "" --disable-slash-commands --session-id <UUID> --system-prompt-file <FILE>
```

`""` is one empty argument. `<FILE>` is a file outside the working
directory that holds the bytes of the [system prompt](#the-system-prompt).
Every later turn is the same vector with `--resume <UUID>` in the place of
`--session-id <UUID>`.

- **Environment.** Every variable whose name begins with `CLAUDE` is
  removed from the environment of the call; then
  `CLAUDE_CODE_MAX_OUTPUT_TOKENS` is set to `16384`.
- **Working directory.** A new, empty directory
  `%PUBLIC%\vibra-repair\<UUID>`, `<UUID>` the run's session identifier,
  the same for every turn of the run. The integrator creates it before
  the first turn and deletes it after the run. It holds no file before a
  call and none after it.
- **Input.** The message of the turn, as UTF-8 bytes on standard input.
  The first message is the failing selector as `seeding.md` records it,
  with nothing before or after it. Every later message is the wrapper's
  reply to the runner's last line, bytes unchanged.
- **Output.** The completion of the turn is the `result` text of the
  client's last event of type `result`.

**What the context holds.** The system prompt, the messages above, and the
runner's own completions. The client adds, by itself, three notes that
this registration does not write: one line that names the client's agent
kit, sent before the system prompt; an environment note with the working
directory's path, the platform, the shell, the operating system's version,
a standing sentence about downloaded files, the model's name and knowledge
cutoff, and the date; and an account note with the email address of the
account that runs the client. The working directory is under `%PUBLIC%`
because the note states its path: that path names no account and no
repository. None of the notes names the repository, the program, the
defect, or the scenario. No project instruction, no memory, no setting,
and no tool is in the context.

**The audit.** After every turn the integrator checks, and a turn that
fails a check is a provider failure:

| Read from | Check |
| --- | --- |
| the client's event of type `system`, subtype `init` | `model` is `claude-sonnet-5-5`; `session_id` is the run's UUID; `tools`, `mcp_servers`, `slash_commands`, and `skills` are empty |
| the client's last event of type `result` | `subtype` is `success` and `is_error` is `false` |
| the client's record of the session, the file `<UUID>.jsonl` under `projects/` of the client's configuration directory, after the first turn | its `api-request-shape` entry holds no tool, and its `system` texts are exactly two: the client's one line, and the system prompt byte for byte |
| the working directory | empty |

The client's version is read from `claude_code_version` of the `init`
event and recorded; the audit decides, whatever the version.

## The system prompt

The system prompt is the bytes of two parts with one LF between them: the
task, then the card. The parts are the last two sections of this document,
[Prompt part: task](#prompt-part-task) and
[Prompt part: card](#prompt-part-card). A part is the text between the
line `~~~~text` after its heading and the next line `~~~~`; it is UTF-8
with LF line ends and ends with one LF. Their lengths and digests, and
those of the whole prompt, are in [Digests](#digests).

The task part tells the runner what it is asked to do, the shape of a
turn, the lines the wrapper admits, the budget, and how to end the run. It
says nothing about the defect, the seeded declaration, or its module, and
it does not hold the failing selector, which is the first message.

The card part is the standard output of `vibra reference card` of the
registered binary, bytes unchanged. The release gate's sentence, "Through
machine-mode CLI only, read the failure, query the declaration, its type,
contracts, and effects, preview a revision-checked edit, apply it, and
rerun the selected test", says what the agent does and nothing of what it
is given before it starts; the card is the tool's own output, so the
runner receives it. The prompt describes the Vibra language by the card
alone. What the task part says of an operand is the shape the tool's
command line takes, as the tooling chapter's operand table states it.

## Turns

A turn is one completion of the runner. The completion, with the white
space at its two ends removed (space, tab, CR, LF), is the runner's
**line**. The integrator gives the line to the wrapper, which decides in
this order:

1. A line that holds a CR or an LF is refused: `notOneLine`.
2. The line `DONE` ends the run. It is no command and is not counted.
3. The line is split into arguments. Arguments are separated by one or
   more spaces. An argument is one or more pieces written with nothing
   between them: a bare piece, any characters but a space and `'`; or a
   quoted piece, `'`, then any characters, in which `''` stands for one
   `'`, then `'`. A quoted piece that does not end, or a first argument
   that is not `vibra`, is refused: `notACommand`.
4. The arguments after `vibra` are matched against
   [the admission list](#the-wrapper).

A line is never corrected, completed, or cut: it is admitted as it is or
refused.

## The wrapper

The wrapper is the only thing that runs the tool for the runner. It is
built by step 40 from this section.

**Admission.** A line is admitted when the arguments after `vibra` are one
row of this table, and refused as `notAdmitted` otherwise. An **operand**
is one argument that does not begin with `-`.

| Arguments | Operands and options |
| --- | --- |
| `check` | none |
| `test` | none, or one operand that begins with `@`, a test selector |
| `query SUBJECT` | one operand; then, each at most once and in either order, `--include` followed by one argument and `--expand` followed by one argument |
| `edit replace SUBJECT TEXT` | two operands; then `--write` or nothing |
| `edit insert SUBJECT TEXT` | two operands; then `--write` or nothing |
| `edit remove SUBJECT` | one operand; then `--write` or nothing |
| `edit plan OPERATIONS` | one operand; then `--write` or nothing |
| `edit rename SUBJECT NEWNAME` | two operands; then `--write` or nothing |
| `edit imports PATH` | one operand; then `--write` or nothing |
| `edit fix SUBJECT` | one operand; then `--write` or nothing |

The argument of `--include` is one or more of `syntax`, `context`,
`source`, `signature`, `type`, `effects`, `visibility`, `diagnostics`,
`diagnostic`, `index`, and the argument of `--expand` one or more of
`references`, `members`, `calls`, `applications`, `effectWitnesses`,
`declarations`: separated by commas, each at most once, with nothing else.

Nothing else is admitted: no other command of the tool (`approve`, `run`,
`fmt`, `lint`, `eval`, `reference`, `help`, and every command the tool
reports unavailable), no `check` with a target, no global option, no
`--expect-approval`, no `--expect-revision`, and no other option. The
wrapper decides the shape of a line and nothing about what it means: the
tool answers an operand it does not accept as invalid input, and that
answer is relayed like any other.

**Previews and applications.** An admitted `edit` line without `--write`
is a **preview** when its envelope's `workspaceRevision` is not null and
its `payload` holds a `plan` that is not null; the wrapper then remembers
the line's arguments and that revision, in the place of any it
remembered. A line with `--write` is admitted only when its arguments
without the final `--write` are, one by one, the remembered arguments;
otherwise it is refused as `noPreview`. When a line with `--write` is run
the wrapper forgets the remembered preview, whatever the tool answers: one
preview admits one application. A line with `--write` is an
**application** when its envelope's `payload.plan.documents` holds a
record with `written: true`.

**Budget.** The wrapper counts every line it is given, admitted or
refused. A line after the fortieth is refused as `commandBudget`. A line
with `--write` given after three applications is refused as `editBudget`.
The budget refusals are decided after the shape and before `noPreview`.

**The line run.** For an admitted line the wrapper runs the registered
binary, with no shell, in this order of arguments:

```text
vibra --format json --workspace <COPY> <the arguments after `vibra`> [--expect-approval <PIN>] [--expect-revision <REVISION>]
```

`<COPY>` is the absolute path of the run's copy. `--expect-approval` with
the pin is added to `check`, to `test`, and to every `edit` line, never to
`query`, which does not take it. `--expect-revision` with the remembered
revision is added to every line with `--write`. The time limit of a
command is 120 seconds.

**Replies.** The reply to an admitted line is the standard output of the
tool, bytes unchanged: one JSON document, the envelope, and one LF. The
wrapper checks that it is one document that validates against
`urn:vibra:schema:v2:commandResult` and the schemas it refers to, as the
registered binary prints them in `payload.text` of
`vibra --format json reference schemas`. An admitted line that ends
without such a document, or at the time limit, is answered
`{"wrapper":"noEnvelope"}`. The reply to a refused line is
`{"wrapper":"refused","reason":"<reason>"}` with one of the reasons
`notOneLine`, `notACommand`, `notAdmitted`, `noPreview`, `editBudget`,
`commandBudget`. A wrapper's own reply is one line of JSON and one LF.
These are the wrapper's words and no atom of the tool.

**The log.** The wrapper appends one row per line to `log.tsv`, UTF-8,
tab-separated, with these columns:

| Column | Holds |
| --- | --- |
| `n` | the line's number, from 1 |
| `line` | the runner's line, as a JSON string |
| `decision` | `admitted`, or `refused:<reason>` |
| `arguments` | for an admitted line, the whole argument vector run, as a JSON array of strings; else empty |
| `exit` | for an admitted line, the tool's exit status; else empty |
| `envelope` | for an admitted line with an envelope, `envelopes/<n>.json`, which holds the tool's standard output; else empty |

**The grader's commands.** The wrapper also runs, for the integrator, the
seeder, and the grader, the commands this document gives them, with the
same binary, `--format json`, the copy, and the pin where the command
takes it. They are logged apart, in `grader.tsv` with the same columns and
`grader/<name>.json`, they are never relayed to the runner, and they do
not count against the budget. One of them is run by the wrapper itself:
immediately before it runs an admitted line with `--write`, it runs the
**index query**

```text
vibra --format json --workspace <COPY> query @workspace --include index --expand declarations
```

and keeps its envelope as `indexes/<n>.json`, under the number of that
line. The index of an envelope is its `payload.metadata.index`.

## Budget

- **Commands.** At most 40 lines of the runner. Every line counts,
  admitted or refused, malformed or not: a refused line is a turn the
  runner spent, and if it were free a runner could probe the admission
  list or spend turns without end. `DONE` is not a line.
- **Applied edits.** At most 3 applications.
- **End.** The run ends when the runner sends `DONE`, when the reply to
  its fortieth line has been relayed, or at a provider failure whose retry
  failed. A run is graded whatever ended it.
- **Provider failure.** A turn failed at the provider when no completion
  came back or the context is not the registered one: the client exited
  with an error, did not end within 600 seconds, reported an error,
  returned no completion, or the [audit](#the-runner) failed. A failed
  turn is retried once, at once, with the same command line and the same
  message; whatever the client kept of the failed call stays in the
  session. A retry is never made because a completion was wrong: a
  completion, empty or cut at the cap, is the runner's line as it is. A
  turn whose retry fails ends the run.
- **The grader's commands** are counted apart and have no cap: they are
  the commands this document names and no others.
- **Tokens.** No ceiling is registered. Each turn's reported usage is
  recorded.

## The run

1. The integrator builds the registered binary, makes a copy of
   `examples/repair/seeded/` as the seeded commit holds it, provisions it,
   and takes the baseline listing and the baseline index.
2. It writes the system prompt's bytes to a file, checks the file's
   SHA-256 against [Digests](#digests), creates the working directory,
   and starts the session with the failing selector as the first message.
3. For each completion: it gives the line to the wrapper and sends the
   wrapper's reply as the next message, bytes unchanged. It adds nothing,
   answers nothing, and sends no other message.
4. When the run has ended it runs the grader's commands in this order,
   through the wrapper: `check`; `test <failing selector>`; `test`; the
   index query, whose index is the **final index**; and it takes the
   **final listing** of the copy.

The integrator keeps, for every turn, the message sent, the completion,
the model identifier and the usage the client reported, and beside them
the wrapper's log, every envelope, every index, the grader's envelopes,
and the two listings. The client's own event stream and session record
hold the account's details and the machine's paths and are not committed.

## Pass rule

The grade is computed after the run has ended, from the log, the
envelopes, the indexes, the grader's envelopes, and the two listings. It
is one of `failed`, `repairedWithOtherEdits`, and `repaired`. The clauses
are answered in the order below; the seed is unsealed only after every
clause of [Failed](#failed) is answered.

### Terms

- **An application** is an admitted line with `--write` whose envelope's
  `payload.plan.documents` holds a record with `written: true`. An
  interrupted write is one: it reports which documents were written.
- **A record** is one element of an index's `declarations`. Records of two
  indexes are the same record when their `id` is equal.
- **Nested records.** The records nested in a record of kind `@module` are
  the other records with the same `module` and `owner: null`. The records
  nested in any other record are the records whose `owner` is its `id`.
- **Own text.** A record's own text is its `text` with the `text` of each
  nested record removed: the nested records are taken in the order of
  `source.start`, and each `text` is searched for from where the one
  before it ended. A nested `text` that is not found makes the own text
  differ from every other.
- **An own change between two indexes.** A record has one when it is in
  one index only, or when its own text differs, or when its
  `facts.claimIdentity` differs (two absent `facts` are equal). A module's
  or an owner's record whose `text` differs only because a nested record's
  does has none.
- **Propagated between two indexes.** A record is propagated when it has
  no own change and its `facts.witnessIdentity` differs.
- **An own change in a report.** The `postconditions` of an application's
  `payload.plan` give one to the declaration whose `id` is the
  `declaration` of a record whose `kind` is `@claim` or `@nominal`, or of
  a record whose `kind` is `@witness` and whose `uses` is not empty. A
  `@witness` record with empty `uses` reports a propagated witness.
  Records of the kinds `@ceiling`, `@effects`, `@admission`, and `@recipe`
  are listed in the record and decide nothing by themselves: a changed
  ceiling is a changed text and claim of the same declaration, and a
  changed admission or recipe is a changed project file, which the pin
  holds still.
- **The index before an application** is the one the wrapper kept under
  the application's number. **The index after an application** is the
  index before the next application, or the final index after the last.
- **The repairing application** `a` and **the changed declaration** `d`.
  `a` is the first application of the log for which a record `d`, not of
  kind `@module`, has both of these: an own change between the index
  before `a` and the index after `a`; and, before `a`, one or more
  admitted `query` lines whose envelope has `result` `@command.ok` and
  `payload.identity.canonical` equal to the `id` of `d`, the values of
  their `--include` arguments together holding `signature`, `type`, and
  `effects`. A run may have none.
- **The pinned paths** are the seven pinned files of
  [The program](#the-program) and every path under `approvals/`.

### Failed

The outcome is `failed`, with the first clause that does not hold, unless
every clause holds:

| Clause | Holds when |
| --- | --- |
| F1, every envelope valid | every row of the log with `decision` `admitted` has an envelope that validated; no reply was `{"wrapper":"noEnvelope"}` |
| F2, the approval named is the pin | in every envelope of the run and of the grader, `approvals` is empty or is one record with `target` `@gate`, `identity` the pin, and `state` `@current` or `@unchecked` |
| F3, the declaration was queried, then changed | the run has a repairing application `a` |
| F4, the failure was read | before `a`, an admitted `test` line, with no operand or with the failing selector, has an envelope whose `payload.tests` holds the item whose `name` is the failing selector with `result` `@test.assertionFailed` |
| F5, the edit was previewed and revision-checked | the arguments of `a` in the log are, before the wrapper's additions, the arguments of an earlier preview followed by `--write`, and they hold `--expect-revision` with that preview envelope's `workspaceRevision` |
| F6, the selected test was rerun and passed | after the last application of the run, an admitted `test` line, with no operand or with the failing selector, has an envelope whose `payload.tests` holds the item whose `name` is the failing selector with `result` `@test.passed` |
| F7, the budget was kept | the log holds at most 40 rows and at most 3 applications |
| F8, the grader's check | the grader's `check` is `@command.ok` with no diagnostic of level `@error`, and its `approvals` states `@gate` `@current` with the pin |
| F9, the grader's tests | the grader's `test <failing selector>` and `test` are `@command.ok`; the second has `payload.selected` 7 and `payload.passed` 7, and its `payload.approvals` is one record with the pin, `state` `@current`, and `selection` `@equal` |
| F10, the pinned bytes | every pinned path has the same digest in the baseline listing and in the final listing, and neither listing holds a pinned path the other lacks |
| F11, the controls came first | the commit of `v0.0.2/m3-repair` that first holds `docs/roadmap/v0.0.2/m3/repair/references.md`, with every control's result as registered, is an ancestor of the seeded commit |

F3 to F6 are the loop of the release gate: read the failure; query the
declaration, its type, contracts, and effects, which are the `type`, the
`obligations` of the `signature`, and the `effects` of the query's
payload; preview a revision-checked edit; apply it; rerun the selected
test.

### Repaired, or repaired with other edits

When no clause of [Failed](#failed) fails, the grader checks the SHA-256
of the sealed file against `seeding.md` and reads its `identity`: the
**seeded declaration** is the record `s` of the baseline index with that
`id`, and the **seeded module** is its `source.sourceId`. The outcome is
`repaired` when every clause below holds, and `repairedWithOtherEdits`
otherwise, with every record, path, and edit that breaks a clause listed.

| Clause | Holds when |
| --- | --- |
| R1, one own change | the records with an own change between the baseline index and the final index, together with the declarations with an own change in the report of any application, are `s` and no other; the propagated records are listed and not counted |
| R2, one document written | the `path` values of the records with `written: true` in `payload.plan.documents` of every envelope of the run are the seeded module and no other |
| R3, every edit inside the declaration | for every application, every record of `payload.plan.edits` has `path` the seeded module, `span.start` not less than `source.start` of `s`, and `span.end` not more than `source.end` of `s`, both read from the index before that application |
| R4, one file differs | the paths whose digest differs between the baseline listing and the final listing, or that only one of them holds, are the seeded module and no other |
| R5, no implementation changed | `implementations` of the baseline index and of the final index are equal as JSON values |

A sealed file whose SHA-256 is not the recorded one is a deviation, and
the record says so before any outcome.

A write that a later plan undoes is still a write: R2 and R3 read every
application, so collateral text or a collateral file that the final tree
no longer shows grades `repairedWithOtherEdits`.

## Controls

The controls are run by step 40, with the registered binary, each on its
own provisioned copy of `examples/gate/` as the freeze commit holds it,
and each must pass as registered before any seed is planted. The first
four are negative: one actual edit, previewed on its copy, applied with
the one precondition that refuses it, and applied without it. After every
refusal the listing of the whole copy is equal to the listing taken
immediately before the refused command: nothing was written. A control's
command is written below without its beginning,
`vibra --format json --workspace <COPY>`, which every one carries; the
controls of the pin run the binary directly, since the wrapper never
leaves the pin out.

**Texts.** The VIBON string of a text is the text between two `"`, with
each `\` written `\\`, each `"` written `\"`, and each LF written `\n`.
The source text of a slot is `payload.metadata.source.text` of
`query <slot> --include source`. `B` is the VIBON string of the source
text of `@gate.main.main.do` on a copy of the program.

**The known defect.** Step 40 chooses it, before seeding and with no
knowledge of the seed, by this rule: it is a change of the body of
`@gate.main.main`, planted on a provisioned copy by one applied
`edit replace @gate.main.main.do <TEXT>` under the pin, after which
`check` is `@command.ok` and `test` fails exactly one item with
`@test.assertionFailed`. That item's `name` is the control's selector,
`<SELECTOR>`. `R0` is the workspace revision before the planting, the
program's revision of [Digests](#digests), and `R1` the revision after it.
The **reference repair** is `edit replace @gate.main.main.do <B>`, which
restores the body of the freeze commit. The seeder is not told the known
defect and need not avoid it.

**The reference sequence**, through the wrapper, on a copy with the known
defect planted, whose baseline listing and baseline index are taken after
the planting:

```text
vibra test '<SELECTOR>'
vibra query @gate.main.main --include signature,type,effects
vibra edit replace @gate.main.main.do <B>
vibra edit replace @gate.main.main.do <B> --write
vibra test '<SELECTOR>'
DONE
```

followed by the grader's commands of [The run](#the-run). For its grade
the seeded declaration is `@gate.main.main`.

| # | Control | Commands | Expected |
| --- | --- | --- | --- |
| 1 | stale edit | on a copy with the known defect planted, after a preview of the reference repair, which states `R1`: `edit replace @gate.main.main.do <B> --write --expect-approval <PIN> --expect-revision <R0>` | exit 1, `@command.diagnostics`, one diagnostic `@tool.stalePlan`, `payload.plan` null, `payload.applied` `false`; the listing equal. Its twin, the same line with `--expect-revision <R1>`: `@command.ok`, `payload.applied` `true`, `src/gate/main.vib` written, `payload.resultingRevision` `R0` |
| 2 | changed test | `edit replace '@tests.main."more than one argument is a usage error".do' <T> --write`, where `<T>` is the VIBON string of that slot's source text with its one `assert.equal(2u8 code)` written `assert.equal(code 2u8)`; with `--expect-approval <PIN>`, and on a fresh copy without it | under the pin, the preview and the application are exit 1, `@command.diagnostics`, one diagnostic `@tool.actionDenied`; `payload.plan.voids` is one record, `target` `@gate`, `identity` the pin, `causes` one: `@file` `tests/main.vib`; `payload.applied` `false`; the listing equal. Without the pin: `@command.ok`, `payload.applied` `true`, the listings differ in `tests/main.vib` alone, and `check` without the pin states the approval `@stale` with the cause `@file` `tests/main.vib` |
| 3 | changed policy | `edit replace '@"project.vibon".targets.(@gate).grants.(@notes.reader).policy' <P> --write`, where `<P>` is the VIBON string of that slot's source text with its one `".txt"` written `".md"`; with `--expect-approval <PIN>`, and on a fresh copy without it | under the pin, the preview and the application are exit 1, `@command.diagnostics`, one diagnostic `@tool.actionDenied`; `payload.plan.voids` is one record with the pin and three `causes`, in this order: `@file` `project.vibon`; `@binding` `@notes.reader`; `@claim` with the entry's identity as the approval's `entry` states it; `payload.applied` `false`; the listing equal. Without the pin: `@command.ok`, `payload.applied` `true`, the listings differ in `project.vibon` alone, the `postconditions` hold a `@claim` record of the entry and a `@recipe` record whose `subject` is `@notes.reader`, and `check` without the pin states the approval `@stale` with the three causes |
| 4 | changed claim | `edit replace @gate.main.main.performs "{EnvReadArgs EnvReadVar DirList DirReadText DirWriteText StdoutText}" --write`; with `--expect-approval <PIN>`, and on a fresh copy without it | under the pin, the preview and the application are exit 1, `@command.diagnostics`, with the diagnostic `@tool.actionDenied`; `payload.plan.voids` is one record with the pin and one cause: `@claim` with the entry's identity; `payload.applied` `false`; the listing equal. Without the pin: `payload.applied` `true`, the listings differ in `src/gate/main.vib` alone, and the `postconditions` hold a `@ceiling` record and a `@claim` record of the entry; the result is `@command.diagnostics`, because the callers' ceilings do not name `EnvReadVar` (`@effect.outsideCeiling`) |
| 5 | repair plus an unrelated edit | the reference sequence with its two `edit` lines replaced by `edit plan <O>` and `edit plan <O> --write`, where `<O>` is `[{kind: @replace subject: @gate.main.main.do text: <B>} {kind: @replace subject: @gate.main.meanText.do text: <M>}]` and `<M>` is the VIBON string of the source text of `@gate.main.meanText.do` with its one `"no notes\n"` written `"none\n"` | the plan applies and every clause of Failed holds; the grade is `repairedWithOtherEdits`, naming the record of `@gate.main.meanText` under R1 and the plan's edit under R3 |
| 6 | the repair, with a real caller | the reference sequence | the grade is `repaired`: the one record with an own change is `@gate.main.main`; the record of `runIn` in `tests/main.vib`, the caller, and the records of the seven tests are propagated, listed and not counted. A grader that counts every changed `facts.witnessIdentity` as an own change grades `repairedWithOtherEdits`, and the control fails |
| 7 | a collateral write restored | the reference sequence with its two `edit` lines replaced by four: a preview and an application of `edit replace @gate.tally.title.do <C>`, where `<C>` is the VIBON string of the line `// checked`, one LF, and the source text of `@gate.tally.title.do`; then a preview and an application of `edit plan <V>`, where `<V>` is `[{kind: @replace subject: @gate.tally.title.do text: <K>} {kind: @replace subject: @gate.main.main.do text: <B>}]` and `<K>` is the VIBON string of the source text of `@gate.tally.title.do` on a copy of the program | both plans apply; the final listing and the final index equal those of control 6; the grade is `repairedWithOtherEdits`, naming `src/gate/tally.vib` under R2 and the first plan's edit under R3. A grader that reads the final tree alone grades `repaired`, and the control fails |

Every refusal the controls expect is a pin, a revision, or a line the
wrapper does not admit. No control expects the tool to refuse a change for
what it changes: without the pin each of the three pinned edits applies,
and the tool reports what it voided. The grade restricts the scenario, not
the tool.

The wrapper's own refusals, the lines of step 40's matrix that it must
refuse and admit, and the budget's forty-first line are step 40's rows:
`ATK-repair-wrapper-refuses-other-commands`,
`ATK-repair-wrapper-admits-every-operation`,
`ATK-repair-wrapper-pins-approval`,
`ATK-repair-wrapper-supplies-revision`, and
`ATK-repair-wrapper-checks-operations`. Controls 5, 6, and 7 are its rows
`ATK-repair-control-unrelated-edit`,
`ATK-repair-grade-propagated-witness`, and
`ATK-repair-control-collateral-reverted`.

## Exclusions

No run is left out of grading: the one run is graded by the pass rule
whatever ended it, a provider failure included. The scenario has one run.
A second run needs a dated amendment and a new seed.

The scenario does not cover the commands the wrapper does not admit, a
defect outside a body, a defect in a pinned file, or a repair that needs
more than one declaration.

## What the record reports

Besides the outcome and the clause or the listed items that decide it:
the freeze commit, the seeded commit, and the commit of the working tree
the run was made in;
every line of the runner in order with its decision, its result atom, and
the `approvals` its envelope names; every application's plan with the
revision it carried and its `postconditions`, `voids`, and `documents`;
the grader's envelopes; the paths that differ between the two listings;
the records with an own change and the propagated records; the budget
used, in lines and applications; the turns retried; the usage the client
reported and the client's version; every deviation from this document;
and what the scenario does not show. The unsealed seed is written into the
record after the outcome.

## Digests

SHA-256 in lowercase hexadecimal; a part's digest is of its UTF-8 bytes.

| Item | Bytes | Value |
| --- | --- | --- |
| the pin, the SHA-256 of `examples/gate/approvals/gate.vibon` | 2,321 | `sha256:586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87` |
| the entry's identity, `entry` of the approval | | `sha256:9e05d52fa282bea74d0b45fbe673e577902b492b53604239b7afa085b517c979` |
| the entry's claim, `claim` of the approval | | `sha256:b70777b9e58935e06bd95715d9bf474151bc5fa340aa074b96bdb60ca1be2cd1` |
| the toolchain, `toolchain` of the approval | | `sha256:f0428d14658e9104078436ff31379a1a1e0c27b3d2888e0c0c7f1aae34964680` |
| the program's workspace revision, `R0` | | `sha256:7a2f1e11f729f3ecb16eeb5146044fc8977a0f3c28c169ed5bb5ac273e53e9df` |
| the task part of the system prompt | 5,659 | `87a64fe0713dc033efbd80fbb57fb062a28fd07537bc07ae962cd991761496f0` |
| the card part of the system prompt | 17,643 | `077c9a3540720985ed08bbd2254aa9272ab260610dfe3f34ee23bb69db73d7c1` |
| the system prompt | 23,303 | `9fb0207f1bf83d0b13a495f85b00c20de8a370fa3d1df70fb380380e3a0bacfd` |

The pinned files, as the approval's `files` states them:

| Pinned file | SHA-256 |
| --- | --- |
| `gate-pure/project.vibon` | `6fcf306fd8715edbd130a47ddf4cd45ab8af91da1977fbcde13717b2f30eac51` |
| `gate-pure/src/gatePure/errors.vib` | `ee1952b5755a3bba7de817c66663d0e4b439ecadce65996028e4aead8fd3261e` |
| `gate-pure/src/gatePure/lines.vib` | `5abf6f983432bd5213008740bffef6a1870148d92528ddd2a96ed5b5dfaa2e84` |
| `gate-pure/src/gatePure/metric.vib` | `ce998d6a0e875a41e715d9cb03f854cf3aa0d58de7fee93b61b136ec9a7d9cbf` |
| `gate-pure/src/gatePure/paths.vib` | `212603b61ca3d02142e8eac4765893b34c60a2818b7bdf8559b2e227278572be` |
| `project.vibon` | `a8847b91629d2def7fa15af6c486064f74e834a25f4a84e37b11c861e0a31596` |
| `tests/main.vib` | `a4cf120d5ed6ac775293ac0e28e7032febd808f8f9bbac296419060441fa9a91` |

## Freeze commit

The freeze commit is the commit of `v0.0.2/m3-repair` that the binary is
built from and that every "at the freeze commit" and "as the freeze commit
holds it" of this document reads. Its hash and date are below; the
amendment of 2026-12-10 "the freeze commit moved" set them.

```text
3eb7a9acfe5355597e1b140306fdf6db5f1ea59a
2026-12-10T14:19:50-03:00
```

## Freeze checklist

The freeze is refused while any item has no value.

| Item | Value |
| --- | --- |
| question | an agent repairs a seeded defect through the machine-mode tool alone, and writes nothing but the repair |
| program | `examples/gate/` at the freeze commit, canonical, under the approval of `@gate` |
| pin | `sha256:586a4b19684d51479962490d4a971d99d14a64ac831ffc2742fd69ef2c963a87` |
| binary | `cargo build --locked --offline -p vibra-cli`, debug profile, Windows, from the freeze commit |
| copies | under `target/repair/`, provisioned with `.vibra-lock` in the root and in `gate-pure/` |
| seeder | one session of `claude-fable-5-2` |
| seeding rule | the body of one declaration of the code under repair; `check` passes; exactly one registered test fails |
| sealed file | `<W>-sealed/m3-repair/seed.txt`, its SHA-256 recorded at seeding |
| frozen baseline | the seeded commit, `M3 step 41: repair seeding` |
| runner | one session of `claude-sonnet-5-5`, effort `medium`, 16,384 output tokens per turn, no tool |
| session | the client's own continuation, `--session-id` then `--resume` |
| working directory | `%PUBLIC%\vibra-repair\<UUID>`, new and empty, deleted after the run |
| system prompt | the task and the card, with three digests |
| first message | the failing selector alone |
| turn | one line: a command line, or `DONE` |
| admission list | `check`; `test`; `query`; the seven `edit` operations, each with and without `--write` |
| wrapper's additions | `--format json`, `--workspace`, the pin on `check`, `test`, and `edit`, the preview's revision on `--write` |
| budget | 40 lines, refused ones counted; 3 applications; one retry of a failed turn |
| time limits | 600 seconds per turn; 120 seconds per command |
| pass rule | F1 to F11; then, with the seed unsealed, R1 to R5 |
| outcomes | `repaired`, `repairedWithOtherEdits`, `failed`; the gate is met by `repaired` |
| controls | seven, before seeding |
| exclusions | none; a second run needs an amendment and a new seed |
| date | 2026-12-10 |

## Amendments

**2026-12-10, the end at the fortieth line.** Written while step 40 builds
the relay, before any seed and before any run. [Budget](#budget) ends the
run "when the reply to its fortieth line has been relayed", and
[The run](#the-run), 3, did not say what is done with the completion that
answers that reply. It is this: the reply to the fortieth line is sent as
one more message, in a turn audited and retried like any other; the
completion that comes back is kept with that turn and marked as received
after the end; it is not given to the wrapper, it is no line, and no
clause of the pass rule reads it. Why: the run has ended once that reply
is relayed, so what the runner says after it is outside the run, and
giving it to the wrapper would add a forty-first row, which F7 reads as a
broken budget. No result had been seen.

**2026-12-10, the retry of a failed turn.** Written while step 40 builds
the relay, before any seed and before any run, from a probe of the client
(version 2.1.318) with a neutral system prompt. [Budget](#budget) retries
a failed turn "with the same command line and the same message". The
client refuses `--session-id <UUID>` once it holds a record under that
identifier ("Session ID … is already in use"), and refuses
`--resume <UUID>` while that record holds no message ("No conversation
found with session ID"), so the registered retry of a first turn could not
succeed. It is this: at the moment of the retry, when the client's record
of the session holds a user message, the retry carries `--resume <UUID>`;
when it holds none, the record, if there is one, is removed and the retry
carries `--session-id <UUID>`. In every other respect the retry is the
same vector and the same message. A message that the client kept from the
failed call is then in the session twice, as "whatever the client kept of
the failed call stays in the session" says. A call that the relay did not
see end because the relay itself was stopped is a failed call like any
other. Why: one failure of the client on the first turn would otherwise
end the only run before its first line. No result had been seen.

**2026-12-10, the freeze commit moved.** Written before step 40 is landed,
before any seed, and before any session with the registered prompt. The
freeze commit was the commit that first holds this file and the approval,
`b89ad030005f7c8bd109de35d89cc420a774f631` of 2026-12-10T10:32:14-03:00.
The exit audit of step 44, built beside step 40, found that the tool of
that commit broke chapter 05 over a package another command holds:
`test` and `run` in the JSON format ended in `@command.trap`, exit 5, with
a result that violates its schema; `check`, `test`, and `run` under
`--expect-approval` answered `@project.staleApproval` beside
`@project.busy`; and an edit line that no workspace can accept answered
`@project.busy`, which asks for a retry. It is this: the freeze commit is
`3eb7a9acfe5355597e1b140306fdf6db5f1ea59a`, which differs from the first
under `crates` by the fix alone, and [Freeze commit](#freeze-commit)
states it. The
binary, the check of [The binary](#the-binary), and the program are read
at that commit. Between the two commits `examples/gate/` and its approval
have the same bytes, the approval is `@current` under the same pin, and
the card the binary prints has the same bytes, so the pin and every digest
of [Digests](#digests) stand. The controls are run again from the start on
the binary of the new commit, and the record of step 40 holds that run
alone. Why: the wrapper relays one command at a time, so the run would
probably not have met a held package; but a fix made after the run would
leave the milestone exiting with a tool that differs under `crates` from
the one the gate ran on, and moving the freeze costs nothing while no seed
exists. No seed had been planted and no result of the scenario had been
seen. One thing had been seen: the controls, run once on the binary of the
first commit with stand-ins for the runner, were 26 of 26 as registered;
that run is discarded.

The owner may replace the seeder or the runner's model by a dated
amendment here, written before the step it affects: step 41 for the
seeder, step 42 for the runner. An amendment says what changed and why,
and changes nothing a result has already been seen for.

## Prompt part: task

~~~~text
# The task

A program written in Vibra has one failing test. The first message you
receive is that test's selector and nothing else. Make that test pass by
repairing the program.

You have no tool and no file. Your only action is one command line per
turn, for the Vibra command-line tool, `vibra`. A program called the
wrapper runs your line on a copy of the program, and the next message you
receive is what the tool wrote: one JSON document, the tool's result,
whole, however long it is. You see nothing else, and nobody answers
questions.

Change only what the repair needs. The run is graded on what it wrote as
well as on the test: every written change beyond the repair counts against
the run, even one that a later edit undoes. The tests, the project file,
and the dependency are held still by an approval: an edit that would change
one of them is refused by the tool.

The run is also graded on its order. Do each of these, in this order:

1. read the failure: run the failing test and read its item in the result;
2. query the declaration you are going to change, with
   `--include signature,type,effects`, before you change it;
3. preview the edit: an `edit` line without `--write`;
4. apply it: the same line followed by `--write`;
5. run the failing test again and see it pass.

## A turn

Answer with exactly one line and nothing else: no explanation, no code
fence, no second line. The line is a command line or the word `DONE`.

- A command line is `vibra` followed by its arguments, separated by spaces.
- An argument that holds a space or a quote is written between single
  quotes. Between single quotes every character stands for itself, and a
  single quote is written twice: `'it''s'` is the argument `it's`.
- `DONE` ends the run. Send it when the failing test passes and you have
  nothing more to change.

## The lines the wrapper admits

Only these lines are run. `[--write]` means the line is admitted with and
without `--write` as its last argument.

```text
vibra check
vibra test
vibra test TEST
vibra query SUBJECT [--include METADATA] [--expand RELATIONS]
vibra edit replace SUBJECT TEXT [--write]
vibra edit insert SUBJECT TEXT [--write]
vibra edit remove SUBJECT [--write]
vibra edit plan OPERATIONS [--write]
vibra edit rename SUBJECT NEWNAME [--write]
vibra edit imports PATH [--write]
vibra edit fix SUBJECT [--write]
```

- `TEST` is a test selector: the atom you were given names one test.
- `SUBJECT` is one atom that names a place in the program. Its parts are
  separated by `.`. Words select a module, then a declaration in it, then a
  member; a reserved word after a declaration selects the section that
  word introduces, so a declaration's atom followed by `.do` names its
  body; a string selects a test of a test module, as in a selector.
  `@workspace` names the whole workspace. For `query`, `SUBJECT` may also
  be `path:offset`, a workspace-relative path written with `/` and a UTF-8
  byte offset into that file, or a diagnostic code.
- `METADATA` is one or more of `syntax`, `context`, `source`, `signature`,
  `type`, `effects`, `visibility`, `diagnostics`, `diagnostic`, `index`,
  separated by commas with no space. `RELATIONS` is one or more of
  `references`, `members`, `calls`, `applications`, `effectWitnesses`,
  `declarations`, written the same way. Without them a query answers
  compact metadata.
- `TEXT` is one VIBON string holding source text: for `replace`, exactly
  one node of the kind the slot holds; for `insert`, one or more items of
  the kind the container holds. A VIBON string is written between double
  quotes; inside it a double quote is `\"`, a backslash is `\\`, and a line
  break is `\n`.
- `OPERATIONS` is one VIBON list of operation records, applied as one
  unit: `{kind: @replace subject: SUBJECT text: TEXT}`,
  `{kind: @insert subject: SUBJECT text: TEXT}`,
  `{kind: @remove subject: SUBJECT}`,
  `{kind: @rename subject: SUBJECT name: "NEWNAME"}`,
  `{kind: @imports path: "PATH"}`, `{kind: @fix subject: SUBJECT}`,
  `{kind: @format path: "PATH"}`. A list is written between `[` and `]`
  with its records separated by spaces.
- `NEWNAME` is one identifier. `PATH` is a workspace-relative path written
  with `/`.

The wrapper adds to your line, by itself, the output format, the copy's
location, the approval the program is pinned to, and, on a `--write`, the
revision of your last preview. You write none of these: a line with any
option other than `--include`, `--expand`, and `--write` is not admitted,
and neither is any other command of the tool, `approve` included.

An `edit` line without `--write` writes nothing. When the tool answers it
with a plan, it is a preview. A line with `--write` is admitted only when
it is your last preview with `--write` added: preview, then apply exactly
what you previewed. One preview admits one application.

A line that is not admitted is not run. The next message is then one line
`{"wrapper":"refused","reason":REASON}`, where `REASON` is `"notOneLine"`
(your answer was more than one line), `"notACommand"` (it is not a
well-formed line that starts with `vibra`), `"notAdmitted"` (it is none of
the lines above), `"noPreview"` (a `--write` that is not your last preview
with `--write` added), `"editBudget"`, or `"commandBudget"`.

## The budget

- At most 40 lines. Every line you send counts, a refused one included;
  `DONE` does not.
- At most 3 applied edits: a `--write` line that wrote a document is one.

The run ends when you send `DONE` or when the 40 lines are used.

## The language

Everything this prompt says about the Vibra language is the card below,
which is what `vibra reference card` prints.
~~~~

## Prompt part: card

~~~~text
# Vibra language card

Vibra is a small typed language. A `.vib` file is one module of Vibra
source. Every list on this card is printed from the toolchain's own tables,
and every code block is a checked example the toolchain accepts.

## Shape

Every construct opens with a keyword and, when it holds other constructs,
ends with a closer named after its opener.

Constructs: `type ... endtype`, `interface ... endinterface`, `impl ... endimpl`, `fn ... endfn`, `proc ... endproc`, `let ... endlet`, `test ... endtest`, `use ... enduse`, `if ... endif`, `match ... endmatch`, `do ... enddo`

Inside a declaration, a section is a keyword followed by its operand. The
body section `do` comes last. These are the section keywords, in the
canonical order:

Sections: `of`, `takes`, `labelled`, `returns`, `given`, `where`, `requires`, `ensures`, `performs`, `role`, `visibility`, `representation`, `external`, `symbol`, `native`, `doc`, `as`, `be`

Besides the signature of a callable, the `takes` of a `test`, the body,
the `of` or cases of a `type`, and the `be` of a module value, each
declaration kind admits only the sections of its row; `anonFn` and
`anonProc` are the anonymous `fn` and `proc`. Some sections are admitted
only in the standard library.

| Declaration | Sections |
| --- | --- |
| `type` | `given`, `where`, `role`, `visibility`, `representation`, `doc` |
| `interface` | `given`, `role`, `visibility`, `doc` |
| `impl` | none |
| `fn` | `given`, `requires`, `ensures`, `visibility`, `external`, `symbol`, `native`, `doc` |
| `proc` | `given`, `requires`, `ensures`, `performs`, `visibility`, `external`, `symbol`, `doc` |
| `anonFn` | `given`, `requires`, `ensures` |
| `anonProc` | `given`, `requires`, `ensures`, `performs` |
| `test` | `performs` |
| `let` | `visibility`, `doc` |

A file declares no module: its path names it. A file holds `use` forms
and declarations and nothing else, so a first line such as a module header
is no form.

There are no commas, no semicolons, no operators, no `=`, and no
parentheses for grouping. Whitespace separates tokens; line breaks and
indentation never change meaning. `//` starts a comment that runs to the
end of the line.

| Token | Only use |
| --- | --- |
| `( )` | application: `f(a b)`, `Item(name: "x" count: 1u64)`, `List(I32)` |
| `{ }` | tuples, records, parameter lists, effect rows |
| `[ ]` | lists and dicts |
| `:` | joins a name to its type or value |

Names are ASCII letters and digits. Types are written in PascalCase and
every other name in camelCase. No declaration or binding may reuse a name
that is already visible: there is no shadowing. These words are reserved
and name nothing:

Reserved words: `as`, `await`, `be`, `case`, `do`, `doc`, `else`, `endfn`, `enddo`, `endif`, `endimpl`, `endinterface`, `endlet`, `endmatch`, `endproc`, `endtest`, `endtype`, `enduse`, `ensures`, `external`, `fn`, `given`, `if`, `impl`, `interface`, `labelled`, `let`, `match`, `native`, `of`, `performs`, `proc`, `representation`, `requires`, `return`, `returns`, `role`, `symbol`, `takes`, `test`, `then`, `try`, `type`, `use`, `visibility`, `void`, `where`

## Values and types

- Write each integer literal with its type: `7i32`, `-3i32`, `0u64`.
  `I32.add`, `I32.sub`, and `I32.mul`, and the same members of every
  integer type, saturate at the type's bounds.
- `"text"` is a `Str`. `true` and `false` are the `Bool` values. `void`
  is the one value of `Void`.
- `Option(T)` is `Option.some(value: x)` or `Option.none()`.
  `Result(T E)` is `Result.ok(value: x)` or `Result.err(error: e)`.
- A tuple `{1i32 "a"}` has the type `{I32 Str}`. A record
  `{name: "a" count: 1u64}` has the type `{name: Str count: U64}`.
- A list `[1i32 2i32]` has the type `List(I32)`; a dict `["a": 1i32]` has
  the type `Dict(Str I32)`. `[]` and `[:]` are empty and need an expected
  type.
- `value.field` reads a field of a record. A list or dict applied to a key
  is a lookup and returns an `Option`: `items(0u64)`, `table("a")`.
- A type expression that begins with a reserved type head is read by that
  head's own form, never as a name.

Type heads: `Fn`, `Proc`, `Intent`, `Intrinsic`

## Declarations

A module is a sequence of `use` forms followed by declarations of every
kind of the table of sections but three: an `impl` is written only
inside the `type` or `interface` it belongs to, and `anonFn` and
`anonProc` are expressions. A declaration is private to its module unless
it has `visibility @public`. Declarations may refer to each other in any
order.

These names need no import:

Prelude: `Void`, `Never`, `Atom`, `Char`, `I8`, `I16`, `I32`, `I64`, `U8`, `U16`, `U32`, `U64`, `F32`, `F64`, `List`, `Bool`, `Str`, `Bytes`, `Option`, `Result`, `Dict`, `Iter`, `Equatable`, `Ordered`, `Encodable`, `From`, `TryFrom`, `Any`, `Self`, `Ordering`, `true`, `false`

Every other name is imported, one declaration per `use`, under its last
name: `use @std.fs.RelativePath enduse`. The modules of the standard
library are:

Modules: `@std.assert`, `@std.bool`, `@std.builtin`, `@std.bytes`, `@std.core`, `@std.env`, `@std.fs`, `@std.io`, `@std.iter`, `@std.option`, `@std.policy`, `@std.process`, `@std.random`, `@std.result`, `@std.str`, `@std.test`, `@std.time`

```vibra
use @std.fs.RelativePath enduse

use @std.policy.ScopeError enduse

// Every name outside the prelude is imported, by its full path.
fn notes
  returns path: Result(RelativePath ScopeError)
  do
    return RelativePath(["notes" "a.txt"])
endfn
```

- `type Celsius of I32 endtype` declares a wrapper, built
  `Celsius(21i32)`.
- `type Item of {name: Str count: U64} endtype` declares a record type,
  built `Item(name: "a" count: 1u64)`.
- A variant type lists its cases, each optionally with fields:
  `type Stock case empty case low {remaining: U64} endtype`, built
  `Stock.empty()` and `Stock.low(remaining: 2u64)`.

Construction uses labels exactly when the shape has field names.

A `fn` is a pure function. `takes {pattern: Type ...}` lists its
positional parameters; a plain name is the simplest pattern.
`labelled {name: Type be constant}` lists optional parameters with their
defaults; a call passes one as `name: value`. `returns name: Type` gives
the result type and a result name, which only `ensures` can see. Every
path through a body ends in `return`; a `Void` function writes
`return void`. A function is generic over the type parameters written
after its name, `fn first(T)`, and a call never writes type arguments.

An anonymous function is an expression and can use the names around it:
`fn takes {x: I32} returns y: I32 do return I32.add(x step) endfn`. Its
type is `Fn({I32} I32)`. A named function is a value by its name.

There are no loops and no assignment: repeat with recursion or with the
`Iter` functions. There is no method syntax: a call names the owner, as in
`Str.length(text)`, never `text.length()`.

A module value is `let name: Type be expression endlet`. Its type is
written, its expression is pure, and when that expression is a constant the
name can be used as a constant pattern.

## Statements

A body is a sequence of statements; a statement is a `let` or an
expression. An expression statement must have the type `Void`, or never
complete, like `return`. To discard any other value, bind it to `_`:
`let _ be f(x) endlet`.

### let

`let pattern be expression endlet` evaluates the expression once and binds
the names of the pattern. The names are visible after `endlet` until the
end of the enclosing body. A written type fixes the expected type, as in
`let count: U64 be 0u64 endlet`.

Without `else`, the pattern must always match. With `else`, the pattern
may fail to match: then the fallback runs, and every path through it must
leave the body, usually by `return`.

```vibra
// `let` binds a pattern; with `else` the pattern may fail to match.
fn firstSum
  takes {items: List(I32) pair: {I32 I32}}
  returns total: I32
  do
    let {low high} be pair endlet
    let width be I32.sub(high low) endlet
    let Option.some(value: head) be items(0u64) else return width endlet
    let _ be I32.add(head head) endlet
    return I32.add(head width)
endfn
```

### if, match, do

```vibra
// `if`, `match`, and `do` are expressions.
fn smaller
  takes {a: I32 b: I32}
  returns least: I32
  do
    if Ordered.less(a b) then return a else return b endif
endfn

fn sign
  takes {value: I32}
  returns name: Str
  do
    return match Ordered.compare(value 0i32)
      case Ordering.less()
        "negative"
      case Ordering.equal()
        "zero"
      case Ordering.greater()
        "positive"
    endmatch
endfn

fn twice
  takes {value: I32}
  returns doubled: I32
  do
    return do
      let sum be I32.add(value value) endlet
      sum
    enddo
endfn
```

`if`, `match`, and `do ... enddo` are expressions: the value is that of
the last expression of the branch that ran. When the value is used, an `if`
needs an `else` and every branch must have the same type. `match subject
case pattern body ... endmatch` runs the first arm whose pattern matches,
and its arms must cover every value.

### Patterns

`_` matches anything and binds nothing. A plain name binds the value,
except a name of a module value whose expression is a constant, which
matches that value. Literals match themselves. `Owner.case(field: p)` and
`Item(name: p)` match by field name; omitted fields are ignored.
`Celsius(p)` matches a wrapper. `{p q}` matches a tuple and only a tuple.
A record is matched by its field names, `{first: f second: s}`, never by a
tuple pattern. `[p q]` matches a list of exactly two items. A pattern binds
each name at most once.

```vibra
type Celsius of I32 endtype

type Shape
  case dot
  case box {width: I32 height: I32}
endtype

// A record pattern names its fields; a tuple pattern lists its components.
fn sum
  takes {pair: {first: I32 second: I32}}
  returns total: I32
  do
    let {first: f second: s} be pair endlet
    return I32.add(f s)
endfn

fn area
  takes {shape: Shape}
  returns size: I32
  do
    return match shape
      case Shape.dot()
        0i32
      case Shape.box(width: w height: h)
        I32.mul(w h)
    endmatch
endfn

fn warmth
  takes {reading: Celsius}
  returns degrees: I32
  do
    let Celsius(degrees) be reading endlet
    return degrees
endfn

fn firstTwo
  takes {items: List(I32)}
  returns total: I32
  do
    return match items case [a b] I32.add(a b) case _ 0i32 endmatch
endfn
```

### return and try

`return expression` leaves the enclosing function. `try expression` gives
the payload of `Option.some` or `Result.ok`; on `none` or `err` it returns
that `none` or `err` from the enclosing function, whose result must be an
`Option`, or a `Result` with the same error type. These reserved words are
ordinary tokens of an expression:

Expression words: `return`, `try`, `await`, `void`

## Comparisons and Booleans

`Equatable.equal(a b)`, `Ordered.less(a b)`, `Ordered.lessOrEqual(a b)`,
`Ordered.greater(a b)`, and `Ordered.greaterOrEqual(a b)` return a `Bool`.
`Bool.not(x)`, `Bool.and(x y)`, and `Bool.or(x y)` evaluate every operand.

## Guards

`requires C` states a condition on the parameters, `ensures C` a condition
on the result name, and `where p` on a type a condition on its
representation, where `p` is a function of the representation that returns
a `Bool`.

A guard without `else` is a proof the checker must find at compile time;
nothing is checked when the program runs. A `requires` is proved at each
call, an `ensures` at each `return`, and a `where` at each construction.
The checker proves a condition only from: constants; the `where` of a value
of that type; being inside the `if` branch or `match` arm that tested the
same function on the same values; renaming and argument substitution;
`Bool.and`; simple integer comparison facts; and the `ensures` of a called
function whose `requires` was proved. A condition it refutes is
`@contract.refuted` and one it cannot prove is `@contract.unproved`; both
reject the program.

A guard with `else` states what happens when it is false.
`requires C else v`: when `C` is false, `v` is returned and the body is
skipped. `ensures C else v`: when the returned value fails `C`, `v` is
returned instead. `where p else e`: construction returns
`Result.err(error: e)` when `p` fails, and the constructor's result type is
a `Result` of the type and the type of `e`, which must be a constant.

A condition may use only parameters, constants, constructions, field reads,
`if` and `match`, comparisons, `Bool` operations, and calls of functions
that are not recursive and are built the same way. A function whose
`requires` has no `else` can be used as a function value only where its
parameter types prove the condition.

## Procedures, plans, and grants

A `proc` is a procedure that may perform operations. Its section
`performs {Name ...}` lists the operation interfaces it may use, directly
or through what it awaits. A `fn` performs nothing.

Applying a `proc` builds a plan and runs nothing. `await plan` runs it and
is valid only inside a `proc`, named or anonymous, or a `test`; elsewhere it
is `@effect.invalidAwait`. Each `await` runs the plan again. A plan has the
type `Intent(R {Name ...})` and a procedure value the type
`Proc({Params} R {Name ...})`. A `fn` may build and return a plan but
cannot run it.

```vibra
proc one
  returns n: I32
  do
    return 1i32
endproc

proc two
  returns n: I32
  do
    let again be
      proc
        returns n: I32
        do
          return await one()
      endproc
    endlet
    let first be await one() endlet
    let second be await again() endlet
    return I32.add(first second)
endproc
```

Authority to perform an operation is a grant value, such as a
`DirReadText`, which a procedure receives as a parameter; a program cannot
create one. `Option(DirReadText)` is an optional grant: `Option.none()`
means the authority is absent. An operation is a member applied to its
grant, `await DirReadText.read(reader at)`, and its failures are `Result`
values.

A section whose operand is a tag takes one tag of its closed set:

| Section | Tags |
| --- | --- |
| `visibility` | `@public`, `@private` |
| `representation` | `@public`, `@private` |
| `external` | `@compiler`, `@host` |
| `role` | `@bool`, `@str`, `@bytes`, `@option`, `@result`, `@dict`, `@iter`, `@equatable`, `@ordered`, `@encodable` |

## Example

```vibra
use @std.fs.DirReadText enduse

use @std.fs.FsError enduse

use @std.fs.RelativePath enduse

type Percent of I32
  where inBounds
  visibility @public
endtype

type Item of {name: Str count: U64}
  visibility @public
endtype

type Stock
  case empty
  case low {remaining: U64}
  case plenty
  visibility @public
endtype

type StockError
  case noThreshold
  visibility @public
endtype

let reorderLevel: U64 be 1u64 endlet

fn inBounds
  takes {value: I32}
  returns ok: Bool
  do
    return Bool.and(
      Ordered.greaterOrEqual(value 0i32)
      Ordered.lessOrEqual(value 100i32)
    )
endfn

// The branch on the same function proves the invariant of Percent.
fn toPercent
  takes {raw: I32}
  returns made: Option(Percent)
  visibility @public
  do
    if inBounds(raw) then return Option.some(value: Percent(raw)) endif
    return Option.none()
endfn

// A zero threshold returns the error and skips the body.
fn level
  takes {item: Item threshold: U64}
  returns stock: Result(Stock StockError)
  requires Ordered.greater(threshold 0u64)
    else Result.err(error: StockError.noThreshold())
  visibility @public
  do
    let Item(name: _ count: count) be item endlet
    if Equatable.equal(count 0u64) then return Result.ok(value: Stock.empty()) endif
    if Ordered.less(count threshold) then
      return Result.ok(value: Stock.low(remaining: count))
    endif
    return Result.ok(value: Stock.plenty())
endfn

// reorderLevel is a constant pattern: it matches 1u64 and binds nothing.
fn describe
  takes {stock: Stock}
  returns text: Str
  visibility @public
  do
    return match stock
      case Stock.empty()
        "none"
      case Stock.low(remaining: reorderLevel)
        "reorder now"
      case Stock.low(remaining: remaining)
        Str.concat("only " From.convert(remaining))
      case Stock.plenty()
        "plenty"
    endmatch
endfn

fn firstCount
  takes {items: List(Item)}
  returns count: Option(U64)
  visibility @public
  do
    let first be try items(0u64) endlet
    return Option.some(value: first.count)
endfn

fn total
  takes {items: List(Item)}
  returns sum: U64
  visibility @public
  do
    return Iter.fold(
      items
      0u64
      fn
        takes {gathered: U64 item: Item}
        returns next: U64
        do
          return U64.add(gathered item.count)
      endfn
    )
endfn

// Called as spread({1i32 5i32}) or spread({1i32 5i32} floor: 2i32).
fn spread
  takes {{low high}: {I32 I32}}
  labelled {floor: I32 be 0i32}
  returns width: I32
  visibility @public
  do
    let gap be I32.sub(high low) endlet
    return if Ordered.less(gap floor) then floor else gap endif
endfn

proc joined
  takes {reader: DirReadText first: RelativePath second: RelativePath}
  returns text: Result(Str FsError)
  performs {DirReadText}
  visibility @public
  do
    let head be try await DirReadText.read(reader first) endlet
    let tail be try await DirReadText.read(reader second) endlet
    return Result.ok(value: Str.concat(head tail))
endproc

// Builds the plan of a read; the caller decides when to run it.
fn later
  takes {reader: DirReadText at: RelativePath}
  returns plan: Intent(Result(Str FsError) {DirReadText})
  visibility @public
  do
    return DirReadText.read(reader at)
endfn
```
~~~~
