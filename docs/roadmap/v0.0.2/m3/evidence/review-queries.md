# Review of the queries and the test limits

This document is the evidence of [step 27](../steps/27-review-queries.md).
It is an adversarial review of the code that answers `vibra query` and of
the limits of `vibra test`: the subjects, the structural record of a
position, the checker's facts, the semantic members, the `effects` member,
and the work limit of a test item. The review reads that code against
[05 Tooling](../../../../spec/05-tooling.md),
[07 Diagnostics and conformance](../../../../spec/07-diagnostics-and-conformance.md),
the decided answers of the [questions](../spec-questions.md), and rows I5,
I16, I18, and I19 of the [architecture](../architecture.md), section 2. It
changes no code.

## 1. Reviewer and commit

| | |
| --- | --- |
| Reviewing model | `claude-fable-5-2` |
| Commit reviewed | `f9e85b3b` (`f9e85b3bfd67a76397720383cbc8dfede96434c6`) |
| Tool | `target/debug/vibra` built from that commit, `toolVersion` `0.0.1` |

The review has 12 findings: no blocker, 4 major, and 8 minor.

## 2. Findings

A finding is a behaviour of the tool that a sentence of a chapter or of a
decided answer contradicts, and that a probe reproduces. Its class says what
is wrong: `behaviour` (the tool does something else), `status` (a field
carries a status its layer did not give it), `subject` (a subject answers at
the wrong node), `limit` (a limit is not reported), `case` (a conformance
case pins the behaviour), or `specification` (the chapters are silent or
disagree, and the review does not decide). Its severity is `blocker` when
the tool states something false, grants, or runs code a query must not run;
`major` when a repair loop would act on a wrong status, node, or count; and
`minor` for anything else a user can observe.

