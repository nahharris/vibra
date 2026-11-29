# v0.0.2 M3: specification batch

Every sentence of chapters 01 to 07 that a ruling of the
[question list](spec-questions.md) changes or adds, with the current
sentence, the replacement, and the question that rules it. Step
[01](steps/01-spec-batch.md) applies this file to the chapters and is the
only step that edits them, with one exception: the bytes and hash of the
`@witness.v2` vector are recomputed by the framing test of the witness step
and written by that step. A builder of a later step cites the chapters as
this file leaves them. A replacement that is a table or a block follows its
row under the heading the row names. "none" in the current column marks an
addition. A link inside a quoted sentence is written `LINK(text, target)`,
the target relative to the chapter; step 01 writes it as the chapter's own
Markdown link.

## 01 Source language

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Lexical structure, the grammar | `atom-part   = letter, { letter \| digit } ;` | `atom-part   = word \| string \| "(", data, ")" ;` and the new line `word        = letter, { letter \| digit } ;` before it; `data` is the value production of LINK(chapter 04, 04-programs-and-packages.md#decoded-values-and-canonical-bytes) | Q48 |
| Atoms, first paragraph | "An atom is `@` followed by one or more dot-separated parts. A part starts with an ASCII letter and continues with ASCII letters and digits. Atoms are written in camelCase like every other value name, the registered tags of the toolchain included: `@runtime.invalidHostValue`, `@auditTrace.v1`. An `@` directly followed by a letter, a digit, or `_` starts an atom token; one that fails the production, such as `@a.` or `@1`, is `@syntax.invalidName` over the whole token. Any other `@` starts no token." | "An atom is `@` followed by one or more dot-separated parts. A part is a **word** (an ASCII letter, then ASCII letters and digits; a reserved word is a word here), a **string** literal, or one literal **value** of the data grammar in parentheses (a number, an atom, a record, a list, a dict; never an identifier and never an expression). The three kinds of part are distinct: `@a.b` and `@a."b"` are different atoms. Two atoms are equal when their parts are equal in order, a word to a word by its text, a string to a string by its value, a value to a value by the equality of its canonical form; an atom therefore has one canonical text. A part has one spelling, decided by its kind: a string is written as a string literal and never in parentheses, so `@a.("b")` is `@syntax.invalidName`, as `@a.` and `@1` are; white space inside the parentheses is layout the formatter removes; a part's value counts toward the source nesting limit, one level for the part. Atoms are written in camelCase like every other value name, the registered tags of the toolchain included: `@runtime.invalidHostValue`, `@auditTrace.v1`. An `@` directly followed by a letter, a digit, `_`, `"`, or `(` starts an atom; one that fails the production is `@syntax.invalidName` over the whole atom. Any other `@` starts no token." | Q48, Q62 |
| Atoms, the bullets | "The locator of an `use` is an entity reference. Its path is matched against actual entity names with exact case." | "The locator of an `use` is an entity reference. Its path is matched against actual entity names with exact case; a part that is a string or a value names no entity." | Q62 |

## 03 Effects

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Implementation status | "The Windows file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on a local NTFS volume, as its feasibility record shows." | "The file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on Windows (a local NTFS volume, as its feasibility record shows), on Linux, and on macOS; the differences between the three, the by-name window of `renameat` and `unlinkat` included, are recorded in the M3 architecture." | Q16, Q54 |

## 04 Programs and packages

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Decoded values and canonical bytes, the grammar | `data   = string \| character \| boolean \| integer \| float \| void \| atom` and the paragraph after it | the same line; after "Every terminal is spelled as in the LINK(source language, 01-source-language.md#lexical-structure):" add "an atom's parts are words, strings, or parenthesised values of this grammar, as the source language defines them, and an atom's canonical text is its one spelling;" | Q48, Q62 |
| Discovery, the reserved unit names | "or dependency named `tests` or `std` is `@project.reservedUnitName`." | "or dependency named `tests`, `std`, or `workspace` is `@project.reservedUnitName`." | Q48 |
| Startup order, last paragraph | "In this release `@host.fs.directory` has a driver on Windows only, so on every other platform admission refuses a target with a directory leaf." | "`@host.fs.directory` has a driver on Windows, Linux, and macOS; on a platform with none, admission refuses a target with a directory leaf." | Q16 |
| Dependencies and lock, second paragraph | "Local dependencies are not copied and are fingerprinted in every snapshot." | "Local dependencies are not copied and are fingerprinted in every snapshot. Their modules and project files are the workspace's own code: the tooling chapter's edits reach them as they reach the root project's." | Q44 |

## 05 Tooling

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| One workspace engine, "Formats" | "Persistent project, lock, approval, policy, and build documents are canonical `.vibon` data." | "Persistent project, lock, approval, journal, policy, and build documents are canonical `.vibon` data." | Q15 |
| Command surface, the block | the lines `edit fix SUBJECT [--write]`, `edit rename SUBJECT NEWNAME [--write]`, `edit imports PATH [--write]`; no `approve`, no `reference` | the block below | Q1, Q8, Q38, Q47 |
| Command surface, the operand table | `SUBJECT`: "a LINK(query subject, #workspace-queries)"; `TEST`; no `TEXT`, `OPERATIONS`, `KIND`, `DIGEST` | `SUBJECT`: "a LINK(query subject, #workspace-queries): one atom, a position, or `@workspace`"; `TEST`: "a test selector, the atom of LINK(Tests and selection, #tests-and-selection)"; new rows: `TEXT`, "one canonical VIBON string holding source text: for `replace`, exactly one node of the kind the slot holds; for `insert`, one or more items of the container's kind, as LINK(Transactional edit plans, #transactional-edit-plans) states"; `OPERATIONS`, "one canonical VIBON list of operation records"; `KIND`, "one of `grammar`, `diagnostics`, `commands`, `schemas`, `card`, `examples`"; `DIGEST`, "`sha256:` and 64 lower-case hexadecimal digits" | Q1, Q38, Q40, Q48 |
| Command surface, the bullets | none | "Every mutating command takes `--expect-revision DIGEST` at most once, the workspace revision the caller planned against; with it a different revision is `@tool.stalePlan` with nothing written. `check`, `test`, `run`, and every mutating command take `--expect-approval DIGEST` at most once; with it one decision is made before the command does anything and, for a mutating command, again at its commit point: the approval must exist, be current for the snapshot, and be the approval of the command's target or in force for its own, else `@project.staleApproval`; a mutating command whose result would void it is refused as `@tool.actionDenied` with nothing written; `approve --write` is refused under the pin of the target it would renew." | Q14, Q40, Q10 |
| Command surface, the bullets | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity, and checks collisions before planning. A subject that matches nothing, or several things, is invalid input. No tool guesses an edit." | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity. A subject that selects nothing is invalid input; one whose part selects several candidates with no ordinal part after it is `@tool.invalidPlan` with each candidate related, and so is a plan whose operations name slots that nest or overlap. No tool guesses an edit. `edit recover` acts on a pending publication journal and on nothing else. `reference` takes no snapshot and reads no file of the workspace." | Q1, Q18, Q38, Q42, Q47, Q48 |
| Formatting, the bullets | "A captured module is formatted with a semantic check of the candidate text in place of the captured bytes. A file that is not a module is formatted by syntax alone." | "A captured module is formatted with a semantic check of the candidate text in place of the captured bytes. A file that is not a module is formatted by syntax alone; with `--write` such a file is published as a syntax-only destination of LINK(Transactional edit plans, #transactional-edit-plans): it enters no snapshot, changes no revision, and voids no approval. `fmt --write` of a module whose bytes an approval pins carries the approvals it voids and why in `voids`, as a plan does." | Q61, Q63 |
| Formatting, the outcome table | the three rows | the same rows with a fourth column `voids`: "`[]`" for preview and "the approvals the write voids, as a plan's `voids`" for written | Q61 |
| Tests and selection, first paragraph | "A test selector is the test module's atom, `::`, and the test's name as one canonical string literal: `@tests.math::"adds one"`. It contains no other whitespace and its module begins `@tests.`. A malformed selector is invalid input (exit 2, no diagnostics)." | "A test selector is one atom: the test module's atom followed by the test's name as a string part, `@tests.math."adds one"`. Its parts before the string are words and the first is `tests`. A malformed selector is invalid input (exit 2, no diagnostics). The same atom names the test as a LINK(query subject, #workspace-queries) and in every document that prints a selector." | Q48, Q59 |
| Program arguments, execution and evaluation, "Eval" | "`SUBJECT`, with `--arg` values that are checked against its parameter types." | "`SUBJECT`, with one `--arg` per positional parameter, each one `@value.v2` document whose `typeInfo` is the parameter's type and whose value the LINK(value decoder, 06-runtime.md#values) accepts; labelled parameters take their defaults." | Q23 |
| Program arguments, execution and evaluation, "Limits", last sentence | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, and the derivation limit of the discharge of an obligation is `proofDerivations`." | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, of an `eval` `evalReductions`, and of one test item `testReductions`; the derivation limit of the discharge of an obligation is `proofDerivations`; the bound on the JSON envelope is `outputBytes`. `m1Default` allows an `eval` 10,000,000 reductions, a test item 100,000,000, and an envelope 16 MiB, and charges an operation of the test world 1,024 reductions and one more per byte it moves." | Q26, Q27, Q28 |
| Tests and selection, item results | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`" | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`, or its work limit, `@tool.limitExceeded` naming `testReductions`" | Q27 |
| Versioned envelope and results, the envelope | the object without `approvals` | the object with `"approvals": []` after `limits`; the bullet: "`approvals` lists `{target, identity, state, cause}` for every approval document the checked snapshot holds, `state` one of `@current`, `@stale`, `@unchecked` (a target a partial check did not cover), and `cause` the first voiding cause, `{kind, subject}` with `kind` one of `@file`, `@binding`, `@claim`, `@selection`, `@toolchain`, or absent; it is a statement of fact and raises no diagnostic; it is empty when no approval exists or no snapshot was taken. For `run`, it describes the snapshot the run started from; what the program then wrote under its grants is the program's authority." | Q40, Q61 |
| Versioned envelope and results, `workspaceRevision` | "`workspaceRevision` is `null` only when no snapshot was taken (help, a command-line error, or failed discovery) and for invalid input." | "`workspaceRevision` is `null` only when no snapshot was taken (help, `reference`, a command-line error, failed discovery, a pending publication journal, or a package another vibra command holds) and for invalid input." | Q15, Q38, Q46, Q56 |
| Versioned envelope and results, `limits.reached` | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, and `\"proofDerivations\"` for the limits of …" | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, `\"evalReductions\"`, `\"testReductions\"`, `\"proofDerivations\"`, and `\"outputBytes\"` for the limits of …" | Q26 to Q28 |
| Versioned envelope and results, output | "When output would exceed its limit, the tool emits a bounded, valid document with status `unknown`. It never emits truncated JSON and never silently omits facts." | "When output would exceed its limit, `outputBytes`, the tool emits the exhausted envelope instead: the envelope with status `unknown`, result `@command.diagnostics`, one `@tool.limitExceeded`, `complete: false`, and the command's exhausted payload, in which every list is empty, every string from the program or the source is empty or `null`, and the fields that state what was committed (`applied`, `resultingRevision`, `written`, `path`) are kept. A mutating command renders its result before its commit point, so an exhausted envelope never states a write whose report it could not return: its `applied` is `false` and nothing was written. It never emits truncated JSON and never silently omits facts." | Q28, Q58 |
| Versioned envelope and results, the result table, the `@command.diagnostics` row | "`@command.diagnostics` \| 1 \| `refuted` \| static diagnostics prevent admission" | "`@command.diagnostics` \| 1 \| `refuted`, or `unknown` when a limit or an unproved obligation leaves the verdict open \| static diagnostics prevent admission, or a mutating command was refused before its commit, or its written result has errors" | Q50 |
| Versioned envelope and results, after the result table | none | the matrix below | Q50 |
| Command payloads, the table | the `edit` row; the `fmt` row; no `approve`, no `reference`; the `test` row | `project add`, `project remove`, every `edit`: "`plan`: `EditPlan` or null; `applied`: boolean; `resultingRevision`: digest or null" (unchanged words; `EditPlan` as below); `fmt`: the row with "`voids`: `Voided[]`" added; new rows `approve`: "`target`: atom string; `entry`: `Identity`; `claim`: digest; `bindings`: `PresentedBinding[]`; `designLimits`: `{atom, sentence}[]`; `codeUnderRepair`: atom string list, the units whose modules an approval does not pin; `previous`: `{state, identity}` or null, the approval found before a write; `approval`: `{state, identity}`, `state` one of `@none`, `@current`, `@stale`; `written`: boolean; `path`: confined path or null"; `reference`: "`kind`: string; `format`: one of `@vibon`, `@json`, `@markdown`; `text`: string"; `test`: "…; `tests`: `TestItem[]`; `approvals`: `{target, identity, state, selection}[]`, `selection` one of `@equal`, `@covers`, `@part`, `@other`" | Q8, Q38, Q40, Q49, Q61 |
| Command payloads, `CommandCapability` | "the [case operations] whose observation a supported command produces, and its own name for `help`" | "the [case operations] whose observation a supported command produces, and its own name for `help` and `reference`" | Q38 |
| Command payloads, `TestItem` | "`name`, the selector" (the field's words as they stand) | the same field, "the selector, an atom" | Q59 |
| Snapshot, claim and witness identity, the `@claim.v2` table | no `members` row | after `implementations`: "`members` \| optional list of `{name: Str kind: Atom access: Atom signature: G}` sorted by the UTF-8 bytes of `name`, `signature` optional \| present for a declaration that has members: for an interface one entry per abstract member, default member, and associated type; for a type one entry per case and per `fn` and `proc` member; `signature` the member's signature record over the owner's binders, absent for an associated type" | Q41 |
| Snapshot, claim and witness identity, the `@witness.v2` table | "`members` \| list of `{path: Atom declaration: Str body: Str}` sorted by the UTF-8 bytes of the spelling of `path` \| every member, by name: its canonical path, its identity, and the canonical source text of the whole declaration"; "`dependencies` \| … \| one per declaration outside the group that a member's body resolves to, with the witness identity of that declaration's own group" | "`members` \| list of `{path: Atom declaration: Str body: Str uses: List({token: U64 declaration: Str}) choices: List({site: U64 kind: Atom declaration: Str instantiation: Str})}` sorted by the UTF-8 bytes of the spelling of `path` \| every member, by name: its canonical path, its identity, the canonical source text of the whole declaration, one `uses` entry per name token of that text that resolution binds, in token order, with the token's ordinal in the text and the identity it binds to, and one `choices` entry per site where the checker chose what the source does not spell, with the site's ordinal, the edge kind (`@implementationMember`, `@defaultMember`, `@conformance`, `@generatedMember`), the chosen identity, and the canonical text of the receiver and type arguments of the choice"; "`dependencies` \| … \| one per declaration outside the group that a use or a choice of a member names, with the witness identity of that declaration's own group"; the paragraph after the table gains "Equal witness implies an equal resolved program: the record carries which token binds to which identity and which choice was made at which site, so a change of meaning that leaves the text and the set of dependencies unchanged still changes the witness." | Q5, Q57 |
| Snapshot, claim and witness identity, the witness vector | the record shown and its bytes and hash | the record with `uses: []` and `choices: []` after `body`; the byte count and hash recomputed and written by the witness step's framing test | Q57 |
| Snapshot, claim and witness identity, the approval paragraph | "An approval separately protects the test bodies it selected, their helper code and data, the selection, and the runner, tool, driver, and policy versions. A manifest MUST distinguish the code under repair from the protected test code: pinning every body would make repair impossible. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. A report says which category changed and against which approved revision." | "An approval is one `@approval.v2` document per target at `approvals/<target>.vibon`, written by `approve --write` and read by every command that takes a snapshot. It pins the entry's claim and bindings, the selection, the toolchain, and the **pinned set**: by source kind, every `project`, `dependency`, and `lock` record the snapshot read and every `source` record of `@tests` and of a dependency unit; never a `source` record of the project's own targets, which are the code under repair (pinning every body would make repair impossible; a helper that lives in one of those targets is code under repair and is not protected even when a test imports it, so evidence belongs in `@tests` or in a dependency); never an `approval` record; never the `toolchain` record, which the `toolchain` field covers. A lock is pinned exactly when the snapshot reads one. An approval is stale when anything it pins changes, which every command states as a fact in its `approvals` list with the first cause (a changed binding as cause `@binding`); a stale approval refuses nothing by itself. The pin a caller gives with `--expect-approval` is the boundary: it refuses as `@project.staleApproval` (a changed binding as `@grant.invalidBinding`) before anything else, and a mutating command whose result would void it as `@tool.actionDenied`. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. An edit's plan says which approvals its result voids and why, against which approved identity." Then the `@approval.v2` table and example below. | Q7, Q7b, Q9, Q10, Q40, Q61 |
| Workspace queries, first paragraph | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), a canonical entity atom, a registered diagnostic code, or `@workspace`." | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), `@workspace`, a registered diagnostic code, or an **atom that names a slot**: each part is a key at the node the parts before it reached. A word selects a child module, a declaration or import of that name, a member, case, or associated type, a field of a record value, or a member or choice of an `impl` block; a reserved word selects the section it introduces, and `impl` the `impl` blocks of an owner; a string selects a test of a module (`@tests.main."counts"`), an `impl` block by the canonical text of its target (`@app.model.User.impl."Printable"`), or, as the first part, the confined data document at that workspace path (`@"project.vibon".targets.(@gate).effects`); a value in parentheses selects a list entry by position, a record of a list keyed by `name` or a dict entry by its key, or, after a part that selected several candidates, the candidate at that position in source order. A part that selects nothing is invalid input; one that selects several candidates with no ordinal after it is `@tool.invalidPlan` with each candidate related." | Q48 |
| Index records, last paragraph | "A diagnostic code used as a query subject reads the compiler's registry." | "A diagnostic code used as a query subject reads the compiler's registry; the registered codes and `@workspace` are read before any slot, so a module that spells a registered code is reached by a position subject." | Q48 |
| Command payloads, `query` | "`resolvedKind`: string or null" | "`resolvedKind`: one of `position`, `entity`, `slot`, `diagnosticCode`, `workspace`, or null" | Q33, Q48 |
| Transactional edit plans, the whole section | the section as written | the section below | Q1, Q10, Q12, Q13, Q15, Q17, Q18, Q19, Q20, Q44, Q45, Q47, Q49, Q56, Q58, Q63 |
| Schemas, delivery and exclusions, first paragraph | "Persistent project, lock, build, policy, and approval documents are typed VIBON with decode and round-trip tests, and have no second JSON form." | "Persistent project, lock, build, policy, approval, and journal documents are typed VIBON with decode and round-trip tests, and have no second JSON form." | Q15 |

### Command surface, the block

```text
vibra [GLOBAL...] project init [DEST]
vibra [GLOBAL...] project inspect
vibra [GLOBAL...] project add target|dependency DATA [--write]
vibra [GLOBAL...] project remove target|dependency NAME [--write]
vibra [GLOBAL...] project sync
vibra [GLOBAL...] fmt PATH [--write]
vibra [GLOBAL...] check [TARGET]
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
vibra [GLOBAL...] edit recover [--write]
vibra [GLOBAL...] mcp [SERVER-PERMISSION...]
vibra [GLOBAL...] help
```

### Versioned envelope and results, the matrix

A mutating command's outcome is one of these; `applied` states the commit
and the result states the verdict:

| Outcome | Result | Exit | Status | `applied` |
| --- | --- | --- | --- | --- |
| written, with warnings only or none | `@command.ok` | 0 | `passed` | `true` |
| written, with resulting errors | `@command.diagnostics` | 1 | `refuted` | `true` |
| refused before the commit: `@tool.stalePlan`, `@tool.actionDenied`, `@tool.invalidPlan`, `@project.staleApproval`, a syntax rejection of the text | `@command.diagnostics` | 1 | `refuted` | `false` |
| the result would exceed `outputBytes`: nothing written | `@command.diagnostics` | 1 | `unknown` | `false` |
| a pending journal, a package another vibra command holds, a move that failed after the journal | `@command.operationalFailure` | 3 | `unknown` | `false` |
| an ill-formed operand or subject | `@command.invalidInput` | 2 | `unknown` | `false` |

### Snapshot, claim and witness identity: the `@approval.v2` record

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

The document's identity is `sha256:` and the SHA-256 of its canonical bytes,
which are the file's bytes. The example is shape only; its identities and
digests are placeholders:

```vibon
{
  format: @approval.v2
  target: @hello
  entry: "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
  claim: "sha256:ee7305039b18bffa7745b5a96ed3790419bb8d26782a75558a3c5a354004302a"
  bindings: [{leaf: @out recipe: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}]
  files: [
    {sourceId: "project.vibon" digest: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}
    {sourceId: "tests/main.vib" digest: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"}
  ]
  selection: [@tests.main."prints"]
  toolchain: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
}
```

### Transactional edit plans, the section

An edit is one or more **operations** over **slots**. A slot is one child of
a list the grammar makes variable (a top-level form of a module, an item of
a `type`, an `interface`, or an `impl`, a case of a variant, an entry of a
project list or dict) or one named section of a declaration, present at
most once. A slot is named by an atom, as LINK(Workspace queries,
#workspace-queries) reads it. The written operations are `replace` (the
node at the slot is replaced), `insert` (one or more items are appended to
a container: a module, created with its directories when its file does not
exist; a `type`, an `interface`, an `impl`; a project list or dict), and
`remove` (the node at the slot is removed: a declaration, an import, a
test, an `impl`, a member, a case, an optional section, a module and its
file, a project entry). The derived operations are canonical format, safe
diagnostic fix, rename, and organize imports; the tool computes their
edits. `edit plan` applies several operations as one unit. Each operation
names a slot and, for `replace`, the source text of exactly one node of
the kind the slot holds, or, for `insert`, the source text of one or more
items of the container's kind. The tool parses the text as that kind,
consuming the whole text; places the parsed node in the document's tree
where the grammar requires it; prints the composed tree with the
formatter; and parses the printed document again, which MUST hold the node
at the slot and, at every other slot, the node it held before. No text is
spliced into text, and no edit produces a document the reader rejects. A
text whose parse fails or that is not consumed whole (an unterminated
string or doc string, a closer, a section keyword, a second declaration or
operand, a trailing token), and a composed document the reader rejects, is
a syntax rejection of the operation: `@command.diagnostics` with the syntax
diagnostics located in the text and `plan: null`, distinct from a checker
rejection of the result. A slot that selects nothing, a required section
removed, an insert into something that is not a container, a subject in
`@std` or under a vendored tree, or an operand that is not a VIBON string is
invalid input. Arbitrary syntax patterns, free text replacement, and patch
languages are not compiler operations.

The result of a plan is captured through a **staged tree**, the captured
tree with the plan's additions, replacements, and removals laid over it, by
the same discovery, layout rules, and checks as a workspace: a project edit
that adds a root or a dependency, a new module, a file beside a directory
of its name, and a removal are seen as a capture would see them, and the
whole staged workspace is checked, so a diagnostic the change causes in an
untouched module is in the result.

**`EditPlan`, version 2:** `{schemaVersion, toolVersion, workspaceRevision,
operations, documents, edits, resultingDiagnostics, postconditions, voids,
complete}`. `operations` lists the operation records as the caller wrote
them, each `subject` an atom. `documents` lists each affected input as
`{path, change, revision}`, with `change` one of `@changed`, `@created`,
`@removed`, and `revision` the `sha256:` digest of the document's exact
bytes, absent for a created document. An edit has a confined path, a
half-open UTF-8 byte span, replacement text, the expected syntax identity
(`<sourceId>#<start>-<end>` with the node's kind atom), and a source
fingerprint (the `sha256:` digest of the replaced bytes). Edits are ordered
by path and span and do not overlap. `postconditions` lists, as
`{declaration, kind, subject, before, after, uses}` sorted by `declaration`
then `kind`, every identity of the local units the result changes:
`@nominal`, `@claim`, `@witness` (with `uses`, each use or checker choice
of the declaration whose bound identity differs between the two snapshots,
as `{site, before, after}`, a side absent when the use gains or loses its
target and `@unavailable` when the fact is unavailable), `@effects` (a
declaration's complete row, with the rows' canonical texts), `@admission`
(a target's admission ceiling, under its entry's identity), and `@recipe`
(a binding's recipe identity, `subject` the leaf). `voids` lists, as
`{target, identity, kind, subject}`, every approval current for the
snapshot before that the result would void, with `kind` one of `@file`,
`@claim`, `@binding` and the file, entry, or leaf as `subject`. `complete`
is `false` when a project edit prevented a complete staged capture; the
capture's diagnostics are then the `resultingDiagnostics`, and
`postconditions` and `voids` are empty. Every field of the report is
computed by the engine from the snapshot before and the staged snapshot
after; the caller's text is never the record.

A mutating command previews unless `--write` is given; over MCP, writing
needs the write permission and a plan returned earlier. On the command
line a preview is not required before a write: the applied result carries
the whole report, and a write whose report would exceed `outputBytes` is
not committed. Applying a plan:

1. render the applied result and refuse when it exceeds the output bound;
2. hold every local package the plan moves a file in, exclusively, through
   its coordination file;
3. verify the workspace revision, every document revision, and every input
   the staged capture consulted, the absence of what it found absent
   included;
4. preflight every destination, admit the pin on the pre-state and on the
   result, and only then publish every document, or none, as every vibra
   command observes it.

A plan that is stale, ambiguous, or overlapping fails with nothing written;
so does one whose result would void an approval the caller pinned with
`--expect-approval`. A plan whose result the checker rejects is written when
`--write` is given, and its result carries `applied: true` and the resulting
diagnostics; the command result is the check's verdict.

**Coordination.** Every local package has one coordination file,
`.vibra-lock`, beside its `project.vibon`, created by the first publication
that moves a file in it and never removed; its presence means nothing and
the operating system's lock on it means everything. A command that takes a
snapshot holds the file of every package it reads shared, from before the
package's `project.vibon` is read until its last input is read, and creates
nothing; a publication holds the file of every package it moves a file in
exclusive, in path order, from before its commit validation until its
journal is gone. The lock ends with the handle or the process, so no lock is
ever stale. A command that cannot take its hold within two seconds is
`@project.busy` (`@command.operationalFailure`), with nothing changed, and
is retried by its caller. Every workspace-reading command therefore reads
the tree before a publication or the tree after it, for publications made
by vibra, in every package it reads; another program MAY observe the tree
between two moves.

**Publication.** A publication writes every new content under a reserved
name derived from its destination, `.<leaf>.vibra-publish` in the
destination's directory, flushed, with its directory flushed; writes the
journal, `.vibra-journal.vibon` at the workspace root, one `@editJournal.v2`
record, under its own reserved name, flushed, renamed to its name, with the
root flushed; and only then moves the documents into place in path order,
each directory flushed after its moves, and removes the journal. The
journal is therefore visible complete or not at all, and no destination
changes before it exists. What is known to make a move fail (a directory or
a link in the destination's place, a second hard link, another device, a
read-only attribute) is refused before any file is written. No vibra
command takes a snapshot while the journal exists: it answers
`@project.pendingPublication` until `edit recover --write` completes the
remaining moves, which `edit recover` previews as a plan. A crash therefore
leaves either nothing changed or a journal from which the publication is
completed, and an interrupted application is never reported as applied. A
move that fails after the journal exists leaves the journal pending and is
reported with its reason. Recovery derives every reserved name from its
destination, decides each move's state from the tree, applies the
destination rule of the transaction's kind, admits a pin on the completed
tree before any move, and reports the revision it computes from the tree
after the last move beside the one the journal predicted. A backend that
cannot replace a document by one rename, cannot create a file exclusively,
or cannot lock a file MUST refuse before writing.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@editJournal.v2` | required |
| `transaction` | `@source`, or `{kind: @approval target: Atom}` | the transaction's kind; an approval transaction has one move, `approvals/<target>.vibon` |
| `revision` | `Str` | the plan's workspace revision |
| `predictedRevision` | `Str` | the workspace revision the plan computed for the moves' result |
| `moves` | list of `{path: Str kind: Atom before: Str after: Str}` sorted by `path`, paths unique, `before` and `after` optional | one per destination: `kind` one of `@replace`, `@create`, `@remove`; `before` the `sha256:` digest of the destination's bytes, absent for a create; `after` the digest of the reserved file's bytes, absent for a remove; the reserved name is derived from `path` and never stored |

```vibon
{
  format: @editJournal.v2
  transaction: @source
  revision: "sha256:5fdc01744c45544c5765d4ec386b7a45bb990bc4b4c0ca415493546c7f36c8ec"
  predictedRevision: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
  moves: [
    {
      path: "src/hello/main.vib"
      kind: @replace
      before: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
      after: "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
    }
  ]
}
```

Rename rejects discards, generated nodes, keywords, and a new name that is
a reserved word or a prelude name; a collision, a shadowing, or a private
access the new name causes is a resulting diagnostic. A field is renamed
only where resolution binds a token to that field; an equal atom or string
is left alone. Edits reach the modules and project files of the local
packages, a `@path` dependency beneath the root included, and syntax-only
formatting reaches a confined `.vib` or `.vibon` file that is no module, no
project file, no approval, and no lock, which enters no snapshot and voids
no approval; no edit reaches a vendored tree, the lock, or an approval.
Organizing imports sorts a module's imports and removes every import no
reference of the module resolves through, keeping one whose removal the
check would report; it changes neither resolution nor operand order. An
edit may change a pinned test, a claim, or a policy: its plan states which
approvals the result voids, and under `--expect-approval` an edit whose
result would void the pinned approval fails with nothing written. Creating
or replacing an approval is `approve --write` and is never implied by a
plan's `--write`.

## 07 Diagnostics and conformance

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| The registry table | no rows for the four codes | after `@project.staleLock`: "`@project.staleApproval` \| `@error`", "`@project.pendingPublication` \| `@error`", and "`@project.busy` \| `@error`"; after `@tool.stalePlan`: "`@tool.invalidPlan` \| `@error`" | Q9, Q46, Q56, Q42 |
| Availability, discovery and resolution, the table | none | after the `@project.staleLock` row: "the approval the caller pinned with `--expect-approval` is missing, has another identity, or is stale: its entry claim, pinned files, selection, or toolchain no longer match the snapshot \| `@project.staleApproval`, the approval's `format` field when the document exists, else no location; related to the changed field and, for a pinned file, offset 0 of that file"; "a publication journal pending at the workspace root, or a move that failed after the journal was written \| `@project.pendingPublication`, the journal's `format` field, or the failed move's path with the system's reason; no snapshot is taken"; "a local package whose coordination file another vibra command holds for longer than the bound \| `@project.busy`, no location; nothing was read or changed, and the caller retries" | Q9, Q46, Q56 |
| Runtime and tool failures, the table | "an MCP or tool action the server's permissions deny \| `@tool.actionDenied`, no location" | "an MCP or tool action the server's permissions, or an approval the caller pinned, deny \| `@tool.actionDenied`, no location; for a pinned approval, related to the first voiding cause"; new row after `@tool.stalePlan`: "a plan that is ambiguous or overlapping: two operations whose slots nest or overlap, or a subject one of whose parts selects several candidates and no ordinal settles which \| `@tool.invalidPlan`, no location; for an ambiguous subject, one related span per candidate in source order" | Q10, Q42 |
| Runtime and tool failures, `@tool.limitExceeded` | "a tool limit reached, with an unknown, incomplete status \| `@tool.limitExceeded`; the predicate …; for source nesting …; otherwise no location" | the same row with "for a test item that exhausts its work, attributed to the item" added before "otherwise no location" | Q27 |
| Case operations and inputs, the table | no `eval`, no `edit` | after `interpret`: "`eval` \| the same tree, a subject, `arguments`: files each holding one `@value.v2` document \| the canonical result document, or an observation error, or the diagnostics of a refused or limited evaluation"; after `query`: "`edit` \| a captured workspace, `operations`: one file holding the VIBON operation list \| the edit plan, previewed" | Q31 |
| Case operations and inputs, the bullets | "The keys of a `query` case's subject, offset, and options are not defined." | "A `query` case names `subject` (an atom, a position, or `@workspace`), `include`, and `expand` under `inputs`; its expectation `query` is the VIBON projection of the payload, and `index` an `@index.v2` document. An `edit` case names `operations`; its expectation `edit` is the projection of the `edit` payload. An `eval` case names `subject` and `arguments`; its expectation `eval` is a `@value.v2` document. The VIBON projection of a JSON document is a function of the JSON value alone, on the domain the tool's documents use: an object whose every key is a non-empty identifier that is not a reserved word is a record, any other object a dict from `Str`, the fields or entries of either sorted by the UTF-8 bytes of their keys; an array a list; a string a string; a number is an integer within `-9007199254740991` to `9007199254740991`, mapped by its value to the `u64` literal when non-negative and to the `i64` literal when negative, whatever its spelling, and any other number is outside the domain and refused, the case reported malformed; `true` and `false` the booleans; `null` the atom `@null`. A projected expectation is compared as decoded values." | Q30, Q31, Q60 |
| Conformance profiles, the table | `interpreterV2` … `interpret`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query` | `interpreterV2` … `interpret`, `eval`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query`, `edit` | Q31 |
| Conformance profiles, after the table | "`help` offers no case operation; its own operation `help` belongs to `toolingV2`, whose CLI contract covers it." | "`help` and `reference` offer no case operation; their own operations `help` and `reference` belong to `toolingV2`, whose CLI contract covers them." | Q38 |
| Persistent observations, the `@testRun.v2` example | `name: "@tests.notes::\"counts the lines of a note\""` | `name: @tests.notes."counts the lines of a note"` (an atom, as the `name` field's type becomes `Atom`) | Q59 |
| Required coverage 14 | "stale and replaced plans, changed policy, and a dirty tree rejected; tampering with a protected test body, helper, fixture, or selection rejected, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; atomic edits across files; interrupted application; vendored and escaping paths denied; MCP permissions make no grant." | "stale and replaced plans and a dirty tree rejected; a changed policy, test body, helper, fixture, or selection stated as voiding the approval that pinned it, and refused under a pin, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; edits across files all-or-nothing for every vibra command and across a crash, with recovery; interrupted application never reported applied; vendored and escaping paths denied; MCP permissions make no grant." | Q10, Q15 |
