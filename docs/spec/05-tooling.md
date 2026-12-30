# Vibra CLI, MCP, and code tooling

Status: normative target
Implementation status: see the [feature map](../manual/features.md) for
the shipped CLI subset. A tool MUST
report which commands, profiles, and schema versions it actually
supports, as
[Conformance profiles](07-diagnostics-and-conformance.md#conformance-profiles)
requires.

## M4 source and data identities

Canonical token text MUST preserve a space before a new application after
a word or closed form. Keep dots tight in applied interface selectors.
Print one space on either side of `=` except in `[=]`. Preserve a colon
on the preceding name followed by one space in a type or bound. For
revision-bound edits use the span of the actual operand, including the
callee as slot zero. Inserting the first dictionary entry replaces the
empty marker. Reject stale revisions before mutation. Recompute hashes
from the new canonical bytes, including nested atom parts. Never reuse
approvals, traces or cached results for a changed identity. JSON field
names and registered protocol tags retain their spelling.

## One workspace engine

The CLI, the MCP server, editor integrations, and the compiler MUST use one
workspace engine. That engine acquires source, parses it losslessly, resolves
names, checks types, guards, and effects, produces diagnostics, answers
queries, and plans edits. An adapter MAY present the engine's facts
differently. It MUST NOT contain a second checker or a second symbol index.

- **Explicit inputs.** Semantic phases consume immutable inputs they are
  given. They MUST NOT read files, dependencies, environment values, or the
  network themselves.
- **One source alone.** A single source given to the checker is one module of
  a one-module library workspace with the embedded standard library. It keeps
  the identity it was given, can import only modules captured in that
  workspace, and MUST receive the same verdict and spans as the same module
  in a project. No tool uses a weaker checker for snippets.
- **Files are the authority.** A content-addressed cache MAY hold derived
  results. Deleting it MUST NOT change source, approvals, identity, or
  execution. There is no staged codebase, no live redefinition, no
  publication step, and no second representation of source.
- **Formats.** JSON is the format of command and MCP responses. Persistent
  project, lock, approval, policy, and build documents are canonical `.vibon`
  data. A `.vib` file holds Vibra source. A loader chooses by extension, MUST
  NOT inspect content to choose, and MUST NOT accept a retired spelling.

## Command surface

```text
vibra [GLOBAL...] project init [DEST]
vibra [GLOBAL...] project inspect
vibra [GLOBAL...] project add target|dependency DATA [--write]
vibra [GLOBAL...] project remove target|dependency NAME [--write]
vibra [GLOBAL...] project sync
vibra [GLOBAL...] fmt PATH [--write]
vibra [GLOBAL...] check [TARGET] [--feedback]
vibra [GLOBAL...] lint [TARGET] [--write]
vibra [GLOBAL...] test [TEST]
vibra [GLOBAL...] run [TARGET] [-- ARG...]
vibra [GLOBAL...] approve TARGET [--write]
vibra [GLOBAL...] eval SUBJECT [--arg VIBON]...
vibra [GLOBAL...] build [TARGET] [--target TRIPLE]
vibra [GLOBAL...] query SUBJECT [--include METADATA] [--expand RELATIONS]
vibra [GLOBAL...] reference KIND
vibra [GLOBAL...] edit replace SUBJECT TEXT [--write]
vibra [GLOBAL...] edit insert SUBJECT TEXT [--write]
vibra [GLOBAL...] edit remove SUBJECT [--write]
vibra [GLOBAL...] edit plan OPERATIONS [--write]
vibra [GLOBAL...] edit rename SUBJECT NEWNAME [--write]
vibra [GLOBAL...] edit imports PATH [--write]
vibra [GLOBAL...] edit fix SUBJECT [--write]
vibra [GLOBAL...] mcp [SERVER-PERMISSION...]
vibra [GLOBAL...] help
```

This is the grammar of a process command line, not Vibra source.

**Names.** A code entity is written in camelCase or PascalCase everywhere,
the command line included: an argument that names one, such as an atom, a
profile, or a result, keeps the entity's spelling. Every other word of the
command line, a command or an option, may be kebab-case. A command name is
short, preferably one word: `edit imports` organizes imports.

| Operand | Meaning |
| --- | --- |
| `GLOBAL` | `--format human\|json` (default `human`) and `--workspace PATH` (default: the current directory), each at most once, before the command |
| `PATH`, `DEST` | a workspace-relative path, written with `/` in results, confined beneath the workspace root |
| `TARGET` | the atom naming one validated local target, such as `@app`; never a file path |
| `TRIPLE` | a nonempty Unicode argument naming a platform, compared exactly. A name outside the host's supported profile is an unsupported target. |
| `DATA` | one canonical VIBON value holding the complete typed target or dependency record |
| `NAME` | the name of a target, or the key of a dependency, which is the name of the library it binds |
| `SUBJECT` | a [query subject](#workspace-queries): one atom, a position, or `@workspace` |
| `NEWNAME` | one valid identifier |
| `TEST` | a test selector, the atom of [Tests and selection](#tests-and-selection) |
| `TEXT` | one canonical VIBON string holding source text: for `replace`, exactly one node of the kind the slot holds; for `insert`, one or more items of the container's kind, as [Transactional edit plans](#transactional-edit-plans) states |
| `OPERATIONS` | one canonical VIBON list of operation records |
| `KIND` | one of `grammar`, `diagnostics`, `commands`, `schemas`, `card`, `examples` |
| `DIGEST` | `sha256:` and 64 lower-case hexadecimal digits |

- An unknown command or option, a repeated single option, and an extra
  positional are invalid input. So are a command line with no command and a
  command group, `project` or `edit`, with no subcommand of the group
  after it; the response then carries the empty command name.
- Invalid input is answered in the format recognized before the fault:
  `--format json --format human help` is refused in JSON, and
  `--format xml help` in the human format. It carries no diagnostic. In the
  human format it is one line on standard error, whose wording is not a
  contract.
- Every token after `mcp` is a server permission operand, whatever it
  begins with; none is read as an option.
- A known command the tool does not yet support is **unavailable**, which is
  a different outcome from an unknown spelling. The support inventory MUST
  name every such command. A well-formed line of such a command is
  unavailable whatever its operands hold: its typed operands are not
  validated.
- `help`, `--help`, and `-h` in the command position are equivalent and take
  no arguments. Help shows this hierarchy with the supported inventory and
  MUST NOT present an unavailable command as working. In JSON it returns the
  usage text and the supported commands, profiles, and schemas.
- There are no aliases such as `init`, `show`, or `find`.
- Without `TARGET`, `check` and `lint` cover every local target and the
  `@tests` unit, and the `check` payload's obligations include those of the
  test modules. `check @app` covers that target only, not `@tests`. A target
  whose kind the tool's profile does not support still decodes with the
  project: it is reported `@tool.unavailable` at its target record, with the
  status `unsupported`, and the other targets are checked. `run` and
  `build` need the project's only binary target; with none or several and no
  selector, the command is invalid input with no source diagnostic. A missing
  target, or a library given to `run` or `build`, is invalid input. So is a
  `TARGET` that is not an atom, as in `run tool`, or that names no local
  target, as in `check @nope`: the result is `@command.invalidInput`, with
  no diagnostic. `run` and `build` select the target before checking source
  and then check that target, so a selector that names no binary target is
  answered with no diagnostic whatever the sources hold.
- An operand of `--expect-approval` or `--expect-revision` that is not a
  `DIGEST` can equal no identity: on every supported command that takes the
  option it is `@command.invalidInput`, exit 2, with no diagnostic,
  decided from the argument alone before anything is read, as a `TARGET`
  that is not an atom is.
- Every mutating command takes `--expect-revision DIGEST` at most once, the
  workspace revision the caller planned against; with it a different
  revision, or none where the capture failed, is `@tool.stalePlan` with
  nothing written. `check`, `test`, `run`, and every mutating command take
  `--expect-approval DIGEST` at most once; with it one decision is made on
  the snapshot the command read first, before it plans, runs, or writes, a
  syntax-only `fmt` included, and, for a mutating command, again on its
  result before its first move: the approval must exist, be current for the
  snapshot, and be the approval of the command's target or in force for its
  own, else `@project.staleApproval`, and where the capture failed no
  approval is current; a mutating command whose result would void it is
  refused as `@tool.actionDenied` with nothing written; `approve --write` is
  refused under the pin of the target it would renew. The expected revision
  and the pin are preconditions on that snapshot and are decided together:
  every one that does not hold is stated in the one refusal, beside the
  capture's faults where the command reports them (`check`, `test`, `run`,
  `approve`, `lint`; a syntax-only `fmt` reports none of its own), in the
  envelope's order.
  A mutating command without `--write` decides everything its write decides
  before the first move, in the same order, the expected revision and the
  pin before its plan, and answers what the write would answer there.
- `edit fix` needs exactly one applicable safe fix. `edit rename` needs a
  subject atom that names a declaration with an identity: a top-level
  declaration of a local unit, a member, a case, an associated type, or a choice
  of an `impl` block. A field, a labelled parameter, a type parameter, and a
  local have no subject and are rewritten with `replace` of the slot that holds
  them; a subject that names no identity is invalid input. A subject that
  selects nothing is invalid input; one whose part selects several candidates
  with no ordinal part after it is `@tool.invalidPlan` with each candidate
  related, and so is a plan whose operations name slots that nest or overlap. No
  tool guesses an edit. `reference` takes no snapshot and reads no file of the
  workspace.

### Diagnostic feedback

Only `check --feedback` sets a zero evaluation budget for final folding of
certified, slot-independent function guards with an explicit consequence
in non-embedded modules. The checker MUST retain certification, proof
obligations, pattern analysis and all mandatory checks. At each deferred
predicate it MUST report `@tool.limitExceeded`, name `feedbackGuardFolds`
once in `limits.reached`, set `complete` and `accepted` false, and follow
the usual status priority (unknown unless a refutation takes precedence).
This replaces any result of that evaluation, including exhaustion of the
ordinary reduction limit. If no evaluation is deferred, the ordinary
result applies. A partial check MUST NOT authorize execution or publication.
Other commands MUST reject the option.

### Program arguments, execution and evaluation

**Arguments.** Only `run` accepts `--`, after its optional target. Every
token after it is a program argument, in order, including another `--` or a
token that begins with `-`. `--` with nothing after it supplies no
arguments. The argument operation observes exactly these values. An argument
that is not Unicode is that operation's typed error, not malformed command
input. A test takes no program arguments; its world supplies them.

**Run, test and eval** execute on the reference interpreter and MUST NOT need a
linker.

**Build** checks one binary with the same workspace engine as `run`.
Omitting `--target` selects the host triple. An explicit triple MUST
select the same platform as the host. No fallback, cross-link, network
fetch, project tool override or test launcher is permitted. The driver
MUST use the original immutable snapshot and the preparation made from
it. The publication of [build products](04-programs-and-packages.md#build-products)
does not edit the input tree. The edit options `--write`,
`--expect-revision` and `--expect-approval` do not apply to `build`.
Building neither acquires the target's grants nor runs its startup or
entry. The public command has no MCP counterpart.

**Run** validates the target's binding recipes, acquires its grants in the
[startup order](04-programs-and-packages.md#startup-order) the programs
chapter defines, and then invokes the entry. Startup work and its authority
are reported separately from the entry's body. A tool permission flag never
approves a program's resource policy.

**Eval** calls one checked pure module function, named by `SUBJECT`, with
one `--arg` per positional parameter, each one `@value.v2` document whose
`typeInfo` is the parameter's type and whose value the
[value decoder](06-runtime.md#values) accepts; labelled parameters take their
defaults.

- It MUST NOT run a procedure or a plan, make a grant, or use ambient
  authority.
- An argument that cannot have the required type is an input error.
- A result that cannot be shown is an explicit tool outcome, not a trap.
- Each call runs against a fresh snapshot. Eval is not a REPL and redefines
  nothing.
- An unproved static obligation is an error for eval as for check; eval
  cannot postpone it to run time.

**Limits.** Every executing command runs under published, versioned limits
on work, memory, and output. Its result names the engine, the limit profile,
the limits reached, and whether the observation is complete. Reaching a tool
limit is an **unknown** outcome. It MUST NOT be reported as a pass, as a
false guard, or as an error value of the program. A scheduler quota only
suspends and resumes; it is never a program result. The compiler's own
constant evaluation uses the same interface: a required constant or
obligation that is not established within the limits fails its check. The
published limit profile is `m1Default`. It allows one compile-time
evaluation 10,000,000 reductions, a reduction being the evaluation of one
checked node, and the discharge of one obligation 100,000 attempted
derivations of
[integer facts](07-diagnostics-and-conformance.md#integer-facts), a
derivation being one application of one fact to one premise or one pair of
premises, or one comparison of two constants, whether or not its conclusion
is new. A discharge that this limit stops before the rules reach a verdict
is reported as [Bare guards](02-type-system.md#bare-guards) states. Each
limit a command reaches is `@tool.limitExceeded` and is named in
`limits.reached`: the reduction limit of a compile-time evaluation is
`compileTimeReductions`, of an `eval` `evalReductions`, and of one test item
`testReductions`; the derivation limit of the discharge of an obligation is
`proofDerivations`. The bound on the JSON envelope is `outputBytes`.
The [native representation limits](#build-results) share the name
`nativeBuildSize`.
`m1Default` allows an `eval` 10,000,000 reductions, a test item 100,000,000,
and an envelope 16 MiB, and charges an operation of the test world 1,024
reductions and one more per byte it moves. The data an operation moves is
the value it delivers to a resource or returns from one; what names the
resource, such as a path or a variable's name, is not moved, and an
operation that returns a typed error is charged the call alone.

`m1Default` also bounds **source nesting** at 1,024 levels. A *form*
encloses the tokens written inside it:

- a bracket form `(…)`, `[…]`, or `{…}`, and a construct of an expression
  or a statement (`block … endblock`, `if … endif`, `match … endmatch`, a
  `let … endlet` statement, a `lambda … endlambda` or `procLambda … endprocLambda`),
  the tokens between its opener and its closer;
- `return`, `try`, and `await`, the tokens of the expression after them;
- each field read `.name` of a `postfix`, the tokens of the form it
  selects from. In `((f a) b)` the outer call encloses `(f a)` by the
  bracket rule alone.

A declaration encloses nothing, and neither does its `do` section, which
its own closer ends. A token is nested one level in each form that encloses
it: in `let x = block [y] endblock`, `y` is nested two levels. Each
link of a chain is a form, so in `return try await y`, `y.a.b`, and
`((y))`, `y` is nested three, two, and two levels, and in `if c do 1i32
else if d do 2i32 else 3i32 endif endif` the second `if` is nested one
level and `d` two. The limit is the tool's, not the language's: the source
grammar nests without bound, and the reader and `fmt` read any depth. The
length of a sequence, the statements of a body, the elements of a list, or
the arms of a `match`, is not nesting, and this limit does not bound it.

- Each source module and data document a command reads, a project file
  included, is measured once after it is read, before any later stage.
- A document with a token other than whitespace or a comment nested more
  than 1,024 levels is `@tool.limitExceeded` at the first such token in
  source order. That is the document's only diagnostic, the status is
  `unknown`, `limits.reached` names `sourceNesting`, and `complete` is
  `false`.
- No later stage runs on the snapshot that holds such a document: `check`,
  `test`, and `run` report the limit alone, and `fmt` formats by syntax
  alone, as when checking is unavailable.
- A type nested more than 64 levels, at most 1,024, is still
  [`@type.depthExceeded`](02-type-system.md#structural-types).

### Initialization and project operations

**Init.** `DEST` defaults to the workspace. It MUST be absent, or an empty
confined directory whose parents exist. Init creates only `project.vibon`,
`src/`, `tests/`, and one binary module, and refuses rather than overwrite.
`created` lists the paths in the order made. The generated module is current
source, takes no grants, and has an entry `proc` that returns a successful
`ExitCode`. The project has version `0.1.0`, no dependency, one binary
target, and an empty `grants` dict. The field names and the entry signature
are those of the [programs chapter](04-programs-and-packages.md#targets),
not of a template.

The default name of the package and of its target is derived from the
destination's name. Split it into runs of ASCII letters and digits and
lower-case each run. The name is the first run followed by each later run
with its first letter upper-cased, so `my-app` gives `myApp`. With no run
the name is `hello`. If the name starts with a digit, `project` is put
before it: `project2048`.

**Inspect** returns the captured project, its targets, each dependency's
source and state, the supported operations, and diagnostics. It fetches
nothing.

**Add and remove** take typed records, never a shell fragment or a text
patch. Each previews a plan and applies it only with `--write`. An invalid
or ambiguous identity is rejected. The edit keeps comments where it can and
lays the file out with the
[source-preserving formatter](04-programs-and-packages.md#decoded-values-and-canonical-bytes)
of the programs chapter.

**Sync** is the only command that acquires dependencies from the network.
It accepts exact HTTPS Git revisions and confined local dependencies,
verifies every input, runs no dependency code and no lifecycle script,
exports no Git metadata, and publishes the vendor tree and lock only after
everything validates. It rejects vendor content that conflicts. A dependency
cycle is an error whatever the revisions.

### Formatting

`fmt PATH` formats source or VIBON according to the extension. For VIBON it
is the source-preserving formatter: it keeps comments, spellings, and the
written order of entries; inside an atom's parenthesised part it removes
layout, since an atom has one spelling. It previews by default; `--write`
applies. `PATH` is decided as the destination of an edit is: the file is
reached from the workspace root one real name at a time, and a symbolic
link, a junction, or a component whose real name differs on it is
`@module.ioError` and a `..` on it `@module.pathEscape`, before anything is
read through it, in a preview as with `--write`. A link, a junction, or a
differing real name is the refusal an edit whose destination has one on
its path gets: `@command.operationalFailure`, exit 3. The payload's `path`
is then the file's real path, which is the path given.
`fmt` has no mode for the files of the embedded standard library: the
extension alone selects the grammar, so a section only the library admits is
reported as in any other file. The toolchain's own tests keep those files
canonical.

| Outcome | `changed` | `written` | `text` | `voids` | `complete` |
| --- | --- | --- | --- | --- | --- |
| preview | input bytes differ from the formatted bytes | `false` | the formatted text | `[]` | as a plan's `complete` |
| written | `true` | `true` | `null` | the approvals the write voids, as a plan's `voids` | as a plan's `complete` |
| diagnostics prevent writing | as computed | `false` | the planned text | `[]` | as a plan's `complete` |

- The formatter MUST NOT rename an identifier, drop or add an `as`, or
  reorder operands, labelled arguments, field initializers, or dict pairs. A
  name-case convention is a diagnostic, never a reason to rename.
- Source the parser recovered from ambiguously is kept byte for byte. The
  formatter does not repair by guessing.
- A file that is not valid UTF-8 is `@syntax.invalidEncoding` and plans no
  edit: `changed` is `false` and `text` is `null`. It is never decoded
  lossily.
- A captured module is formatted with a semantic check of the candidate text
  in place of the captured bytes. A file that is not a module is formatted
  by syntax alone; with `--write` such a file is published as a syntax-only
  destination of [Transactional edit plans](#transactional-edit-plans): it
  enters no snapshot and changes no revision. Whether a formatted file voids
  an approval is decided by the pinned set alone: a syntax-only file is in no
  pinned set and voids nothing, while a project file or a module an approval
  pins is, so `fmt --write` that changes its bytes carries the approvals it
  voids and why in `voids`, as a plan does, and is refused under a pin of
  one. `complete` is `false` exactly when the plan of the write is: where
  the state before had no snapshot no approval is read, `voids` is empty,
  and `complete` says that it could not be decided. When checking is
  unavailable, or a module of the snapshot
  is over the source nesting limit, formatting proceeds from exact syntax
  facts; no incomplete fact authorizes a semantic edit.

### Tests and selection

A test selector is one atom: the test module's atom followed by the test's
name as a string part, `@tests.math."adds one"`. Its parts before the string
are words and the first is `tests`. A malformed selector is invalid input
(exit 2, no diagnostics). The same atom names the test as a
[query subject](#workspace-queries) and in every document that prints a
selector.

1. Tests are discovered in canonical module order, then declaration order.
   With no selector, a missing or empty test root is an empty passing suite.
2. Project, source-graph, and required parse errors, and a document over the
   [source nesting](#program-arguments-execution-and-evaluation) limit, are
   reported first, with zero counts and no items. Without a selector every
   test module is parsed; with one, its module is.
3. A selector that then names no module or no test is invalid input.
4. Every selected test is checked before any runs. An ordinary error in the
   selection invalidates all of it: every item is `@test.invalid` and none
   runs. Warnings do not block.
5. A valid construct the tool does not support marks `@test.unavailable`
   only the items whose declarations reach it. The others may run.
6. Each test runs in a fresh fake world with its declared ceiling and no
   real grant.

| Item result | Meaning |
| --- | --- |
| `@test.passed` | the body completed with no failed assertion |
| `@test.assertionFailed` | an assertion was false, or an operand could not be observed |
| `@test.trap` | a toolchain defect trap |
| `@test.invalid` | the selection had static errors, or the test's `TestWorld.directory` fixture conflicts, `@test.conflictingFixture` |
| `@test.unavailable` | the item needs an unsupported construct |
| `@test.exhausted` | the item exhausted its memory, the host event `@runtime.memoryExhausted`, or its work limit, `@tool.limitExceeded` naming `testReductions` |

`selected` counts selected items, `passed` only `@test.passed`, and `failed` is
their difference. An item that ended unknown or exhausted is never counted as
passed, and the other items keep their results. When items differ, the suite
result follows this precedence: trap, operational exhaustion, unavailable, test
failed, ok; a test whose fixture conflicts counts as failed. A diagnostic
appears once in the envelope. Every error is attributed to every item of an
invalid selection; an item's ending diagnostic (its `@tool.unavailable`, its
`@test.conflictingFixture`, its trap, its exhaustion, or its observation
error) is attributed to that item; a warning is attributed to no item. An item
keeps the audit events it completed before a later failure.

## Machine contracts

### Versioned envelope and results

The contracts of this chapter use JSON Schema major version 2, with
identifiers `urn:vibra:schema:v2:<documentKind>`, every part of an
identifier a camelCase word with no hyphen, such as
`urn:vibra:schema:v2:commandResult`. A producer MUST validate
every document it emits against its published schema, including rules that
relate fields.

JSON is the only place `null` appears: it is the **JSON projection** of an
absent optional field of a VIBON document, and of an unavailable fact.
Every VIBON document a response carries is embedded as its canonical text.
A code, whether a diagnostic code of the registry, a `@command.*` result,
or a `@test.*` result, is spelled in JSON as its full atom text, `@`
included: an observation error carries `"@tool.unsupportedValue"`, never
`"unsupportedValue"`.
Every structured response is a closed object with these fields:

```json
{
  "schemaVersion": 2,
  "toolVersion": "version",
  "command": "check",
  "workspaceRevision": "sha256:...",
  "status": "passed",
  "result": "@command.ok",
  "diagnostics": [],
  "limits": {"profile": "id", "reached": [], "complete": true},
  "approvals": [],
  "payload": {}
}
```

- `workspaceRevision` is `null` only when no snapshot was taken (help,
  `reference`, a command-line error, failed discovery, a capture that
  failed, or a package another vibra command holds) and for invalid input.
  It is never invented: a revision of the inputs a failed capture did read
  would name less than the tree, so none is stated, and an expected
  revision given against such a tree matches nothing.
- `status` is `passed`, `refuted`, `unknown`, or `unsupported`. It describes
  the observation requested. Passing sampled tests is `passed` for that run,
  not a universal claim about the program. The result fixes it, as the table
  below states, with two exceptions: a reached limit and a bare guard that
  is not established make it `unknown`.
- `command` is the words that select the command, joined by one space:
  `check`, `project init`, `edit imports`. An operand is never part of it,
  so `project add target` has the name `project add`.
- `limits.profile` names the published limit profile, with its units, defaults,
  and engine version. `reached` lists the names of the limits reached, in order:
  `"memory"` for the memory limit, and `"sourceNesting"`,
  `"compileTimeReductions"`, `"evalReductions"`, `"testReductions"`,
  `"proofDerivations"`, `"nativeBuildSize"`, and `"outputBytes"` for the limits of
  [Program arguments, execution and evaluation](#program-arguments-execution-and-evaluation).
  The [feedback budget](#diagnostic-feedback) adds `"feedbackGuardFolds"` for a deferred predicate.
  `complete` is `false` after truncation or exhaustion.
- `approvals` lists `{target, identity, state, causes}` for every approval
  document the checked snapshot holds, `state` one of `@current`, `@stale`,
  `@unchecked`, and `causes` the list of every voiding cause that is
  independently known, each `{kind, subject}` with `kind` one of `@file`,
  `@binding`, `@claim`, `@selection`, `@toolchain`, in that order, empty for
  a current approval. A cause the captured bytes decide (a pinned file, a
  binding, the selection, the toolchain) is known whatever was checked, so
  it makes the approval `@stale` under a partial check and under a
  syntax-only `fmt` alike; `@unchecked` is stated only when no cause is
  known and the one undecided cause, the entry's claim, needs a check that
  was not run. A check that ran and left the entry with no claim makes the
  approval `@stale` with a `@claim` cause. The list is a statement of fact
  and raises no diagnostic; it is empty when no approval exists or no
  snapshot was taken. It describes the snapshot `workspaceRevision` names,
  the one the command read first, which for a mutating command is the tree
  before the write, whose effect on the approvals is its plan's `voids` and
  whose resulting tree is `resultingRevision`; a command that ran a check
  of that snapshot for its own answer, every `edit` with and without
  `--write` that staged its plan among them, states each claim as the check
  decided it, as `check` does, and none runs a check only to state them.
  For `run`, it describes the snapshot the run started
  from; what the program then wrote under its grants is the program's
  authority.
- When output would exceed its limit, `outputBytes`, the tool emits the
  exhausted envelope instead: the envelope with status `unknown`,
  `complete: false`, and the command's exhausted payload, in which every
  list is empty, every string from the program or the source is empty or
  `null`, and the fields that state what was committed (`applied`,
  `resultingRevision`, `written`, `durable`, `path`) are kept. It loses no
  limit and no result: `limits.reached` lists every limit the command
  reached, in its order, then `outputBytes`, each with its diagnostic (a
  `@tool.limitExceeded`, or the `@runtime.memoryExhausted` of the memory
  limit), and the result is the greater, in the order of the result table,
  of the command's own result and `@command.diagnostics`, so a command
  that would have been `@command.ok` is `@command.diagnostics`, and the
  exit code follows the result. A mutating command renders the largest result
  its write can end with before its first move, so an exhausted envelope
  never states a write whose report it could not return and is never
  emitted after a move: its `applied` and `written` are `false` and nothing
  was written. It never emits truncated JSON and never silently omits facts.

| Result | Exit | Status | Meaning |
| --- | --- | --- | --- |
| `@command.ok` | 0 | `passed` | the requested operation completed and succeeded |
| `@command.diagnostics` | 1 | `refuted`, or `unknown` when a limit or an unproved obligation leaves the verdict open | static diagnostics prevent admission, or a mutating command was refused before its first move, or its written result has errors |
| `@command.testFailed` | 1 | `refuted` | at least one selected test failed |
| `@command.invalidInput` | 2 | `unknown` | invalid command, selector, or typed input |
| `@command.operationalFailure` | 3 | `unknown` | tool, host, or startup failure, or memory exhaustion |
| `@command.unavailable` | 4 | `unsupported` | a known operation outside the supported profile |
| `@command.trap` | 5 | `unknown` | a registered toolchain or runtime defect |
| `@command.programFailed` | 6 | `unknown` | the program returned a non-zero `ExitCode` |

Publication of build products has its own [result rules](#build-results).
It does not mutate workspace inputs. A mutating command's outcome is
one of these. The field `written`, per document,
states the commit and the result states the verdict. `fmt` and `approve`
write one document and carry `written` beside `path`; an edit plan carries
`written` in each entry of `documents`, and its `applied` is `true` exactly
when every document is written and the command was not refused:

| Outcome | Result | Exit | Status | Documents `written` |
| --- | --- | --- | --- | --- |
| written, with warnings only or none | `@command.ok` | 0 | `passed` | every one; `applied: true` |
| written, with resulting errors | `@command.diagnostics` | 1 | `refuted` | every one; `applied: true` |
| refused before the first move: `@tool.stalePlan`, `@tool.actionDenied`, `@tool.invalidPlan`, `@project.staleApproval`, a syntax rejection of the text | `@command.diagnostics` | 1 | `refuted` | none |
| the largest result the write can end with would exceed `outputBytes`, for a preview as for the write: nothing written | `@command.diagnostics` | 1 | `unknown` | none |
| a package another vibra command holds; a failure before the first move | `@command.operationalFailure` | 3 | `unknown` | none |
| a move that failed after another succeeded | `@command.operationalFailure` | 3 | `unknown` | those before the failure, as `documents[].written` says; `applied: false`; the report describes the plan and not the tree |
| a directory flush that failed after a move, or a destination that does not name the staged object after its rename | `@command.operationalFailure` | 3 | `unknown` | every document moved so far; the one whose flush failed `durable: false`; `applied` as `written` derives it |
| every document moved and flushed, and the tree read again after the last move not the plan's result: changed behind the tool after the replay | `@command.operationalFailure` | 3 | `unknown` | every one, as the moves and flushes left them; `applied` as `written` derives it; `complete: false`; `resultingRevision` the tree's; `@tool.stalePlan` naming both revisions |
| an ill-formed operand or subject | `@command.invalidInput` | 2 | `unknown` | none |

- A bare guard that is disproved has status `refuted`; one that is not
  established has status `unknown`. Both prevent admission.
- **Exit code of a program.** `run` records the program's value in
  `programResult` and `applicationCode`, and maps any non-zero code to
  `@command.programFailed`, exit 6. A built executable returns the code
  itself. A non-zero code is not a trap, a diagnostic, or a startup failure.
  After a startup failure `programResult` is `null`.
- **Streams.** In JSON format the tool writes exactly one envelope to
  standard output and its logs to standard error. `run` captures the
  program's output into the payload; bytes that are not UTF-8 show as U+FFFD
  there, and the audit trace keeps the exact bytes. In human format the
  program's bytes go straight through, and diagnostics and the tool's logs
  go to standard error.
- **Invalid input.** The response has the recognized command name, or an
  empty one, a `null` `workspaceRevision`, no diagnostic, and the empty
  payload, whether the fault is found before or after a snapshot.

### Command payloads

Each payload is a closed object. A field described as optional is a required
field that may be `null`. `SpanDocument` and `DiagnosticDocument` are defined
in the
[diagnostics chapter](07-diagnostics-and-conformance.md#diagnostic-documents-and-spans).

| Command | Payload fields |
| --- | --- |
| `help` | `usage`: string; `capabilities`: `CommandCapability[]` |
| `project init` | `workspace`: string; `created`: string[] |
| `project inspect` | `project`: VIBON text or null; `targets`: `TargetSummary[]`; `dependencies`: `DependencySummary[]` |
| `fmt` | `path`: string; `changed`: boolean; `written`: boolean, the one commit indicator of every mutating command, per document: true once the document's move returned; `durable` is true once its directory's flush after the move returned; `durable`: boolean; `text`: string or null; `voids`: `Voided[]`; `complete`: boolean, `false` exactly when the plan of the write is |
| `check` | `accepted`: boolean; `obligations`: `ObligationRecord[]` |
| `lint` | `accepted`: boolean, the verdict of the result the command wrote or previewed; `plan`: `EditPlan` or null; `applied`: boolean, as for `edit`; `resultingRevision`: digest or null |
| `query` | `subject`: string; `resolvedKind`: one of `position`, `entity`, `slot`, `diagnosticCode`, `workspace`, or null; `identity`: `Identity` or null; `metadata`: object; `expansions`: object |
| `reference` | `kind`: string; `format`: one of `@vibon`, `@json`, `@markdown`; `text`: string |
| `eval` | `subject`: `Identity` or null; `value`: canonical VIBON text or null; `observationError`: `ObservationError` or null |
| `run` | `target`: atom string; `programResult`: canonical value text or null; `applicationCode`: integer 0–255 or null; `stdout`: string; `stderr`: string; `auditTrace`: `AuditEvent[]`, the events of phase `@entry`; `drivers`: `{provider, version}[]`; `policies`: object from policy hash to the canonical text of the normalized `@scopePolicy.v1` document; `startup`: `StartupRecord`; `trap`: `TrapRecord` or null |
| `approve` | `target`: atom string; `entry`: `Identity`; `claim`: digest; `bindings`: `PresentedBinding[]`; `designLimits`: `{atom, sentence}[]`; `codeUnderRepair`: atom string list, the units whose modules an approval does not pin; `previous`: `{state, identity}` or null, the approval the snapshot holds for the target, `state` one of `@current`, `@stale`; `approval`: `{state, identity}`, the document the command computes, `state` `@current` when that document is the one installed and `@none` otherwise; `written`: boolean; `durable`: boolean; `path`: confined path or null |
| `test` | `selected`, `passed`, `failed`: non-negative integers; `tests`: `TestItem[]`; `approvals`: `{target, identity, state, selection}[]`, `selection` one of `@equal`, `@covers`, `@part`, `@other` |
| `build` | `target`: atom string; `triple`: string; `executable`: confined path or null; `manifest`: canonical build VIBON text or null; `semanticIdentity`: digest or null; `artifactIdentity`: digest or null |
| `project add`, `project remove`, every `edit` | `plan`: `EditPlan` or null; `applied`: boolean, true exactly when every document of the plan is `written` and the command was not refused, so a plan with no document that was not refused is applied, in a preview as with `--write`; `resultingRevision`: digest or null, the revision of the tree a write produced, `null` when that tree has no snapshot, and for a plan with no document that was not refused the snapshot's |
| `project sync` | `dependencies`: `DependencySummary[]`; `lock`: confined path or null; `written`: boolean |

| Record | Fields |
| --- | --- |
| `CommandCapability` | one per line of the command surface, in its order: `command`, the command name; `operations`: string[], the [case operations](07-diagnostics-and-conformance.md#case-operations-and-inputs) whose observation a supported command produces, and its own name for `help` and `reference`; `profiles`: string[], the profiles of those operations in the [profile table](07-diagnostics-and-conformance.md#conformance-profiles), and `toolingV2`, whose CLI contract covers them, for `help` and `reference`; `supported`: boolean; `schemaIds`: exact published identifiers of the documents it emits. The three lists are empty for an unsupported command |
| `Voided` | one approval current for the snapshot before that a write voids, as an edit plan's `voids` lists it: `target`: atom string, the approved target; `identity`: digest, the approval document's identity; `causes`: `{kind, subject}[]`, every independently known voiding cause, the one list of causes an approval's state uses: `kind` one of `@file`, `@binding`, `@claim`, `@selection`, `@toolchain`, in that order, and the file, the leaf, the entry, a selector of the approval that names no declared test, or the toolchain digest as `subject` |
| `TargetSummary` | `name`; `kind`; `root`; `entry` (nullable); `bindingStatus`: `exact`, `recovered`, or `unavailable` |
| `DependencySummary` | `name`, the dependency's key, which is the name of the library it binds; `kind`; `source`; `status`: `captured`, `verified`, `unavailable`, or `refuted`; `identity` (nullable) |
| `TestItem` | `name`, the selector, an atom; `result`, the `@test.*` atom; `failure` (nullable); `trap` (nullable); `auditTrace`: `AuditEvent[]`, the test's events in completion order, each a `@host` event of phase `@entry`, since a test completes only host calls under its own world and has no startup; `diagnostics`: string[], the codes of the envelope's diagnostics attributed to the item; `status`, that of the command result the item's result corresponds to: `passed` for `@test.passed`, `refuted` for `@test.assertionFailed` and `@test.invalid`, `unknown` for `@test.trap` and `@test.exhausted`, and `unsupported` for `@test.unavailable` |
| `TestItem.failure` | `kind`: `assertion` or `observation`; `assertion`, `expected`, `actual`: canonical text or null; `primarySpan`: `SpanDocument`; `observationError`: null for an assertion |
| `TrapRecord` | `trapCode`; `origin`: the `SpanDocument` of the trapping operation's [source origin](06-runtime.md#audit-trace), or null |
| `ObservationError` | `code`: `"@tool.unsupportedValue"`, the observation error; `type`: the canonical `@type.v2` text of the operand's type, or null; `origin`: the `SpanDocument` of the observed expression's source origin, or null |
| `StartupRecord` | `status`: `notStarted`, `acquired`, or `failed`; `bindings`; `auditTrace`: `AuditEvent[]`, the `@startup` events and the `@host` events of phase `@startup`; `failure`: null or `{binding, code, origin}`, where `origin` is the `SpanDocument` of the leaf's recipe in the project document and `code` is `@grant.requiredUnavailable` for a refused required leaf and `@grant.acquisitionFailed` for a failed acquisition; `null` with the status `failed` when a [fault of the broker](06-runtime.md#entry-outcome), a defect trap or memory exhaustion, ended startup, which no leaf stopped |
| `StartupRecord.bindings[]` | one per processed leaf, in processing order: `name`; `recipeIdentity`: `sha256:` and the SHA-256 of `vibraRecipeIdentityV2`, a zero byte, and the canonical bytes of the recipe with its policy normalized, in which `after` keeps its written order, so two recipes that differ only in that order have different identities; `providerIdentity`: `{provider, version}`; `status`: `refused` or `failed`, two outcomes of the [startup order](04-programs-and-packages.md#startup-order), or `released` for an acquired leaf, since every acquired binding of a finished command is released; `acquired` is the status inside the `@startup` event, which is appended before release; `grantProjection` (nullable) |

`PresentedBinding`, one leaf of an `approve` payload, which lists them in
the [startup order](04-programs-and-packages.md#startup-order): data about
the leaf's recipe, read from the project file alone, as a grant projection
is data about a grant. Its fields, in this order:

| Field | Type | Meaning |
| --- | --- | --- |
| `leaf` | atom string | the leaf |
| `operationInterface` | `{path, seed}` | the operation interface the leaf's grant permits, as an entity reference record |
| `provider` | atom string | the recipe's provider |
| `resource` | string | the canonical VIBON text of the recipe's resource record |
| `source` | atom string or null | the leaf whose grant performs the startup read that chooses the resource; null for a resource not read from the process |
| `policy` | string | the hash of the normalized policy, or `""` for none, as a grant projection's `policy` |
| `terms` | string or null | the policy in plain terms: the canonical text of the normalized `@scopePolicy.v1` document, as `run`'s `policies` holds it; null for none |
| `limits` | `{invocations, inputBytes, outputBytes}` or null | the recipe's limits, each null when unset, as a grant projection's `limits`; null when none is set |
| `after` | atom string list | the leaves acquired before this one, as written |

A summary never executes an acquisition. A grant projection is data that
describes a grant; it cannot be turned back into one, and its schema and
`AuditEvent` belong to the [runtime chapter](06-runtime.md#audit-trace). A
function, a plan, or a grant is never encoded by inventing a string for it.
A failed command keeps the startup events that completed. The events of a
run are split by phase, so no event is in both `startup.auditTrace` and the
payload's `auditTrace`; `drivers` and `policies` are those of the run's
`@auditTrace.v2` document, so every projection's `policy` hash is a key of
`policies`.

Beside a refused hold, whose answer
[Transactional edit plans](#transactional-edit-plans) states under
"Coordination", two endings of `run` carry the empty payload `{}` instead of
a `run` payload. A run whose project could not be captured selected no
target: it
answers `@command.diagnostics` with the capture's diagnostics. A run whose
outcome the payload cannot state, because its trace holds an event of a
kind that has no JSON projection or a binding is still `acquired` after the
run, is a toolchain defect: it fails closed as `@command.trap` with the
run's diagnostics, adding none of its own, and in the human format one line
on standard error says so. A toolchain defect found after the check and
before startup, such as an entry that is not lowered or a leaf with no
host interface, or a value returned by the entry that is no `ExitCode`, is
`@command.trap` with a `run` payload: its diagnostic and its trap record are
`@runtime.invalidCheckedProgram` with no origin.

A human test report keeps selectors and result atoms, prints each item that
did not pass with its diagnostic, failure, or trap, and ends with the
passed, failed, and selected counts. Its exact wording is not a contract.

**Reference documents.** The `text` of a `reference` payload is one document
of its kind, computed from the toolchain's tables at the call. `schemas` is
one JSON object from each published schema identifier to that schema, as
the toolchain embeds it. `card` is Markdown. `grammar`, `diagnostics`,
`commands`, and `examples` are canonical VIBON laid out by the formatter's
rules and ended with one LF, each a record with these fields, in this
order.

`@referenceGrammar.v2`, the `grammar` document:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@referenceGrammar.v2` | required |
| `reservedWords` | list of `Str` | every reserved word of the source grammar |
| `constructs` | list of `{opener: Str closer: Str}` | each opener keyword with its typed closer |
| `sections` | list of `Str` | the section keywords in canonical order |
| `admissibleSections` | list of `{kind: Str sections: list of Str}` | each declaration kind with the sections it admits, in canonical order; `lambda` and `procLambda` use the protocol tags `anonFn` and `anonProc` |
| `tagSets` | list of `{section: Str tags: list of atoms}` | each section whose operand is a tag, with its closed tag set |
| `typeHeads` | list of `Str` | the reserved type heads |
| `expressionWords` | list of `Str` | the reserved words that are ordinary tokens of an expression |

`@referenceDiagnostics.v2`, the `diagnostics` document:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@referenceDiagnostics.v2` | required |
| `diagnostics` | list of `{code: atom level: atom domain: Str summary: Str fixCapability: atom}` | one record per code of the registry, in registry order: its code, its level `@error` or `@warning`, its domain, its summary, and its fix capability `@safe` or `@none`, the record a query of the code answers |

`@referenceCommands.v2`, the `commands` document:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@referenceCommands.v2` | required |
| `commands` | list of `{command: Str operations: list of Str profiles: list of Str supported: Bool schemaIds: list of Str}` | one `CommandCapability` per line of the command surface, in its order, as `help` answers it |
`@referenceExamples.v2`, the `examples` document:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@referenceExamples.v2` | required |
| `examples` | list of `{path: Str verdict: atom codes: list of atoms source: Str}` | one record per checked example, in the order of the toolchain's table: its path among the examples, its registered verdict `@accepted`, `@refuted`, `@unknown`, or `@unsupported`, the codes of every diagnostic its check reports, in order, and its source, checked as the one module of a one-module library workspace |

### Snapshot, claim and witness identity

**Workspace revision.** `workspaceRevision` is `sha256:` and 64 lower-case
hexadecimal digits. It hashes captured input bytes, never timestamps or
absolute paths, and deliberately not canonical bytes: an edit that changes
only a comment or a spelling is a new revision. The hashed bytes are, in
order:

1. the ASCII text `vibraWorkspaceRevisionV2`;
2. one zero byte;
3. the number of records, as a big-endian 64-bit integer;
4. the records, sorted by the UTF-8 bytes of `(kind, sourceId)`.

A record is three byte strings, each preceded by its length as a big-endian
64-bit integer: the kind, the project-relative source identifier, and the
exact input bytes. The kinds are `project`, `lock`, `policy`, `approval`,
`source`, `dependency`, and `toolchain`. The single `toolchain` record has
the identifier `@toolchain` and holds canonical VIBON naming the exact
grammar, checker, standard library, driver, and policy profile identities.
Every admitted input contributes a record; an absent optional file
contributes none. Identifiers are unique within a kind.

A query answers from one captured revision. It never rereads the disk and
never mixes revisions. Configuration that exists only at run time is
recorded in startup evidence, not in the snapshot.

Test vector (raw bytes, no trailing newline): `project/project.vibon` holds
`project`; `source/src/main.vib` holds
`fn f {} answer: Str do return "ok" endfn`; `toolchain/@toolchain`
holds `toolchain`. The revision is
`sha256:36e700404d77769a9940f0df3587732b4443018678575618dd041da1afcfb7ff`.
The vector tests the framing only; its contents are not a valid project.
Host tests MUST cover it and an edit of equal length.

The `toolchain` record is a `@toolchain.v2` document:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@toolchain.v2` | required |
| `version` | `Str` | the toolchain release |
| `grammar` | `Str` | the source and VIBON grammar identity |
| `checker` | `Str` | the checker identity |
| `stdlib` | `Str` | `sha256:` and the SHA-256 of the canonical bytes of the embedded [`@stdlibManifest.v2`](04-programs-and-packages.md#the-standard-library) |
| `drivers` | `Str` | the driver set identity |
| `policy` | `Str` | the policy profile identity |
| `registry` | record `major: U32`, `minor: U32` | the host registry the toolchain implements |

```vibon
{
  format = @toolchain.v2
  version = "0.0.3"
  grammar = "sourceV2"
  checker = "staticV2"
  stdlib = "sha256:2d889f161507c96df825a62b37385cb1e4791aa628778a77454880941a8588aa"
  drivers = "systemV2"
  policy = "scopePolicyV1"
  registry = {major = 2u32 minor = 0u32}
}
```

Every snapshot has exactly one `toolchain` record, whose bytes are the
canonical bytes of this document, so a revision changes with the toolchain
and with its embedded library even when no project byte changes. Every
field but `stdlib` is a name fixed by the toolchain release: those of the
example are the names of the release `0.0.3`. A toolchain's `stdlib` is the
digest of the manifest it embeds, so it changes with every change to the
embedded library; the `stdlib` value of the example is an example digest,
not that of any particular build. A revision written in an expected
observation, such as the `revision` of an audit trace, is computed with
this record.

**Claim and witness.** Each declaration but a module has two further hashes,
each `sha256:` and 64 lower-case hexadecimal digits of the SHA-256 of a
framing text, one zero byte, and the canonical bytes of a record. A module is
a declaration kind and has neither a claim nor a witness.

| Identity | Framing text | Record | Covers |
| --- | --- | --- | --- |
| claim | `vibraClaimIdentityV2` | `@claim.v2` | public signatures with their binders and bounds, labelled defaults, nominal anchors, representations and their visibility, the declaration order of a type's fields and cases, the claims of its members, guard predicates and consequences, implementations with their choices, and the approved bindings and policies of every target the declaration is the entry of |
| witness | `vibraWitnessIdentityV2` | `@witness.v2` | the checked bodies of one recursive group and the witnesses of everything they resolve to |

An identity exists exactly when every field of its record is decided: a
claim has none when the checker recovered from an error in the
declaration's header, in a member's header, or in a declaration its
signature needs, and a witness has none when it recovered from an error in
a member's body or a dependency has no witness. The checker recovers from an
error when, reporting it, it drops, replaces, or retypes something written,
or leaves it uncomputed, whatever the error's code: `@tool.unavailable` at a
form this checker does not support is such an error. An error reported while
every fact at its site is recorded as written removes no identity: a repeated
root, a missing required import, and what the review of checked guards and
constant constructions finds, a proof that fails or reaches a limit, a guard
outside the certified fragment, a pattern a construction may not match, or a
lost obligation. Nor does an error that no field is computed from, so a sound
declaration keeps both beside an error elsewhere.

A `@claim.v2` record has these fields, in this order:

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@claim.v2` | required |
| `declaration` | `Str` | the declaration's identity |
| `kind` | atom | a declaration kind atom of the [type chapter](02-type-system.md#declared-types) |
| `access` | atom | `@public` or `@private` |
| `representationAccess` | optional atom | `@public` or `@private`, for a type: the access of its representation |
| `signature` | optional [signature record](06-runtime.md#open-signatures) | for a callable, a type, an interface, or a module value: its binders with their bounds, its receiver slot, and its type when it has one |
| `order` | optional list of `Str` | for a type, the names of the fields of the record written after `=`, or of its cases, in declaration order, empty for any other body; for a case, the names of its fields in declaration order, empty for a nullary or positional case; absent for every other declaration |
| `defaults` | dict from `Str` label to `Str` | the canonical source text of the constant default of each labelled parameter; written even when empty |
| `guards` | list of `{kind: Atom predicate: Str consequence: Str}` in written order | `consequence` optional; `kind` one of `@requires`, `@ensures`, `@where`; each text the canonical source of the expression |
| `implementations` | list of [implementation records](06-runtime.md#open-signatures) | every implementation written in the declaration, sorted by the canonical bytes of `contract`, then of `receiver` |
| `members` | optional list of `{name: Str claim: Str}` sorted by the UTF-8 bytes of `name` | present for a declaration that has members: for an interface one entry per abstract member, default member, and associated type; for a type one entry per case and per `fn` and `proc` member; `claim` the member's claim identity, which determines its kind, access, signature, defaults, and guards; a member with no claim leaves its owner with none |
| `targets` | list of target facts sorted by `target` | one per binary target whose `entry` is this declaration; written even when empty |

Two declarations that a client can tell apart without reading a body have
different claims. A declared type's declaration order fixes its discriminants,
rendering, and comparison order, so `order` states it while the signature record
states the fields in canonical name order. An owner's claim holds each member's
claim identity, so it changes whenever a member's claim does, a member's default
included; no member's claim reads its owner's. A bound is written on its binder,
so the order of `where` entries is in no claim and the order of the header's
type parameters is. A result's name is in no claim: no caller can name it, so a
claim is the same under its renaming, as under the renaming of a positional
parameter; a guard that names it is canonical text in `guards`, so a rename
changes a claim exactly when a guard says so. A test performs its row and the
runner calls it, so its claim describes it as a procedure: `signature` is
`{binders: [] typeInfo: {kind: @proc parameters: P labels: [=] result: @void
effects: R}}`, where `P` is `[]`, or the type `@std.test.TestWorld` when the parameter vector
is written, and `R` is the written row, the empty row when `performs` is
omitted; `defaults` is `[=]` and `guards` is empty.

A **target fact** is `{target: Atom effects: E bindings: B}`: the target's
name; its admission ceiling `E`, a list of entity reference records sorted
by `path`; and `B`, a list of `{leaf: Atom recipe: Str}` sorted by the
UTF-8 bytes of the leaf's spelling, where `recipe` is the recipe identity
of [Command payloads](#command-payloads). The recipe identity covers the
provider, the resource, the normalized policy, the limits, and `after`, so
changing what a target binds or permits changes its entry's claim.

A `@witness.v2` record covers one **recursive group**: a maximal set of
declarations each of whose bodies reaches every other through resolved
references. A declaration that is not recursive is a group of one. The
group is hashed as one unit, so no witness depends on itself, and every
member has the group's witness identity.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@witness.v2` | required |
| `members` | list of `{path: Atom declaration: Str body: Str uses: (List {token: U64 declaration: Str}) choices: (List {site: U64 kind: Atom declaration: Str instantiation: Str})}` sorted by the UTF-8 bytes of the spelling of `path` | every member, by name: its canonical path, its identity, the canonical source text of the whole declaration, one `uses` entry per name token of that text that resolution binds, in token order, with the token's ordinal in the text and the identity it binds to, and one `choices` entry per site where the checker chose what the source does not spell, with the site's ordinal, the edge kind (`@implementationMember`, `@defaultMember`, `@conformance`, `@generatedMember`), the chosen identity, and the canonical text of the receiver and type arguments of the choice |
| `dependencies` | list of `{declaration: Str witness: Str}` sorted by `declaration` | one per declaration outside the group that a use or a choice of a member names, with the witness identity of that declaration's own group |

An `impl` block is no declaration (the
[type chapter](02-type-system.md#declared-types)), but it has an identity
hashed the same way and a witness record of its own, at the path of its
owner, the word `impl`, and the canonical text of its target as a string
part: `@app.model.User.impl."Printable"`. A path that resolution
binds as a whole to one declaration, such as `Str.length`, is one `uses`
entry, at the path's first token. A workspace with a module that has no
canonical text has no witness.

A dependency is pinned by its witness, so a change to the body of anything
a declaration resolves to, however far, changes the declaration's witness.
The groups form an acyclic graph, because a cycle of references is one
group. Equal witness implies an equal resolved program: the record carries
which token binds to which identity and which choice was made at which site,
so a change of meaning that leaves the text and the set of dependencies
unchanged still changes the witness.

Test vectors. Both hash the record's canonical bytes: one line, with no
trailing newline. The records are shown laid out for reading. The vectors
test the framing and the serialization only; their identities are
placeholders and their lists are not those of a real program. The claim
record below has 457 canonical bytes and hashes to
`sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d`:

```vibon
{
  format = @claim.v2
  declaration = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
  kind = @proc
  access = @public
  signature = {
    binders = []
    typeInfo = {
      kind = @proc
      parameters = []
      labels = [=]
      result = {
        kind = @declared
        path = @std.process.ExitCode
        seed = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
        arguments = []
      }
      effects = {roots = []}
    }
  }
  defaults = [=]
  guards = []
  implementations = []
  targets = []
}
```

Its canonical bytes begin `{format = @claim.v2 declaration = "sha256:213e`
and end `implementations = [] targets = []}`. The witness record below has
259 canonical bytes and hashes to
`sha256:b8bedac7c2ae9d70c407e2fc19208173263fa783d5388ab1713ccd211acd3194`:

```vibon
{
  format = @witness.v2
  members = [
    {
      path = @hello.main.main
      declaration = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      body = "proc main {} code: ExitCode do return (ExitCode 0u8) endproc"
      uses = []
      choices = []
    }
  ]
  dependencies = []
}
```

An approval is one `@approval.v2` document per target at
`approvals/<target>.vibon`, written by `approve --write` and read by every
command that takes a snapshot. It pins the entry's claim and bindings, the
selection, the toolchain, and the **pinned set**: by source kind, every
`project`, `dependency`, and `lock` record the snapshot read and every
`source` record of `@tests` and of a dependency unit; never a `source`
record of the project's own targets, which are the code under repair
(pinning every body would make repair impossible; a helper that lives in
one of those targets is code under repair and is not protected even when a
test imports it, so evidence belongs in `@tests` or in a dependency); never
an `approval` record; never the `toolchain` record, which the `toolchain`
field covers. A lock is pinned exactly when the snapshot reads one. An
approval is stale when anything it pins changes, which every command states
as a fact in its `approvals` list with every cause that is independently
known (a changed binding as cause `@binding`); a stale approval refuses
nothing by itself. The pin a caller gives with `--expect-approval` is the
boundary: it refuses as `@project.staleApproval` (a changed binding as
`@grant.invalidBinding`, one diagnostic whatever the causes), decided on
the snapshot the command read first, before the plan, with every other
precondition that does not hold, and a mutating command whose result
would void it as `@tool.actionDenied`. Changing a guard, a consequence, a
test, or an implementation's choice is never a witness-only change. An
edit's plan says which approvals its result voids and why, against which
approved identity.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@approval.v2` | required |
| `target` | atom | the approved target |
| `entry` | `Str` | the entry's declaration identity |
| `claim` | `Str` | the entry's claim identity |
| `bindings` | list of `{leaf: Atom recipe: Str}` sorted by the UTF-8 bytes of `leaf` | the recipe identity of every leaf |
| `files` | list of `{sourceId: Str digest: Str}` sorted by `sourceId` | the pinned set: every `project`, `dependency`, and `lock` record the snapshot read, and every `source` record of `@tests` and of a dependency unit; `digest` is `sha256:` and the SHA-256 of the file's exact bytes |
| `selection` | list of `Atom` sorted by canonical text | the acceptance selection, as test selectors |
| `toolchain` | `Str` | `sha256:` and the SHA-256 of the canonical bytes of the `@toolchain.v2` record |

The document's identity is `sha256:` and the SHA-256 of the file's bytes,
so a person computes it with any hashing tool. `approve --write` writes the
canonical bytes of the record, so for a document the tool wrote the two
agree; a document whose bytes are not canonical is an approval under its
file's hash, and no fault. The example is shape only; its identities and
digests are placeholders:

```vibon
{
  format = @approval.v2
  target = @hello
  entry = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
  claim = "sha256:cb751abac030a18afb8628a850b862ce120c4b3b75ff79fa05334a9e5430505d"
  bindings = [
    {
      leaf = @out
      recipe = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
  ]
  files = [
    {
      sourceId = "project.vibon"
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
    {
      sourceId = "tests/main.vib"
      digest = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
    }
  ]
  selection = [@tests.main."prints"]
  toolchain = "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
}
```

A declared type's identity follows the logical anchor of the
[type chapter](02-type-system.md#declared-types). Editing a body does not
change it. A rename or move changes it, and the edit preview says so.

## Workspace queries

`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined
source), `@workspace`, a registered diagnostic code, or an **atom that names
a slot**: each part is a key at the node the parts before it reached. A word
selects a child module (an existing one, or one to create, the words after
the last existing container being the path of the module to create and its
missing directories), a declaration or import of that name, a member, case,
or associated type, a field of a record value, or a member or choice
of an `impl` block. A callable's `signature` selects its complete parameter
vector and named result as one required slot. The quoted part `"="`
selects the mandatory right-hand side of a module binding or a type
declaration. For example, `@app.model.Shape."="` accepts `enum {dot: {}}`.
A clause word selects the section it introduces, and
`impl` the `impl` blocks of an owner; a string selects a test of a module
(`@tests.main."counts"`), an `impl` block by the canonical text of its
target (`@app.model.User.impl."Printable"`), or, as the first part, the
confined data document at that workspace path
(`@"project.vibon".targets.(@gate).effects`); a value in parentheses selects
a list entry by position, a record of a list keyed by `name` or a dict entry
by its key, or, after a part that selected several candidates, the candidate
at that position in source order. A part that selects nothing is invalid
input; one that selects several candidates with no ordinal after it is
`@tool.invalidPlan` with each candidate related. A present section's node is
its operand, the node `edit replace` takes: the payload's `nodeId` and the
span of its `source` are one span. An absent section has a place and no
node: its `nodeId` is `null`, and its `source` is the empty span of the
place where the section is written, with empty text. It returns compact
metadata by default.

| Option | Values, comma-separated |
| --- | --- |
| `--include` | `syntax`, `context`, `source`, `signature`, `type`, `effects`, `visibility`, `diagnostics`, `diagnostic`, `index` |
| `--expand` | `references`, `members`, `calls`, `applications`, `effectWitnesses`, `declarations` |

`calls` holds the edges that execute a function. `applications` also holds
constructions, projections, collection lookups, and the building of plans.
An application applies a declaration when its `callee` is that declaration,
its `dispatch.member` is, or its `dispatch.selected` is, so a call through an
interface applies the interface member whatever its selection, and a member of
an `impl` block exactly where a selection names it. At a member of an `impl`
block `calls` lists the applications whose selection chose it, and
`applications` every application that applies it; only a contract application
carries a dispatch, so the two lists are equal there. An application whose
selection is `closed` or `dynamic` applies the interface member alone and is
listed there with its selection stated, which is how a client finds the
executions no static fact names. It is the same as a function passed as a
value: `calls` never claims every execution. No application applies an `impl`
block or a choice, so at either both lists are empty. They hold the
applications of every body of the local package, the bodies of `impl` members
included, which the index states in the `facts` of each member's entry.

Query results are projections of the one checker's facts for one snapshot,
never a second computation. They report the grammar slot, visible locals and
imports, expected and observed types, whether the expected type was written,
constructors and fields, generic bounds, applicable operands, static
obligations, grant and driver summaries, diagnostics and fix capability, and
the revision. For a callable of unknown body the operation row is still
known exactly; which resource it holds may be unknown. Unknown never means
"no authority".

### Structural position and semantic envelope

A position query selects the smallest non-empty syntax node that contains
the offset. Its semantic fields are the facts of one node, the fact node:
the selected node when it carries a fact, else the innermost node of which
the selected node is a part of the syntax (the application for its
parentheses, the `match` for its `case` word); trivia is a part of no node.
The payload's `nodeId` names the fact node; the structural record describes
the selected node and states its span. At every subject that names a node,
the payload's `nodeId` and `context`'s `nodeId` are one: a position's fact
node, an entity's declaration, whose role and identity `context` holds, and
a slot's node.
The offset MUST be on a character boundary and may be the end of
the file. A zero-width recovery node at the offset wins; ties go to the
deepest node, then source order. An offset outside the source or inside a
character is rejected.

**Structural record** (`sourcePositionQuery`, version 2):
`schemaVersion`, `offset`, `sourceId`, `span`, `mode` (`source` or `data`),
`syntaxKind`, `category`, `status`, `permittedForms`, `permittedLabels`. The
categories are `module`, `declaration`, `type`, `pattern`, `expression`,
`declarationAttribute`, `effectRow`, `dataField`, `trivia`, and
`recovery`. `null` means unavailable; an empty array means known to be
empty. Structural facts do not imply the source checked.

**Semantic envelope** (`workspacePositionQuery`, version 2):
`schemaVersion`, `toolVersion`, `workspaceRevision`, `sourceId`, `offset`,
`nodeId`, `structural`, `role`, `context`, `identity`, `expectedType`,
`observedType`, `visibleLocals`, `visibleImports`, `declarationCandidates`,
`application`, `pattern`, `effects`, `obligations`.

In a query result the semantic fields are held by the members `--include`
names. `context` holds `nodeId`, `role`, `context`, `identity`,
`visibleLocals`, `visibleImports`, and `declarationCandidates`. `type`
holds `expectedType`, which is `{status, value, written}` with `written`
whether the expected type was written, and `observedType`. `signature`
holds `declaration`, `application`, `pattern`, and `obligations`.
`declaration` is the [signature record](06-runtime.md#open-signatures) of
the declaration the payload's `identity` names: the entity itself, or the
declaration a position or a slot lies in; it is `exact` with `null` where
there is no such declaration or it has no signature record, and
`unavailable` when the checker's types of that declaration are not known.
At a position, `application` and `pattern` are the node's facts and
`obligations` those whose span holds the node; at an entity or a slot,
`application` and `pattern` are `unavailable`, as at a node that is
neither, and `obligations` are those whose span lies in the subject's.
`effects` holds `effects`. A member has one shape for every kind of
subject.

- `nodeId` is `<sourceId>#<start>-<end>`. A consumer joins facts by
  `(workspaceRevision, sourceId, nodeId)`, never by spelling.
- Each semantic field is `{status, value}`. The status is `exact`,
  `recovered`, or `unavailable` (with a `null` value). A complete fact stays
  `exact` beside an unrelated broken module. An incomplete fact is
  `recovered`; it is not an exact lower bound. Statuses are ordered
  `exact < recovered < unavailable`, and a fact's status is the least upper
  bound of its own and of every fact it was computed from. The unit of
  dependence is the declaration: its own subtree and the signatures, never
  the bodies, of what it refers to.
- **Roles:** `@atomValue`, `@entityReference`, `@codeReference`,
  `@literal`, `@localBinding`, `@discard`, `@declaration`, `@application`,
  `@unknown`. A role comes from the grammar or schema slot, not from how the
  token looks: `@std.io` is an atom value in an expression and an entity
  reference in an import. A `performs` entry resolves a name to an
  interface. Name binding decides the role of a name, never typing. A
  binder (a `let` name, a parameter, a name a pattern binds, the name of
  a result binding, or a type parameter's name in a declaration's
  parameter list) is `@localBinding`, with the identity
  `binder:<sourceId>:<start>-<end>` of its own span, and a use that binds
  to a local or to a type parameter is `@localBinding` with that binder's
  identity. A use that binds to a declaration (a function, type,
  interface, constant, member, or variant), a `performs` entry included,
  is `@codeReference` with the declaration's identity, and a
  declaration's own name where it is declared is `@declaration`. `Self`
  in a type position is `@codeReference` to what it names: the interface
  in a member of the interface, the type in the type and in an `impl` the
  type holds, and in an `impl` an interface holds the type the block is
  for, as its target names it; a type with no declaration leaves the
  identity `unavailable`. In a `where` entry the parameter is a use of the
  type parameter it names and the bound a use of its interface. An
  associated type's name where its interface declares it is
  `@declaration`, and its bare name in a member of the interface or of an
  `impl` of it is `@codeReference` to that declaration. A name
  that binds to nothing is `@unknown`: its role is `exact` and its
  identity `unavailable`. `@entityReference` is an atom or a path in a slot
  that names an entity and not code, such as a `use` path. A project
  entry, driver, or policy reference resolves only because its typed data
  slot says so.
- **Contexts:** `module`, `initializer`, `function`, `proc`, `parameter`,
  `anonymousFunction`, `letValue`, `letElseFallback`, `returnOperand`,
  `branch`, `argument`, `result`, `contractPredicate`,
  `contractConsequence`, `trivia`, `recovery`. `result` is the context of a
  signature's result binding, as `parameter` is of a positional input.
- **Locals.** A `let` opens no nested scope. The visible locals at a
  position are every local binder a name written there may bind to, as
  name binding scopes it: the parameters of the enclosing callables, the
  names enclosing patterns bind, and the earlier successful `let`s of the
  same sequence, in the order of their binders' spans. An entry of
  `visibleLocals` is `{name, identity}`, the identity a use of that local
  has. A `let`'s own names are not visible in its initializer or its
  `else`. `_` has the discard role and no identity, definition,
  references, or rename.
- **Identities** are `{kind, canonical}`. A declaration uses its canonical
  logical identity. A local uses `binder:<sourceId>:<start>-<end>`, valid
  within one revision only. Lists of locals are in lexical order, imports in
  written order, and candidates in identity order. An entry of
  `visibleImports` is `{name, identity}`: the name the import binds and the
  identity of the module or declaration it names. The candidates are the
  identities of the declarations a name written at the position may bind
  to without a new import: the module's own top-level declarations, each
  declaration an import names, and the public top-level declarations of
  each module an import names. A private entity is not a candidate where
  it is not visible.

**Type document:** the JSON projection of the
[canonical type encoding](06-runtime.md#types). At a position inside an
open declaration it is the projection of the
[open type encoding](06-runtime.md#open-signatures), whose binder
references index the binders of the enclosing declaration's signature
record; there is no other spelling of a type parameter. A declared type is
referenced by its path and identity, never expanded; an interface value
carries its fixed `choices`; a callable carries its `labels` and, for a
`proc` or `intent`, its complete `effects`.

**Application fact:** `{kind, callee, calleeType, positional, labels,
resultType, dispatch}`.

- `kind` is `@function`, `@procPlan`, `@constructor`, `@contract`,
  `@recordProjection`, or `@collectionLookup`.
- Operands are in written order. `callee` is `null` without one resolved
  declaration.
- A constructor's `resultType` is `T` for a bare `invariant` and
  `(Result T E)` for `invariant … else`, whatever the checker can fold.
- `dispatch` is `null` or `{contract, member, receiver, selection,
  destination, selected}`. `selection` is `static`, `default`, `dynamic`, or
  `closed`: `static` for an implementation selected for a concrete receiver,
  structural conformance included; `default` when the interface's default
  member is taken; `closed` when the receiver is a type parameter in scope
  and the selection is the activation's evidence; `dynamic` when the
  receiver is an interface value. `destination` is `true` for a member with
  no receiver slot that was chosen by the expected type. `selected` is the
  identity of the member the selection executes where that member is
  declared: for `static` with an implementation written in an `impl` block,
  the member of that block, in whatever package it is declared; for
  `default`, the interface's own member, equal to `member`. It is `null` for
  a structural selection, whose generated member is declared nowhere, and
  for `closed` and `dynamic`, where the activation's evidence or the value
  decides the implementation at run time.
- Applying a `proc` member builds a plan and performs nothing. An `await` is
  reported separately, with the plan's type, its complete row, and its
  witness.

**Pattern fact:** `{kind, scrutineeType, bindings, constructor}`, where
`kind` is `@wildcard`, `@binding`, `@literal`, `@constant`, `@variant`,
`@record`, `@tuple`, `@wrapper`, or `@list`, `bindings` is the ordered list
of identities and types, and `constructor` is the resolved identity or
`null`.

**Obligation record:** `{kind, declaration, predicateIdentity, source,
status, ruleIds, dependencies, counterexample}`, the JSON form of the
[obligation record](07-diagnostics-and-conformance.md#persistent-observations)
of `@types.v2`, whose table gives each field with its JSON name and type:
`declaration` and `predicateIdentity` are strings, `source` is a
`SpanDocument`, and `counterexample` is a string or `null`. A guard with
`else` is recorded in the declaration's metadata with its consequence;
having a consequence never makes its predicate `passed`.

### Effect and authority projections

The `effects` value is `{enclosing, application, target, authority,
awaited}`, plus `witnesses` under `--expand effectWitnesses`.

| Field | Content |
| --- | --- |
| `enclosing` | `null` or `{identity, kind, ceiling, performed}`; `kind` is `function`, `proc`, `operation`, `anonymousFunction`, or `test`. An operation's ceiling includes its owner. An anonymous `lambda` or `proc` is a body of its own, with `identity` `null`; an anonymous `lambda` has empty rows. |
| `application` | `null` or `{immediate, latent, awaitSite}`. Building a plan performs none of its latent row. |
| `target` | `null` or `{entry, bindings, possibleOperations, startupOperations}`: the reviewed recipes and drivers and the operations they allow, never a blanket permission. |
| `authority` | the grant projections known at this position and, explicitly, what is unknown. It grants nothing. |
| `awaited` | `null`, or at the application an `await` directly takes that applies a member bound with `external @host`, `{operation, delivery, binding}`: the wire symbol and the delivery class atom of the member's registry row, and `binding`, a fact of its own, the binding of `target` for the receiver's leaf when the enclosing declaration is a target's entry and the receiver is a grant its recipe binds (a parameter, or a leaf of a structural record parameter), otherwise unavailable. |
| `witnesses` | `{root, hops}` per root, in identity order; `root` is an entity reference record, as every root of a row is. A hop is `{span, callee}`: `span` is a span record, and `callee` is `{kind, identity}` with kind `function`, `proc`, `operation`, `functionValue`, or `contractMember` and `identity` the canonical identity string, `null` for a function value. |

The records of `target` and `authority` are these. No field of a payload
record is named by a reserved word.

| Record | Fields |
| --- | --- |
| `target` | `entry` (identity record), `bindings`, `possibleOperations`, `startupOperations`, `policies` |
| binding | `leaf`, `operationInterface` (entity reference record), `provider`, `policy` (policy hash, or `""` for none), `limits` |
| possible operation | `leaf`, `operation` (wire symbol), `delivery` (delivery class atom) |
| startup operation | `leaf`, `operationInterface` |
| authority entry | `name`, `operationInterface`, `leaf`, `policy`, `limits`, `status` |

`policies` is a dict from each policy hash a binding names to its
normalized `@scopePolicy.v1` document, as the `run` payload writes its
`policies`: the hash is the policy in plain terms.

A witness is the same chain, with the same tie-breaks, that
`@effect.outsideCeiling` reports. For each `await` the report is `awaited`
at its operand: the operation, its delivery class, the driver bound for
the target (`binding.provider`), and the policy in plain terms
(`binding.policy`, its document under `target.policies`). The witness of an
`await` is the witness of `effectWitnesses` whose first hop is at the
`await`. A static summary names operation interfaces; it never invents
which resource a run will touch.

### Index records

The canonical `@index.v2` VIBON document defines the index: its fields, their
order, and its bytes. `query @workspace --include index` answers with its JSON
form, `urn:vibra:schema:v2:index`, as the `index` member of the payload: the
same facts, the records of each list in the same order, atoms keeping their
`@`, and absent optional fields projected as `null`. A JSON object's members
carry no order, and the envelope writes them as every envelope does. The index
is whole wherever it is stated: it holds every declaration of the local
package with or without `--expand declarations`, which adds that expansion as
at any subject. The index describes the workspace, not the subject: at every
subject that takes `--include`, its content is the same. The index is for
retrieval; embedding, ranking, and storage are not compiler services.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@index.v2` | required |
| `revision` | `Str` | the workspace revision |
| `declarations` | list of declaration records sorted by the UTF-8 bytes of `id` | every declaration of the local package |
| `implementations` | list of index implementation records sorted by the canonical bytes of `implementation.contract`, then of `implementation.receiver` | every implementation of the local package |
| `references` | list of reference records sorted by `source`, then `start`, then `end` | every resolved reference |

| Record | Fields |
| --- | --- |
| declaration | `id` (`Str`, the identity); `kind` (a declaration kind atom of the [type chapter](02-type-system.md#declared-types)); `module` (atom); `owner` (optional `Str`, the owner's identity; absent at top level); `access` (optional, `@public` or `@private`; absent for a module, present for every other declaration); `source` (a span record); `text` (`Str`, the formatted source); `binding` (optional record `provider: Atom`, `wireSymbol: Str`, present for an external declaration); `facts` (optional, absent when the declaration has neither a claim nor a witness) |
| `facts` | in this order: `signature` (optional [signature record](06-runtime.md#open-signatures); absent for a module, an interface, and an associated type); `ceiling` (optional row, the declaration's ceiling: its written `performs`, with its owner for an operation; present for a `proc` and a test); `effects` (optional row, the performed row; present for a `proc` or a test that has a body and whose own body was checked to its end); `errors` (list of open type encodings, the ordinary result error types, in written order, written even when empty); `applications` (optional list of application facts sorted by `source`, present, even when empty, exactly where the declaration has a body and its own body was checked to its end); `contracts` (list of `{kind: Atom predicate: Str consequence: Str}` in written order, with `consequence` optional, distinguishing bare guards from guards with a consequence; written even when empty); `claimIdentity` (optional `Str`, absent when the declaration has no claim); `witnessIdentity` (optional `Str`, absent when the declaration has no witness) |
| application fact | in this order: `source` (a span record); `kind` (`@function`, `@procPlan`, `@constructor`, `@contract`, `@recordProjection`, or `@collectionLookup`); `callee` (optional `Str` identity, absent without one resolved declaration); `calleeType` (optional open type encoding, the type of the value applied: absent where what is applied is not a value, a constructor or a contract; for a record projection and a collection lookup, the type of the record or collection applied); `positional` (list of open type encodings, the operand types in written order); `labels` (dict from `Str` label to open type encoding); `resultType` (an open type encoding, required for every application of a checked body); `dispatch` (optional dispatch fact) |
| dispatch fact | in this order: `contract` (`Str`, the interface's identity); `member` (`Str`, the member's identity); `receiver` (an open type encoding); `selection` (`@static`, `@default`, `@dynamic`, or `@closed`); `destination` (`Bool`, `true` for a member with no receiver slot chosen by the expected type); `selected` (optional `Str`, the identity of the member the selection executes: present for `@static` with an implementation written in an `impl` block and for `@default`, where it equals `member`; absent for a structural selection and for `@closed` and `@dynamic`) |
| index implementation | in this order: `id` (`Str`, the identity of the `impl` block); `implementation` (an [implementation record](06-runtime.md#open-signatures): its binders, its positional interface key `contract`, its `receiver`, and its `choices`); `source` (a span record); `text` (`Str`); `members` (list, in written order, of the block's members, its choices among them, each `{id: Str member: Str source: S signature: G text: Str facts: F}`, where `id` is the identity of the member or choice, the block's identity, `.`, and its name, `member` is the identity of the contract member it implements, for a choice the associated type it chooses, `S` a span record, `G` an optional signature record over the implementation's binders, absent for a choice as it is for an associated type, and `F` the optional record `{effects applications}`, the body side of a `facts` record for the member's body by the same rule, absent for a choice, which has no body; an entry states no claim and no witness identity, which are its owner's) |
| reference | `from` (`Str`, the identity of the enclosing declaration); `written` (`Str`); `source` (a span record); `to` (`Str`, the identity of the declaration resolution bound the name to) |

A span record is `{sourceId: Str start: U64 end: U64}`. A row is `{roots: R}`,
with `R` a list of [entity reference records](06-runtime.md#types). Every open
type encoding inside a `facts` record refers to the binders of that record's
`signature`. A `facts` record states each of its two identities that exists and
at least one, so it is never empty. Its `signature` and `contracts` are fields
of the declaration's claim record. The header side of the record, `signature`,
`ceiling`, `errors`, and `contracts`, rests on what the claim rests on; its body
side, `effects` and `applications`, rests on the declaration's own body checked
to its end and is absent otherwise, so an empty `applications` is a body checked
whole that applies nothing. A body is the `do` section or the initializer that
the witness covers as the declaration's own text: a `fn` or `proc` with a `do`
section, a test, a module value, and a type whose `invariant` operand is an
anonymous `lambda` have one; an abstract member, an interface, any other type, a
case, an associated type, and an external declaration have none, so their
`facts` have no body side. The two conditions differ: a witness names a closure
and the body side one body, so a sound body that reaches a declaration with no
witness states its applications and no witness. The `declarations` expansion is
decided per declaration, so an error of resolution or of checking elsewhere
leaves the records of the sound declarations stated. A module that does not
parse leaves no list over the package known: its declarations are not known,
so beside it the index and every expansion are `unavailable`, never a shorter
list, and no record states a claim or a witness identity. What is decided
without that module's declarations is stated as beside any other broken
module: the subject's identity, the resolution facts and the position facts of
a sound module, and the entry's claim, where its closure holds no module that
does not parse. The closure is what the claim reads: the entry's module, the
module of each interface the target's `effects` names, and every module those
import, directly or through others. An entry whose closure holds such a module
has no claim, so its approval is `@stale` with a `@claim` cause. The syntax
diagnostics say why.

A name token is a reference exactly when what it names has an identity, and a
reference is recorded where resolution binds the name in a module, its `to` the
declaration named; an atom of a project file is no reference record. A path,
the bare name of an associated type, and a label that names an associated type
of the interface it is applied to, as `Item` in `(Source Item = I32)`, are
references; a label that names a labelled parameter, and a bare `Self`, which
names a binder, name nothing with an identity and are no references. A name
that binds to nothing is no reference either: it leaves no reference record and
has its diagnostic, so every reference states its `to`. A choice of an `impl`
block is a member of its block with the block's identity, `.`, and its name;
resolution pairs it once with the associated type of its name, which it
implements as a member of the block implements an interface member. No member
of an `impl` block, a choice included, is a record of `declarations`: each is
an entry of its implementation's `members`, which states its identity as `id`,
and the implementation record states its block's identity as `id`.

The index holds referential integrity: it is a relation, and each field whose
value is a declaration's identity is a foreign key. Every such identity it
states that names a declaration of the local package, a reference's `from`
and `to`, an `owner`, an application's `callee`, a dispatch fact's
`contract`, `member`, and `selected`, an entry's `member`, and the `seed` of a
declared type, an interface key, or a row's entity, is an identity a record of
the same index
states: the `id` of a declaration record, of an index implementation record,
or of an entry of its `members`. An identity of another package is outside
the index. Every value `from` takes names the local package. A name is stated
exactly where the thing named exists, so a reference written inside an `impl`
member or a choice joins to its entry, and through it to its block, by
identity. Each `id` is the identity `query` states at that slot and the one an
edit's subject names, and an entry's `id` is the `from` of every reference
written in its text and the `selected` of every application whose selection
chose that member.

The example indexes the package `hello` of version `0.1.0`, whose one
target is the library `@hello` with its root at `src/hello`, and whose one
module, `src/hello/main.vib`, is:

```vibra
use @std.process.ExitCode

proc main {} code: ExitCode
  do
    return (ExitCode 0u8)
endproc
```

The `id` of `main` is the declaration identity test vector of the
[type chapter](02-type-system.md#declared-types), which matches its module
and name. The module's record has no `access` and no `facts`. `main` has a
claim and a witness, so its record has `facts`, and each `ExitCode` it
writes is a reference to the library's type:

```vibon
{
  format = @index.v2
  revision = "sha256:0075c06eb6f96f9fa0cefbf0c54b96e74fc03452dfddc89767ef88c7912fcb7c"
  declarations = [
    {
      id = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      kind = @proc
      module = @hello.main
      access = @private
      source = {sourceId = "src/hello/main.vib" start = 34u64 end = 106u64}
      text = "proc main {} code: ExitCode do return (ExitCode 0u8) endproc"
      facts = {
        signature = {
          binders = []
          typeInfo = {
            kind = @proc
            parameters = []
            labels = [=]
            result = {
              kind = @declared
              path = @std.process.ExitCode
              seed = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
              arguments = []
            }
            effects = {roots = []}
          }
        }
        ceiling = {roots = []}
        effects = {roots = []}
        errors = []
        applications = [
          {
            source = {sourceId = "src/hello/main.vib" start = 85u64 end = 98u64}
            kind = @constructor
            callee = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
            positional = [@u8]
            labels = [=]
            resultType = {
              kind = @declared
              path = @std.process.ExitCode
              seed = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
              arguments = []
            }
          }
        ]
        contracts = []
        claimIdentity = "sha256:49815f192b7130ecc3f3251f0df5644b869838d8030e14eb59c0f7281a7f118c"
        witnessIdentity = "sha256:88c5b55f43833ad739719f7038b81994712ad116d4e075d302213df6b9e22fc7"
      }
    }
    {
      id = "sha256:41feaa245bda2bfdfb22c9683000aaeb9063b7641f409a8d08713ac38d89adb5"
      kind = @module
      module = @hello.main
      source = {sourceId = "src/hello/main.vib" start = 0u64 end = 107u64}
      text = "use @std.process.ExitCode proc main {} code: ExitCode do return (ExitCode 0u8) endproc"
    }
  ]
  implementations = []
  references = [
    {
      from = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      written = "ExitCode"
      source = {sourceId = "src/hello/main.vib" start = 60u64 end = 68u64}
      to = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
    }
    {
      from = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      written = "ExitCode"
      source = {sourceId = "src/hello/main.vib" start = 85u64 end = 93u64}
      to = "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
    }
  ]
}
```
- An implementation is identified by the applied interface and the receiver
  type together, and a member also by its contract member. Two
  implementations for different applications of a generic interface never
  collapse into one, and a changed choice changes the implementation's
  observation and the receiver's claim.
- A module declaration has no `access` and no `facts`, and its whole
  formatted text. The index covers the local package; a dependency or
  standard-library entity appears only as a reference target unless expanded.
- A rejected body never shows exact rows or proofs.

A diagnostic code used as a query subject reads the compiler's registry; the
registered codes and `@workspace` are read before any slot, so a module that
spells a registered code is reached by a position subject. It never loads or
runs a declaration.

## Transactional edit plans

An edit is one or more **operations** over **slots**. A slot is one child of
a list the grammar makes variable (a top-level form of a module, an item of
a `type`, an `interface`, or an `impl`, a case of a variant, an entry of a
project list or dict) or one section of a declaration. Each written
`where` and `requires` has a separate span in source order. An edit MUST
reject an ambiguous reference to several clauses. The `=` operand of a
type declaration includes the entire type expression, including any
`enum` opener and braces. The first labelled clause added to a positional
declaration MUST add its typed closer exactly once. Removing the last
clause MUST remove the closer when no body remains. A slot is named by an atom, as
[Workspace queries](#workspace-queries) reads it. The written operations are
`replace` (the node at the slot is replaced), `insert` (one or more items
are appended to a container: a module, created with its directories when
its file does not exist, beneath the root its unit's target declares in its
project file, whether or not the unit holds a module yet; a `type`, an
`interface`, an `impl`; a project list or dict), and `remove` (the node at
the slot is removed: a declaration, an import, a test, an `impl`, a member,
a case, an optional section, a module and its file, a project entry). Only
`insert` creates a module. The derived operations are canonical
format, safe diagnostic fix, rename, and organize imports; the tool computes
their edits. `edit plan` applies several operations as one unit. Two of its
operations overlap when one names the slot the other names or a slot
inside it; two different sections of one declaration, present or absent,
are two slots and never overlap, and absent sections written at one place
are composed in canonical order whatever the order of the list. The slot an
operation names is decided by the operation, never by whether it changes
anything: an `insert` names the place its items go in the container, so an
insert of a `use` names the module's import block and an insert of other
forms a place among the module's declarations; organizing imports names the
import block; canonical format names none, being the print every plan ends
with; a rename and a fix name the tokens and the slots they rewrite. Each
operation names a slot and, for `replace`, the source text of exactly one
node of the kind the slot holds, or, for `insert`, the source text of one or
more items of the container's kind. The tool parses the text as that kind,
consuming the whole text; places the parsed node in the document's tree
where the grammar requires it; prints the composed tree with the formatter;
and parses the printed document again, which MUST equal the composed tree in
the formatter's canonical form: the node at the slot, and every subtree the
composition did not touch, equal by canonical text, with comments by
attachment. No text is spliced into text, and no edit produces a document
the reader rejects. A text whose parse
fails or that is not consumed whole (an unterminated string or doc string, a
closer, a section keyword, a second declaration or operand, a member, an
`impl`, or a `case` after a section's operand, a trailing token), and a
composed document the reader rejects, is a syntax rejection
of the operation: `@command.diagnostics` with the syntax diagnostics located
in the text and `plan: null`, distinct from a checker rejection of the
result. A slot that selects nothing (a `replace` or `remove` of a module
that does not exist included), a module to create whose name the
[layout rule](04-programs-and-packages.md#discovery-and-the-source-snapshot)
rejects (a segment that is a reserved word or no identifier, or a file or
directory on its path whose name differs only by case from one its unit
holds, which the layout makes `@module.caseCollision` on every host, so
`@app.MATH` beside `math.vib` names no place), a required section removed, an
insert into something that is not a container, a subject in `@std` or under
a vendored tree, or an operand that is not a VIBON string is invalid input,
decided when the subject is resolved. A
subject that names the root's project file as a whole (`@"project.vibon"`)
resolves from the document's bytes, so a project record that does not
decode can be replaced; the staged result is then captured, validated, and
reported as any plan is, with `workspaceRevision: null` for the state that
had no snapshot. Arbitrary syntax patterns, free text replacement, and patch
languages are not compiler operations.

The result of a plan is captured through a **staged tree**, the captured
tree with the plan's additions, replacements, and removals laid over it, by
the same discovery, layout rules, and checks as a workspace: a project edit
that adds a root or a dependency, a new module, a file beside a directory
of its name, and a removal are seen as a capture would see them, and the
whole staged workspace is checked, so a diagnostic the change causes in an
untouched module is in the result. A command with a `TARGET`, as
`lint @app`, reports as `resultingDiagnostics` the check of the staged
workspace over that target's coverage, as `check @app` reports it; every
other field of the report is the whole workspace's.

**`EditPlan`, version 2:** `{schemaVersion, toolVersion, workspaceRevision,
operations, documents, edits, resultingDiagnostics, postconditions, voids,
complete}`. `operations` lists the operation records as the caller wrote
them, each `subject` an atom. `documents` lists each affected input as
`{path, change, revision, written, durable}`, with `change` one of
`@changed`, `@created`, `@removed`, `revision` the `sha256:` digest of the
document's exact bytes, absent for a created document, `written` the
commit indicator: `false` in a preview, `true` once the document's move
returned, and `durable` the durability statement: `true` once the
document's directory was flushed after its move, `false` otherwise. An
edit has a confined path, a half-open UTF-8 byte span, replacement text,
the expected syntax identity (`<sourceId>#<start>-<end>` with the node's
kind atom), and a source
fingerprint (the `sha256:` digest of the replaced bytes). Edits are ordered
by path and span and do not overlap. `postconditions` lists, as
`{declaration, kind, subject, before, after, uses}` sorted by `declaration`
then `kind`, every identity of the local units the result changes:
`@nominal`, `@claim`, `@witness` (with `uses`, each use or checker choice
of the declaration whose bound identity differs between the two snapshots,
as `{site, before, after}`, a side absent when the use gains or loses its
target and `@unavailable` when the fact is unavailable), `@ceiling` (a
procedure's written `performs` row, with the rows' canonical texts),
`@effects` (a declaration's checked performed row, with the rows' canonical
texts), `@admission` (a target's admission ceiling, under its entry's
identity), and `@recipe` (a binding's recipe identity, `subject` the leaf).
A row is a set of operation interfaces, so its canonical text is its
resolved roots, each the atom of the interface it binds, sorted, in braces
(`{@std.fs.DirReadText}`), whatever import a module spelled it through: a
respelling that binds the same interfaces changes no row, and one name
bound to another interface does. A `before` or `after` is `@unavailable`
exactly when that side's identity is undecided.
`voids` lists, as `{target, identity, causes}`, every approval current for
the snapshot before that the result would void, `causes` every
independently known cause as `{kind, subject}`, the one list of causes an
approval's state uses: `kind` one of `@file`, `@binding`, `@claim`,
`@selection`, `@toolchain`, in that order, and the file, the leaf, the
entry, a selector of the approval that names no declared test, or the
toolchain digest as `subject`. `complete` is `false` when the plan's
semantic facts are unavailable: a project edit
prevented a complete staged capture (the capture's diagnostics are then
the `resultingDiagnostics`, `postconditions` is empty, and `voids` keeps
the causes the captured bytes alone decide), the state before had no
snapshot (`postconditions` and `voids` are empty), the state before or the
staged one holds a module that does not parse (its syntax diagnostics are
the `resultingDiagnostics`, `postconditions` and `voids` are empty), or a
write installed an object that is not the staged one. Every field of the report is
computed by the engine from the snapshot before and the staged snapshot
after; the caller's text is never the record.

A mutating command previews unless `--write` is given; over MCP, writing
needs the write permission and a plan returned earlier. On the command
line a preview is not required before a write: the applied result carries
the whole report, and a write whose report would exceed `outputBytes` is
not begun. A command given `--write` does everything inside one exclusive
hold over its package set:

1. hold every local package of the set, exclusively, through its
   coordination file, before the first read;
2. capture, and decide the expected revision and the pin on that
   snapshot, before the plan, stating every one that does not hold;
3. compute the plan, render the largest result the write can end with (the
   report with every document's bits, the revision, and one bounded
   failure record), refusing when it exceeds the output bound, and admit
   the pin on the result;
4. preflight every destination and replay every observation the captures
   recorded (the digest of every file read, the approval documents
   included, every directory listing as the base tree answered it, every
   kind, every absence) against the live tree, refusing on a difference;
5. stage every document under its reserved name, flushed, then move the
   documents into place in path order, each move followed by its
   directory's flush before the next move, and report `written` and
   `durable` per document.

A plan that is stale, ambiguous, or overlapping fails with nothing written;
so does one whose result would void an approval the caller pinned with
`--expect-approval`. A plan whose result the checker rejects is written when
`--write` is given, and its result carries `applied: true` and the resulting
diagnostics; the command result is the check's verdict. A move that fails
after another succeeded stops the write: `documents[].written` says which
documents were written and which were not, `resultingRevision` is the
revision of the tree as it is, the result is `@command.operationalFailure`
with `@module.ioError` or `@project.ioError` related to the failed document,
`applied` is `false`, and the report describes the plan and not the tree. A
directory flush that fails after a move stops the write the same way,
related to the directory: the moved document is `written` and not
`durable`, and `applied` follows `written`. A destination that, after its
rename, does not name the object the writer staged is a moved document
whose result is not the staged one: `written: true`, the result
`@command.operationalFailure` related to the document, `resultingRevision`
the revision of the tree as it is, and `complete: false`.

**Coordination.** Every local package has one coordination file,
`.vibra-lock`, beside its `project.vibon`, created by the first write in it
and never removed; its presence means nothing and the operating system's
lock on it means everything. A command's package set is every local package
its capture reads: the invoked root, every `@path` dependency reached from
it, and any package a staged project edit adds. A file belongs to the
package of the nearest `project.vibon` above it, and the layout rule of the
[packages chapter](04-programs-and-packages.md#discovery-and-the-source-snapshot)
keeps a target root out of another package's directory, so one lock per
package is one lock per file; a syntax-only file is held through its own
package, which MUST be in the set. A command that takes a snapshot holds
the file of every package of its set shared, from before its first read
until its capture is complete, and creates nothing; a command
given `--write` holds the file of every package of its set exclusive, from
before its first read until its last move, and computes its plan inside
that hold. Locks are acquired in the byte order of the packages' real root
paths; a set that discovery finds larger than what is held is released and
acquired again, a bounded number of times. The lock ends with the handle or
the process, so no lock is ever stale. A command that cannot take its hold
within two seconds is `@project.busy` (`@command.operationalFailure`), with
nothing changed, and is retried by its caller; progress under contention is
not guaranteed. A refused hold read nothing, so its answer states nothing of
the tree, whatever the command: `@project.busy` is its one diagnostic,
`workspaceRevision` is `null`, `approvals` is empty, and the payload is the
empty payload `{}`. A fault of the command line decided from the arguments
alone whose answer is `@command.invalidInput`, such as a `TARGET` that is not
an atom, a selector that is not well formed, or a `NEWNAME` that is no
identifier, states nothing of the tree either: it is that answer whatever
the packages' state, and it is decided before the hold is asked for. Every
other answer is decided on the capture, after the hold, so over a held
package it is `@project.busy`: one that needs the tree, as a `TARGET` that
names no local target does, and one that states anything of the tree, as
the `@module.pathEscape` of a `..` in the `PATH` of `fmt` does, with the
tree's revision. Every workspace-reading command therefore reads the tree
before a write or the tree after it, for writes made by vibra, in every
package of its set; another program MAY observe the tree between two
moves. The coordination file is opened by its exact confined name, MUST be a
regular file with one link on a local filesystem, and is checked after the
lock to be the object the name still refers to.

**Publication.** A plan over several documents is written document by
document, under the exclusive hold, in path order. Every new content is
written under a reserved name derived from its destination,
`.<leaf>.vibra-publish` in the destination's directory, and flushed, before
the first move; a destination is then replaced by one rename of its
reserved file, created by one rename into a name that MUST NOT exist, or
removed by one unlink; after a rename the writer checks, through the handle
it kept on the staged file, that the destination names the object it
staged; each move is followed by its directory's flush before the next
move. A destination's name therefore never refers to a partial document,
and a result never claims a document the move did not install. What is
known to make a move fail (a directory or a link in the destination's
place, a second hard link, another device, a read-only attribute) is
refused before any file is written; a move that fails after another
succeeded stops the write and the result says which documents were written.
A reserved file left by a write that did not finish is disposable: a later
writer removes it, and no reader reads it. A process that dies between two
moves leaves some documents new and some old: no result was issued for that
tree, the next command reads it as it is and names it by its own revision,
and a pinned command refuses the approval the interrupted write left stale.
A backend that cannot replace a document by one rename, cannot create a
file exclusively, or cannot lock a file MUST refuse before writing.

Rename rejects discards, generated nodes, keywords, and a new name that is a
reserved word or a prelude name; a collision, a shadowing, or a private access
the new name causes is a resulting diagnostic. A rename edits the renamed
declaration's name and every token bound to its identity, and no other; the
rename of an interface member or an associated type also renames each member or
choice of an `impl` block paired with it, and every token bound to those; an
equal atom, an equal string, and a name bound to another declaration are left
alone. A target's `entry` atom and each atom of its `effects` resolve to the
declaration they name, as a `use` locator does, so each is a token bound to
its identity; an equal atom left alone is an atom value, which names nothing.
Edits reach the modules and project files of the local packages, a
`@path` dependency beneath the root included wherever its directory lies, and
syntax-only formatting reaches a confined `.vib` or `.vibon` file that is no
module, no project file, no approval, and no lock, which enters no snapshot and
voids no approval; no edit reaches a vendored tree, the lock, or an approval.
What is local is decided by what the project files declare, never by how a
path is spelled: a module of a unit of the snapshot is local wherever it lies,
for every command, and any other file belongs to the package of the nearest
`project.vibon` above it. The workspace's own `dep/` is where vendored trees
go: a file under it is local exactly when its package is one a project file
declares by `@path` and is in the command's package set, and any other file
under it is closed as a vendored tree is. A file under the workspace's own
`approvals/` is closed; a directory named `dep` or `approvals` anywhere else is
an ordinary directory. Organizing imports sorts a
module's imports and removes every import no reference of the module resolves
through, keeping one whose removal the check would report; it changes neither
resolution nor operand order. An edit may change a pinned test, a claim, or a
policy: its plan states which approvals the result voids, and under
`--expect-approval` an edit whose result would void the pinned approval fails
with nothing written. Creating or replacing an approval is `approve --write` and
is never implied by a plan's `--write`.

## MCP server

`vibra mcp` serves the same engine over a versioned stdio MCP server rooted
at the workspace. Its tools mirror the CLI: `vibra.query`, `vibra.eval`,
`vibra.edit.renamePlan`, `vibra.edit.applyPlan`, `vibra.test`,
`vibra.run`, `vibra.project.sync`. The server publishes its schemas and
capability inventory, and no tool does anything the engine cannot.

By default the server reads only and executes no project code.

| Flag | Permits |
| --- | --- |
| `--allow-write` | applying a validated plan |
| `--allow-eval` | bounded pure evaluation |
| `--allow-test` | tests in isolated worlds |
| `--allow-run` | running an admitted target |
| `--allow-sync` | dependency acquisition and vendor writes |

- A permission makes no grant, widens no resource scope, and replaces no
  target approval. A target gains no filesystem or network authority because
  MCP may run it.
- The server accepts no executable path, shell fragment, arbitrary
  subcommand, or environment override.
- Paths are confined to the workspace. Escapes through a parent, a symbolic
  link, or a junction, absolute paths outside it, and writes to vendored
  code are rejected.
- Applying needs the exact plan and revision returned earlier.
- A disconnect or cancellation is an explicit incomplete outcome. It does
  not show that an action already dispatched did not happen.

## Local native development

The separate companion executable `vibra-dev [TARGET] [-- ARGS...]` runs one
local binary from the current workspace. It MUST use the same target
preparation, admission, verification, installed archive and native linker
checks as a host build. It MUST reopen the image before launch and MUST
NOT create, select, recover or retire a build generation. It produces
neither a release manifest nor a result envelope. Normal `build` and
interpreter commands retain their contracts.

The launcher MUST forward arguments after `--` without shell expansion,
inherit the working directory and streams, wait for the child, and attempt
to remove its private staging files on return, including on failure.
Interruption MAY leave temporary files. On success it MUST return the
child exit code. Invalid invocation, preparation, launch or cleanup failure
or termination without a code MUST report an error on stderr and exit 1.

The optional companion mode `vibra-dev --session [TARGET]` MUST fix its
working directory and target selector for one process. For each request
it MUST rediscover and capture the workspace. Only an exact match of the
complete captured inputs and expectations MAY reuse a prepared target.
An error MUST discard that target. No grant or execution state carries
over. This protocol runs trusted local projects and does not publish.

A request is one UTF-8 line of at most 64 bytes including LF or CRLF.
EOF ends the session. Invalid UTF-8, an oversized line or transport failure
MUST terminate with an error. For each request emit one compact JSON line
matching the [session schema](session.schema.json).
`prepare` performs full preparation and returns a null exit. `interpret`
and `native` require an entry with no grant leaves and no arguments.
They MUST use a fresh interpreter or temporary native child respectively,
returning its exit code. `reused` indicates a prepared-target hit.
Unknown commands and preparation or execution errors return an error
reply. This protocol does not change the version 2 command envelope.

The separate session request `worker` is opt-in and requires Windows x64
MSVC and a locally installed development runtime. It MUST use the same
grant-free target preparation, verified execution IR and code generation
as `native`. It MUST emit a private PE32+ executable directly, without
discovering or invoking an external linker. It MUST verify the installed
development runtime pin against the installed archive pin bytes, runtime
DLL, import library and entry object, stage private copies, resolve only
the current program and pinned entry against exports of the pinned DLL,
check the embedded descriptor inputs and reopen the output and staged
inputs. The import library remains a checked package input. Only the
generated descriptor and runtime routines may satisfy external references.
Unsupported sections, symbols, relocations or image sizes MUST fail the
request. No fallback to an external linker is permitted.
The pin is a UTF-8 record with LF endings and a final LF. Use this form,
replacing A, D, I and E by lowercase SHA-256 hex of those four inputs in
order.

```vibon
{
  format = @developmentRuntime.v1
  archivePin = "sha256:A"
  runtime = "sha256:D"
  imports = "sha256:I"
  entry = "sha256:E"
}
```

Each request MUST start a fresh child with the staged DLL beside the
executable, no arguments, null stdin and stdout and inherited stderr.
Return its exit code and attempt cleanup as for local development. Report
an error on an unsupported host, missing or mismatched package, or failed
image emission, launch or cleanup. Never fall back to an earlier image. This mode
assumes a trusted installation and private staging. It MUST NOT accept
an object path or publish a build.

## Build results

The version 2 [command envelope](#versioned-envelope-and-results) and
the six [build payload fields](#command-payloads) apply. The manifest
in the payload is the canonical text of the typed `@build.v3` record,
without layout or a final LF. Its file uses the [document layout](04-programs-and-packages.md#decoded-values-and-canonical-bytes).
The command MUST validate both and check that they encode the same
record. The identities, target and triple MUST agree with that record.
The executable path uses project-relative components and `/` separators.
It identifies this generation at publication. The path alone does not
reserve the files. A caller that needs them across later builds MUST
[hold the generation](#reader-lifetime-and-retirement) or copy the pair
while held.
Human success prints that path and one LF. Human failures print no path
on stdout. The full envelope is validated and budgeted in either format.

Until the tool supports the command the ordinary unavailable rule applies.
Once supported, the first applicable outcome below decides the response.
In the table an empty response payload is `{}` with no revision and no
approvals. Separately, if the tool cannot validate its own response,
its fallback trap carries `{}`, no approvals and any captured revision.
After selection, keep the captured revision and approval facts. A failed
selection of a binary is invalid input. A **failed build payload** gives
the selected target and requested or default triple with `executable`,
`manifest`, `semanticIdentity` and `artifactIdentity` all null. The four
fields MUST be present and non-null together on success only.

| Ending | Result, exit and status | Payload and diagnostics |
| --- | --- | --- |
| Malformed arguments before capture | `@command.invalidInput`, 2, `unknown` | Empty, no diagnostic |
| Package hold refused | `@command.operationalFailure`, 3, `unknown` | Empty, `@project.busy` |
| Project capture failed | `@command.diagnostics`, 1, `refuted` | Empty, capture diagnostics |
| Absent, ambiguous or non-binary selection | `@command.invalidInput`, 2, `unknown` | Empty, no diagnostic |
| Check prevents admission | `@command.diagnostics`, 1, `refuted` or `unknown` under the ordinary limit and obligation rules | Failed build payload, check diagnostics |
| Unsupported or non-host triple | `@command.operationalFailure`, 3, `unknown` | Failed build payload, `@tool.unsupportedTarget` |
| Checked program exceeds a native representation limit | `@command.diagnostics`, 1, `unknown` | Failed build payload, one `@tool.limitExceeded` without a location |
| Invalid checked program detected by the toolchain | `@command.trap`, 5, `unknown` | Failed build payload, `@runtime.invalidCheckedProgram` |
| Remaining [driver refusal](#native-driver-refusals), including a failed reopen after publication | `@command.operationalFailure`, 3, `unknown` | Failed build payload, the first driver error |
| Complete pair published and verified on reopen | `@command.ok`, 0, `passed` | Full build payload for this generation |

After a successful check, `m1Default` allows 65,536 slots per native
function frame, 65,536 origin rows, 16 MiB of encoded origins, 1 MiB
of launch record, 1,024 entry parameters, 2²⁴ entries per descriptor
table and 1 GiB per byte or string constant. A count or offset must
also fit its native representation. Equality fits. On the first excess
the tool MUST stop before linking, report which bound it reached, set
`limits.reached` to `["nativeBuildSize"]` and set `complete` to `false`.
Keep the selected target and triple. If the response also exceeds the
output bound, append `outputBytes` and use the exhausted payload below.

Keep check warnings in order. The ordinary limit rules override the
table. Before moving a selection record, the tool MUST budget the largest
complete response it can return, including any failure after a move.
Count the compact UTF-8 JSON bytes including one final LF. Equality with
`outputBytes` fits. One byte over MUST prevent selection and produce
the exhausted envelope with `@tool.limitExceeded`, `unknown` and
`complete: false`. The exhausted build payload uses empty strings for
`target` and `triple` and four nulls. An empty payload stays empty.
An otherwise successful build then returns `@command.diagnostics`, exit 1.
An already greater failure keeps its result and exit. A failure after
selection MUST set `complete: false`. No failure returns an earlier
generation's path as this attempt's output.

## Build publication

One **generation** is an immutable pair of files in its own directory.
One **selection** identifies a generation that was published. The
following protocol applies to the driver and readers of build products.
The system launcher reads neither selection nor manifest.

### Names and confinement

The slot for one binary and platform is `.vibra-build/K` inside the
project. `K` is the 64 lower-case hexadecimal digits of SHA-256 over
the UTF-8 bytes of `vibraBuildSlotV1`, one zero byte, the selected atom
including `@`, one zero byte and the triple. A generation name is `g`
and 32 lower-case hexadecimal digits chosen by the driver. The driver
MUST exclusively create a fresh directory of that name directly in the
slot. A collision permits a fresh name or a file failure, never reuse.
An outstanding retirement record reserves its generation name even if
the directory has already been removed.
The files inside it are `program.exe` on Windows or `program` elsewhere,
and `program.build.vibon`. Linker scratch files belong outside the pair.
Neither the slot nor the generation name enters either file.

On Linux and macOS the executable MUST have owner execute permission
before publication. A copy of the bytes into a data file can have the
right digest and still lack that permission. Check it on reopen, too.
Neither the manifest nor a selection file needs execute permission.

The driver MUST refuse an output root overlapping a source root, a
dependency package, or a captured input. It MUST work on one supported
local volume through held directories and verify exact names, object
identity and containment before use and after replacement. Refuse links,
aliases, mount crossings, non-regular files, multiple links to a file,
a substituted parent or a collision with an unrelated entry at a
reserved name. Never recursively replace or clear an existing tree.
An operation that cannot enforce these rules fails closed.

### Selection records

`current.vibon` and `previous.vibon` in the slot each hold one closed
record. The fields below are required in schema order. Use the
[canonical file layout](04-programs-and-packages.md#decoded-values-and-canonical-bytes).

| Field | Type and value |
| --- | --- |
| `format` | `@buildSelection.v1` |
| `target` | The selected binary atom |
| `triple` | `Str`, the supported platform triple |
| `generation` | `Str`, one generation name in this slot |
| `executableDigest` | `Str`, the digest of the exact executable file |
| `manifestDigest` | `Str`, the digest of the exact manifest file including layout and LF |

Each digest is `sha256:` followed by 64 lower-case hexadecimal digits.
To verify a selection, decode it and check the canonical file layout.
Match the requested target and triple and validate the generation as one
component before opening any path it names. Open both files from its
one named directory, compare both raw digests,
decode and validate the manifest and match its target, triple, output name
and artifact identity. Check the portable preimage from its recorded
fields. A match on executable bytes alone MUST NOT admit a substituted
manifest. The selection serves local consistency. It conveys no grant and
does not authenticate a distributor.

### Commit and recovery

1. Finish shared package capture and release the package holds before
   taking a publication lock. Stage in a new generation, flush the two
   files and their directory, verify them and budget the response.
   For every newly created directory also flush its held parent after
   creation, including the slot after creating the generation.
   Staging MUST NOT alter any selection or any earlier pair.
2. Cooperating processes MUST share one persistent `publish.lock` file
   per slot. A writer creates it exclusively if absent. A reader finding
   no lock checks for either selection and rechecks lock absence. If the
   lock appeared, retry acquisition within the same bound. If still absent,
   report a file failure if a selection exists and no pair otherwise.
   Use the [package lock](#transactional-edit-plans) handle and identity
   rules with a two-second acquisition bound. Readers hold a shared lock
   through selection, verification and acquisition of the generation
   hold. Writers hold an exclusive lock from reading the prior selection
   through final verification and retirement cleanup. They serialize in
   lock order, with no second snapshot or edit lock.
3. Resolve current once. If absent or invalid, only a separately verified
   previous selection may substitute. Treat absent or corrupt records or
   pairs as ineligible. A permission, confinement or other I/O failure
   stops the operation. A digest mismatch on an old pair makes it
   ineligible. A mismatch on the pair this writer is publishing fails
   the attempt, including at the final reopen. If neither prior selection
   is eligible a reader gets no pair and a writer starts fresh. Never
   select a directory found by scanning, by age, or by the mere presence
   of two valid files.
4. If current verified, first [record any retirement](#reader-lifetime-and-retirement)
   and install current's record as previous. When
   recovering from previous leave it intact. Install the fresh selection
   as current only after the pair and any updated previous record have
   been verified. For each installation exclusively stage a sibling
   regular file, flush it, atomically rename it over the destination,
   check the installed object, flush the directory and reopen. The
   successful rename of current is the single publication point.
5. Read back current and its pair under the writer lock and verify the
   exact new generation before reporting success. Do not fall back for
   this check. A post-commit error reports failure without a second
   publication or a rollback. A later reader applies rule 3. A writer
   may discard its own unselected scratch data. Only the retirement
   procedure below can remove a published generation.

Use a single same-directory rename by handle with replace semantics
on Windows and `renameat` for replacement on Linux and macOS. Use
`FlushFileBuffers` for regular files on Windows and `fsync` for files
and directories on Unix, with the additional macOS full flush where
supported. Windows relies on the local filesystem's metadata ordering
where directory flush is unavailable. The interruption table concerns
process termination. Power-loss durability depends on those filesystem
and storage assumptions.

| Last operation before interruption | First publication | Replacement with a verified old pair |
| --- | --- | --- |
| Either file written or flushed, directory flushed, pair verified or budget checked | None | Old |
| Retirement record installed, previous staged, flushed, renamed or reopened, or new current staged or flushed | None | Old |
| Current renamed, before directory flush or reopen | New if valid, else none | New if valid, else verified previous |
| Reopen, release of the hold or scratch cleanup | New if valid, else none | New if valid, else verified previous |

If the process dies no response is inferred. On a first build interrupted
before the rename a retry MUST produce a fresh generation even when the
abandoned pair is byte-identical.

### Reader lifetime and retirement

The slot retains **current and previous only**, plus older generations
while readers hold them. A reader MUST take a shared file lock on the
verified manifest through its open handle before releasing the shared
slot lock. Keep the manifest locked through the last use of either file,
including copying or launching from the generation. Use the same
handle lifetime and lock primitives as for the slot. This lets a writer
publish while readers use earlier pairs. A reader opening a returned
path MUST match its generation to a verified current or previous record
under the slot lock. If neither matches, the path has expired. Never
substitute the newer executable. A path string, an idle process and a
directory found on disk confer no hold.

Before displacing a verified previous generation distinct from current,
the writer MUST durably install a copy of its verified selection record
as `retired-G.vibon` in the slot, where `G` is that generation name.
Use the same staging, flush and reopen rules as for a selection. Create
without replacement. Reuse only an identical record. A missing or corrupt
pair cannot authorize deletion. A retirement record is **never** a
selection, even if both selections are missing.

Under the exclusive slot lock, a writer MUST process pending retirements
before updating selections and again after the final reopen. A reader
releases the generation lock **before** taking the exclusive slot lock
to process its pending retirement. No process waits for a generation
lock while holding the exclusive slot lock. On reader death the OS
releases its lock. The next writer retries unfinished cleanup, including
after process interruption or a release that timed out.

1. Consider only canonical retirement records matching the slot and
   filename. Inspect both selection records again. Never remove a
   generation named by either. If retirement was interrupted before
   replacing previous and its canonical selection record still matches
   the retirement record exactly, cleanup MUST remove only the
   redundant retirement record. The matching records establish that
   displacement did not happen even if a file of the pair is now
   missing or corrupt. Leave the pair untouched. A confinement or
   I/O failure still stops cleanup.
   If a damaged selection makes the names uncertain, defer cleanup
   until valid selections have been restored. This cannot prevent
   recovery under rule 3 above.
2. Try to lock the retired manifest exclusively without waiting. A
   conflicting reader leaves both files and the record intact. With
   the lock, verify the held directory, both names and both digests
   against the retirement record. Refuse substitutions and extra entries.
   Never use byte equality with another generation to decide ownership.
3. Remove the verified executable first, then the manifest, then the
   empty directory, then the retirement record. Flush the held parent
   after each removal. On retry accept only a missing prefix of that
   removal sequence. Recheck every remaining file and its identity
   before removal. With no manifest only an empty or already absent
   directory permits completion. An unexpected entry or mismatched
   record is an unsafe destination. A file error stops cleanup and follows
   the [driver refusal rules](#native-driver-refusals). After publication
   this cannot roll back current. No cleanup step elects a generation.

For example, publish A, B and C while two readers hold A. C is current
and B previous. Both readers can still read A. The first release leaves
A intact. The last release removes A, even if C has identical bytes.
If the last reader dies, the next writer removes A. Damage to C permits
only B as fallback throughout. Neither A nor an abandoned stage can win.

## Native driver refusals

For a checked binary target, the driver MUST stop at the first failed
stage in this order. Report one [chapter 07 error](07-diagnostics-and-conformance.md#runtime-and-tool-failures)
with no location. Its diagnostic message MUST identify the binary target,
requested triple and toolchain even when discovery fails.

1. Reject an unsupported or non-host triple (`@tool.unsupportedTarget`).
   For a supported host, the tool MUST check the [native representation
   limits](#build-results) before discovering link tools or preparing
   output paths. A function that exceeds the backend's code size or
   representation limit counts as `nativeBuildSize`.
2. Discover the linker (`@tool.missingLinkTool` if absent), then the
   required SDK or sysroot (`@tool.missingSdk` if absent). On Linux the
   compiler driver is the link tool. Its absence is `@tool.missingLinkTool`.
   Missing C library startup or link files queried through that driver
   during discovery are `@tool.missingSdk`.
3. Check installed versions in SDK, compiler, linker order against the
   exact versions supplied by the installed Vibra profile for that triple.
   A CLI invoked through a symbolic link MUST locate its installation
   beside the resolved executable.
   A missing required pin, unrecognized version or mismatch is
   `@tool.incompatibleToolchain`. The version discovered on this machine
   MUST NOT supply its own expected value.
4. Prepare build inputs and outputs. At **any** stage a failed driver
   file or directory read or write, including inside a selected SDK or
   reading a runtime archive, is `@tool.buildFileFailed`. Stop at that
   operation, without inferring absence or a version mismatch.
5. After reading inputs, reject a runtime archive that declares a different
   target or launcher profile (`@tool.incompatibleArtifact`) before linking.
   For a public build also require the system launcher and match the exact
   archive bytes to the installed profile's SHA-256 digest. A missing digest
   or mismatch is `@tool.incompatibleArtifact`. A newer timestamp gives no
   exemption. Link the verified inputs. Supply absolute file arguments so
   a caller path beginning with `@` cannot be read as a response file.
6. Start the selected linker. Failure to spawn it (including disappearance
   after selection), abnormal termination or a nonzero exit is
   `@tool.linkFailed`. Do not infer a different error from linker text.
7. Verify and [publish](#build-publication) the completed pair. A digest,
   identity or record mismatch is `@tool.incompatibleArtifact`. An unsafe
   destination, lock timeout or failed file operation at this stage is
   `@tool.buildFileFailed`. A failed cleanup retains the first error.

Separately, at runtime admission reject an incompatible descriptor before
startup (`@tool.incompatibleArtifact`). A build cannot observe this ending.

The [controlled driver cases](07-diagnostics-and-conformance.md#controlled-driver-cases)
MUST remain test-only. No public command accepts their controls.

## Schemas, delivery and exclusions

The toolchain MUST publish, and validate its own output against, version 2
JSON Schemas for command results, diagnostic and span documents, structural
and semantic queries and their expansions, the index, edit plans and
results, test reports, registry inspection, and MCP envelopes. Persistent
project, lock, build, policy, and approval documents are typed VIBON with
decode and round-trip tests, and have no second JSON form. Unknown input
fields and versions are rejected. A change of meaning or of fields is a new
major version.

Read queries, bounded eval, and revision-checked edits belong to the
language release. The MCP server and editor adapters follow in a named
milestone of the [roadmap](../roadmap/README.md). Each v0.0.3 package
MUST identify its [native host target](07-diagnostics-and-conformance.md#differential-execution),
ship its system runtime and toolchain pins, and disclose required external
tools before installation. `build` uses `nativeV1` for that host.
`run`, `test`, `eval` and compile-time evaluation MUST use the interpreter
without requiring a linker. A tool reports what it supports at every stage.

Excluded:

- store stage, status, and publish workflows (`project sync` only acquires
  dependencies);
- a persistent REPL and live redefinition;
- arbitrary patch languages and unrestricted source evaluation;
- renames that keep a nominal identity automatically;
- a second checker or index in an adapter;
- making grants from tool permissions;
- choosing a backend for `run` or `test`;
- unversioned machine output and implicit shell or foreign-function
  execution;
- any claim that passing samples prove a guard for all inputs.