| Finding | Class | Severity | Title |
| --- | --- | --- | --- |
| [RQ-01](#rq-01) | `status` | major | One resolution or syntax error makes every semantic fact of every sound module `unavailable` |
| [RQ-02](#rq-02) | `status` | major | A fact computed from a `recovered` fact is `exact` |
| [RQ-03](#rq-03) | `limit` | major | The JSON envelope of an exhausted test item names `outputBytes` alone and loses `testReductions` and the suite result |
| [RQ-04](#rq-04) | `status` | major | `authority` is an exact empty list wherever no statement holds the subject |
| [RQ-05](#rq-05) | `status` | minor | The obligations of a sound body are `unavailable` beside an unrelated type error |
| [RQ-06](#rq-06) | `specification` | minor | `signature.declaration` beside an unrelated type error: two sentences disagree |
| [RQ-07](#rq-07) | `status` | minor | A position in a comment answers exact semantic fields |
| [RQ-08](#rq-08) | `status` | minor | A role the grammar slot decides is `unavailable` |
| [RQ-09](#rq-09) | `case` | minor | A token inside an application answers with the application's facts under the token's `nodeId` |
| [RQ-10](#rq-10) | `subject` | minor | Section slots: three absent sections share one `nodeId`, and a present one names a node its `source` does not hold |
| [RQ-11](#rq-11) | `behaviour` | minor | A member has two shapes, by the kind of the subject |
| [RQ-12](#rq-12) | `behaviour` | minor | A choice made in a test body exports no checked edge |

## 3. Probes

A probe is one attempt to make the tool contradict a chapter. Each probe
runs the command line on a tree, a small workspace written outside the
repository for that probe alone. The table lists every probe, 43 in all:
27 hold, 15 fail, and 1 was not run. A probe **holds** when the tool did
what the chapters say, and **fails** when it led to a finding. The probes
the guide requires are all among them, and each has an answer; the column
"Guide" gives the position of each in the guide's list.

In a command line, `TREE` is the directory of the tree. A tree holds, unless
the probe says otherwise, the project file

```text
{format: @project.v2 package: {name: "t" version: "0.1.0"} targets: [{name: @app kind: @lib root: "src/app"}] dependencies: [:]}
```

as `project.vibon`. A position subject is `path:offset`, the offset counted
in bytes from 0.

| Probe | Guide | What was tried | Answer | Finding |
| --- | --- | --- | --- | --- |
| P01 | 1 | A role taken from the token's look: `@std.io` in an expression and in a `use`, a parameter named `i32`, `true`, `void`, a type name | holds: `@atomValue` and `@entityReference`, `@localBinding`, `@codeReference`, `@literal`, `@codeReference` | |
| P02 | 1 | The role of a declared name: an interface member, an `impl` member, a variant case | fails: all three are `unavailable` | RQ-08 |
| P03 | 1 | The role of a literal pattern, of the entry atom of a project file, and the type of the receiver of a projection | fails: `unavailable` | RQ-08 |
| P04 | 2 | A fact that stays `exact` in a body with an error: the binder a failed call initializes, and the uses of that binder | fails: the call is `recovered`, the binder and its uses are `exact` | RQ-02 |
| P05 | 3 | A node whose fields share one status: the failed call `double("x")` | holds: its role is `exact`, its observed type `recovered`, its application `unavailable` | |
| P06 | 4 | An effect fact readable before the body's verdict: a body rejected by `@effect.outsideCeiling` | holds: `performed`, `application`, and `awaited` are `unavailable`, the ceiling `exact` | |
| P07 | 4 | A body rejected by a guard of its header, and a body whose row names a type | holds: `performed` is `unavailable`; the invalid row leaves the ceiling `unavailable` too | |
| P08 | 4 | A rejected anonymous `proc`, read inside it and at the body that holds it | holds: `performed` is `unavailable` at both | |
| P09 | 4 | The caller of a procedure whose body is rejected | holds: the caller's rows come from the callee's declared row, which is exact | |
| P10 | 4 | A sound procedure beside a body with a syntax error, in one module | fails: every effect and type field of the sound procedure is `unavailable` | RQ-01 |
| P11 | 5 | A type expanded instead of referenced: a generic record of a declared type and a list of it, an interface value, an anonymous function | holds: each declared type is `{kind: @declared, path, seed, arguments}` | |
| P12 | 6 | A `nodeId` two positions share: a parenthesis inside an application | fails: the token's `nodeId` carries the application's type | RQ-09 |
| P13 | 6 | A `nodeId` two subjects share: the absent sections of one declaration | fails: three slot subjects answer one `nodeId` | RQ-10 |
| P14 | 7 | A query that reads a file after the capture, by reading: every read of the file system on the path of `query` | holds: `query` takes the capture; no file is opened under `query/`, `slot.rs`, or the checker | |
| P15 | 7 | The same by probe on a case-insensitive file system: `SRC/APP/UNI.VIB:7`, `@"PROJECT.VIBON"`, a path with `\`, `./`, `..`, `//` | holds: each is invalid input, so the path is matched against the capture and not opened | |
| P16 | 8 | A captured snapshot over the nesting limit, queried by position in the deep module and in a sound one, by entity, by `@workspace`, by data document, by data slot, by an unknown entity, an unknown file, and an offset past the end | holds: all nine answer status `unknown`, `@tool.limitExceeded`, `limits.reached: ["sourceNesting"]`, an empty payload, and the captured revision | |
| P17 | 8 | A capture fault (an unclosed project file) and a diagnostic-code subject | holds: `workspaceRevision: null` for both, the code subject `@command.ok` | |
| P18 | 9 | A checked edge the facts do not export: a static selection, a destination dispatch, a default member, a bound's conformance, a coercion to an interface value, a `requires` guard, an anonymous function, a module value | holds: each exports its edges from the enclosing declaration | |
| P19 | 9 | A default member that calls a member through `Self` | holds: the selection is `closed`, the activation's evidence, and a default taken through `Self` in `@std.iter` exports its `@defaultMember` edge | |
| P20 | 9 | A static selection in a test body | fails: no edge, and the test's witness record lists no choice | RQ-12 |
| P21 | 10 | A tail loop that is not counted | holds: `@test.exhausted`, `limits.reached: ["testReductions"]` | |
| P22 | 11 | A test-world operation that is not charged: 17 operations, each awaited 202,500 times in an otherwise cheap loop | holds: every one ends `@test.exhausted` | |
| P23 | 11 | A grant narrowing (`DirStat.sub`) in the same loop | holds: `@test.passed`; a narrowing is no operation and costs the reductions of its evaluation | |
| P24 | 12 | A suite whose items reach both limits | holds: `limits.reached: ["memory","testReductions"]`, `@command.operationalFailure`, the passing item kept | |
| P25 | 13 | A failed item followed by an exhausted one | holds: `@command.operationalFailure`, exit 3 | |
| P26 | 13 | The JSON envelope of a run whose one item is exhausted by test-world operations | fails: `outputBytes` alone, `@command.diagnostics`, exit 1 | RQ-03 |
| P27 | 14 | A test run that reaches the runner without the admission hook, by reading | holds: the admission is the first act of the one runner, and every other caller of the interpreter's test entry is a test | |
| P28 | 14 | The same by probe: an endless test under `--expect-approval` with a digest no approval has | holds: `@project.staleApproval`, no item run, the command returns at once | |
| P29 | 15 | The `source` member of an import, a test, an `impl` block, an entity with comments around it, a data field, a dict entry | holds: each is the slot's node alone | |
| P30 | 15 | The `source` member of a section and its `nodeId` | fails: the two spans differ | RQ-10 |
| P31 | 15 | A slot that resolves where the edit engine would resolve another | holds: `query` and `edit` call one resolver, `slot::resolve`; `.impl` alone, `.impl.(0)`, and an absent data field are invalid input for both | |
| P32 | 15 | Ordinals of a data list: `(0)`, `(0u8)`, `(0i32)`, `(00)`, `(-0)`, `(1)` on a list of one | holds: the first four select the entry, the last two are invalid input | |
| P33 | | A sound module beside a module with an unknown name, a missing import, a redeclaration, a syntax error, an unknown type | fails: every semantic field of the sound module is `unavailable` | RQ-01 |
| P34 | | A sound module beside a module with a type error: `signature.obligations` | fails: `unavailable` | RQ-05 |
| P35 | | The same tree: `signature.declaration` | fails: `unavailable`, where two sentences disagree | RQ-06 |
| P36 | | `authority` at an entity, a slot, a parameter, a keyword of the header | fails: an exact empty list | RQ-04 |
| P37 | | A position in a comment, inside a body and at the top of a module | fails: exact effect and signature fields | RQ-07 |
| P38 | | One member at a position, an entity, a slot, and `@workspace` | fails: two shapes | RQ-11 |
| P39 | | Offsets at a boundary of two tokens | holds: the later token answers, so a span is half-open | |
| P40 | | The end of a file with and without a final newline, and an empty file | holds: the last node whose end is the offset; the `@source` node `0-0` | |
| P41 | | An offset inside a character of several bytes, one past the end, and the spellings `007`, `+7`, `7 ` | holds: the first two are invalid input, and so are `+7` and `7 `; `007` is read as 7 | |
| P42 | | A zero-width recovery node: the missing `endmatch` of an unclosed `match` | holds: the `@missing` node `130-130` answers at its offset, category `recovery`, status `recovered`; the nodes beside it are `exact` | |
| P43 | | A position in a module of a dependency package | not run: no tree with a dependency was written | |

## 4. Invariants

### I5: one captured revision

> A query answers from one captured revision, names it, and rereads no
> disk; a captured snapshot that reached a limit still names its revision.

The invariant holds. The command captures once
(`crates/vibra-cli/src/query.rs`, `run`) and hands the capture to
`query::query`. Under `crates/vibra-workspace/src/query/`, in `slot.rs`,
and in the crates of the checker no function opens a file; the approval
state the command reports after the answer is read from the same snapshot.
Probe P15 tried to make the tool open a file the capture does not hold by
spelling a captured path in another case, with `\`, and with `.` and `..`:
each is invalid input. Probe P16 queried a snapshot over the nesting limit
through nine subjects, and every answer names the captured revision; only
a capture fault and a diagnostic-code subject answer
`workspaceRevision: null` (P17), as
[Q36](../spec-questions.md#q36-a-query-over-a-snapshot-the-limit-or-a-capture-fault-stops)
and [Q37](../spec-questions.md#q37-the-diagnostic-code-subject) decide.

### I16: every test item ends within its limits

> Every evaluation and every test item ends within a stated work and
> memory limit with an incomplete outcome, never a program value; an
> operation of the test world is charged deterministically.

The invariant holds in the interpreter and fails in the report of one
format. The machine counts a reduction before it evaluates each step
(`crates/vibra-interp/src/machine.rs`, `execute` and `charge`), a tail call
is a step like any other (P21), and each of the 17 operations of the test
world that P22 tried is charged at its call
(`crates/vibra-interp/src/host.rs`, `operation` and `test_world`). An item
that reaches a limit ends `@test.exhausted`, the other items keep their
results, and the suite follows the precedence (P24, P25). The one runner
admits the run before it runs an item (P27, P28).

The bytes of a reply are charged after the host returned it, since they are
not known before; this was read and not probed. The JSON envelope of an
item that the test-world operations exhaust does not name the limit the
item reached: [RQ-03](#rq-03).

### I18: each field has its own status

> A structural fact never implies the source checked; each semantic field
> is `exact`, `recovered`, or `unavailable` on its own, established by the
> layer that decides it; a complete fact stays `exact` beside an unrelated
> broken module; a rejected body shows no exact rows.

Two clauses hold and two fail. A structural record says nothing of the
check: in the tree of RQ-01 the `syntax` member is `exact` at a position
whose every semantic field is `unavailable`. A rejected body shows no exact
row through any of the ways P06 to P09 tried. One node carries three
statuses (P05).

"A complete fact stays `exact` beside an unrelated broken module" holds only
when the other module's error is a type error: any error of resolution or
of syntax, in any module, removes every semantic fact of the workspace
([RQ-01](#rq-01)), and a type error removes the obligations
([RQ-05](#rq-05)). "Established by the layer that decides it" fails where a
fact is derived from a recovered one ([RQ-02](#rq-02)), where the
projection states an exact empty `authority` no layer decided
([RQ-04](#rq-04)), and in a comment ([RQ-07](#rq-07)).

### I19: the node at an offset

> A position offset is on a character boundary, at most the end of the
> file; the smallest containing node wins, a zero-width recovery node
> first, the deepest then source order.

The invariant holds for the structural record. Probes P39 to P42 tried the
boundary of two tokens, the end of a file with and without a newline, an
empty file, an offset inside a character, an offset past the end, and a
zero-width recovery node beside whitespace; each answer is the node the
sentence selects. The semantic members do not always answer for that node:
at a token that carries no fact they answer for the nearest enclosing node
that does ([RQ-09](#rq-09)).

## 5. The findings in full

An observation quotes members of the JSON envelope the command printed, one
member to a line, as `path: value` with the value as printed; a path that
starts with `metadata` lies in `payload`. A digest is cut to its first
seven hexadecimal digits and `…`. The step reports named
below are the reports the builders of steps 09 to 22 wrote; a finding a
report already recorded stays in this list and says which report.

### RQ-01

**One resolution or syntax error makes every semantic fact of every sound
module `unavailable`.**

Class `status`. Severity major.

Probe. Tree with two modules:

```text
src/app/sound.vib
fn main returns r: I32 do
  let a be 1i32 endlet
  return a
endfn

src/app/broken.vib
fn bad returns r: I32 do
  return nope
endfn
```

```text
vibra --format json --workspace TREE query src/app/sound.vib:58 --include context,type,signature,effects
```

Offset 58 is the `a` of `return a`.

Observed. Exit 0, `"result":"@command.ok"`:

```text
payload.identity: {"kind":"@fn","canonical":"sha256:80a74ce…"}
metadata.context: {"context":{"status":"unavailable","value":null},"declarationCandidates":{"status":"unavailable","value":null},"identity":{"status":"unavailable","value":null},"nodeId":"src/app/sound.vib#58-59","role":{"status":"unavailable","value":null},"visibleImports":{"status":"unavailable","value":null},"visibleLocals":{"status":"unavailable","value":null}}
metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"unavailable","value":null}}
metadata.signature: {"application":{"status":"unavailable","value":null},"declaration":{"status":"unavailable","value":null},"obligations":{"status":"unavailable","value":null},"pattern":{"status":"unavailable","value":null}}
metadata.effects: {"application":{"status":"unavailable","value":null},"authority":{"status":"unavailable","value":null},"awaited":{"status":"unavailable","value":null},"enclosing":{"status":"unavailable","value":null},"target":{"status":"unavailable","value":null}}
```

With `broken.vib` removed, the same command answers

```text
metadata.context.role: {"status":"exact","value":"@localBinding"}
metadata.context.context: {"status":"exact","value":"returnOperand"}
metadata.context.identity: {"status":"exact","value":{"canonical":"binder:src/app/sound.vib:32-33","kind":"@localBinding"}}
metadata.type: {"expectedType":{"status":"exact","value":"@i32","written":true},"observedType":{"status":"exact","value":"@i32"}}
```

The answer is the same, every field `unavailable`, when `broken.vib` holds
instead a missing import (`use @app.missing.Thing enduse`), two functions of
one name, a syntax error (`return (1i32`), or an unknown type
(`returns r: Nope`); and at the entity subject `@app.sound.main`. It is
also the same inside one module: with a `let x be endlet`
(`@syntax.invalidForm`) in the body of one procedure, every field of
`type` and `effects` of a sound procedure declared after it is
`unavailable`.

Contradicts. 05, "Structural position and semantic envelope": "A complete
fact stays `exact` beside an unrelated broken module." 07, "Recovery":
"Later phases use the valid subtrees and suppress errors that only repeat
an earlier one." and "A valid node beside a recovery stays exact."

Decided in `crates/vibra-types/src/check/mod.rs`, `check_with`, which
returns a rejected result with no facts when the resolution has an error;
and in `crates/vibra-workspace/src/query/semantic.rs`, `envelope_at`, and
`crates/vibra-workspace/src/query/effects.rs`, `facts`, which drop the
resolution when it has an error.

The report of step 12 records this behaviour of `check_with` and names both
sentences. A fix must make the facts of what resolved survive an error
elsewhere.

### RQ-02

**A fact computed from a `recovered` fact is `exact`.**

Class `status`. Severity major.

Probe. Tree with `src/app/main.vib`:

```text
fn pick(T) takes {a: T b: T} returns r: T do
  return a
endfn

fn main takes {p: I32} returns r: I32 do
  let y be pick(1i32 "x") endlet
  let w be pick("x" 1i32) endlet
  let z be I32.add(y p) endlet
  return z
endfn
```

`vibra check` reports `@type.argumentMismatch` twice, at lines 6 and 7.

```text
vibra --format json --workspace TREE query src/app/main.vib:119 --include type,context
vibra --format json --workspace TREE query src/app/main.vib:110 --include type,context
vibra --format json --workspace TREE query src/app/main.vib:143 --include type,context
vibra --format json --workspace TREE query src/app/main.vib:189 --include type,context
vibra --format json --workspace TREE query src/app/main.vib:176 --include type,context
```

The offsets are, in order: inside `pick(1i32 "x")`, the binder `y`, the
binder `w`, the use of `y` in `I32.add(y p)`, and the binder `z`.

Observed.

```text
:119 metadata.context.nodeId: "src/app/main.vib#115-129"
:119 metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"recovered","value":"@i32"}}
:110 metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":"@i32"}}
:143 metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":{"arguments":[],"kind":"@declared","path":"@std.str.Str","seed":"sha256:29dc059…"}}}
:189 metadata.type: {"expectedType":{"status":"exact","value":"@i32","written":false},"observedType":{"status":"exact","value":"@i32"}}
:176 metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":"@i32"}}
```

The checker could not decide `T` for either call: it reports the first
call as a recovered `I32` and the second, with the operands exchanged, as a
recovered `Str`. The binder each call initializes is then `exact` at that
guessed type, and so are the use of the binder, the application
`I32.add(y p)` (`"positional":["@i32","@i32"]`, status `exact`), and the
binder `z`.

Contradicts. 05, "Structural position and semantic envelope": "An
incomplete fact is `recovered`; it is not an exact lower bound." 07,
"Recovery": "They never fill an unknown proof or effect with a successful
value."

Decided in `crates/vibra-types/src/check/facts.rs`, `record_expr` and
`record_pattern`: the observed type is `exact` whenever the expression
itself produced a checked node, whatever the status of the facts it read.

A fix must make a fact that rests on a recovered fact at most `recovered`.

### RQ-03

**The JSON envelope of an exhausted test item names `outputBytes` alone and
loses `testReductions` and the suite result.**

Class `limit`. Severity major.

Probe. Tree with `src/app/main.vib` holding
`fn one returns r: I32 do return 1i32 endfn` and `tests/main.vib`:

```text
use @std.assert enduse

use @std.test.TestWorld enduse

use @std.time.WallClock enduse

test "wall" takes {world: TestWorld} performs {TestWorld WallClock} do
  let {wall: w} be await TestWorld.clocks(world) endlet
  await wallOuter(w 450u64)
endtest

proc wallInner takes {g: WallClock k: U64} returns done: Void performs {WallClock} do
  if Equatable.equal(k 0u64) then return void endif
  let _ be await WallClock.read(g) endlet
  return await wallInner(g U64.sub(k 1u64))
endproc

proc wallOuter takes {g: WallClock j: U64} returns done: Void performs {WallClock} do
  if Equatable.equal(j 0u64) then return void endif
  await wallInner(g 450u64)
  return await wallOuter(g U64.sub(j 1u64))
endproc
```

```text
vibra --format json --workspace TREE test
vibra --workspace TREE test
```

Observed. The JSON format, exit 1:

```text
{"schemaVersion":2,"toolVersion":"0.0.1","command":"test","workspaceRevision":"sha256:85f83fe…","status":"unknown","result":"@command.diagnostics","diagnostics":[{"schemaVersion":2,"code":"@tool.limitExceeded","level":"@error","message":"the envelope would exceed `outputBytes`, 16777216 bytes","primarySpan":{"sourceId":null,"start":0,"end":0,"startPosition":{"line":1,"column":1},"endPosition":{"line":1,"column":1}},"related":[],"notes":[],"fixes":[]}],"limits":{"profile":"m1Default","reached":["outputBytes"],"complete":false},"approvals":[],"payload":{"selected":1,"passed":0,"failed":1,"tests":[],"approvals":[]}}
```

The human format of the same run, exit 3:

```text
@tests.main."wall" @test.exhausted
  diagnostic: @tool.limitExceeded
passed 0, failed 1, selected 1
@error @tool.limitExceeded: the limit of 100000000 reductions of a test item is reached
```

The item reached the work limit of a test item, whose name in
`limits.reached` is `testReductions`. Its audit trace holds one event for
each of about 97,000 operations, so the envelope passes the bound on the
JSON envelope, `outputBytes`, and the envelope that replaces it names that
bound alone. The two formats of one run differ in the exit code and the
result.

Contradicts. 05, "Program arguments, execution and evaluation": "Each limit
a command reaches is `@tool.limitExceeded` and is named in
`limits.reached`". 05, "Tests and selection": "the suite result follows
this precedence: trap, operational exhaustion, unavailable, test failed,
ok". [Q27](../spec-questions.md#q27-a-work-limit-for-a-test-item):
"`limits.reached` naming `testReductions`, `complete: false`".
[Q28](../spec-questions.md#q28-the-output-limit-of-every-command) gives
the envelope that replaces an oversized one "`limits.reached:
["outputBytes"]`" and does not say what it holds when another limit was
reached before; the review does not decide between that list and the
sentence of the chapter.

Decided in `crates/vibra-schema/src/envelope.rs`, `Envelope::exhausted`,
which builds the replacing envelope from the output bound alone; the
command that hands it the oversized envelope is
`crates/vibra-cli/src/test.rs`, `run`.

The report of step 22 records that this kind of run exceeds `outputBytes`
through the CLI; it does not record the lost limit or the changed result.
A fix must make the replacing envelope name every limit the run reached and
keep the result the suite's precedence gives.

### RQ-04

**`authority` is an exact empty list wherever no statement holds the
subject.**

Class `status`. Severity major.

Probe. Tree with `src/app/main.vib`:

```text
use @std.io.StdoutText enduse

use @std.io.IoError enduse

proc emit
  takes {out: StdoutText}
  returns outcome: Result(Void IoError)
  performs {StdoutText}
  do
    return await StdoutText.write(out "x")
endproc
```

```text
vibra --format json --workspace TREE query @app.main.emit --include effects
vibra --format json --workspace TREE query @app.main.emit.takes --include effects
vibra --format json --workspace TREE query src/app/main.vib:78 --include context,effects
vibra --format json --workspace TREE query src/app/main.vib:207 --include context,effects
vibra --format json --workspace TREE query src/app/main.vib:168 --include context,effects
```

Offset 78 is the parameter `out`, 207 is `endproc`, and 168 is the `out` in
the body.

Observed.

```text
@app.main.emit        metadata.effects.authority: {"status":"exact","value":[]}
@app.main.emit.takes  metadata.effects.authority: {"status":"exact","value":[]}
:78   metadata.context.visibleLocals: {"status":"unavailable","value":null}
:78   metadata.effects.authority: {"status":"exact","value":[]}
:207  metadata.context.visibleLocals: {"status":"unavailable","value":null}
:207  metadata.effects.authority: {"status":"exact","value":[]}
:168  metadata.context.visibleLocals: {"status":"exact","value":[{"identity":{"canonical":"binder:src/app/main.vib:78-81","kind":"@localBinding"},"name":"out"}]}
:168  metadata.effects.authority: {"status":"exact","value":[{"leaf":null,"limits":null,"name":"out","operationInterface":{"path":"@std.io.StdoutText","seed":"sha256:fe4d0fc…"},"policy":null,"status":"unavailable"}]}
```

Outside the body the tool states exactly that no grant is known, at the
procedure that takes one, while the list of visible locals at the same
positions is `unavailable`. The same exact empty list answers at the entry
of a target whose three grants a recipe binds (the tree of the case
`V2-TOOL-query-effects-target`, subject `@app.main.main`), at a comment, and
at a slot of a data document.

Contradicts. 05, "Workspace queries": "Unknown never means \"no
authority\"." 05, "Effect and authority projections", the row of
`authority`: "the
grant projections known at this position and, explicitly, what is unknown.
It grants nothing."
[Q35](../spec-questions.md#q35-the-effects-value-at-a-position):
"for every other binding they are `null` with `status: unavailable`, which
is the explicit unknown".

Decided in `crates/vibra-workspace/src/query/effects.rs`, `authority_json`,
which returns an exact empty list when no region of visible locals holds
the span. The documentation comment of that function says the field is
"unavailable at an entity or a slot, outside every statement".

The report of step 21 records the exact empty list as an open question
("Outside every statement and guard (at an entity, a slot, or a row), it
is an exact `[]`"). A fix must make the field say that nothing is known
where no binding is in scope.

### RQ-05

**The obligations of a sound body are `unavailable` beside an unrelated
type error.**

Class `status`. Severity minor.

Probe. The tree of RQ-01 with `src/app/broken.vib` holding

```text
fn bad returns r: I32 do
  return "x"
endfn
```

```text
vibra --format json --workspace TREE query @app.sound.main --include signature,type
```

Observed.

```text
metadata.signature.obligations: {"status":"unavailable","value":null}
metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":{"kind":"@fn","labels":{},"parameters":[],"result":"@i32"}}}
```

With `broken.vib` removed: `metadata.signature.obligations:
{"status":"exact","value":[]}`. The type of the same entity stays `exact`
beside the type error; its obligations do not.

Contradicts. 05, "Structural position and semantic envelope": "A complete
fact stays `exact` beside an unrelated broken module."

Decided in `crates/vibra-workspace/src/query/semantic.rs`,
`obligations_in`, which answers only when the types of the whole check are
known (`CheckResult::types_known`).

The report of step 16 records this as an open question ("Is the obligation
list such a fact?").

### RQ-06

**`signature.declaration` beside an unrelated type error: two sentences
disagree.**

Class `specification`. Severity minor.

Probe. The tree and the command line of RQ-05.

Observed.

```text
metadata.signature.declaration: {"status":"unavailable","value":null}
```

With `broken.vib` removed:

```text
metadata.signature.declaration: {"status":"exact","value":{"binders":[],"typeInfo":{"kind":"@fn","labels":{},"parameters":[],"result":"@i32"}}}
```

The sentences. 05, "Structural position and semantic envelope", says of
`declaration`: "it is `exact` with `null` where there is no such declaration
or it has no signature record, and `unavailable` when the checker's types
are not known." The same section says: "A complete fact stays `exact`
beside an unrelated broken module." The signature record of
`@app.sound.main` is complete, and the checker's types are not known
because of `broken.vib`. The tool follows the first sentence. The review
does not decide.

Decided in `crates/vibra-workspace/src/query/semantic.rs`,
`declaration_signature`.

### RQ-07

**A position in a comment answers exact semantic fields.**

Class `status`. Severity minor.

Probe. Tree with `src/app/model.vib` (the tree of RQ-08, RQ-10, and RQ-11
too):

```text
use @std.io.StdoutText enduse

interface Printable
  fn render takes {value: Self} returns text: Str endfn
endinterface

type User of {name: Str}
  visibility @public
  impl Printable
    fn render takes {value: Self} returns text: Str do
      return value.name
    endfn
  endimpl
endtype

// leading comment of one
fn one returns r: I32 do return 1i32 endfn // trailing

proc quiet returns r: Void performs {} do return void endproc

fn bare returns r: Void do
  // only a comment
  return void
endfn
```

```text
vibra --format json --workspace TREE query src/app/model.vib:466 --include syntax,context,effects,signature
```

Offset 466 is the start of `// only a comment`.

Observed.

```text
metadata.nodeId: "src/app/model.vib#466-483"
metadata.syntax.syntaxKind: "@comment"
metadata.syntax.category: "trivia"
metadata.context.context: {"status":"exact","value":"trivia"}
metadata.effects.enclosing.status: "exact"
metadata.effects.enclosing.value.kind: {"status":"exact","value":"function"}
metadata.effects.enclosing.value.performed: {"status":"exact","value":{"roots":[]}}
metadata.effects.application: {"status":"exact","value":null}
metadata.effects.awaited: {"status":"exact","value":null}
metadata.effects.target: {"status":"exact","value":null}
metadata.effects.authority: {"status":"exact","value":[]}
metadata.signature.declaration: {"status":"exact","value":{"binders":[],"typeInfo":{"kind":"@fn","labels":{},"parameters":[],"result":"@void"}}}
```

At the comment before `fn one` (offset 292) the fields are exact as well,
with `metadata.effects.enclosing: {"status":"exact","value":null}`.

Contradicts.
[Q32](../spec-questions.md#q32-position-subjects-at-a-boundary-at-the-end-in-trivia-and-elsewhere):
"In a comment the node is the comment leaf, category `trivia`, and every
semantic field is `unavailable`." For the one field `context` the chapter
and the answer disagree, and the review does not decide: 05 lists `trivia`
among the contexts, which a comment alone could carry.

Decided in `crates/vibra-workspace/src/query/semantic.rs`, `envelope_at`
(the `trivia` context) and `declaration_signature`, and in
`crates/vibra-workspace/src/query/effects.rs`, `effects`, which answers for
the enclosing body whatever the node is.

### RQ-08

**A role the grammar slot decides is `unavailable`.**

Class `status`. Severity minor.

Probe. The tree of RQ-07, and a second tree with `src/app/main.vib`:

```text
type User of {name: Str age: I32} endtype

type Shape
  case dot
  case box {width: I32 height: I32}
endtype

let limit: I32 be 7i32 endlet

fn pick takes {u: User s: Shape n: I32} returns r: I32 do
  let who be u.name endlet
  let k be match n
    case 0i32 limit
    case limit 1i32
    case _ I32.add(u.age n)
  endmatch endlet
  return match s
    case Shape.dot() k
    case Shape.box(width: w height: _) I32.mul(w k)
  endmatch
endfn
```

```text
vibra --format json --workspace TREE query src/app/model.vib:56 --include syntax,context
vibra --format json --workspace TREE query src/app/model.vib:191 --include syntax,context
vibra --format json --workspace TREE2 query src/app/main.vib:61 --include context
vibra --format json --workspace TREE2 query src/app/main.vib:254 --include syntax,context,type,signature
vibra --format json --workspace TREE2 query src/app/main.vib:212 --include syntax,context,type,signature
```

The offsets are, in order: the name `render` in the interface, the name
`render` in the `impl`, the case name `dot`, the literal pattern `0i32`,
and the `u` of `u.name`.

Observed.

```text
model.vib:56   metadata.context.role: {"status":"unavailable","value":null}
model.vib:56   metadata.context.identity: {"status":"unavailable","value":null}
model.vib:191  metadata.context.role: {"status":"unavailable","value":null}
model.vib:191  metadata.context.identity: {"status":"unavailable","value":null}
main.vib:61    metadata.context.role: {"status":"unavailable","value":null}
main.vib:61    metadata.context.identity: {"status":"unavailable","value":null}
main.vib:254   metadata.context.role: {"status":"unavailable","value":null}
main.vib:254   metadata.context.context: {"status":"unavailable","value":null}
main.vib:254   metadata.signature.pattern.value.kind: "@literal"
main.vib:212   metadata.context.role: {"status":"exact","value":"@localBinding"}
main.vib:212   metadata.type.observedType: {"status":"unavailable","value":null}
```

The names of the top-level declarations of the same trees are
`@declaration` with their identity (`User` at `main.vib:5`: `"role":
{"status":"exact","value":"@declaration"}`). The sibling patterns of the
literal, `limit` and `_`, have the context `branch`. In the tree of the case
`V2-TOOL-query-effects-target`, the entry atom of the project file
(`project.vibon:119`, `@app.main.main`) has the role and the identity
`unavailable` as well.

Contradicts. 05, "Structural position and semantic envelope", "Roles": "A
use that binds to a declaration (a function, type, interface, constant,
member, or variant), a `performs` entry included, is `@codeReference` with
the declaration's identity, and a declaration's own name where it is
declared is `@declaration`."; "A role comes from the grammar or schema
slot, not from how the token looks"; "A project entry, driver, or policy
reference resolves only because its typed data slot says so." For the
receiver `u`, the chapter says only that query results "report the grammar
slot, visible locals and imports, expected and observed types".

Decided in `crates/vibra-types/src/check/facts.rs`: `Recorder::slots` and
`Recorder::walk`, the walk that gives each slot its role and context,
record `NodeRole::Declaration` for functions, types, module values, and
associated types alone, and give a literal pattern no role; `record_expr`
gives the name at the head of a projection a role and an identity and no
observed type.

### RQ-09

**A token inside an application answers with the application's facts under
the token's `nodeId`.**

Class `case`. Severity minor.

Probe. Tree with `src/app/main.vib`:

```text
fn double takes {n: I32} returns r: I32 do
  return I32.add(n n)
endfn

fn main takes {p: I32} returns r: I32 do
  let y be double("x") endlet
  let z be I32.add(y p) endlet
  let ok be I32.add(p 1i32) endlet
  let q be double(p p) endlet
  return I32.add(z ok)
endfn
```

```text
vibra --format json --workspace TREE query src/app/main.vib:193 --include syntax,type
vibra --format json --workspace TREE query src/app/main.vib:193 --include context,signature
```

Offset 193 is the `(` of `I32.add(p 1i32)`.

Observed.

```text
--include syntax,type
metadata.nodeId: "src/app/main.vib#193-194"
metadata.syntax.syntaxKind: "@punctuation"
metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":"@i32"}}

--include context,signature
metadata.nodeId: "src/app/main.vib#193-194"
metadata.context.nodeId: "src/app/main.vib#186-201"
metadata.context.role: {"status":"exact","value":"@application"}
metadata.signature.application.value.kind: "@function"
```

The payload names the parenthesis as the node. The members `type` and
`signature` hold the facts of the application `186-201` and carry no
`nodeId` of their own; only `context` says which node the facts belong to.
A consumer that asked for `type` alone joins an exact `I32` to a
punctuation token.

Contradicts. 05, "Structural position and semantic envelope": "A position
query selects the smallest non-empty syntax node that contains the offset."
and "At a position, `application` and `pattern` are the node's facts";
"`nodeId` is `<sourceId>#<start>-<end>`. A consumer joins facts by
`(workspaceRevision, sourceId, nodeId)`, never by spelling." The semantic
envelope of the chapter has one `nodeId`.

The case `conformance/cases/TOOL/V2-TOOL-query-mixed-status-node` pins this
behaviour: its subject `src/app/main.vib:113` is the `(` of `double("x")`,
and its expectation holds the facts of the application with
`"nodeId": "src/app/main.vib#107-118"` in `context`.

Decided in `crates/vibra-workspace/src/query/semantic.rs`, `fact_node`,
which answers the innermost node with a fact that holds the selected node.

### RQ-10

**Section slots: three absent sections share one `nodeId`, and a present
one names a node its `source` does not hold.**

Class `subject`. Severity minor.

Probe. The tree of RQ-07.

```text
vibra --format json --workspace TREE query @app.model.one.requires --include source
vibra --format json --workspace TREE query @app.model.one.ensures --include source
vibra --format json --workspace TREE query @app.model.one.visibility --include source
vibra --format json --workspace TREE query @app.model.one.do --include source
vibra --format json --workspace TREE query @app.model.bare.do --include source
```

Observed. Each answers `"resolvedKind":"slot"`.

```text
@app.model.one.requires    metadata.nodeId: "src/app/model.vib#339-339"  source span 339-339, text ""
@app.model.one.ensures     metadata.nodeId: "src/app/model.vib#339-339"  source span 339-339, text ""
@app.model.one.visibility  metadata.nodeId: "src/app/model.vib#339-339"  source span 339-339, text ""
@app.model.one.do          metadata.nodeId: "src/app/model.vib#340-354"  source span 343-354, text "return 1i32"
@app.model.bare.do         metadata.nodeId: "src/app/model.vib#461-497"  source span 486-497, text "return void"
```

The spans of `source` are `metadata.source.span.start` and `.end`. Three
subjects that name three sections answer one `nodeId`, and nothing in the
payload says that the section is absent. For a present section the `nodeId`
spans the reserved word and its operand, while `source` holds the operand
alone, which is also what `edit replace` takes for that slot; in
`@app.model.bare.do` the `source` leaves out the comment that opens the
body.

Contradicts. 05, "Structural position and semantic envelope": "`nodeId` is
`<sourceId>#<start>-<end>`. A consumer joins facts by `(workspaceRevision,
sourceId, nodeId)`, never by spelling." 05, "Transactional edit plans": "A
slot is one child of a list the grammar makes variable … or one named
section of a declaration, present at most once." and "Each operation names
a slot and, for `replace`, the source text of exactly one node of the kind
the slot holds". The chapter does not say which span a section's `nodeId`
names, nor what an absent section answers.

Decided in `crates/vibra-workspace/src/query/subject.rs`, `resolve_subject`,
which takes the slot's span as the payload's `nodeId`, and in
`crates/vibra-workspace/src/query/semantic.rs`, `slot_source` and
`operand_span`.

### RQ-11

**A member has two shapes, by the kind of the subject.**

Class `behaviour`. Severity minor.

Probe. The tree of RQ-07.

```text
vibra --format json --workspace TREE query @app.model.one --include context,type
vibra --format json --workspace TREE query @app.model.one.do --include context,type,syntax,visibility,signature,effects
vibra --format json --workspace TREE query @workspace --include context,type,signature,effects,diagnostics
```

Observed.

```text
@app.model.one     metadata.type: {"expectedType":{"status":"unavailable","value":null},"observedType":{"status":"exact","value":{"kind":"@fn","labels":{},"parameters":[],"result":"@i32"}}}
@app.model.one.do  metadata.context: {"status":"unavailable","value":null}
@app.model.one.do  metadata.type: {"status":"unavailable","value":null}
@app.model.one.do  metadata.signature: {"application":{"status":"unavailable","value":null},"declaration":{"status":"exact","value":{"binders":[],"typeInfo":{"kind":"@fn","labels":{},"parameters":[],"result":"@i32"}}},"obligations":{"status":"exact","value":[]},"pattern":{"status":"unavailable","value":null}}
@workspace         metadata: {"context":{"status":"unavailable","value":null},"diagnostics":{"status":"unavailable","value":null},"effects":{"status":"unavailable","value":null},"identity":null,"nodeId":null,"resolvedKind":"workspace","signature":{"status":"unavailable","value":null},"type":{"status":"unavailable","value":null}}
```

`type` is a record of two fields at an entity and one `{status, value}` at
a slot; `signature` is a record of four fields at a slot and one
`{status, value}` at `@workspace`; `context`, `syntax`, `visibility`,
`effects`, and `diagnostics` change the same way.

Contradicts. 05, "Structural position and semantic envelope": "A member has
one shape for every kind of subject."

Decided in `crates/vibra-workspace/src/query/mod.rs`, `Member::unavailable`,
which the member functions of `query/semantic.rs` (`context`,
`type_member`, `signature`) answer for a subject the member does not apply
to.

The report of step 16 records the choice: "Where a member does not apply it
is the member `{status: "unavailable", value: null}`".

### RQ-12

**A choice made in a test body exports no checked edge.**

Class `behaviour`. Severity minor.

A checked edge is the record `{from, to, kind, site, instantiation}` the
checker exports for a choice the source does not spell, such as the
implementation a call through an interface selects. The witness of a
declaration, the digest an approval pins, lists each such choice.

Probe. Tree with `src/app/main.vib`:

```text
interface Shown
  visibility @public
  fn render takes {value: Self} returns text: Str endfn
endinterface

type User of {name: Str}
  visibility @public
  impl Shown
    fn render takes {value: Self} returns text: Str do
      return value.name
    endfn
  endimpl
endtype

fn viaStatic takes {u: User} returns text: Str do
  return Shown.render(u)
endfn
```

and `tests/main.vib`:

```text
use @std.assert enduse

use @app.main.Shown enduse

use @app.main.User enduse

test "renders" do
  assert.true(Equatable.equal(Shown.render(User(name: "a")) "a"))
endtest
```

```text
vibra --format json --workspace TREE query tests/main.vib:139 --include signature
vibra --format json --workspace TREE query src/app/main.vib:345 --include signature
```

Both offsets are the `(` of a `Shown.render(…)`. The command line cannot
reach the edges, so the probe is also a test, added to
`crates/vibra-workspace/tests/it/witness.rs`, run, and removed:

```rust
#[test]
fn rq27_probe_edges() {
    let root = PathBuf::from(std::env::var("RQ27_TREE").expect("tree"));
    let inputs = inputs(&root);
    for edge in inputs.edges.iter().filter(|edge| !edge.site.source_id.starts_with('@')) {
        println!("RQ27 EDGE {:?} from={} to={} site={:?}", edge.kind, edge.from, edge.to, edge.site);
    }
    let witnesses = witnesses(&inputs.input, &inputs.resolution, &inputs.edges).expect("witnesses");
    for path in ["@app.main.viaStatic", "@tests.main.\"renders\""] {
        let member = member(&witnesses, path);
        println!("RQ27 MEMBER {path} declaration={} choices={}", member.declaration, member.choices.len());
    }
}
```

```text
cargo test --locked --offline -p vibra-workspace --test it rq27_probe_edges -- --nocapture
```

with the environment variable `RQ27_TREE` set to the tree.

Observed. The two queries answer the same dispatch, one in the test and one
in the function:

```text
tests/main.vib:139    payload.identity: {"kind":"@test","canonical":"sha256:899ce3d…"}
tests/main.vib:139    metadata.signature.application.value.dispatch: {"status":"exact","value":{"contract":"sha256:9d81d13…","destination":false,"member":"sha256:b2a665f…","receiver":{"arguments":[],"kind":"@declared","path":"@app.main.User","seed":"sha256:11805cb…"},"selection":"static"}}
src/app/main.vib:345  payload.identity: {"kind":"@fn","canonical":"sha256:cb8490b…"}
src/app/main.vib:345  metadata.signature.application.value.dispatch: {"status":"exact","value":{"contract":"sha256:9d81d13…","destination":false,"member":"sha256:b2a665f…","receiver":{"arguments":[],"kind":"@declared","path":"@app.main.User","seed":"sha256:11805cb…"},"selection":"static"}}
```

The test prints the edges of the function and none of the test:

```text
RQ27 EDGE Conformance from=sha256:cb8490b… to=sha256:f281a57… site=NodeKey { source_id: "src/app/main.vib", span: 333..348 }
RQ27 EDGE ImplementationMember from=sha256:cb8490b… to=sha256:f281a57….render site=NodeKey { source_id: "src/app/main.vib", span: 333..348 }
RQ27 MEMBER @app.main.viaStatic declaration=sha256:cb8490b… choices=2
RQ27 MEMBER @tests.main."renders" declaration=sha256:899ce3d… choices=0
```

Contradicts.
[Q5](../spec-questions.md#q5-which-references-make-a-witness-dependency):
"every **checked edge**: a choice the checker makes that the source does
not spell, exported by the checker's facts" and "each member lists which
name token binds to which identity and which choice was made at which
site … so that equal witness implies equal meaning."

Decided in `crates/vibra-types/src/check/facts.rs`: `tables` lists the
bodies of functions, module values, and types and no test, so in
`Recorder::choice` a site inside a test has no enclosing declaration and
its edge is dropped.

A fix must make a choice in a test body an edge from the test.
