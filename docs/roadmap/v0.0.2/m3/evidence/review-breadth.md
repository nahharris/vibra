# Review of evaluation, the derived edits, the index, and the references

This document is the evidence of [step 37](../steps/37-review-breadth.md).
It is an adversarial review of nine steps of this milestone: `eval`
(step 15), the expansions of a query (step 29), `edit rename` (step 30),
`edit imports` (step 31), `edit fix` (step 32), the index (step 33), `lint`
and the `format` operation of a plan (step 34), the reference data
(step 35), and the syntax card (step 36). The review reads their code
against [05 Tooling](../../../../spec/05-tooling.md), the other chapters of
the specification, the decided answers of the
[questions](../spec-questions.md), and rows I3, I11, I15, I17, I23, and I24
of the [architecture](../architecture.md). It looks for a program, a
document, or a command line under which an evaluation, an edit, a report, an
index record, or a reference document is other than those texts say. It
changes no code, no case, and no guide.

## 1. Reviewer, machine, and commit

| | |
| --- | --- |
| Reviewing model | `claude-fable-5-2` |
| Commit reviewed | `2845b119` |
| Tool | `target\debug\vibra.exe` built from that commit by `cargo build --locked --offline -p vibra-cli`, `toolVersion` `0.0.1` |
| Machine | Windows 11 Home Single Language, build 10.0.26300; more than 6 GB of memory free before every build and test |
| Probe trees | Under `%TEMP%\vibra-rb37`; none inside the repository |
| Shell | PowerShell 7; every command line below is the tool's own, written after `vibra --format json --workspace TREE` |
| Tests | Three existing tests and five temporary ones of `vibra-workspace`, each run by its name; the temporary tests are in [section 6](#6-the-temporary-tests) and are not in the repository |

The review ran 81 probes. 57 hold and 24 fail or meet a place where the
texts are silent. It has 24 findings: no blocker, 4 major, and 20 minor.

Two words are used throughout. A *tree* is the directory a probe runs in,
given file by file. `LIB` is the one-line project file every library tree
uses unless its own is shown:

```text
{format: @project.v2 package: {name: "t" version: "0.1.0"} targets: [{name: @app kind: @lib root: "src/app"}] dependencies: [:]}
```

The *binding guard* is the check `edit rename` makes on its own plan: it
compares what every name of the modules it touches binds to before and
after, and refuses the plan as `@tool.invalidPlan` when one differs. The
*test seam* `rename::hook::bypass_collisions` is a hook for tests that
makes the guard run where the command would skip it.

A report of a step is the text its author sent when the step ended. The
reports of the nine steps were read once, after every probe had its answer,
only to say where a step had already recorded a finding as a question, a
deviation, or a note. Such a finding stays in the list and names the report.
Probes were run again after that reading only to copy their output on the
small trees this document shows.

## 2. Findings

A finding is a behaviour a probe reproduces and a sentence of a chapter or
of a decided answer contradicts. Its class is the part of the tool it is
observed in: `evaluation`, `rename`, `imports`, `fix` (with `lint` and
`format`), `index` (with the expansions), `reference`, `case` (a conformance
expectation a chapter contradicts), or `specification` (the chapters are
silent or two texts disagree; the review quotes both and does not decide).

The severity is one of three. A `blocker` is an evaluation that reaches a
host, a write that changes what a name binds to, or a claim, an admission,
or the state of an approval, with no statement of it in the report, or a
write begun whose report cannot be returned. A `major` finding is a wrong
edit, plan, report, index record, or reference document that a repair loop
or a person would act on. A `minor` finding is anything else a probe
observes.

| Finding | Class | Severity | Title |
| --- | --- | --- | --- |
| [RB-01](#rb-01) | `fix` | major | An edit traps when a resulting diagnostic is related to a source of the standard library |
| [RB-02](#rb-02) | `rename` | major | The binding guard does not run beside a name error, and a rename that rebinds a name is written |
| [RB-03](#rb-03) | `rename` | major | A rename skips the bare reference of a module that imports the declaration twice, once under an alias |
| [RB-04](#rb-04) | `imports` | major | `edit imports` removes the `@std.assert` import of a test module beside an error of another module |
| [RB-05](#rb-05) | `rename` | minor | `check` accepts a type parameter that shadows a type of its module, so the rename that causes it has no resulting diagnostic |
| [RB-06](#rb-06) | `rename` | minor | A declaration of a `@path` dependency beneath the root is not renameable |
| [RB-07](#rb-07) | `index` | minor | Beside a name error four expansions are unavailable while the index states their records |
| [RB-08](#rb-08) | `index` | minor | Beside a syntax error of another module the index and `declarations` are unavailable |
| [RB-09](#rb-09) | `case` | minor | `V2-TOOL-index-without-expand` expects an index that states no declaration |
| [RB-10](#rb-10) | `index` | minor | `facts.applications` is an empty list for a declaration that has no body |
| [RB-11](#rb-11) | `index` | minor | A member applied through a type parameter is answered with the code of a defect, at no location |
| [RB-12](#rb-12) | `fix` | minor | The safe fix of a missing import is written into a module that declares `assert` |
| [RB-13](#rb-13) | `fix` | minor | A missing `@std.assert` import is not reported, and has no fix, while the module uses `assert` |
| [RB-14](#rb-14) | `fix` | minor | A form that follows a form ending in a comment is printed with no blank line |
| [RB-15](#rb-15) | `fix` | minor | A `lint` preview that fits the output bound is answered with the exhausted envelope |
| [RB-16](#rb-16) | `evaluation` | minor | The reduction limit of an `eval` is given anew to each argument and to the call |
| [RB-17](#rb-17) | `reference` | minor | The card says `await` is allowed only inside a `proc` |
| [RB-18](#rb-18) | `specification` | minor | A rename of a target's entry leaves the `entry` atom of the project file |
| [RB-19](#rb-19) | `specification` | minor | A plan is `complete: false` with no postcondition beside a syntax error of an untouched module |
| [RB-20](#rb-20) | `specification` | minor | An insert into a module and `imports` of that module overlap only when the import block changes |
| [RB-21](#rb-21) | `specification` | minor | An application through an interface states no `callee`, so `calls` at an interface member is empty |
| [RB-22](#rb-22) | `specification` | minor | No command emits the `@index.v2` VIBON document, and the JSON form orders its members by name |
| [RB-23](#rb-23) | `specification` | minor | `members` at a module is unavailable |
| [RB-24](#rb-24) | `specification` | minor | A row that names one interface three times has one diagnostic, so `lint` repairs it in two runs |

Four findings were recorded by a step: RB-02 is a deviation the report of
step 30 states as accepted, RB-09 a deviation in the report of step 33,
RB-13 a note in the second report of step 32 (`m3-32c-report.md`), and RB-20
a rule the report of step 31 states it built.

## 3. Probes

Each row is one probe: what was run or read, the answer, and the finding it
led to. `holds` means the tool did what the texts say. `fails` means a
finding against a sentence, and `silent texts` a finding of the class
`specification`. No probe of the step's list was left without a run.

### Evaluation

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 1 | `eval` of a `fn` that builds the plan of a `proc`, holds it in a local, passes it through a record, and returns a number | holds: the values are 2, 3, and 4, and no plan runs | |
| 2 | `eval` of a `proc`, of a `fn` whose result is a plan, of a `fn` with a function parameter, and of the entry of a `@bin` target | holds: each is invalid input (`is a @proc, not a fn`, `has no value encoding`) | |
| 3 | An argument whose type has a `where`, with the value -5 the invariant refuses, written bare and inside a list, a record type, a variant's payload, an `Option`, a `Dict` value, and a structural record | holds: every position answers `invalid input: argument 1: the value is no value of ...: an invariant or a dict's key order does not hold`; the value 5 is accepted | |
| 4 | Argument documents with dict keys out of order, a repeated key, a wrong width, a wrong suffix, an extra field, a wrong `typeInfo`, and one argument too many or too few | holds: each is invalid input | |
| 5 | `eval` of a generic `fn` and of a `fn` with no type parameter that calls it | holds: the generic subject is invalid input (`is generic`); the wrapper answers 7 | |
| 6 | A tail-recursive loop of 100,000,000 turns | holds: `@tool.limitExceeded`, `limits.reached: ["evalReductions"]`, after 2.7 s | |
| 7 | Three arguments whose invariants and the call's own check of them spend more than 10,000,000 reductions together | fails: the `eval` is `@command.ok` | [RB-16](#rb-16) |
| 8 | `eval` in a tree with an approved `@bin` target, the tree compared byte for byte before and after; `eval.rs` and `evaluate.rs` read for a host context | holds: the tree is unchanged; `evaluate_observed` takes no host context and none is set | |
| 9 | A `fn` whose bare `requires` spends more than half the limit and whose body spends as much again | holds: the guard is discharged under the compile-time limit, as Q24 rules | |

### Rename

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 10 | A rename that rebinds a reference, planned with the collision check bypassed by the test seam, on three shapes: onto a type parameter, onto a parameter the body calls, and onto a function of a `@tests` module ([section 6](#6-the-temporary-tests)) | holds: each is `@tool.invalidPlan` and nothing is written | |
| 11 | The first of those shapes through the command line, with a name error in another module | fails: written, and a name binds to a type parameter | [RB-02](#rb-02) |
| 12 | The same rename in a tree with no error; `check` of a module whose type has the name of a type parameter | fails: `check` accepts the shadowing, so the rename is refused by the guard and has no resulting diagnostic | [RB-05](#rb-05) |
| 13 | A rename whose new name collides only in a `@tests` module | holds: the plan's `resultingDiagnostics` hold `@name.redeclaration` at `tests/t.vib` | |
| 14 | A rename whose new name collides in a module that imports the declaration | holds: `@name.redeclaration` in the importer | |
| 15 | A rename over several documents whose write fails at one move: the existing test `edit_rename::atk_edit_rename_apply_several`, and a `lint` write stopped at its second move ([section 6](#6-the-temporary-tests)) | holds: `applied` is false, each document states its own `written`, the failure names the document, and the revision is the tree's | |
| 16 | A rename whose reference edit lies in a module an approval pins, with and without `--expect-approval` | holds: `voids` names the target with `@file tests/main.vib` and `@claim`; under the pin the answer is `@tool.actionDenied` and nothing is written | |
| 17 | The existing test `edit_rename::atk_edit_rename_binding_guard` | holds: it passes | |
| 18 | A rename of an interface member with an implementation on a builtin type, beside a local, a field, a string, and a comment of the same spelling | holds: the member, its implementations, and the bound tokens change, and nothing else | |
| 19 | A rename of an associated type with its choices and a label that names it | holds: the choices and the label are renamed | |
| 20 | A rename of a module value used as a constant pattern | holds: the pattern is renamed | |
| 21 | A rename of a type with members, read through module paths | holds: every path token changes | |
| 22 | A rename of an interface beside a type error, a name error, and a syntax error of another module | holds: the implementations are renamed in each | |
| 23 | A rename to the name the declaration has | holds: an empty plan, `applied: true` | |
| 24 | A module, a field, and a section as the subject | holds: each is invalid input | |
| 25 | A declaration of a `@path` dependency as the subject | fails: invalid input | [RB-06](#rb-06) |
| 26 | A module with two imports of the renamed declaration, one under an alias | fails: the bare reference keeps the old name | [RB-03](#rb-03) |
| 27 | A rename of the `proc` a target's `entry` names | silent texts: the `entry` atom is left | [RB-18](#rb-18) |

### Imports

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 28 | An import a row, a pattern, an `impl` target, a `requires` guard, a `given` bound, or an alias names through, and no body does | holds: each is kept | |
| 29 | The `@std.assert` import of a test module that names nothing through it, in a clean tree and beside a type error of another module | holds: kept | |
| 30 | The same beside a name error and beside a syntax error of another module | fails: removed | [RB-04](#rb-04) |
| 31 | Comments above imports, a header a blank line separates, a comment between two imports, and the same command a second time | holds: each comment moves with its import or keeps its place, and the second plan is empty | |
| 32 | Two imports of one unused path; one path imported twice where one is required; a block whose imports are all unused | holds: both go; one stays; the block goes and a free comment stays | |
| 33 | The project file, a missing file, a path with a backslash, a path that leaves the root, and a module with a `use` after a declaration | holds: invalid input four times; the last is a syntax rejection with `plan: null` | |
| 34 | A module of a `@path` dependency, and a module of its tests | holds: the first is organized, the second is invalid input | |

### Comments, `format`, and the plan

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 35 | `replace`, `remove`, and `insert` on a top-level form and on a member of a type, with a comment directly above the form and one a blank line separates from it | holds: each operation takes the comments that belong to the form and no other | |
| 36 | The fix that removes a repeated entry of a `performs` row with a comment above the entry | holds under Q20, which names no entry of a row among the forms that own a comment: the comment stays in the row | |
| 37 | The fix that removes a repeated entry of a target's `effects` list with a comment above it and one beside it | holds: both comments go with the entry | |
| 38 | A `@format` operation alone, beside a `replace` in either order, a second time, on a document with a syntax error, on the project file, on a file that is no module, and on a missing file | holds: the text is `fmt`'s; the order changes nothing; the second plan is empty; a syntax rejection; invalid input three times | |
| 39 | A form after a form whose last line ends in a comment, through `fmt`, `lint --write`, and a `@format` operation | fails: no blank line stands between them | [RB-14](#rb-14) |
| 40 | An `@insert` into a module beside `@imports` of that module | silent texts: refused only when the import block changes | [RB-20](#rb-20) |
| 41 | Any edit beside a syntax error of an untouched module | silent texts: `complete: false` and no postcondition | [RB-19](#rb-19) |
| 42 | An edit whose result has a diagnostic related to a declaration of the standard library | fails: the command traps | [RB-01](#rb-01) |

### `lint` and `edit fix`

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 43 | Two fixes in one document, the second of which lies after the span the first changes, and a third in another document | holds: one plan holds the three fixes, each at its own place, and the write leaves both documents as the plan says | |
| 44 | `lint @app` in a tree with fixes in `@app` and in `@tests`; `lint @tests` | holds: the plan changes the module of `@app` alone; invalid input | |
| 45 | The fix of a repeated entry of `effects` in `project.vibon`, canonical and not | holds: `postconditions` is empty, since the admission ceiling is the same set (Q21); a document that is not canonical is printed whole | |
| 46 | `edit fix` at a subject that holds two fixes, at a section, beside a `replace` of the same section, twice in one plan, and under a stale `--expect-revision` | holds: invalid input; the fix; `@tool.invalidPlan` twice; `@tool.stalePlan` | |
| 47 | A test module with no `@std.assert` import that declares a function `assert` | fails: the fix is written and its result is `@name.redeclaration` | [RB-12](#rb-12) |
| 48 | A test module with no `@std.assert` import that uses `assert.equal` | fails: no `@module.missingRequiredImport` and no fix | [RB-13](#rb-13) |
| 49 | `lint --write` whose second move fails ([section 6](#6-the-temporary-tests)) | holds: the first document is written, `applied` is false, and the report states both | |
| 50 | `lint --write` whose largest result does not fit ([section 6](#6-the-temporary-tests)), and on the command line with a document of 16,774,000 bytes | holds: the exhausted envelope, `applied: false`, and the tree unchanged | |
| 51 | `lint` with no `--write` on that document | fails: the exhausted envelope, though the preview fits | [RB-15](#rb-15) |
| 81 | `lint --write` on a row that names one interface three times | silent texts: one fix, and the result still has the error | [RB-24](#rb-24) |

### The index and the expansions

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 52 | A tree with a module, a type, two cases, an interface, an associated type, a `fn`, a module value, a test, an abstract member, and two `impl` blocks, read with `--include index --expand declarations` | holds: every kind has its record in both lists; the members of an `impl` block are under `implementations` only | |
| 53 | The 32 references of that tree counted by hand, the label `Item` of `Source(Item: I32)` among them; the three sort orders | holds | |
| 54 | The same command twice | holds: the two outputs are equal byte for byte | |
| 55 | `references`, `members`, `calls`, and `applications` at five subjects against the index's records filtered by the subject; `declarations` at an entity and at a position against the index's list | holds: equal in a tree with no error | |
| 56 | The same with a name error in another module or in a test | fails: the four expansions are unavailable and the index states the records | [RB-07](#rb-07) |
| 57 | The same with a syntax error in another module | fails: the index and `declarations` are unavailable | [RB-08](#rb-08) |
| 58 | `facts` of a body with a type error, of a sound body that calls it, and of a header with a name error | holds: a signature and a claim with `applications: null` and no witness; applications stated beside no witness; `facts: null` | |
| 59 | `facts.applications` of an abstract member, an interface, a type, and a case | fails: an empty list | [RB-10](#rb-10) |
| 60 | A name the checker could bind and the resolver does not: `Shape.first(s)` and `I32.first(5i32)` for an interface member `first` | holds: `@name.unknownSymbol` and no reference record | |
| 61 | The member applied through a type parameter, `T.first(value)` | fails: `@runtime.invalidCheckedProgram` at no location | [RB-11](#rb-11) |
| 62 | `--include index` with no `--expand declarations` | fails: `declarations: []`, which a case expects | [RB-09](#rb-09) |
| 63 | The `claimIdentity` and `witnessIdentity` of the index against the `before` and `after` of every `@claim` and `@witness` postcondition of six written plans, and against the `claim` of an approval `approve --write` wrote | holds: equal each time, `@unavailable` where the index has `null` | |
| 64 | An envelope of exactly 16,777,216 bytes and one byte more, for the index with `declarations` and for `declarations` alone | holds: the first is emitted whole; the second is the exhausted envelope, with `index: null`, `declarations: []`, and `limits.reached: ["outputBytes"]` | |
| 65 | The example of chapter 05 against `conformance/cases/TOOL/V2-TOOL-index-example/index.vibon` and against the tool's answer for that tree; the test `index::the_index_round_trips` | holds: equal byte for byte; the same facts; the test passes | |
| 66 | The form the command prints | silent texts: JSON only, members in the order of their names | [RB-22](#rb-22) |
| 67 | `calls` and `applications` at an interface member applied four times | silent texts: both are empty | [RB-21](#rb-21) |
| 68 | `members` at a module | silent texts: unavailable | [RB-23](#rb-23) |
| 69 | The `from` of a reference inside an `impl` block | holds as Q66, an open question, describes it: `<block>.<name>`, an identity no record states | |

### The references

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 70 | Each of the eight registered examples checked as the one module of a library tree | holds: each gives its registered verdict and codes | |
| 71 | The five code blocks of the card | holds: each is an accepted example, byte for byte | |
| 72 | Each of the 47 reserved words of `grammar` as a parameter name, and words it does not list | holds: every listed word is refused and no other word tried is | |
| 73 | About forty statements of the card, each as a program: literals, lookups, constructors, an anonymous `fn`, patterns, guards with `else`, plan types, tag sets, rows of the table of sections, saturating arithmetic | holds, but for one | [RB-17](#rb-17) |
| 74 | The six kinds in a sound tree, a tree with a syntax error, and a directory with no project; `reference/mod.rs`, `card.rs`, `data.rs`, and `examples.rs` read for a file read | holds: the documents are equal byte for byte, `workspaceRevision` is `null`, and the code reads embedded data only | |
| 75 | `diagnostics` against `query CODE` for each of its 120 codes and against the tables of chapter 07; `commands` against `help` and the command surface of chapter 05; `schemas` against the 28 files of `crates/vibra-schema/schemas/v2` | holds: the same records in the same order; the schemas are equal as JSON values | |
| 76 | The human format against the `text` of the JSON payload; each kind twice; a kind that does not exist | holds: equal; equal; invalid input | |
| 77 | `git ls-files docs/reference` | holds: `README.md` alone | |

### The invariants

| # | Probe | Answer | Finding |
| --- | --- | --- | --- |
| 78 | Six plans written on copies of one tree (a body, two renames, an associated type, a module value, a removal), each followed by a fresh `check` and a fresh index | holds: [I11](#i11) | |
| 79 | Three edits on copies of a tree with a current approval, each followed by a fresh `check` | holds: [I11](#i11) | |
| 80 | A comment, white space, a `replace` with the same text, a new unrelated `fn`, a body of an `impl` member, and a module value, each followed by a fresh index | holds: [I3](#i3) | |

## 4. The invariants

Each statement says what the review did to break the row, what happened,
and whether the layer the row names enforces it.

### I3

The row says a witness covers the bodies of one recursive group, what their
names bind to, and the witnesses of what they reach, and that an unrelated
change leaves it. The review changed a comment, white space, and a body to
its own text, and added a `fn` nothing calls: no witness of the index
changed. It changed the body of an `impl` member: the witness of every
caller changed, through a static selection and through a generic one, and
so did the witnesses of the type's group. It changed a module value: the
witnesses of its readers changed. The witness layer
(`identity::witness`) enforces the row on these trees. RB-02 does not break
it: the rename that rebinds a name there changes the witness of the
declaration, and its postcondition says so.

### I11

The row says a plan's `postconditions`, `voids`, and `documents` are
computed from the two snapshots, and that the index of the result and a
fresh `check` agree with them. On the six written plans of probe 78 every
`@claim` and `@witness` postcondition's `before` equals the index before
and its `after` the index after, every change between the two indexes is
named by a postcondition, an identity that ends or begins has its `@nominal`
entry, the fresh `check` reports exactly `resultingDiagnostics`, and the
tree's revision is `resultingRevision`. A postcondition on a member of an
`impl` block has no index record to compare with (Q66). On the three edits
of probe 79 the fresh `check` states `@stale` with exactly the causes the
plan's `voids` gave, and an edit with no `voids` leaves `@current`. The
layer the row names (`edit::plan`) enforces it for a plan that is rendered.
RB-01 is the exception the row does not see: a plan whose resulting
diagnostics name a source of the standard library is computed and then not
rendered, so no report is returned; nothing is written in that case.
RB-19 is a plan that states `complete: false` and no postcondition for a
reason the chapter does not list.

### I15

The row says evaluation runs no procedure or plan, makes no grant, and uses
no ambient authority. The review passed a plan through a local, a record,
and a function value (probes 1 and 2), named a `proc` and a target's entry
as the subject, and compared a tree with an approved target before and
after an `eval`. No plan ran, each `proc` subject was invalid input, and the
tree did not change. `eval.rs` refuses a subject that is not a `fn` before
anything is evaluated, and `vibra_interp::evaluate_observed` runs in the
mode of compile-time evaluation with no host context. The layer enforces
the row.

### I17

The row says every command's output is bounded and that the exhausted
envelope is a valid document that states what was committed. The review
built envelopes of exactly the bound and one byte more for the index and
for `declarations` (probe 64), and ran a `lint` write whose largest result
does not fit (probe 50). At the bound the whole document is emitted; one
byte more gives the exhausted envelope, with empty lists and `null` for the
index; the write that does not fit answers `applied: false` and leaves the
file unchanged.
`render::emit` enforces the row. RB-15 is a preview refused though it fits,
which loses a result the bound does not require it to lose. RB-01 is not an
output-bound case.

### I23

The row says every new persistent document decodes its example and returns
to its canonical bytes. The review compared the example of chapter 05 with
the index document of the case `V2-TOOL-index-example` (equal byte for
byte), compared the tool's answer for that tree with both (the same facts
and the same revision), and ran `index::the_index_round_trips` (it passes).
The decoder of `@index.v2` enforces the row for the document. The review
could not ask the tool for that document: the command prints its JSON form
only, with members in another order than the row's last column guards
("a field is written out of schema order"), which is RB-22.

### I24

The row says every document `reference` prints is computed from the reader's
tables, the registry, the inventory, and the schemas, that nothing generated
is committed, and that every checked example gives its registered verdict.
The review ran every example and every code block of the card through
`check`, tried each reserved word and words the list does not hold, compared
`diagnostics`, `commands`, and `schemas` with the registry, `help`, and the
schema files, asked each kind in three workspaces, and listed
`docs/reference`. Everything agrees, and the directory holds its `README.md`
alone. `vibra-cli::reference` enforces the row for every list. The card's
prose is typed by hand in `card-template.md`, and one sentence of it is
wrong (RB-17); no check of the row reads a sentence.

## 5. The findings in full

Each finding gives its class and severity, the probe as a tree and a
command line, what was observed, the sentence it contradicts, and the file
and symbol where the behaviour is decided. A probe's output is shortened
only where three dots stand; a line that starts with `rc=` is the review's
one-line reading of an envelope (the exit code, `status`, `result`, each
diagnostic as `code@source:start-end`, and `limits.reached`), and every
other line of output is the tool's.

### RB-01

**An edit traps when a resulting diagnostic is related to a source of the
standard library.**

Class `fix`: the trap is reached through `rename`, `imports`, a `@format`
operation, and `replace` alike, by the code that renders every plan.
Severity major: the answer a repair loop gets for a common mistake, a member
a builtin type does not have, is a trap with no plan and no diagnostic.

Probe. The tree is `LIB` and one module:

```text
src/app/m.vib
fn other
  returns n: I32
  visibility @public
  do
    return 1i32
endfn
```

```text
edit replace @app.m.other.do "return I32.first(5i32)"
```

Observed, in the JSON format and then in the human format:

```text
{"schemaVersion":2,"toolVersion":"0.0.1","command":"edit replace","workspaceRevision":null,"status":"unknown","result":"@command.trap","diagnostics":[],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{}}
exit code 5

internal error: the plan does not render: no line index was supplied for related source document "@std.builtin"
```

The same happens with `Str.nope(5i32)`, `Option.nope()`, and `List.nope()`
as the text. Once such a body is in the tree, every edit of the tree traps
except the one that repairs it. The second tree holds the mistake and a
sound function:

```text
src/app/m.vib
fn other
  returns n: I32
  visibility @public
  do
    return I32.first(5i32)
endfn

fn two
  returns n: I32
  visibility @public
  do
    return 2i32
endfn
```

```text
check
  rc=1 status=refuted result=@command.diagnostics diags=[@name.unknownSymbol@src/app/m.vib:67-72] reached=[]
  `I32` has no member named `first` related={"span":{"sourceId":"@std.builtin","start":10953,"end":10956,"startPosition":{"line":459,"column":6},"endPosition":{"line":459,"column":9}},"message":"the declaration"}
edit rename @app.m.two second                          => rc=5 status=unknown result=@command.trap
edit imports src/app/m.vib                             => rc=5 status=unknown result=@command.trap
edit plan [{kind: @format path: "src/app/m.vib"}]      => rc=5 status=unknown result=@command.trap
edit replace @app.m.two.do "return 3i32" --write       => rc=5 status=unknown result=@command.trap
edit replace @app.m.other.do "return 1i32"             => rc=0 status=passed result=@command.ok
```

After the `--write` that trapped, `src/app/m.vib` still holds `return 2i32`:
nothing is written. `check` renders the diagnostic and its related span, so
the diagnostic itself is sound.

Contradicts. Chapter 05, "Versioned envelope and results", gives a plan
whose result has errors its own row, and a trap another meaning:

> | written, with resulting errors | `@command.diagnostics` | 1 | `refuted` | every one; `applied: true` |

> | `@command.trap` | 5 | `unknown` | a registered toolchain or runtime defect |

Q45 rules that the result of such a plan "carries every resulting
diagnostic, and the command result is the check's verdict".

Decided in `crates/vibra-cli/src/edit/plan.rs`: `attach` and
`attach_written` render the plan's `resultingDiagnostics` through
`document`, which builds a line index for each source of the workspace and
none for a source of the standard library, and `trapped` turns the error
into the trap. The error text is that of
`crates/vibra-schema/src/diagnostic.rs`, line 29.

A fix must make a plan render every diagnostic `check` renders for the same
tree.

### RB-02

**The binding guard does not run beside a name error, and a rename that
rebinds a name is written.**

Class `rename`. Severity major. It is not rated a blocker because the
report states the change, though only as a use that lost its target: the
`@witness` postcondition of the declaration has
`uses: [{site: 12, before: <the type>, after: null}]`. No diagnostic and no
refusal names it. The report of step 30 records the cause as an accepted
deviation: "The binding guard runs a trial plan of the rename on its own.
It is skipped when the staged check reports a `@name` error, unless a test
bypass is set."

Probe. The tree is `LIB` and two modules. The second holds a name error
that has nothing to do with the rename:

```text
src/app/box.vib
type Thing of I32
  visibility @public
endtype

fn keep(T)
  takes {value: T other: Thing}
  returns same: T
  visibility @public
  do
    return value
endfn

fn make
  returns thing: Thing
  visibility @public
  do
    return Thing(1i32)
endfn

src/app/other.vib
fn broken
  returns n: I32
  visibility @public
  do
    return missing(1i32)
endfn
```

```text
edit rename @app.box.Thing T --write
```

Observed:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@name.unknownSymbol@src/app/other.vib:64-71] reached=[]
  applied=True
  resulting: @name.unknownSymbol src/app/other.vib:64-71 "`missing` names nothing here"
  postcondition: {"declaration":"sha256:1b4fa5cc161cb351222f678ac89adcb362ae6c5aba496f797bc8d9d9536301e7","kind":"@nominal","subject":null,"before":"sha256:1b4fa5cc161cb351222f678ac89adcb362ae6c5aba496f797bc8d9d9536301e7","after":null,"uses":null}
  postcondition: {"declaration":"sha256:51c0d8e8e2469e2c8b157bf97f3e595465adc07999e88588e61eea6414f42215","kind":"@nominal","subject":null,"before":null,"after":"sha256:51c0d8e8e2469e2c8b157bf97f3e595465adc07999e88588e61eea6414f42215","uses":null}
  postcondition: {"declaration":"sha256:62a09a0dad029fd42494734361a9b4413c6cb8852e9b13a24e294bf34761fa66","kind":"@claim","subject":null,"before":"sha256:dd0da17517c4e39a3d69e74e5952954e31322f504e196143dff59631634cdef8","after":"sha256:9e0dc5dbddd0e31d7c777bf2c1f6e4fff337d6b43e3b3bac9591c4c29577addc","uses":null}
  postcondition: {"declaration":"sha256:62a09a0dad029fd42494734361a9b4413c6cb8852e9b13a24e294bf34761fa66","kind":"@witness","subject":null,"before":"sha256:196a43a7703596f2ba4e984770f948a59c1311ec3a112a126683f4fb5e2c148e","after":"sha256:30aacebdfde959c32e0c3e84d71470ed7852a2b262d5df48789d445ff23436b7","uses":[{"site":12,"before":"sha256:1b4fa5cc161cb351222f678ac89adcb362ae6c5aba496f797bc8d9d9536301e7","after":null}]}
  ...
```

The module after the write:

```text
type T of I32
  visibility @public
endtype

fn keep(T)
  takes {value: T other: T}
  returns same: T
  visibility @public
  do
    return value
endfn
...
```

`query src/app/box.vib:73 --include context`, at the second `T` of the
`takes` section, answers the role `@localBinding` with the identity
`binder:src/app/box.vib:73-78`: the name the edit wrote in place of `Thing`
binds to the type parameter of `keep`, and the second parameter of `keep`
has another type than before. In the same tree without `src/app/other.vib`
the command is refused:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@tool.invalidPlan@:0-0] reached=[]
  diagnostic: @tool.invalidPlan :0-0 "the rename rebinds a name of `src/app/box.vib`: a reference bound to a declaration before is bound to another after"
```

The first temporary test of [section 6](#6-the-temporary-tests) runs the
tree with the name error through the engine: with the guard forced by the
test seam the plan is refused, and without it the plan is given.

Contradicts. Chapter 05, "Transactional edit plans":

> a collision, a shadowing, or a private access the new name causes is a
> resulting diagnostic. A rename edits the renamed declaration's name and
> every token bound to its identity, and no other

The shadowing the new name causes is no resulting diagnostic here
([RB-05](#rb-05) is why), and the guard that stands in for it is skipped.

Decided in `crates/vibra-workspace/src/edit/rename.rs`, `guard`:
`if reported && !hook::bypassed(root) { return Ok(()); }`, where `reported`
is true when the staged check holds any diagnostic of the name domain, in
any module.

A fix must make the guard's answer depend on the bindings the rename
changes and not on an error elsewhere.

### RB-03

**A rename skips the bare reference of a module that imports the
declaration twice, once under an alias.**

Class `rename`. Severity major: the plan is a wrong edit, and its only
trace is a resulting `@name.unknownSymbol`.

Probe. The tree is `LIB` and two modules:

```text
src/app/model.vib
type User of I32
  visibility @public
endtype

src/app/a.vib
use @app.model.User enduse

use @app.model.User as U enduse

fn one
  takes {u: User}
  returns v: U
  visibility @public
  do
    return u
endfn
```

`check` accepts the tree.

```text
edit rename @app.model.User Person
```

Observed:

```text
rc=1 status=refuted result=@command.diagnostics diags=[] reached=[]
  applied=False
  resulting: @name.unknownSymbol src/app/a.vib:84-88 "`User` names nothing here"
  edit src/app/a.vib [0,146) -> "use @app.model.Person enduse\n\nuse @app.model.Person as U enduse\n\nfn one\n  takes {u: User}\n  returns v: U\n  visibility @public\n  do\n    return u\nendfn\n"
  edit src/app/model.vib [0,45) -> "type Person of I32\n  visibility @public\nendtype"
```

Both locators are rewritten and the reference `User` in `takes {u: User}`,
which was bound to the renamed type, is left.

Contradicts. Chapter 05, "Transactional edit plans":

> A rename edits the renamed declaration's name and every token bound to its
> identity, and no other

Decided in `crates/vibra-workspace/src/edit/rename.rs`, `tokens`: a module
that holds an aliased import of the declaration is put in the set `aliased`,
and `if at == 0 && aliased.contains(reference.source_id()) { continue; }`
then skips the first token of every reference of that module, the one bound
through the import with no alias among them.

A fix must make the skip depend on the import a reference came through and
not on the module it is in.

### RB-04

**`edit imports` removes the `@std.assert` import of a test module beside
an error of another module.**

Class `imports`. Severity major: the plan is a wrong edit that is written,
and the diagnostic it causes shows only after the other error is repaired.

Probe. The tree is `LIB` and three modules:

```text
src/app/ok.vib
fn one
  returns n: I32
  visibility @public
  do
    return 1i32
endfn

src/app/bad.vib
fn bad
  returns n: I32
  visibility @public
  do
    return missing()
endfn

tests/t.vib
use @std.assert enduse

use @app.ok enduse

test "only here"
  do
    let k be ok.one() endlet
endtest
```

```text
edit imports tests/t.vib --write
```

Observed:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@name.unknownSymbol@src/app/bad.vib:61-68] reached=[]
  applied=True complete=True
  resulting: @name.unknownSymbol src/app/bad.vib:61-68 "`missing` names nothing here"
```

`tests/t.vib` after the write:

```text
use @app.ok enduse

test "only here"
  do
    let k be ok.one() endlet
endtest
```

The plan has no postcondition and no `voids`. With `return missing()`
replaced by `return 1i32` in `src/app/bad.vib`, `check` reports what the
edit caused, and the plan of that replacement is the first report that
holds it:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@module.missingRequiredImport@tests/t.vib:25-36] reached=[]
  diagnostic: @module.missingRequiredImport tests/t.vib:25-36 "a module that declares a test imports `@std.assert`, under any name"
```

The same plan is given when `src/app/bad.vib` holds a syntax error
(`return (1i32`). In the tree without `src/app/bad.vib`, and beside a type
error in it, the plan keeps the import and only sorts the block:

```text
  edit tests/t.vib [0,103) -> "use @app.ok enduse\n\nuse @std.assert enduse\n\ntest \"only here\"\n  do\n    let k be ok.one() endlet\nendtest\n"
```

Contradicts. Chapter 05, "Transactional edit plans":

> Organizing imports sorts a module's imports and removes every import no
> reference of the module resolves through, keeping one whose removal the
> check would report

Q20 rules the same: "an import whose removal the staged check reports is
kept".

Decided in `crates/vibra-workspace/src/edit/imports.rs`, `plan_imports` and
`Trial::reports`: the trial counts the diagnostics of the staged check, and
that check does not report the removal beside a name error or a syntax
error, because `missing_imports` in
`crates/vibra-types/src/check/testing.rs` "is found on the checked program,
whose every name resolved without the import" ([RB-13](#rb-13) is the same
cause seen through `check`).

A fix must make the kept import not depend on whether another module has an
error.

### RB-05

**`check` accepts a type parameter that shadows a type of its module, so
the rename that causes it has no resulting diagnostic.**

Class `rename`. Severity minor: in a tree with no other error the rename is
refused, but as an invalid plan and not with the diagnostic the texts
promise, and [RB-02](#rb-02) is what the missing diagnostic lets through.

Probe. The tree is `LIB` and one module:

```text
src/app/box.vib
type T of I32
  visibility @public
endtype

fn keep(T)
  takes {value: T}
  returns same: T
  visibility @public
  do
    return value
endfn
```

```text
check
```

Observed:

```text
rc=0 status=passed result=@command.ok diags=[] reached=[]
```

In the tree of [RB-02](#rb-02) without its second module,
`edit rename @app.box.Thing T` therefore has no `@name.redeclaration` to
report, and is answered by the guard:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@tool.invalidPlan@:0-0] reached=[]
  diagnostic: @tool.invalidPlan :0-0 "the rename rebinds a name of `src/app/box.vib`: a reference bound to a declaration before is bound to another after"
```

Contradicts. Chapter 01, "Declarations":

> No declaration or binder may shadow a visible name, a type parameter
> included.

Chapter 07 gives the code: "a name bound twice, or shadowing |
`@name.redeclaration`, the later name, related to the earlier". Q19 rules
for the rename: "A collision or a shadowing the new name would cause is the
plan's `resultingDiagnostics` (`@name.redeclaration`,
`@name.reservedDeclaration`)". Q42 defines `@tool.invalidPlan` as "a plan
that is ambiguous or overlapping", which this plan is not.

Decided in `crates/vibra-resolve/src/declare.rs`, `header`: a type
parameter is refused when it repeats a parameter of its header or has a
prelude name, and is not compared with the names of the module's scope.

### RB-06

**A declaration of a `@path` dependency beneath the root is not
renameable.**

Class `rename`. Severity minor: a refusal, with nothing written.

Probe. The root project names one dependency by path:

```text
project.vibon
{format: @project.v2 package: {name: "t" version: "0.1.0"} targets: [{name: @app kind: @lib root: "src/app"}] dependencies: ["util": {kind: @path path: "util"}]}

util/project.vibon
{format: @project.v2 package: {name: "util" version: "0.1.0"} targets: [{name: @util kind: @lib root: "src/util"}] dependencies: [:]}

util/src/util/n.vib
fn one
  returns r: I32
  visibility @public
  do
    return 1i32
endfn

src/app/m.vib
use @util.n enduse

fn two
  returns r: I32
  visibility @public
  do
    return n.one()
endfn
```

```text
edit rename @util.n.one uno
```

Observed, in the JSON format and then in the human format:

```text
rc=2 status=unknown result=@command.invalidInput diags=[] reached=[]
invalid input: the subject @util.n.one is no declaration of a local unit: a dependency's entity is renamed in its own package; run `vibra help` for the usage
```

In the same tree `edit replace @util.n.one.do "return 2i32"` plans a change
of `util/src/util/n.vib`, and `edit imports util/src/util/n.vib` is
accepted.

Contradicts. Q19 rules: "Renameable: a top-level declaration of a local
unit, a member, a case, an associated type, and a choice of an `impl`
block", and lists as not renameable "a `@std` or vendored entity". Q17
defines the term: "a local unit (a target of the root project, `@tests`, or
the library target of a `@path` dependency beneath the root)". Chapter 05,
"Transactional edit plans":

> Edits reach the modules and project files of the local packages, a
> `@path` dependency beneath the root included

The guide of step 30 says the opposite of the ruling in its task 1 ("a
`@std` or dependency entity ...: invalid input").

Decided in `crates/vibra-workspace/src/edit/rename.rs`, `renamed`, through
`local_modules`, which leaves out every unit of kind `Dependency`.

### RB-07

**Beside a name error four expansions are unavailable while the index
states their records.**

Class `index`. Severity minor: the expansion says it does not know; it
states nothing wrong.

Probe. The tree is `LIB`, one sound module, and a test with a name error:

```text
src/app/m.vib
interface Source
  visibility @public
  fn first
    takes {value: Self}
    returns item: I32
  endfn
  impl I32
    fn first
      takes {value: Self}
      returns item: I32
      do
        return value
    endfn
  endimpl
endinterface

fn helper
  returns n: I32
  visibility @public
  do
    return Source.first(7i32)
endfn

fn caller
  returns n: I32
  visibility @public
  do
    return helper()
endfn

tests/t.vib
use @std.assert enduse

use @app.m enduse

test "t"
  do
    assert.equal(m.caller() missing())
endtest
```

```text
query @app.m.helper --include index --expand references,calls,applications,declarations
```

Observed, each member of `expansions` and then two counts over the index of
the same answer:

```text
rc=0 status=passed result=@command.ok diags=[] reached=[]
  references={status: unavailable, value: null} calls={status: unavailable, value: null} applications={status: unavailable, value: null} declarations=list of 7
  index: references to the subject=1; application facts whose callee is the subject=1
```

The same holds for `members`, and with the name error in a header of a
declaration of `@app`. With a type error in a body in place of the name
error the expansions are stated.

Contradicts. Q34 rules: "The records are the index's, in their JSON form,
so an expansion and the index never disagree." Chapter 05, "Structural
position and semantic envelope": "A complete fact stays `exact` beside an
unrelated broken module."

Decided in `crates/vibra-workspace/src/query/expansions.rs`, `package`:
`parsed_package(capture, resolved).filter(|records|
!records.resolution.has_errors())`. `references`, `members`, `calls`, and
`applications` read `package`; `declarations` and the index read
`parsed_package`.

### RB-08

**Beside a syntax error of another module the index and `declarations` are
unavailable.**

Class `index`. Severity minor, as [RB-07](#rb-07).

Probe. The tree is `LIB`, the module `src/app/m.vib` of [RB-07](#rb-07),
and one module that does not parse:

```text
src/app/bad.vib
fn bad
  returns n: I32
  do
    return (1i32
endfn
```

```text
query @app.m.helper --include index --expand declarations,references
```

Observed:

```text
rc=0 status=passed result=@command.ok diags=[] reached=[]
  index={status: unavailable, value: null} declarations={status: unavailable, value: null} references={status: unavailable, value: null} identity=sha256:e6649cf79e15312da55882e03b9dd165f96146f2570d8c2d1f1453e6186f89fc
```

The query still resolves the subject and states its identity.

Contradicts. Chapter 05, "Index records":

> The `declarations` expansion is decided per declaration, so an error
> elsewhere, a name error included, leaves the records of the sound
> declarations stated.

Decided in `crates/vibra-workspace/src/query/expansions.rs`,
`parsed_package`, which is `None` when the query's check did not run, as it
does not beside a module that does not parse.

### RB-09

**`V2-TOOL-index-without-expand` expects an index that states no
declaration.**

Class `case`. Severity minor: the document has the format atom of the
index and an empty list where the chapter's table says every declaration
is. The report of step 33 records it as a deviation: "`declarations` inside
the index is filled only under `--expand declarations`, and it is otherwise
`[]`."

Probe. The tree is `LIB` and the module `src/app/m.vib` of
[RB-07](#rb-07).

```text
query @workspace --include index
query @workspace --include index --expand declarations
```

Observed, the counts of the three lists of each answer:

```text
  format=@index.v2 declarations=0 implementations=1 references=7
  with --expand declarations: declarations=5 implementations=1 references=7
```

The case `conformance/cases/TOOL/V2-TOOL-index-without-expand` expects the
first shape: its `index.vibon` holds `declarations: []`, and its description
reads "--include index without --expand declarations states no declaration
record, and every implementation and reference".

Contradicts. Chapter 05, "Index records", in the table of the document's
fields:

> | `declarations` | list of declaration records sorted by the UTF-8 bytes of `id` | every declaration of the local package |

and, on what the index depends on: "The index describes the workspace, not
the subject: at every subject that takes `--include`, its content is the
same." The chapter names the command with both options and says nothing of
an index asked for with one.

Decided in `crates/vibra-workspace/src/query/index.rs`, `index`, whose
module comment says the list "is empty unless that expansion is asked for".

### RB-10

**`facts.applications` is an empty list for a declaration that has no
body.**

Class `index`. Severity minor.

Probe. The tree and the second command of [RB-09](#rb-09). Observed, the
kind, the first line of the text, and `facts.applications` of three of the
five declaration records:

```text
  @fn fn first ... applications=list of 0
  @interface interface Source ... applications=list of 0
  @fn fn helper ... applications=list of 1
```

The first record is the abstract member `first` of the interface, which has
no `do` section; the second is the interface. A type, a case, and an
associated type give the same empty list in a larger tree.

Contradicts. Chapter 05, "Index records", in the row of `facts`:

> `applications` (optional list of application facts sorted by `source`,
> present, even when empty, exactly where the declaration's own body was
> checked to its end)

and below the table: "an empty `applications` is a body checked whole that
applies nothing".

Decided in `crates/vibra-workspace/src/query/expansions.rs`, `facts` and
`established`.

### RB-11

**A member applied through a type parameter is answered with the code of a
defect, at no location.**

Class `index`: the probe is the one for a name the checker binds and the
resolver does not. The behaviour is decided in the checker, outside the nine
steps. Severity minor.

Probe. The tree is `LIB` and one module:

```text
src/app/m.vib
interface Source
  visibility @public
  fn first
    takes {value: Self}
    returns item: I32
  endfn
endinterface

fn viaParameter(T)
  takes {value: T}
  returns n: I32
  given {T: Source}
  visibility @public
  do
    return T.first(value)
endfn
```

```text
check
```

Observed:

```text
{"schemaVersion":2,"toolVersion":"0.0.1","command":"check","workspaceRevision":"sha256:3062835a8e4e6d57a32af3f45fde9de1b4a03431815c9d6bbba56c4d1dc1fbc3","status":"refuted","result":"@command.diagnostics","diagnostics":[{"schemaVersion":2,"code":"@runtime.invalidCheckedProgram","level":"@error","message":"the checker built an invalid module set: the function `app.m.viaParameter` was not lowered","primarySpan":{"sourceId":null,"start":0,"end":0,"startPosition":{"line":1,"column":1},"endPosition":{"line":1,"column":1}},"related":[],"notes":[],"fixes":[]}],"limits":{"profile":"m1Default","reached":[],"complete":true},"approvals":[],"payload":{"accepted":false,"obligations":[]}}
```

`query @workspace --include index --expand declarations` on the same tree
is `@command.ok` and states an index. With `Source.first(value)` in the
body `check` accepts the module.

Contradicts. Chapter 07, "Runtime and tool failures", keeps the code for a
defect of the tool, not for a program:

> | impossible typed IR, descriptor, or continuation; an unknown engine trap; a defect of the embedded standard library found at load | `@runtime.invalidCheckedProgram`, the source origin when known, otherwise none |

Decided in `crates/vibra-types/src/check/lower.rs`, where the message "the
function `{}` was not lowered" is built.

### RB-12

**The safe fix of a missing import is written into a module that declares
`assert`.**

Class `fix`. Severity minor: the report states the error the fix causes and
`accepted: false`, and the tree is left with an error no fix removes.

Probe. The tree is `LIB` and two modules:

```text
src/app/ok.vib
fn one
  returns n: I32
  visibility @public
  do
    return 1i32
endfn

tests/t.vib
use @app.ok enduse

fn assert
  returns n: I32
  do
    return ok.one()
endfn

test "t"
  do
    let k be assert() endlet
endtest
```

```text
check
lint --write
lint
```

Observed, one answer for each command:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@module.missingRequiredImport@tests/t.vib:84-87] reached=[]

rc=1 status=refuted result=@command.diagnostics diags=[@name.redeclaration@tests/t.vib:47-53] reached=[]
  accepted=False applied=True
  resulting: @name.redeclaration tests/t.vib:47-53 "`assert` is already declared in this module"

rc=1 status=refuted result=@command.diagnostics diags=[@name.redeclaration@tests/t.vib:47-53] reached=[]
  accepted=False plan=null
```

After the write `tests/t.vib` begins with `use @app.ok enduse`, a blank
line, and `use @std.assert enduse`.

Contradicts. Chapter 07, "Diagnostics are a language surface":

> Only `@safe` permits an automatic fix; there is no "review needed" level
> between them.

Chapter 04, "Tests", lets the import take another name: "an import that
resolves to the module `@std.assert`, under any local name".

Decided in `crates/vibra-workspace/src/edit/fix.rs`, `plan_fix`, which
inserts `use @std.assert enduse` whatever the module declares.

A fix must make the import the fix writes one the module accepts.

### RB-13

**A missing `@std.assert` import is not reported, and has no fix, while the
module uses `assert`.**

Class `fix`. Severity minor. The second report of step 32
(`m3-32c-report.md`) notes it: "Removing `use @std.assert enduse` from
`tests/main.vib` leaves unresolved `assert` names, and that check reports
no `@module.missingRequiredImport`, so no fix applies."

Probe. The tree is `LIB` and two modules:

```text
src/app/m.vib
fn one
  returns n: I32
  visibility @public
  do
    return 1i32
endfn

tests/t.vib
use @app.m enduse

test "t"
  do
    assert.equal(1i32 m.one())
endtest
```

```text
check
lint
```

Observed:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@name.unknownSymbol@tests/t.vib:37-43] reached=[]
  diagnostic: @name.unknownSymbol tests/t.vib:37-43 "`assert` names nothing here"
  fixes=0

rc=1 status=refuted result=@command.diagnostics diags=[@name.unknownSymbol@tests/t.vib:37-43] reached=[]
  accepted=False plan=null
```

With `let k be m.one() endlet` as the test's body, `check` reports
`@module.missingRequiredImport` at `tests/t.vib:24-27` with one fix. The
test that forgets the import and uses it, the common case, is the one with
no fix.

Contradicts. Chapter 07, "Availability, discovery and resolution":

> | a module of the `@tests` unit that declares a `test` and has no import that resolves to `@std.assert` | `@module.missingRequiredImport`, at its first test's name |

Chapter 04, "Tests": "A module that declares a test MUST contain an import
that resolves to the module `@std.assert`, under any local name
(`@module.missingRequiredImport`)."

Decided in `crates/vibra-types/src/check/testing.rs`, `missing_imports`,
which "is found on the checked program, whose every name resolved without
the import".

### RB-14

**A form that follows a form ending in a comment is printed with no blank
line.**

Class `fix`, with `format`. Severity minor.

Probe. The tree is `LIB` and one module, written on two lines:

```text
src/app/m.vib
fn one returns n: I32 do return 1i32 endfn // tail
fn two returns n: I32 do return 2i32 endfn
```

```text
vibra --workspace TREE fmt src/app/m.vib
```

Observed:

```text
fn one
  returns n: I32
  do
    return 1i32
endfn // tail
fn two
  returns n: I32
  do
    return 2i32
endfn
```

The fix of a missing import gives the same shape. In a tree whose
`tests/t.vib` begins `use @app.ok enduse // tail`, `lint --write` is
`@command.ok` with `accepted: true` and leaves:

```text
use @app.ok enduse // tail
use @std.assert enduse

test "t"
  do
    let k be ok.one() endlet
endtest
```

Contradicts. Chapter 01, "Canonical format":

> - one blank line between top-level forms, which keep their written order;

Decided in `crates/vibra-fmt/src/source.rs`, `separate`: after a comment
the next top-level line gets a blank line "only where one was written", and
the comment that ends a form's last line is taken as such a comment.

### RB-15

**A `lint` preview that fits the output bound is answered with the
exhausted envelope.**

Class `fix`. Severity minor: a preview is lost that the bound allows; no
write is involved.

Probe. The tree is `LIB`, a module, and a test module with no
`@std.assert` import whose body holds one string of `n` letters `a`:

```text
src/app/m.vib
fn one
  returns n: I32
  visibility @public
  do
    return 1i32
endfn

tests/t.vib
use @app.m enduse

test "t"
  do
    let s be "aaa...a" endlet
    let k be m.one() endlet
endtest
```

```text
lint
```

Observed. With `n` = 16,700,000 the envelope is 16,701,228 bytes, exit code
0: the preview costs `n` + 1,228 bytes. With `n` = 16,774,000 the preview
would be 16,775,228 bytes, 1,988 under the bound of 16,777,216, and the
answer is:

```text
{"schemaVersion":2,"toolVersion":"0.0.1","command":"lint","workspaceRevision":"sha256:6829f54735e12aeee9e1d06b38a3621a489d378cab0d6d972d8c891d00fb5dfb","status":"unknown","result":"@command.diagnostics","diagnostics":[{"schemaVersion":2,"code":"@tool.limitExceeded","level":"@error","message":"the envelope would exceed `outputBytes`, 16777216 bytes","primarySpan":{"sourceId":null,"start":0,"end":0,"startPosition":{"line":1,"column":1},"endPosition":{"line":1,"column":1}},"related":[],"notes":[],"fixes":[]}],"limits":{"profile":"m1Default","reached":["outputBytes"],"complete":false},"approvals":[],"payload":{"accepted":false,"plan":null,"applied":false,"resultingRevision":null}}
```

The message says the envelope would exceed the bound, and the envelope of
the preview would not.

Contradicts. Chapter 05, "Versioned envelope and results", states the
condition as the output's own size: "the result would exceed `outputBytes`".
Q58 sizes "the largest result the write can end with", with its failure
record, for "every writing command"; a preview writes nothing and has no
failure record.

Decided in `crates/vibra-workspace/src/edit/apply.rs`, `gate`, which
`preview` and the write share: `if !(self.request.fits)(&worst) { return
Err(Stop::Exhausted); }`. The `fits` of `crates/vibra-cli/src/lint.rs` and
of `crates/vibra-cli/src/edit/write.rs` (`worst_fits`) sizes the worst
result of a write in both cases.

### RB-16

**The reduction limit of an `eval` is given anew to each argument and to
the call.**

Class `evaluation`. Severity minor: the work stays bounded, by the limit
times the number of arguments plus one, and no host is reached.

Probe. The tree is `LIB` and one module of 25 lines. `g0` to `g19` each
call the one before twice, so each costs twice the one before:

```text
src/app/m.vib
fn g0 takes {n: I32} returns r: Bool do return Ordered.less(0i32 n) endfn
fn g1 takes {n: I32} returns r: Bool do return Bool.and(g0(n) g0(n)) endfn
...
fn g19 takes {n: I32} returns r: Bool do return Bool.and(g18(n) g18(n)) endfn
fn once18 takes {n: I32} returns r: Bool do return g18(n) endfn
fn once19 takes {n: I32} returns r: Bool do return g19(n) endfn
type Slow17 of I32 where fn takes {raw: I32} returns ok: Bool do return g17(raw) endfn endtype
fn three17 takes {a: Slow17 b: Slow17 c: Slow17} returns r: Bool do return true endfn
fn four17 takes {a: Slow17 b: Slow17 c: Slow17 d: Slow17} returns r: Bool do return true endfn
```

`I` is the argument `{format: @value.v2 typeInfo: @i32 value: 1i32}`, and
`S` is a value of `Slow17`, whose seed `query @app.m.three17 --include
signature` gives:

```text
{format: @value.v2 typeInfo: {kind: @declared path: @app.m.Slow17 seed: "sha256:dd4a9aab1bc656be404b6ac1ad30ab6389b5323b4b778063bd838d4bec592619" arguments: []} value: {kind: @wrapper typeInfo: {kind: @declared path: @app.m.Slow17 seed: "sha256:dd4a9aab1bc656be404b6ac1ad30ab6389b5323b4b778063bd838d4bec592619" arguments: []} value: 1i32}}
```

```text
eval @app.m.once18 --arg I
eval @app.m.once19 --arg I
eval @app.m.three17 --arg S --arg S --arg S
eval @app.m.four17 --arg S --arg S --arg S --arg S
```

Observed:

```text
eval @app.m.once18:  rc=0 status=passed result=@command.ok reached=[] complete=True
eval @app.m.once19:  rc=1 status=unknown result=@command.diagnostics diagnostics=[@tool.limitExceeded] reached=[evalReductions] complete=False
eval @app.m.three17: rc=0 status=passed result=@command.ok reached=[] complete=True
eval @app.m.four17:  rc=1 status=unknown result=@command.diagnostics diagnostics=[@tool.limitExceeded] reached=[evalReductions] complete=False
```

The first two answers bound the cost of `g18`: it fits the limit and twice
it does not, so `g18` costs more than 5,000,000 reductions and `g17` more
than 2,500,000. `three17` checks the invariant of `Slow17`, one `g17`, once
for each argument as it is decoded and once more for each as the call takes
it: six times, more than 15,000,000 reductions, and the `eval` is
`@command.ok` with `complete: true`. `four17` reaches the limit because the
call alone checks four, more than 10,000,000.

Contradicts. Chapter 05, "Program arguments, execution and evaluation":

> `m1Default` allows an `eval` 10,000,000 reductions

Q26 rules: "`eval` runs under 10,000,000 reductions of its own".

Decided in `crates/vibra-workspace/src/eval.rs`, `call`: each argument is
decoded by `decode_argument(set, document, parameter, limits)`, an
evaluation of its own under `EVAL_LIMITS`, and the call is
`vibra_interp::evaluate_observed(set, &expr, &values, limits)`, another.

### RB-17

**The card says `await` is allowed only inside a `proc`.**

Class `reference`. Severity minor: one sentence of a reference document a
model reads before it writes a test.

Probe. `reference card` prints, from
`crates/vibra-cli/src/reference/card-template.md`, line 220:

```text
Applying a `proc` builds a plan and runs nothing. `await plan` runs it and
is allowed only inside a `proc`.
```

The tree is `LIB` and two modules:

```text
src/app/m.vib
proc work
  returns n: I32
  visibility @public
  do
    return 1i32
endproc

tests/t.vib
use @std.assert enduse

use @app.m enduse

test "t"
  do
    let k be await m.work() endlet
    assert.equal(k 1i32)
endtest
```

```text
check
test
```

Observed:

```text
rc=0 status=passed result=@command.ok diags=[] reached=[]
rc=0 status=passed result=@command.ok diags=[] reached=[]
"payload":{"selected":1,"passed":1,"failed":0,"tests":[{"name":"@tests.t.\"t\"","result":"@test.passed","failure":null,"trap":null,"auditTrace":[],"diagnostics":[],"status":"passed"}],"approvals":[]}
```

Contradicts. Chapter 01, "`return`, `try`, `await`":

> `await expr` runs a plan. It is valid only inside a `proc`, named or
> anonymous, or a `test`; elsewhere it is `@effect.invalidAwait`.

Decided in `crates/vibra-cli/src/reference/card-template.md`, the prose of
the card, which no test reads.

### RB-18

**A rename of a target's entry leaves the `entry` atom of the project
file.**

Class `specification`. Severity minor: the plan states the error it leaves.

Probe. The tree is a `@bin` target and its entry:

```text
project.vibon
{format: @project.v2 package: {name: "t" version: "0.1.0"} targets: [{name: @app kind: @bin root: "src/app" entry: @app.main.main effects: [] grants: [:]}] dependencies: [:]}

src/app/main.vib
use @std.process.ExitCode enduse

proc main
  returns code: ExitCode
  visibility @public
  do
    return ExitCode(0u8)
endproc
```

```text
edit rename @app.main.main start
```

Observed:

```text
rc=1 status=refuted result=@command.diagnostics diags=[] reached=[]
  applied=False
  resulting: @name.unknownSymbol project.vibon:115-129 "`@app.main.main` names nothing"
  document src/app/main.vib @changed
```

In a tree with an approval of the target the plan's `voids` names it, with
the causes `@file` and `@claim`, and a fresh `check` agrees.

The texts. Chapter 05, "Transactional edit plans", says both:

> A rename edits the renamed declaration's name and every token bound to its
> identity, and no other; [...] an equal atom, an equal string, and a name
> bound to another declaration are left alone. Edits reach the modules and
> project files of the local packages

Chapter 05, "Structural position and semantic envelope", says what the
atom is: "`@entityReference` is an atom or a path in a slot that names an
entity and not code, such as a `use` path. A project entry, driver, or
policy reference resolves only because its typed data slot says so." The
`entry` atom resolves to the renamed declaration, as a `use` path does, and
a rename rewrites a `use` path; it is also "an equal atom". The texts do
not say which sentence governs it.

Decided in `crates/vibra-workspace/src/edit/rename.rs`, `tokens`, which
gathers the references and imports of modules and no slot of a project
file.

### RB-19

**A plan is `complete: false` with no postcondition beside a syntax error
of an untouched module.**

Class `specification`. Severity minor.

Probe. The tree is `LIB` and the three modules of [RB-04](#rb-04), with
`return (1i32` as the body of `src/app/bad.vib`.

```text
edit replace @app.ok.one.do "return 2i32"
```

Observed, and then the same command in the tree without `src/app/bad.vib`:

```text
rc=1 status=refuted result=@command.diagnostics diags=[] reached=[]
  workspaceRevision=sha256:f48af9d5e3da3e596d956a6f6a2ce54425368a216aa2fff20ff8857181a58622 complete=False postconditions=[] resulting=[@syntax.invalidForm@src/app/bad.vib, @syntax.unmatchedDelimiter@src/app/bad.vib]

rc=0 status=passed result=@command.ok diags=[] reached=[]
  workspaceRevision=sha256:8a6a8918f52101a85b18913616cf7906449fd39e24b3b265d7ad586e8e671275 complete=True postconditions=[@witness, @witness] resulting=[]
```

The edit changes the witness of `one` and of the test that calls it, and
beside the syntax error the plan states neither.

The texts. Chapter 05, "Transactional edit plans", lists when a plan is
incomplete:

> `complete` is `false` when the plan's semantic facts are unavailable: a
> project edit prevented a complete staged capture [...], the state before
> had no snapshot (`postconditions` and `voids` are empty), or a write
> installed an object that is not the staged one.

The tree before has a revision, the envelope states it, and the edit is no
project edit. Chapter 05, "Structural position and semantic envelope", says
of a fact: "A complete fact stays `exact` beside an unrelated broken
module." The texts do not say whether a tree with a module that does not
parse is a state with "no snapshot", nor whether a postcondition of a sound
declaration is a fact that stays exact.

Decided in `crates/vibra-workspace/src/edit/operations.rs`, `report`:
`if before.identities.is_none() || now.identities.is_none() { builder =
builder.incomplete(); }`, a fourth condition beside the three the chapter
lists, and the one that holds here.

### RB-20

**An insert into a module and `imports` of that module overlap only when
the import block changes.**

Class `specification`. Severity minor. The report of step 31 states the
rule it built: "`nesting` gains one clause: an insert into a module and the
block of that module overlap, because the block is a slot of the module."

Probe. The tree is `LIB` and three modules. The imports of `m.vib` are out
of order and one is unused; those of `s.vib` need no change:

```text
src/app/ok.vib
fn one
  returns n: I32
  visibility @public
  do
    return 1i32
endfn

src/app/m.vib
use @std.fs.DirList enduse

use @app.ok enduse

fn two
  returns n: I32
  visibility @public
  do
    return ok.one()
endfn

src/app/s.vib
use @app.ok enduse

fn two
  returns n: I32
  visibility @public
  do
    return ok.one()
endfn
```

Observed, three plans:

```text
edit plan [{kind: @insert subject: @app.m text: "fn four returns n: I32 do return 4i32 endfn"} {kind: @imports path: "src/app/m.vib"}]
  => rc=1 status=refuted result=@command.diagnostics diags=[@tool.invalidPlan@:0-0] reached=[]
  diagnostic: @tool.invalidPlan :0-0 "the slots of operations 0 and 1 of `src/app/m.vib` nest or overlap"

edit plan [{kind: @insert subject: @app.s text: "fn four returns n: I32 do return 4i32 endfn"} {kind: @imports path: "src/app/s.vib"}]
  => rc=0 status=passed result=@command.ok diags=[] reached=[]

edit plan [{kind: @insert subject: @app.m text: "fn four returns n: I32 do return 4i32 endfn"} {kind: @replace subject: @app.m.two.do text: "return 2i32"}]
  => rc=0 status=passed result=@command.ok diags=[] reached=[]
```

The same two operations are an invalid plan or a valid one by what the
imports of the module happen to be.

The texts. Chapter 05, "Transactional edit plans":

> Two of its operations overlap when one names the slot the other names or
> a slot inside it

An `@insert` names the module and `@imports` names a path; the chapter does
not say that the import block is a slot inside the module that an insert
names, nor that the answer may depend on whether the block changes. An
insert beside a `replace` of a section of the same module, which is a slot
inside it by the same reading, does not overlap.

Decided in `crates/vibra-workspace/src/edit/operations.rs`, `nesting`.

### RB-21

**An application through an interface states no `callee`, so `calls` at an
interface member is empty.**

Class `specification`. Severity minor: a caller that asks who calls a
member of an interface is told nobody.

Probe. The tree is `LIB` and the module `src/app/m.vib` of
[RB-07](#rb-07), in which `helper` applies `Source.first(7i32)` and the
selection is static.

```text
query @workspace --include index --expand declarations
query @app.m.Source.first --expand references,calls,applications
```

Observed, the one application fact of `helper` in the index, and the
expansions at the member:

```text
{"callee":null,"calleeType":null,"dispatch":{"contract":"sha256:e5d78f30b58ed02279fe499c90cdc1e4f87fb3a321d4775969a44ca14e4b0afa","destination":false,"member":"sha256:e25a49ab58de0d0543e643d252a60a02c592b6deb54ce2e7e5eb320d668ca460","receiver":"@i32","selection":"@static"},"kind":"@contract","labels":{},"positional":["@i32"],"resultType":"@i32","source":{"end":323,"sourceId":"src/app/m.vib","start":305}}

  @app.m.Source.first: references=list of 1 calls=list of 0 applications=list of 0
```

At the member of the `impl` block, the function that runs, the three lists
are empty, the reference list included.

The texts. Chapter 05, "Workspace queries":

> `calls` holds the edges that execute a function. `applications` also holds
> constructions, projections, collection lookups, and the building of plans.

Chapter 05, "Index records", in the row of an application fact: "`callee`
(optional `Str` identity, absent without one resolved declaration)". Q34
rules: "`calls` the application facts whose `callee` is the subject and
whose kind is `@function` or `@procPlan`; `applications` every application
fact whose `callee` is the subject". An application of kind `@contract`
with a static selection executes one function, the fact's
`dispatch.member` names one resolved declaration, and by Q34 it is in no
list of any subject. The texts do not say whether such an edge is one of
"the edges that execute a function".

Decided in `crates/vibra-workspace/src/query/expansions.rs`, `applied`,
which compares `application.callee` with the subject.

### RB-22

**No command emits the `@index.v2` VIBON document, and the JSON form orders
its members by name.**

Class `specification`. Severity minor.

Probe. The tree and the first command of [RB-21](#rb-21), in the JSON
format and in the human format. Observed, the start of the member `index`
of the JSON payload, the member names of a declaration record and of its
`facts`, and the human output:

```text
"index":{"declarations":[{"access":null,"binding":null,"fact...
  record members: access, binding, facts, id, kind, module, owner, source, text
  facts members: applications, ceiling, claimIdentity, contracts, effects, errors, signature, witnessIdentity

@workspace workspace
  identity: none
  index: {"declarations":[],"format":"@index.v2","implementations":[{"implementation":{"binders":[],...
  nodeId: null
```

The chapter's document begins `format`, `revision`, `declarations`, and a
declaration record `id`, `kind`, `module`. Both formats print the JSON
form, and the tool has no other format.

The texts. Chapter 05, "Index records":

> `query @workspace --include index --expand declarations` emits a canonical
> `@index.v2` VIBON document. Its JSON form is `urn:vibra:schema:v2:index`,
> with the same order and facts, atoms keeping their `@`, and absent
> optional fields projected as `null`.

Chapter 05, "Versioned envelope and results": "In JSON format the tool
writes exactly one envelope to standard output". The texts do not say
which command or format emits the VIBON document, nor whether "the same
order" is the order of the records of each list, which the tool keeps, or
also the order of the members of each record, which it does not.

Decided in `crates/vibra-workspace/src/query/index.rs`, `index`, which
builds the JSON form the payload holds; the VIBON document is built from
that form by `IndexDocument::from_json` and is what the conformance case
compares, and no command prints it.

### RB-23

**`members` at a module is unavailable.**

Class `specification`. Severity minor.

Probe. The tree of [RB-21](#rb-21), which has no error.

```text
query @app.m --expand members
query @app.m.Source --expand members
```

Observed:

```text
rc=0 status=passed result=@command.ok diags=[] reached=[]
  resolvedKind=slot members={status: unavailable, value: null}
  @app.m.Source members=list of 1
```

The texts. Q34 rules: "`members` the declaration records of the subject's
members". Chapter 05, "Index records", makes a module a declaration: "A
module declaration has no `access` and no `facts`, and its whole formatted
text", and `declarations` holds the module's record. The texts do not say
whether the top-level declarations of a module are its members, nor that a
module, alone among the declarations, has an expansion that is unavailable
in a sound tree.

Decided in `crates/vibra-workspace/src/query/expansions.rs`, `members`,
which looks the subject up among the declarations of the resolution, where
a module is none.

### RB-24

**A row that names one interface three times has one diagnostic, so `lint`
repairs it in two runs.**

Class `specification`. Severity minor: each report is true of its tree; the
first `lint --write` answers `accepted: false` for an error it holds the fix
of.

Probe. The tree is `LIB` and one module:

```text
src/app/m.vib
use @std.io.StdoutText enduse

proc first
  takes {out: StdoutText}
  returns done: Bool
  performs {StdoutText StdoutText StdoutText}
  visibility @public
  do
    let _ be await StdoutText.write(out "a") endlet
    return true
endproc
```

```text
check
lint --write
lint --write
```

Observed, with the `performs` line of the module after each write:

```text
rc=1 status=refuted result=@command.diagnostics diags=[@effect.duplicateRoot@src/app/m.vib:112-122] reached=[]

rc=1 status=refuted result=@command.diagnostics diags=[@effect.duplicateRoot@src/app/m.vib:112-122] reached=[]
  accepted=False applied=True
  performs {StdoutText StdoutText}

rc=0 status=passed result=@command.ok diags=[] reached=[]
  accepted=True applied=True
  performs {StdoutText}
```

The texts. Chapter 03, "Effect ceilings":

> A row that names one interface twice, under any spelling, is
> `@effect.duplicateRoot` at the later entry.

Chapter 07, "Contract, effect and authority diagnostics": "a row, or a
target's `effects` list, names one interface twice, under any spelling |
`@effect.duplicateRoot`, the second entry, related to the first". Q22
rules that `lint` is "one plan that holds every safe fix of the check's
diagnostics". A third entry is a later entry too; the texts do not say
whether it has a diagnostic of its own, and with one diagnostic the one
plan leaves the row with the error it repairs.

Decided in `crates/vibra-types/src/check/effects/rows.rs`, `resolve`, which
reports the first repeat of a row and no other (`if repeat.is_none()`).

## 6. The temporary tests

Five tests were written into
`crates/vibra-workspace/tests/it/rb37_tmp.rs`, declared by one line
`mod rb37_tmp;` in `tests/it/main.rs`, run each by its name with
`cargo test --locked --offline -p vibra-workspace --test it NAME -- --exact
--nocapture`, and removed. Neither file is in the commit. The first three
plan one rename twice, as the command does and with the binding guard
forced by the test seam `rename::hook::bypass_collisions`, and then write
it with the seam still set. The last two publish the plan of `lint` for the
tree of the case `V2-TOOL-lint-two-fixes`, once with the move of the second
document failing and once with a report that never fits.

```rust
//! Temporary probes of the breadth review. Never committed.

use vibra_workspace::edit::apply::{self, Applied, Destinations, Request};
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::lint::plan_lint;
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::rename::hook::bypass_collisions;
use vibra_workspace::edit::{Planned, plan};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

use crate::edit_apply::{case_tree, listing, revision_now, write};
use crate::support::{LIBRARY, TempDir};

fn said(planned: &Planned) -> String {
    match planned {
        Planned::Plan(proposal) => format!(
            "Plan resulting={:?}",
            proposal
                .plan
                .resulting_diagnostics
                .iter()
                .map(|diagnostic| (diagnostic.code(), diagnostic.source_id()))
                .collect::<Vec<_>>()
        ),
        Planned::Invalid(_, refusal) => {
            format!("Invalid {:?} {}", refusal.code(), refusal.message())
        }
        other => format!("{other:?}"),
    }
}

fn both(label: &str, tree: &TempDir, operations: &str) {
    let operations = decode_operations_operand(operations).expect("operations");
    let capture = || WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    let plain = plan(&capture(), &operations).expect("an answer");
    println!("RB37 {label} guarded: {}", said(&plain));
    let before = listing(tree.path());
    let _bypass = bypass_collisions(tree.path());
    let bypassed = plan(&capture(), &operations).expect("an answer");
    println!("RB37 {label} bypassed: {}", said(&bypassed));
    let outcome = write(tree.path(), &operations);
    let wrote = listing(tree.path())
        .into_iter()
        .filter(|(path, _)| !path.ends_with(".vibra-lock"))
        .collect::<Vec<_>>()
        != before
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".vibra-lock"))
            .collect::<Vec<_>>();
    println!(
        "RB37 {label} bypassed write: applied={} tree changed={wrote}",
        matches!(outcome.applied, Applied::Applied(_))
    );
}

#[test]
fn rb37_guard_type_parameter() {
    let tree = TempDir::project(
        "rb37-a",
        LIBRARY,
        &[
            (
                "src/app/box.vib",
                "type Thing of I32\n  visibility @public\nendtype\n\nfn keep(T)\n  takes {value: T other: Thing}\n  returns same: T\n  visibility @public\n  do\n    return value\nendfn\n\nfn make\n  returns thing: Thing\n  visibility @public\n  do\n    return Thing(1i32)\nendfn\n",
            ),
            (
                "src/app/other.vib",
                "fn broken\n  returns n: I32\n  visibility @public\n  do\n    return missing(1i32)\nendfn\n",
            ),
        ],
    );
    both(
        "type-parameter",
        &tree,
        "[{kind: @rename name: \"T\" subject: @app.box.Thing}]",
    );
}

#[test]
fn rb37_guard_local_capture() {
    let tree = TempDir::project(
        "rb37-b",
        LIBRARY,
        &[(
            "src/app/m.vib",
            "fn helper\n  takes {n: I32}\n  returns r: I32\n  visibility @public\n  do\n    return n\nendfn\n\nfn user\n  takes {x: Fn({I32} I32)}\n  returns r: I32\n  visibility @public\n  do\n    return helper(x(1i32))\nendfn\n",
        )],
    );
    both(
        "local-capture",
        &tree,
        "[{kind: @rename name: \"x\" subject: @app.m.helper}]",
    );
}

#[test]
fn rb37_guard_tests_only() {
    let tree = TempDir::project(
        "rb37-c",
        LIBRARY,
        &[
            (
                "src/app/m.vib",
                "fn one\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n",
            ),
            (
                "tests/t.vib",
                "use @std.assert enduse\n\nuse @app.m.one enduse\n\nfn two\n  returns n: I32\n  do\n    return 2i32\nendfn\n\ntest \"t\"\n  do\n    assert.equal(I32.add(one() 1i32) two())\nendtest\n",
            ),
        ],
    );
    both(
        "tests-only",
        &tree,
        "[{kind: @rename name: \"two\" subject: @app.m.one}]",
    );
}

#[test]
fn rb37_lint_write_second_move_fails() {
    let tree = case_tree("V2-TOOL-lint-two-fixes");
    let expectations = Expectations::default();
    let planner = |capture: &WorkspaceCapture| {
        plan_lint(capture, None)
            .1
            .unwrap_or_else(|| Planned::InvalidInput("no fix".to_owned()))
    };
    let request = Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &expectations,
        destinations: Destinations::Source,
        fits: &|_| true,
        plan: &planner,
    };
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("tests/smoke.vib") => Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "injected by the test",
        )),
        _ => Ok(()),
    });
    let outcome = apply::publish_source(&request);
    match &outcome.applied {
        Applied::Interrupted(written, diagnostic) => {
            println!(
                "RB37 lint interrupted: bits={:?} applied={} code={:?} source={:?} revision is the tree's={} smoke unchanged={} main fixed={}",
                written
                    .proposal
                    .plan
                    .documents
                    .iter()
                    .map(|document| (document.path.as_str(), document.written))
                    .collect::<Vec<_>>(),
                written.proposal.plan.applied(),
                diagnostic.code(),
                diagnostic.source_id(),
                written.resulting_revision == revision_now(tree.path()),
                tree.read("tests/smoke.vib").starts_with("test \"starts\""),
                tree.read("src/app/main.vib")
                    .contains("performs {DirReadText}"),
            );
        }
        other => println!("RB37 lint not interrupted: {other:?}"),
    }
}

#[test]
fn rb37_lint_unfit_report_writes_nothing() {
    let tree = case_tree("V2-TOOL-lint-two-fixes");
    let expectations = Expectations::default();
    let planner = |capture: &WorkspaceCapture| {
        plan_lint(capture, None)
            .1
            .unwrap_or_else(|| Planned::InvalidInput("no fix".to_owned()))
    };
    let request = Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &expectations,
        destinations: Destinations::Source,
        fits: &|_| false,
        plan: &planner,
    };
    let before = listing(tree.path());
    let outcome = apply::publish_source(&request);
    let after = listing(tree.path())
        .into_iter()
        .filter(|(path, _)| !path.ends_with(".vibra-lock"))
        .collect::<Vec<_>>();
    println!(
        "RB37 lint unfit: exhausted={} tree unchanged={}",
        matches!(outcome.applied, Applied::Exhausted(_)),
        after == before
    );
}
```

Each test passed and printed:

```text
RB37 type-parameter guarded: Plan resulting=[(NameUnknownSymbol, Some("src/app/other.vib"))]
RB37 type-parameter bypassed: Invalid ToolInvalidPlan the rename rebinds a name of `src/app/box.vib`: a reference bound to a declaration before is bound to another after
RB37 type-parameter bypassed write: applied=false tree changed=false
RB37 local-capture guarded: Plan resulting=[(NameRedeclaration, Some("src/app/m.vib"))]
RB37 local-capture bypassed: Invalid ToolInvalidPlan the rename rebinds a name of `src/app/m.vib`: a reference bound to a declaration before is bound to another after
RB37 local-capture bypassed write: applied=false tree changed=false
RB37 tests-only guarded: Plan resulting=[(NameRedeclaration, Some("tests/t.vib"))]
RB37 tests-only bypassed: Invalid ToolInvalidPlan the rename rebinds a name of `tests/t.vib`: a reference bound to a declaration before is bound to another after
RB37 tests-only bypassed write: applied=false tree changed=false
RB37 lint interrupted: bits=[("src/app/main.vib", true), ("tests/smoke.vib", false)] applied=false code=ModuleIoError source=Some("tests/smoke.vib") revision is the tree's=true smoke unchanged=true main fixed=true
RB37 lint unfit: exhausted=true tree unchanged=true
```

The first line is [RB-02](#rb-02) through the engine: with the guard as the
command runs it the plan is given, and its only resulting diagnostic is the
name error of the other module. In the second and third shapes the plan as
the command runs it carries the `@name.redeclaration` the new name causes,
so the collision is stated without the guard. The two existing tests,
`edit_rename::atk_edit_rename_binding_guard` and
`edit_rename::atk_edit_rename_apply_several`, pass when run the same way,
and so does `index::the_index_round_trips`.
