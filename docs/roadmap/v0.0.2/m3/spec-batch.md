# v0.0.2 M3: specification batch

Every sentence of chapters 01 to 07 that a ruling of the
[question list](spec-questions.md) changes or adds, with the current
sentence, the replacement, and the question that rules it. Step
[01](steps/01-spec-batch.md) applies the rows a question rules. A row whose
last cell cites a step's report states a ruling made while that step was
built, and that step writes it into the chapter with the code that needs
it. Two more edits belong to a later step: the two `vibon` fences
whose example spells an atom with a string part (the `@approval.v2`
example of chapter 05 and the `@testRun.v2` example of chapter 07) are
written by step [03](steps/03-atom-parts.md), which lands the reader that
reads them, since the conformance test reads every fence of the chapters
with the current reader; and the bytes and hash of the `@witness.v2`
vector are recomputed by the framing test of the witness step and written
by that step. A builder of a later step cites the chapters as this file
leaves them. A replacement that is a table or a block follows its
row under the heading the row names. "none" in the current column marks an
addition. A link inside a quoted sentence is written `LINK(text, target)`,
the target relative to the chapter; step 01 writes it as the chapter's own
Markdown link.

## 01 Source language

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Lexical structure, the grammar | `atom-part   = letter, { letter \| digit } ;` | `atom-part   = word \| string \| "(", data, ")" ;` and the new line `word        = letter, { letter \| digit } ;` before it; `data` is the value production of LINK(chapter 04, 04-programs-and-packages.md#decoded-values-and-canonical-bytes) | Q48 |
| Atoms, first paragraph | "An atom is `@` followed by one or more dot-separated parts. A part starts with an ASCII letter and continues with ASCII letters and digits. Atoms are written in camelCase like every other value name, the registered tags of the toolchain included: `@runtime.invalidHostValue`, `@auditTrace.v1`. An `@` directly followed by a letter, a digit, or `_` starts an atom token; one that fails the production, such as `@a.` or `@1`, is `@syntax.invalidName` over the whole token. Any other `@` starts no token." | "An atom is `@` followed by one or more dot-separated parts. A part is a **word** (an ASCII letter, then ASCII letters and digits; a reserved word is a word here), a **string** literal, or one literal **value** of the data grammar in parentheses (a number, an atom, a record, a list, a dict; never an identifier and never an expression). The three kinds of part are distinct: `@a.b` and `@a."b"` are different atoms. Two atoms are equal when their parts are equal in order, a word to a word by its text, a string to a string by its value, a value to a value by the equality of its canonical form; an atom therefore has one canonical text. A part has one spelling, decided by its kind: a string is written as a string literal and never in parentheses, so `@a.("b")` is `@syntax.invalidName`, as `@a.` and `@1` are; white space inside the parentheses is layout the formatter removes; a part's value counts toward the source nesting limit, one level for the part. A `(` opens a part only directly after `@` or after `.`: `@thing(0)` is the atom `@thing` followed by a postfix application, as the grammar reads it. Atoms are written in camelCase like every other value name, the registered tags of the toolchain included: `@runtime.invalidHostValue`, `@auditTrace.v1`. An `@` directly followed by a letter, a digit, `_`, `"`, or `(` starts an atom; one that fails the production is `@syntax.invalidName` over the whole atom. Any other `@` starts no token." | Q48, Q62 |
| Atoms, the bullets | "The locator of an `use` is an entity reference. Its path is matched against actual entity names with exact case." | "The locator of an `use` is an entity reference. Its path is matched against actual entity names with exact case; a part that is a string or a value names no entity." | Q62 |
| Canonical format, the bullets | "one space between tokens on a line; none inside `(`, `)`, `{`, `}`, `[`, `]`, before `(`, before `:`, or around `.`; one after `:`;" | "one space between tokens on a line; none inside `(`, `)`, `{`, `}`, `[`, `]`, before `(`, before `:`, or around `.`; one after `:`; an atom is printed as its one canonical text, so no layout and no comment stands inside a parenthesised part;" | Q62 |

## 02 Type system

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Declared types, the `impl` anchor | "The target is its source text with every run of white space dropped next to `(`, `)`, `{`, `}`, and `:`, and shortened to one space elsewhere, so `Iter( U8 )` and `Iter(U8)` name one block." | "The target is the canonical text of its type expression: its tokens with trivia excluded, laid out by the one rule of the LINK(tooling chapter, 05-tooling.md#snapshot-claim-and-witness-identity) for canonical source text, the contents of literals preserved, so `Iter( U8 )`, `Iter(U8)`, and a target holding a comment name one block, while `Feed(@"a  b")` and `Feed(@"a b")` name two, as their keys are two. The same text keys the block as a query subject." | Q46 |
| Declared types, after the `impl` anchor | "A member of an `impl` block is identified by the block's identity followed by `.` and the member's name." | "A member of an `impl` block is identified by the block's identity followed by `.` and the member's name, and so is a choice of an associated type, a declaration of kind `@associatedType` resolution pairs with the associated type of its name." | Q65 |

## 03 Effects

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Implementation status | "The Windows file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on a local NTFS volume, as its feasibility record shows." | "The file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on Windows (a local NTFS volume, as its feasibility record shows), on Linux, and on macOS; the differences between the three, the by-name window of `renameat` and `unlinkat` included, are recorded in the M3 architecture." | Q16, Q54 |

## 04 Programs and packages

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Decoded values and canonical bytes, the grammar | `data   = string \| character \| boolean \| integer \| float \| void \| atom` and the paragraph after it | the same line; after "Every terminal is spelled as in the LINK(source language, 01-source-language.md#lexical-structure):" add "an atom's parts are words, strings, or parenthesised values of this grammar, as the source language defines them, and an atom's canonical text is its one spelling;" | Q48, Q62 |
| Discovery, the reserved unit names | "or dependency named `tests` or `std` is `@project.reservedUnitName`." | "or dependency named `tests`, `std`, or `workspace` is `@project.reservedUnitName`." | Q48 |
| Discovery and the source snapshot, the collision | "A file `text.vib` beside a directory `text/` is `@module.fileDirectoryCollision`." | "A file `text.vib` beside a directory `text/` that holds a module is `@module.fileDirectoryCollision`; the layout is a function of the module files, so a directory that holds no module is no part of it and collides with nothing." | Q52 |
| Discovery and the source snapshot, the roots | "Canonical target roots MUST be pairwise disjoint, neither equal nor nested, or the later one is `@project.overlappingTargetRoots` at its `root` value, with no related span. These checks finish before any source directory is listed." | "Canonical target roots MUST be pairwise disjoint, neither equal nor nested, or the later one is `@project.overlappingTargetRoots` at its `root` value, with no related span. A file belongs to the package of the nearest `project.vibon` above it, so a target root MUST NOT lie at or beneath a directory inside the project root that holds another `project.vibon`: such a root is `@project.invalidTargetRoot` at its `root` value, related to that marker at offset 0. These checks finish before any source directory is listed. A `project.vibon` found in a directory walked beneath a target root is the same fault, decided when that directory is listed and before any source byte beneath it is read." | Q56 |
| Project file, the `target` row | "`name` is a one-part atom whose part is not a reserved word" | "`name` is a one-part atom whose part is a word that is not a reserved word" | Q62 |
| Startup order, last paragraph | "In this release `@host.fs.directory` has a driver on Windows only, so on every other platform admission refuses a target with a directory leaf." | "`@host.fs.directory` has a driver on Windows, Linux, and macOS; on a platform with none, admission refuses a target with a directory leaf." | Q16 |
| Dependencies and lock, second paragraph | "Local dependencies are not copied and are fingerprinted in every snapshot." | "Local dependencies are not copied and are fingerprinted in every snapshot. Their modules and project files are the workspace's own code: the tooling chapter's edits reach them as they reach the root project's." | Q44 |

## 05 Tooling

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| One workspace engine, "Formats" | "Persistent project, lock, approval, policy, and build documents are canonical `.vibon` data." | the sentence stands; the approval document is one of them | Q7 |
| Command surface, the block | the lines `edit fix SUBJECT [--write]`, `edit rename SUBJECT NEWNAME [--write]`, `edit imports PATH [--write]`; no `approve`, no `reference` | the block below | Q1, Q8, Q38 |
| Command surface, the operand table | `SUBJECT`: "a LINK(query subject, #workspace-queries)"; `TEST`; no `TEXT`, `OPERATIONS`, `KIND`, `DIGEST` | `SUBJECT`: "a LINK(query subject, #workspace-queries): one atom, a position, or `@workspace`"; `TEST`: "a test selector, the atom of LINK(Tests and selection, #tests-and-selection)"; new rows: `TEXT`, "one canonical VIBON string holding source text: for `replace`, exactly one node of the kind the slot holds; for `insert`, one or more items of the container's kind, as LINK(Transactional edit plans, #transactional-edit-plans) states"; `OPERATIONS`, "one canonical VIBON list of operation records"; `KIND`, "one of `grammar`, `diagnostics`, `commands`, `schemas`, `card`, `examples`"; `DIGEST`, "`sha256:` and 64 lower-case hexadecimal digits" | Q1, Q38, Q40, Q48 |
| Command surface, the bullets | none | "Every mutating command takes `--expect-revision DIGEST` at most once, the workspace revision the caller planned against; with it a different revision is `@tool.stalePlan` with nothing written. `check`, `test`, `run`, and every mutating command take `--expect-approval DIGEST` at most once; with it one decision is made before the command does anything, a syntax-only `fmt` included, and, for a mutating command, again on its result before its first move: the approval must exist, be current for the snapshot, and be the approval of the command's target or in force for its own, else `@project.staleApproval`; a mutating command whose result would void it is refused as `@tool.actionDenied` with nothing written; `approve --write` is refused under the pin of the target it would renew." | Q14, Q40, Q10 |
| Command surface, the bullets | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity, and checks collisions before planning. A subject that matches nothing, or several things, is invalid input. No tool guesses an edit." | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity. A subject that selects nothing is invalid input; one whose part selects several candidates with no ordinal part after it is `@tool.invalidPlan` with each candidate related, and so is a plan whose operations name slots that nest or overlap. No tool guesses an edit. `reference` takes no snapshot and reads no file of the workspace." | Q1, Q18, Q38, Q42, Q48 |
| Command surface, the bullets, after the sentence on `--expect-revision` and `--expect-approval` | none | "A mutating command without `--write` decides everything its write decides before the first move, in the same order, the expected revision and the pin before its plan, and answers what the write would answer there." | step 25 review |
| Formatting, first paragraph | "For VIBON it is the source-preserving formatter: it keeps comments, spellings, and the written order of entries." | "For VIBON it is the source-preserving formatter: it keeps comments, spellings, and the written order of entries; inside an atom's parenthesised part it removes layout, since an atom has one spelling." | Q62 |
| Formatting, the bullets | "A captured module is formatted with a semantic check of the candidate text in place of the captured bytes. A file that is not a module is formatted by syntax alone." | "A captured module is formatted with a semantic check of the candidate text in place of the captured bytes. A file that is not a module is formatted by syntax alone; with `--write` such a file is published as a syntax-only destination of LINK(Transactional edit plans, #transactional-edit-plans): it enters no snapshot and changes no revision. Whether a formatted file voids an approval is decided by the pinned set alone: a syntax-only file is in no pinned set and voids nothing, while a project file or a module an approval pins is, so `fmt --write` that changes its bytes carries the approvals it voids and why in `voids`, as a plan does, and is refused under a pin of one." | Q61, Q63 |
| Formatting, the outcome table | the three rows | the same rows with a fourth column `voids`: "`[]`" for preview and "the approvals the write voids, as a plan's `voids`" for written | Q61 |
| Formatting, the outcome table, the row "diagnostics prevent writing" | an empty `voids` cell | "`[]`": nothing is written, so nothing is voided | step 01 report |
| Tests and selection, first paragraph | "A test selector is the test module's atom, `::`, and the test's name as one canonical string literal: `@tests.math::"adds one"`. It contains no other whitespace and its module begins `@tests.`. A malformed selector is invalid input (exit 2, no diagnostics)." | "A test selector is one atom: the test module's atom followed by the test's name as a string part, `@tests.math."adds one"`. Its parts before the string are words and the first is `tests`. A malformed selector is invalid input (exit 2, no diagnostics). The same atom names the test as a LINK(query subject, #workspace-queries) and in every document that prints a selector." | Q48, Q59 |
| Program arguments, execution and evaluation, "Eval" | "`SUBJECT`, with `--arg` values that are checked against its parameter types." | "`SUBJECT`, with one `--arg` per positional parameter, each one `@value.v2` document whose `typeInfo` is the parameter's type and whose value the LINK(value decoder, 06-runtime.md#values) accepts; labelled parameters take their defaults." | Q23 |
| Program arguments, execution and evaluation, "Limits", last sentence | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, and the derivation limit of the discharge of an obligation is `proofDerivations`." | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, of an `eval` `evalReductions`, and of one test item `testReductions`; the derivation limit of the discharge of an obligation is `proofDerivations`; the bound on the JSON envelope is `outputBytes`. `m1Default` allows an `eval` 10,000,000 reductions, a test item 100,000,000, and an envelope 16 MiB, and charges an operation of the test world 1,024 reductions and one more per byte it moves." | Q26, Q27, Q28 |
| Program arguments, execution and evaluation, "Limits", after the sentence on the test world's charge | none | "The data an operation moves is the value it delivers to a resource or returns from one; what names the resource, such as a path or a variable's name, is not moved, and an operation that returns a typed error is charged the call alone." | step 22 report |
| Tests and selection, item results | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`" | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`, or its work limit, `@tool.limitExceeded` naming `testReductions`" | Q27 |
| Versioned envelope and results, the envelope | the object without `approvals` | the object with `"approvals": []` after `limits`; the bullet: "`approvals` lists `{target, identity, state, causes}` for every approval document the checked snapshot holds, `state` one of `@current`, `@stale`, `@unchecked`, and `causes` the list of every voiding cause that is independently known, each `{kind, subject}` with `kind` one of `@file`, `@binding`, `@claim`, `@selection`, `@toolchain`, in that order, empty for a current approval. A cause the captured bytes decide (a pinned file, a binding, the selection, the toolchain) is known whatever was checked, so it makes the approval `@stale` under a partial check and under a syntax-only `fmt` alike; `@unchecked` is stated only when no cause is known and the one undecided cause, the entry's claim, needs a check that was not run. The list is a statement of fact and raises no diagnostic; it is empty when no approval exists or no snapshot was taken. For `run`, it describes the snapshot the run started from; what the program then wrote under its grants is the program's authority." | Q40, Q61 |
| Versioned envelope and results, `workspaceRevision` | "`workspaceRevision` is `null` only when no snapshot was taken (help, a command-line error, or failed discovery) and for invalid input." | "`workspaceRevision` is `null` only when no snapshot was taken (help, `reference`, a command-line error, failed discovery, or a package another vibra command holds) and for invalid input." | Q38, Q56 |
| Versioned envelope and results, `limits.reached` | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, and `\"proofDerivations\"` for the limits of …" | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, `\"evalReductions\"`, `\"testReductions\"`, `\"proofDerivations\"`, and `\"outputBytes\"` for the limits of …" | Q26 to Q28 |
| Versioned envelope and results, output | "When output would exceed its limit, the tool emits a bounded, valid document with status `unknown`. It never emits truncated JSON and never silently omits facts." | "When output would exceed its limit, `outputBytes`, the tool emits the exhausted envelope instead: the envelope with status `unknown`, result `@command.diagnostics`, one `@tool.limitExceeded`, `complete: false`, and the command's exhausted payload, in which every list is empty, every string from the program or the source is empty or `null`, and the fields that state what was committed (`applied`, `resultingRevision`, `written`, `durable`, `path`) are kept. A mutating command renders the largest result its write can end with before its first move, so an exhausted envelope never states a write whose report it could not return and is never emitted after a move: its `applied` and `written` are `false` and nothing was written. It never emits truncated JSON and never silently omits facts." | Q28, Q58 |
| Versioned envelope and results, the result table, the `@command.diagnostics` row | "`@command.diagnostics` \| 1 \| `refuted` \| static diagnostics prevent admission" | "`@command.diagnostics` \| 1 \| `refuted`, or `unknown` when a limit or an unproved obligation leaves the verdict open \| static diagnostics prevent admission, or a mutating command was refused before its first move, or its written result has errors" | Q50 |
| Versioned envelope and results, after the result table | none | the matrix below | Q50 |
| Command payloads, the table | the `edit` row; the `fmt` row; the `lint` row; no `approve`, no `reference`; the `test` row | `project add`, `project remove`, every `edit`: "`plan`: `EditPlan` or null; `applied`: boolean, true exactly when every document of the plan is `written`; `resultingRevision`: digest or null" (`EditPlan` as below); `fmt`: the row with "`voids`: `Voided[]`" and "`durable`: boolean" added and `written` described as "the one commit indicator of every mutating command, per document: true once the document's move returned; `durable` is true once its directory's flush after the move returned"; `lint`: "`accepted`: boolean, the verdict of the result the command wrote or previewed; `plan`: `EditPlan` or null; `applied`: boolean, as for `edit`; `resultingRevision`: digest or null"; new rows `approve`: "`target`: atom string; `entry`: `Identity`; `claim`: digest; `bindings`: `PresentedBinding[]`; `designLimits`: `{atom, sentence}[]`; `codeUnderRepair`: atom string list, the units whose modules an approval does not pin; `previous`: `{state, identity}` or null, the approval found before a write; `approval`: `{state, identity}`, `state` one of `@none`, `@current`, `@stale`; `written`: boolean; `durable`: boolean; `path`: confined path or null"; `reference`: "`kind`: string; `format`: one of `@vibon`, `@json`, `@markdown`; `text`: string"; `test`: "…; `tests`: `TestItem[]`; `approvals`: `{target, identity, state, selection}[]`, `selection` one of `@equal`, `@covers`, `@part`, `@other`" | Q8, Q22, Q38, Q40, Q47, Q49, Q50, Q61 |
| Command payloads, `CommandCapability` | "the [case operations] whose observation a supported command produces, and its own name for `help`" | "the [case operations] whose observation a supported command produces, and its own name for `help` and `reference`" | Q38 |
| Command payloads, `CommandCapability`, `profiles` | "and `toolingV2`, whose CLI contract covers it, for `help`" | "and `toolingV2`, whose CLI contract covers them, for `help` and `reference`" | step 01 report, Q38 |
| Command payloads, `TestItem` | "`name`, the selector" (the field's words as they stand) | the same field, "the selector, an atom" | Q59 |
| Command payloads, the record table | no `Voided` row | after `CommandCapability`: "`Voided` \| one approval current for the snapshot before that a write voids, as an edit plan's `voids` lists it: `target`: atom string, the approved target; `identity`: digest, the approval document's identity; `causes`: `{kind, subject}[]`, every independently known voiding cause, the one list of causes an approval's state uses: `kind` one of `@file`, `@binding`, `@claim`, `@selection`, `@toolchain`, in that order, and the file, the leaf, the entry, the selector, or the toolchain digest as `subject`"; `PresentedBinding` stays undefined until its fields are ruled | step 01 report, Q49 |
| Command payloads, the record table, the `Voided` row | "and the file, the leaf, the entry, the selector, or the toolchain digest as `subject`" | "and the file, the leaf, the entry, a selector of the approval that names no declared test, or the toolchain digest as `subject`": an approval's selection is part of the document, so a document that selects another declared test is another approval, and `@selection` has this one meaning | step 14 report |
| Snapshot, claim and witness identity, the `@claim.v2` table | no `members` row | after `implementations`: "`members` \| optional list of `{name: Str kind: Atom access: Atom signature: G}` sorted by the UTF-8 bytes of `name`, `signature` optional \| present for a declaration that has members: for an interface one entry per abstract member, default member, and associated type; for a type one entry per case and per `fn` and `proc` member; `signature` the member's signature record over the owner's binders, absent for an associated type" | Q41 |
| Snapshot, claim and witness identity, the `@witness.v2` table | "`members` \| list of `{path: Atom declaration: Str body: Str}` sorted by the UTF-8 bytes of the spelling of `path` \| every member, by name: its canonical path, its identity, and the canonical source text of the whole declaration"; "`dependencies` \| … \| one per declaration outside the group that a member's body resolves to, with the witness identity of that declaration's own group" | "`members` \| list of `{path: Atom declaration: Str body: Str uses: List({token: U64 declaration: Str}) choices: List({site: U64 kind: Atom declaration: Str instantiation: Str})}` sorted by the UTF-8 bytes of the spelling of `path` \| every member, by name: its canonical path, its identity, the canonical source text of the whole declaration, one `uses` entry per name token of that text that resolution binds, in token order, with the token's ordinal in the text and the identity it binds to, and one `choices` entry per site where the checker chose what the source does not spell, with the site's ordinal, the edge kind (`@implementationMember`, `@defaultMember`, `@conformance`, `@generatedMember`), the chosen identity, and the canonical text of the receiver and type arguments of the choice"; "`dependencies` \| … \| one per declaration outside the group that a use or a choice of a member names, with the witness identity of that declaration's own group"; the paragraph after the table gains "Equal witness implies an equal resolved program: the record carries which token binds to which identity and which choice was made at which site, so a change of meaning that leaves the text and the set of dependencies unchanged still changes the witness." | Q5, Q57 |
| Snapshot, claim and witness identity, the witness vector | the record shown and its bytes and hash | the record with `uses: []` and `choices: []` after `body`; the byte count and hash recomputed and written by the witness step's framing test | Q57 |
| Snapshot, claim and witness identity, the approval paragraph | "An approval separately protects the test bodies it selected, their helper code and data, the selection, and the runner, tool, driver, and policy versions. A manifest MUST distinguish the code under repair from the protected test code: pinning every body would make repair impossible. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. A report says which category changed and against which approved revision." | "An approval is one `@approval.v2` document per target at `approvals/<target>.vibon`, written by `approve --write` and read by every command that takes a snapshot. It pins the entry's claim and bindings, the selection, the toolchain, and the **pinned set**: by source kind, every `project`, `dependency`, and `lock` record the snapshot read and every `source` record of `@tests` and of a dependency unit; never a `source` record of the project's own targets, which are the code under repair (pinning every body would make repair impossible; a helper that lives in one of those targets is code under repair and is not protected even when a test imports it, so evidence belongs in `@tests` or in a dependency); never an `approval` record; never the `toolchain` record, which the `toolchain` field covers. A lock is pinned exactly when the snapshot reads one. An approval is stale when anything it pins changes, which every command states as a fact in its `approvals` list with every cause that is independently known (a changed binding as cause `@binding`); a stale approval refuses nothing by itself. The pin a caller gives with `--expect-approval` is the boundary: it refuses as `@project.staleApproval` (a changed binding as `@grant.invalidBinding`, one diagnostic whatever the causes) before anything else, and a mutating command whose result would void it as `@tool.actionDenied`. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. An edit's plan says which approvals its result voids and why, against which approved identity." Then the `@approval.v2` table below; the example and the sentence that introduces it are step 03's. | Q7, Q7b, Q9, Q10, Q40, Q61 |
| Workspace queries, first paragraph | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), a canonical entity atom, a registered diagnostic code, or `@workspace`." | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), `@workspace`, a registered diagnostic code, or an **atom that names a slot**: each part is a key at the node the parts before it reached. A word selects a child module (an existing one, or one to create, the words after the last existing container being the path of the module to create and its missing directories), a declaration or import of that name, a member, case, or associated type, a field of a record value, or a member or choice of an `impl` block; a reserved word selects the section it introduces, and `impl` the `impl` blocks of an owner; a string selects a test of a module (`@tests.main."counts"`), an `impl` block by the canonical text of its target (`@app.model.User.impl."Printable"`), or, as the first part, the confined data document at that workspace path (`@"project.vibon".targets.(@gate).effects`); a value in parentheses selects a list entry by position, a record of a list keyed by `name` or a dict entry by its key, or, after a part that selected several candidates, the candidate at that position in source order. A part that selects nothing is invalid input; one that selects several candidates with no ordinal after it is `@tool.invalidPlan` with each candidate related." | Q48 |
| Index records, last paragraph | "A diagnostic code used as a query subject reads the compiler's registry." | "A diagnostic code used as a query subject reads the compiler's registry; the registered codes and `@workspace` are read before any slot, so a module that spells a registered code is reached by a position subject." | Q48 |
| Command payloads, `query` | "`resolvedKind`: string or null" | "`resolvedKind`: one of `position`, `entity`, `slot`, `diagnosticCode`, `workspace`, or null" | Q33, Q48 |
| Structural position and semantic envelope, "Roles" | "A `performs` entry resolves a name to an interface." | "A `performs` entry resolves a name to an interface. Name binding decides the role of a name, never typing. A binder (a `let` name, a parameter, a name a pattern binds, the name of a `returns` entry, or a type parameter's name in a declaration's parameter list) is `@localBinding`, with the identity `binder:<sourceId>:<start>-<end>` of its own span, and a use that binds to a local or to a type parameter is `@localBinding` with that binder's identity. A use that binds to a declaration (a function, type, interface, constant, member, or variant), a `performs` entry included, is `@codeReference` with the declaration's identity, and a declaration's own name where it is declared is `@declaration`. `Self` in a type position is `@codeReference` to the interface or type declaration that encloses it. A name that binds to nothing is `@unknown`: its role is `exact` and its identity `unavailable`. `@entityReference` is an atom or a path in a slot that names an entity and not code, such as a `use` path." | step 12 report |
| Structural position and semantic envelope, "Contexts" | none | after the list: "`result` is the context of a signature's `returns` entry, as `parameter` is of a `takes` entry." | step 12 report |
| Structural position and semantic envelope, "Roles" | "`Self` in a type position is `@codeReference` to the interface or type declaration that encloses it." | "`Self` in a type position is `@codeReference` to what it names: the interface in a member of the interface, the type in the type and in an `impl` the type holds, and in an `impl` an interface holds the type the block is for, as its target names it; a type with no declaration leaves the identity `unavailable`." | step 16 report |
| Structural position and semantic envelope, "Roles" | none | after the sentence on `Self`: "In a `given` entry the parameter is a use of the type parameter it names and the bound a use of its interface. An associated type's name where its interface declares it is `@declaration`, and its bare name in a member of the interface or of an `impl` of it is `@codeReference` to that declaration." | step 16 report |
| Structural position and semantic envelope, "Semantic envelope" | none | after the field list of the semantic envelope: "In a query result the semantic fields are held by the members `--include` names. `context` holds `nodeId`, `role`, `context`, `identity`, `visibleLocals`, `visibleImports`, and `declarationCandidates`. `type` holds `expectedType`, which is `{status, value, written}` with `written` whether the expected type was written, and `observedType`. `signature` holds `declaration`, `application`, `pattern`, and `obligations`. `declaration` is the LINK(signature record, 06-runtime.md#open-signatures) of the declaration the payload's `identity` names: the entity itself, or the declaration a position or a slot lies in; it is `exact` with `null` where there is no such declaration or it has no signature record, and `unavailable` when the checker's types are not known. At a position, `application` and `pattern` are the node's facts and `obligations` those whose span holds the node; at an entity or a slot, `application` and `pattern` are `unavailable`, as at a node that is neither, and `obligations` are those whose span lies in the subject's. `effects` holds `effects`. A member has one shape for every kind of subject." | step 16 report |
| Structural position and semantic envelope, "Locals" | "The visible locals at a position are the earlier successful `let`s of the same sequence; a `let`'s own names are not visible in its initializer or its `else`." | "The visible locals at a position are every local binder a name written there may bind to, as name binding scopes it: the parameters of the enclosing callables, the names enclosing patterns bind, and the earlier successful `let`s of the same sequence, in the order of their binders' spans. An entry of `visibleLocals` is `{name, identity}`, the identity a use of that local has. A `let`'s own names are not visible in its initializer or its `else`." | step 16 report |
| Structural position and semantic envelope, "Identities" | none | after "candidates in identity order.": "An entry of `visibleImports` is `{name, identity}`: the name the import binds and the identity of the module or declaration it names. The candidates are the identities of the declarations a name written at the position may bind to without a new import: the module's own top-level declarations, each declaration an import names, and the public top-level declarations of each module an import names." | step 16 report |
| Structural position and semantic envelope, Application fact, `dispatch` | "`selection` is `static`, `default`, `dynamic`, or `closed`." | "`selection` is `static`, `default`, `dynamic`, or `closed`: `static` for an implementation selected for a concrete receiver, structural conformance included; `default` when the interface's default member is taken; `closed` when the receiver is a type parameter in scope and the selection is the activation's evidence; `dynamic` when the receiver is an interface value." | step 12 report |
| Snapshot, claim and witness identity, after the `@witness.v2` field table | none | a paragraph before "A dependency is pinned by its witness": "An `impl` block is a declaration and has a record of its own, at the path of its owner, the word `impl`, and the canonical text of its target as a string part: `@app.model.User.impl."Printable"`. A path that resolution binds as a whole to one declaration, such as `Str.length`, is one `uses` entry, at the path's first token. A workspace with a module that has no canonical text has no witness." | step 13 report |
| Transactional edit plans, the whole section | the section as written | the section below | Q1, Q10, Q12, Q13, Q15, Q17, Q18, Q19, Q20, Q44, Q45, Q47, Q49, Q51, Q56, Q58, Q63 |
| Transactional edit plans, the paragraph on `voids` | "and the file, the leaf, the entry, the selector, or the toolchain digest as `subject`" | "and the file, the leaf, the entry, a selector of the approval that names no declared test, or the toolchain digest as `subject`": an approval's selection is part of the document, so a document that selects another declared test is another approval, and `@selection` has this one meaning | step 14 report |
| Snapshot, claim and witness identity, the `@claim.v2` table, the fifth row | "`representation` \| optional atom \| `@public` or `@private`, for a type" | "`representationAccess` \| optional atom \| `@public` or `@private`, for a type: the access of its representation"; a reserved word is no field name, and `access` is the sibling field with the same two values | step 08 report |
| Snapshot, claim and witness identity, the `@claim.v2` table, the `signature` row | "for a callable, a type, or a module value: its binders with their bounds, its receiver slot, and its type" | "for a callable, a type, an interface, or a module value: its binders with their bounds, its receiver slot, and its type when it has one" | step 08 report |
| Snapshot, claim and witness identity, after the `@claim.v2` table | none | "A bound is written on its binder, so the order of `given` entries is in no claim and the order of the header's type parameters is." | step 08 report |
| Snapshot, claim and witness identity, after the `@claim.v2` table, after the sentence on bounds, before the sentence on tests | none | "A result's name is in no claim: no caller can name it, so a claim is the same under its renaming, as under the renaming of a positional parameter; a guard that names it is canonical text in `guards`, so a rename changes a claim exactly when a guard says so." | step 14 report |
| Snapshot, claim and witness identity, after the `@claim.v2` table, after the sentence on bounds | none | "A test performs its row and the runner calls it, so its claim describes it as a procedure: `signature` is `{binders: [] typeInfo: {kind: @proc parameters: P labels: [:] result: @void effects: R}}`, where `P` is `[]`, or the type `@std.test.TestWorld` when `takes` is written, and `R` is the written row, the empty row when `performs` is omitted; `defaults` is `[:]` and `guards` is empty." | step 08 report |
| Versioned envelope and results, first paragraph | "with identifiers `urn:vibra:schema:v2:<document-kind>`." | "with identifiers `urn:vibra:schema:v2:<documentKind>`, every part of an identifier a camelCase word with no hyphen, such as `urn:vibra:schema:v2:commandResult`." | step 35 report |
| Command payloads, after the human test report paragraph | none | a paragraph "Reference documents" stating that `schemas` is one JSON object from each published schema identifier to that schema, `card` is Markdown, and `grammar`, `diagnostics`, and `commands` are canonical VIBON records with these fields, in this order, followed by one field table each for `@referenceGrammar.v2` (`format`, `reservedWords`, `constructs` `{opener closer}`, `sections`, `admissibleSections` `{kind sections}`, `tagSets` `{section tags}`, `typeHeads`, `expressionWords`), `@referenceDiagnostics.v2` (`format`, `diagnostics` `{code level domain summary fixCapability}`), and `@referenceCommands.v2` (`format`, `commands` `{command operations profiles supported schemaIds}`) | step 35 report |
| Command payloads, "Reference documents" | "`grammar`, `diagnostics`, and `commands` are canonical VIBON laid out by the formatter's rules and ended with one LF, each a record with these fields, in this order." | "`grammar`, `diagnostics`, `commands`, and `examples` are canonical VIBON laid out by the formatter's rules and ended with one LF, each a record with these fields, in this order.", and after the `@referenceCommands.v2` table a field table for `@referenceExamples.v2`, the `examples` document (`format`, `examples` `{path verdict codes source}`: the path among the examples, the registered verdict `@accepted`, `@refuted`, `@unknown`, or `@unsupported`, the codes of every diagnostic in order, and the source, checked as the one module of a one-module library workspace) | step 36 report |
| Effect and authority projections, after the table | none | "The records of `target` and `authority` are these. No field of a payload record is named by a reserved word." and a table, one row per record: `target` (`entry` (identity record), `bindings`, `possibleOperations`, `startupOperations`, `policies`), binding (`leaf`, `operationInterface` (entity reference record), `provider`, `policy` (policy hash, or `""` for none), `limits`), possible operation (`leaf`, `operation` (wire symbol), `delivery` (delivery class atom)), startup operation (`leaf`, `operationInterface`), authority entry (`name`, `operationInterface`, `leaf`, `policy`, `limits`, `status`); then "`policies` is a dict from each policy hash a binding names to its normalized `@scopePolicy.v1` document, as the `run` payload writes its `policies`: the hash is the policy in plain terms." | step 21 report |
| Effect and authority projections, first sentence | "The `effects` value is `{enclosing, application, target, authority}`, plus `witnesses` under `--expand effectWitnesses`." | "The `effects` value is `{enclosing, application, target, authority, awaited}`, plus `witnesses` under `--expand effectWitnesses`." | step 21 report |
| Effect and authority projections, the table, after the `authority` row | none | "`awaited` \| `null`, or at the application an `await` directly takes that applies a member bound with `external @host`, `{operation, delivery, binding}`: the wire symbol and the delivery class atom of the member's registry row, and `binding`, a fact of its own, the binding of `target` for the receiver's leaf when the enclosing declaration is a target's entry and the receiver is a grant its recipe binds (a parameter, or a leaf of a structural record parameter), otherwise unavailable." | step 21 report |
| Effect and authority projections, the paragraph after the record table | "For each `await` a report shows the operation, its delivery class, the driver bound for the target, and the policy in plain terms." | "For each `await` the report is `awaited` at its operand: the operation, its delivery class, the driver bound for the target (`binding.provider`), and the policy in plain terms (`binding.policy`, its document under `target.policies`). The witness of an `await` is the witness of `effectWitnesses` whose first hop is at the `await`." | step 21 report |
| Effect and authority projections, the table, the `witnesses` row | "`{root, hops}` per root, in identity order. A hop is `{span, callee}`; `callee` is `{kind, identity}` with kind `function`, `proc`, `operation`, `functionValue`, or `contractMember`." | "`{root, hops}` per root, in identity order; `root` is an entity reference record, as every root of a row is. A hop is `{span, callee}`: `span` is a span record, and `callee` is `{kind, identity}` with kind `function`, `proc`, `operation`, `functionValue`, or `contractMember` and `identity` the canonical identity string, `null` for a function value." | step 21 report |
| Effect and authority projections, the table, the `enclosing` row | "An operation's ceiling includes its owner." | "An operation's ceiling includes its owner. An anonymous `fn` or `proc` is a body of its own, with `identity` `null`; an anonymous `fn` has empty rows." | step 21 report |
| Command payloads, after the record table | none | "`PresentedBinding`, one leaf of an `approve` payload, which lists them in the LINK(startup order, 04-programs-and-packages.md#startup-order): data about the leaf's recipe, read from the project file alone, as a grant projection is data about a grant. Its fields, in this order:" and the table of `leaf`, `operationInterface` (`{path, seed}`, an entity reference record), `provider`, `resource` (the canonical VIBON text of the resource record), `source` (the leaf of the startup read, or null), `policy` (the hash, or `""` for none), `terms` (the canonical text of the normalized `@scopePolicy.v1` document, as `run`'s `policies` holds it, or null), `limits` (`{invocations, inputBytes, outputBytes}`, each null when unset, or null when none is set), and `after` | step 18 report |
| Command payloads, the table, the `approve` row | "`previous`: `{state, identity}` or null, the approval found before a write; `approval`: `{state, identity}`, `state` one of `@none`, `@current`, `@stale`;" | "`previous`: `{state, identity}` or null, the approval the snapshot holds for the target, `state` one of `@current`, `@stale`; `approval`: `{state, identity}`, the document the command computes, `state` `@current` when that document is the one installed and `@none` otherwise;" | step 18 report |
| Transactional edit plans, after the list of `postconditions` | none | "A row is a set of operation interfaces, so its canonical text is its resolved roots, each the atom of the interface it binds, sorted, in braces (`{@std.fs.DirReadText}`), whatever import a module spelled it through: a respelling that binds the same interfaces changes no row, and one name bound to another interface does." | step 17 report |
| Command payloads, the table, the `edit` row | "`applied`: boolean, true exactly when every document of the plan is `written`; `resultingRevision`: digest or null" | "`applied`: boolean, true exactly when every document of the plan is `written`, so a plan with no document is applied, in a preview as with `--write`; `resultingRevision`: digest or null, the revision of the tree a write produced, and for a plan with no document the snapshot's" | step 17 report |
| Versioned envelope and results, the sentence before the outcome table | "an edit plan carries `written` in each entry of `documents`, and its `applied` is `true` exactly when every document is written:" | "an edit plan carries `written` in each entry of `documents`, and its `applied` is `true` exactly when every document is written and the command was not refused:" | step 25 review |
| Versioned envelope and results, the outcome table | none | after the row of a directory flush that failed: "every document moved and flushed, and the tree read again after the last move not the plan's result: changed behind the tool after the replay \| `@command.operationalFailure` \| 3 \| `unknown` \| every one, as the moves and flushes left them; `applied` as `written` derives it; `complete: false`; `resultingRevision` the tree's; `@tool.stalePlan` naming both revisions" | step 25 review |
| Versioned envelope and results, the `approvals` bullet | none | before "For `run`, it describes the snapshot the run started from": "It describes the snapshot `workspaceRevision` names, the one the command read first, which for a mutating command is the tree before the write, whose effect on the approvals is its plan's `voids` and whose resulting tree is `resultingRevision`; a command that ran a check of that snapshot for its own answer, every `edit` with and without `--write` that staged its plan among them, states each claim as the check decided it, as `check` does, and none runs a check only to state them." | step 25 review |
| Command payloads, the table, the `edit` row | "`applied`: boolean, true exactly when every document of the plan is `written`, so a plan with no document is applied, in a preview as with `--write`; `resultingRevision`: digest or null, the revision of the tree a write produced, and for a plan with no document the snapshot's" | "`applied`: boolean, true exactly when every document of the plan is `written` and the command was not refused, so a plan with no document that was not refused is applied, in a preview as with `--write`; `resultingRevision`: digest or null, the revision of the tree a write produced, and for a plan with no document that was not refused the snapshot's" | step 25 review |
| Command payloads, the table, the `edit` row, `resultingRevision` | "`resultingRevision`: digest or null, the revision of the tree a write produced, and for a plan with no document that was not refused the snapshot's" | "`resultingRevision`: digest or null, the revision of the tree a write produced, `null` when that tree has no snapshot, and for a plan with no document that was not refused the snapshot's" | step 25 review |
| Index records, the declaration record, `access` | "`access` (`@public` or `@private`);" | "`access` (optional, `@public` or `@private`; absent for a module, present for every other declaration);" | step 29 report |
| Index records, the bullets | "A module declaration has no `facts.signature` and its whole formatted text." | "A module declaration has no `access` and no `facts`, and its whole formatted text." | step 29 report |
| Index records, the application fact, `calleeType` and `resultType` | "`calleeType` (an open type encoding);" and "`resultType` (an open type encoding);" | "`calleeType` (optional open type encoding, the type of the value applied: absent where what is applied is not a value, a constructor or a contract; for a record projection and a collection lookup, the type of the record or collection applied);" and "`resultType` (an open type encoding, required for every application of a checked body);" | step 29 report |
| Index records, the `facts` record, `ceiling` and `effects` | "`ceiling` (optional row, the written `performs`; present for a `proc` and a test); `effects` (optional row, the performed row; present with `ceiling`);" | "`ceiling` (optional row, the declaration's ceiling: its written `performs`, with its owner for an operation; present for a `proc` and a test); `effects` (optional row, the performed row; present for a `proc` or a test with a checked body);" | step 29 report |
| Structural position and semantic envelope, the bullet on `{status, value}` | none | after "it is not an exact lower bound.": "Statuses are ordered `exact < recovered < unavailable`, and a fact's status is the least upper bound of its own and of every fact it was computed from. The unit of dependence is the declaration: its own subtree and the signatures, never the bodies, of what it refers to." | step 27 review |
| Structural position and semantic envelope, `declaration` | "`unavailable` when the checker's types are not known." | "`unavailable` when the checker's types of that declaration are not known." | step 27 review |
| Versioned envelope and results, the bullet on the output limit | "the envelope with status `unknown`, result `@command.diagnostics`, one `@tool.limitExceeded`, `complete: false`, and the command's exhausted payload, …" | "the envelope with status `unknown`, `complete: false`, and the command's exhausted payload, …" and, after the sentence on the fields kept: "It loses no limit and no result: `limits.reached` lists every limit the command reached, in its order, then `outputBytes`, each with its diagnostic (a `@tool.limitExceeded`, or the `@runtime.memoryExhausted` of the memory limit), and the result is the greater, in the order of the result table, of the command's own result and `@command.diagnostics`, so a command that would have been `@command.ok` is `@command.diagnostics`, and the exit code follows the result." | step 27 review |
| Structural position and semantic envelope, after "A position query selects the smallest non-empty syntax node that contains the offset." | none | "Its semantic fields are the facts of one node, the fact node: the selected node when it carries a fact, else the innermost node of which the selected node is a part of the syntax (the application for its parentheses, the `match` for its `case` word); trivia is a part of no node. The payload's `nodeId` names the fact node; the structural record describes the selected node and states its span. At every subject that names a node, the payload's `nodeId` and `context`'s `nodeId` are one: a position's fact node, an entity's declaration, whose role and identity `context` holds, and a slot's node." | step 27 review |
| Workspace queries, the paragraph of the subject, before "It returns compact metadata by default." | none | "A present section's node is its operand, the node `edit replace` takes: the payload's `nodeId` and the span of its `source` are one span. An absent section has a place and no node: its `nodeId` is `null`, and its `source` is the empty span of the place where the section is written, with empty text." | step 27 review |
| Formatting, the first paragraph, after "It previews by default; `--write` applies." | none | "`PATH` is decided as the destination of an edit is: the file is reached from the workspace root one real name at a time, and a symbolic link, a junction, or a component whose real name differs on it is `@module.ioError` and a `..` on it `@module.pathEscape`, before anything is read through it, in a preview as with `--write`. A link, a junction, or a differing real name is the refusal an edit whose destination has one on its path gets: `@command.operationalFailure`, exit 3. The payload's `path` is then the file's real path, which is the path given." | step 25 review, RE-02 |
| Transactional edit plans, the operations, `insert` | "a module, created with its directories when its file does not exist;" | "a module, created with its directories when its file does not exist, beneath the root its unit's target declares in its project file, whether or not the unit holds a module yet;" | step 25 review, RE-11 |
| Transactional edit plans, after the operations | none | "Only `insert` creates a module." | step 25 review, RE-12 |
| Transactional edit plans, after "`edit plan` applies several operations as one unit." | none | "Two of its operations overlap when one names the slot the other names or a slot inside it; two different sections of one declaration, present or absent, are two slots and never overlap, and absent sections written at one place are composed in canonical order whatever the order of the list." | step 25 review, RE-08 |
| Transactional edit plans, a text not consumed whole | "a closer, a section keyword, a second declaration or operand, a trailing token" | "a closer, a section keyword, a second declaration or operand, a member, an `impl`, or a `case` after a section's operand, a trailing token" | step 25 review, RE-07 |
| Transactional edit plans, invalid input | "A slot that selects nothing, a required section removed, an insert into something that is not a container, a subject in `@std` or under a vendored tree, or an operand that is not a VIBON string is invalid input." | "A slot that selects nothing (a `replace` or `remove` of a module that does not exist included), a module to create whose name the LINK(layout rule, 04-programs-and-packages.md#discovery-and-the-source-snapshot) rejects (a segment that is a reserved word or no identifier, or a file or directory on its path whose name differs only by case from one its unit holds, which the layout makes `@module.caseCollision` on every host, so `@app.MATH` beside `math.vib` names no place), a required section removed, an insert into something that is not a container, a subject in `@std` or under a vendored tree, or an operand that is not a VIBON string is invalid input, decided when the subject is resolved." | step 25 review, RE-09, RE-12 |
| Snapshot, claim and witness identity, after the table of the two identities | none | "An identity exists exactly when every field of its record is decided: a claim has none when the checker recovered from an error in the declaration's header, in a member's header, or in a declaration its signature needs, and a witness has none when it recovered from an error in a member's body or a dependency has no witness. The checker recovers from an error when, reporting it, it drops, replaces, or retypes something written, or leaves it uncomputed, whatever the error's code: `@tool.unavailable` at a form this checker does not support is such an error. An error reported while every fact at its site is recorded as written removes no identity: a repeated root, a missing required import, and what the review of checked guards and constant constructions finds, a proof that fails or reaches a limit, a guard outside the certified fragment, a pattern a construction may not match, or a lost obligation. Nor does an error that no field is computed from, so a sound declaration keeps both beside an error elsewhere." | step 32 report, question 1 |
| Versioned envelope and results, the `approvals` bullet | "`@unchecked` is stated only when no cause is known and the one undecided cause, the entry's claim, needs a check that was not run." | the same, then "A check that ran and left the entry with no claim makes the approval `@stale` with a `@claim` cause." | step 32 report, question 1 |
| Transactional edit plans, after the paragraph on the canonical text of a row | none | "A `before` or `after` is `@unavailable` exactly when that side's identity is undecided." | step 32 report, question 1 |
| Command surface, the bullet on `edit fix` and `edit rename` | "`edit rename` needs one resolved renameable identity." | "`edit rename` needs a subject atom that names a declaration with an identity: a top-level declaration of a local unit, a member, a case, or an associated type. A field, a labelled parameter, a type parameter, and a local have no subject and are rewritten with `replace` of the slot that holds them; a subject that names no identity is invalid input." | Q19 |
| Transactional edit plans, the paragraph on rename | "A field is renamed only where resolution binds a token to that field; an equal atom or string is left alone." | "A rename edits the renamed declaration's name and every token bound to its identity, and no other; an equal atom, an equal string, and a name bound to another declaration are left alone." | Q19 |
| Index records, the declaration record | "`facts` (optional, absent when not established)" | "`facts` (optional, absent when the declaration has neither a claim nor a witness)" | step 23 review, RI-13 |
| Index records, the `facts` record | "`claimIdentity` (`Str`, required); `witnessIdentity` (`Str`, required)" | "`claimIdentity` (optional `Str`, absent when the declaration has no claim); `witnessIdentity` (optional `Str`, absent when the declaration has no witness)" | step 23 review, RI-13 |
| Index records, after the span record | "A `facts` record always holds its two identities, so it is never empty." | "A `facts` record states each of its two identities that exists and at least one, so it is never empty. Its `signature` and `contracts` are fields of the declaration's claim record. The header side of the record, `signature`, `ceiling`, `errors`, and `contracts`, rests on what the claim rests on; its body side, `effects` and `applications`, rests on the declaration's own body checked to its end and is absent otherwise, so an empty `applications` is a body checked whole that applies nothing. The two conditions differ: a witness names a closure and the body side one body, so a sound body that reaches a declaration with no witness states its applications and no witness. The `declarations` expansion is decided per declaration, so an error elsewhere, a name error included, leaves the records of the sound declarations stated." | step 23 review, RI-13 |
| Index records, the `facts` record, `effects` and `applications` | "`effects` (optional row, the performed row; present for a `proc` or a test with a checked body); …; `applications` (list of application facts sorted by `source`, written even when empty);" | "`effects` (optional row, the performed row; present for a `proc` or a test whose own body was checked to its end); …; `applications` (optional list of application facts sorted by `source`, present, even when empty, exactly where the declaration's own body was checked to its end);" | step 23 review, RI-13 |
| Snapshot, claim and witness identity, the table of the two identities, the claim's "Covers" | "… representations and their visibility, guard predicates and consequences, …" | "… representations and their visibility, the declaration order of a type's fields and cases, the claims of its members, guard predicates and consequences, …" | step 23 review, RI-10, RI-11 |
| Snapshot, claim and witness identity, the `@claim.v2` table, after `signature` | none | "`order` \| optional list of `Str` \| for a type, the names of the fields of the record written after `of`, or of its cases, in declaration order, empty for any other body; for a case, the names of its fields in declaration order, empty for a case without fields; absent for every other declaration" | step 23 review, RI-10 |
| Snapshot, claim and witness identity, the `@claim.v2` table, `members` | "optional list of `{name: Str kind: Atom access: Atom signature: G}` sorted by the UTF-8 bytes of `name`, `signature` optional \| … `signature` the member's signature record over the owner's binders, absent for an associated type" | "optional list of `{name: Str claim: Str}` sorted by the UTF-8 bytes of `name` \| … `claim` the member's claim identity, which determines its kind, access, signature, defaults, and guards; a member with no claim leaves its owner with none" | step 23 review, RI-11 |
| Snapshot, claim and witness identity, before "A bound is written on its binder" | none | "Two declarations that a client can tell apart without reading a body have different claims. A declared type's declaration order fixes its discriminants, rendering, and comparison order, so `order` states it while the signature record states the fields in canonical name order. An owner's claim holds each member's claim identity, so it changes whenever a member's claim does, a member's default included; no member's claim reads its owner's." | step 23 review, RI-10, RI-11 |
| Snapshot, claim and witness identity, "Claim and witness" | "Each declaration has two further hashes, …" | "Each declaration but a module has two further hashes, … A module is a declaration kind and has neither a claim nor a witness." | step 23 review, RI-12 |
| Snapshot, claim and witness identity, after the `@witness.v2` field table | "An `impl` block is a declaration and has a record of its own, at the path of its owner, …" | "An `impl` block is no declaration (the LINK(type chapter, 02-type-system.md#declared-types)), but it has an identity hashed the same way and a witness record of its own, at the path of its owner, …" | step 23 review, RI-12 |
| Transactional edit plans, first paragraph, after "present at most once." | none | "A slot holds its node with the comments that belong to it: an own-line comment belongs to the form that follows it exactly when no blank line stands between them, as LINK(Canonical format, 01-source-language.md#canonical-format) tells them apart when it keeps a blank line written after an own-line comment, and the comment that ends the node's last line belongs to it. A comment a blank line separates from what follows belongs to no slot and keeps its place among its container's forms, a file's header included. An operation that moves, replaces, or removes a node takes the comments that belong to it and no other, and an item inserted before a form goes before the comments that belong to that form." | Q20 |
| Index records, after the paragraph on the `facts` record | none | "A name token is a reference exactly when what it names has an identity, and a reference is recorded where resolution binds the name, its `to` the declaration named. A path, the bare name of an associated type, and a label that names an associated type of the interface it is applied to, as `Item` in `Source(Item: I32)`, are references; a label that names a labelled parameter names nothing with an identity and is no reference. A choice of an `impl` block is a declaration, a member of its block with the block's identity, `.`, and its name; resolution pairs it once with the associated type of its name, which it implements as a member of the block implements an interface member." | Q65 |
| Command surface, the bullet on `edit fix` and `edit rename` | "… a member, a case, or an associated type." | "… a member, a case, an associated type, or a choice of an `impl` block." | Q19, Q65 |
| Transactional edit plans, the paragraph on rename | "A rename edits the renamed declaration's name and every token bound to its identity, and no other; an equal atom, …" | "A rename edits the renamed declaration's name and every token bound to its identity, and no other; the rename of an interface member or an associated type also renames each member or choice of an `impl` block paired with it, and every token bound to those; an equal atom, …" | Q65 |
| Transactional edit plans, the paragraph on the staged tree, after "untouched module is in the result." | none | "A command with a `TARGET`, as `lint @app`, reports as `resultingDiagnostics` the check of the staged workspace over that target's coverage, as `check @app` reports it; every other field of the report is the whole workspace's." | Q22; step 34's report |
| Versioned envelope and results, the `workspaceRevision` bullet | "`workspaceRevision` is `null` only when no snapshot was taken (help, `reference`, a command-line error, failed discovery, or a package another vibra command holds) and for invalid input. It is never invented." | "`workspaceRevision` is `null` only when no snapshot was taken (help, `reference`, a command-line error, failed discovery, a capture that failed, or a package another vibra command holds) and for invalid input. It is never invented: a revision of the inputs a failed capture did read would name less than the tree, so none is stated, and an expected revision given against such a tree matches nothing." | step 23 review, RI-02 |
| Command surface, the `--expect-revision` and `--expect-approval` bullet | "with it one decision is made before the command does anything, a syntax-only `fmt` included, and, for a mutating command, again on its result before its first move: the approval must exist, be current for the snapshot, and be the approval of the command's target or in force for its own, else `@project.staleApproval`;" | "with it one decision is made on the snapshot the command read first, before it plans, runs, or writes, a syntax-only `fmt` included, and, for a mutating command, again on its result before its first move: the approval must exist, be current for the snapshot, and be the approval of the command's target or in force for its own, else `@project.staleApproval`, and where the capture failed no approval is current; [...] The expected revision and the pin are preconditions on that snapshot and are decided together: every one that does not hold is stated in the one refusal, beside the capture's faults where the command reports them (`check`, `test`, `run`, `approve`, `lint`; a syntax-only `fmt` reports none of its own), in the envelope's order." | step 23 review, RI-06, RI-08 |
| Command surface, the same bullet, the expected revision | "with it a different revision is `@tool.stalePlan` with nothing written." | "with it a different revision, or none where the capture failed, is `@tool.stalePlan` with nothing written." | step 23 review, RI-02, RI-08 |
| Snapshot, claim and witness identity, the paragraph on the pin | "it refuses as `@project.staleApproval` (a changed binding as `@grant.invalidBinding`, one diagnostic whatever the causes) before anything else," | "it refuses as `@project.staleApproval` (a changed binding as `@grant.invalidBinding`, one diagnostic whatever the causes), decided on the snapshot the command read first, before the plan, with every other precondition that does not hold," | step 23 review, RI-08 |
| Transactional edit plans, the steps of `--write`, items 2 and 3 | "2. capture, compute the plan, and render the largest result the write can end with [...], refusing when it exceeds the output bound; 3. verify the expected revision and admit the pin on the pre-state and on the result;" | "2. capture, and decide the expected revision and the pin on that snapshot, before the plan, stating every one that does not hold; 3. compute the plan, render the largest result the write can end with [...], refusing when it exceeds the output bound, and admit the pin on the result;" | step 23 review, RI-08 |
| Formatting, the outcome table | "| Outcome | `changed` | `written` | `text` | `voids` |" | "| Outcome | `changed` | `written` | `text` | `voids` | `complete` |", each outcome's `complete` "as a plan's `complete`" | step 23 review, RI-05 |
| Formatting, the bullet on the pinned set | none | "`complete` is `false` exactly when the plan of the write is: where the state before had no snapshot no approval is read, `voids` is empty, and `complete` says that it could not be decided." | step 23 review, RI-05 |
| Command payloads, the `fmt` row | "`voids`: `Voided[]`" | "`voids`: `Voided[]`; `complete`: boolean, `false` exactly when the plan of the write is" | step 23 review, RI-05 |
| Snapshot, claim and witness identity, the sentence after the `@approval.v2` table | "The document's identity is `sha256:` and the SHA-256 of its canonical bytes, which are the file's bytes." | "The document's identity is `sha256:` and the SHA-256 of the file's bytes, so a person computes it with any hashing tool. `approve --write` writes the canonical bytes of the record, so for a document the tool wrote the two agree; a document whose bytes are not canonical is an approval under its file's hash, and no fault." | step 23 review, RI-09 |
| Command surface, a bullet before the `--expect-revision` bullet | none | "An operand of `--expect-approval` or `--expect-revision` that is not a `DIGEST` can equal no identity: on every supported command that takes the option it is `@command.invalidInput`, exit 2, with no diagnostic, decided from the argument alone before anything is read, as a `TARGET` that is not an atom is." | step 23 review, RI-14 |
| Index records, the example | the paragraph "The example's `id` is the declaration identity test vector of the LINK(type chapter, 02-type-system.md#declared-types), which matches its module and name. The record has no `facts`:" and the `@index.v2` fence after it | the block "Index records, the example" below: the tree the example indexes, its module record, the `facts` of `main`, which has a claim and a witness, and its two references | step 33 report |
| Index records, first paragraph, after "absent optional fields projected as `null`." | none | "The index describes the workspace, not the subject: at every subject that takes `--include`, its content is the same." | step 33 report |
| Index records, the index implementation record, `members` | "`members` (list, in written order, of `{member: Str source: S signature: G text: Str}`, where `member` is the contract member's identity, `S` a span record, and `G` a signature record over the implementation's binders)" | "`members` (list, in written order, of the block's members, its choices among them, each `{member: Str source: S signature: G text: Str}`, where `member` is the identity of the contract member it implements, for a choice the associated type it chooses, `S` a span record, and `G` an optional signature record over the implementation's binders, absent for a choice as it is for an associated type)" | step 33 report |
| Index records, the reference record, `to` | "`to` (optional `Str`, absent when it depends on failed checking)" | "`to` (`Str`, the identity of the declaration resolution bound the name to)" | step 33 report |
| Index records, the paragraph on references | "… are references; a label that names a labelled parameter names nothing with an identity and is no reference. A choice of an `impl` block is a declaration, a member of its block with the block's identity, `.`, and its name; resolution pairs it once with the associated type of its name, which it implements as a member of the block implements an interface member." | "… are references; a label that names a labelled parameter, and a bare `Self`, which names a binder, name nothing with an identity and are no references. A name that binds to nothing is no reference either: it leaves no reference record and has its diagnostic, so every reference states its `to`. A choice of an `impl` block is a member of its block with the block's identity, `.`, and its name; resolution pairs it once with the associated type of its name, which it implements as a member of the block implements an interface member. No member of an `impl` block, a choice included, is a record of `declarations`: each is an entry of its implementation's `members`." | step 33 report |
| Index records, first paragraph | "`query @workspace --include index --expand declarations` emits a canonical `@index.v2` VIBON document. Its JSON form is `urn:vibra:schema:v2:index`, with the same order and facts, atoms keeping their `@`, and absent optional fields projected as `null`." | "The canonical `@index.v2` VIBON document defines the index: its fields, their order, and its bytes. `query @workspace --include index` answers with its JSON form, `urn:vibra:schema:v2:index`, as the `index` member of the payload: the same facts, the records of each list in the same order, atoms keeping their `@`, and absent optional fields projected as `null`. A JSON object's members carry no order, and the envelope writes them as every envelope does. The index is whole wherever it is stated: it holds every declaration of the local package with or without `--expand declarations`, which adds that expansion as at any subject." | step 37 review, RB-09, RB-22 |
| Index records, the `facts` record, `effects` and `applications` | "present for a `proc` or a test whose own body was checked to its end"; "present, even when empty, exactly where the declaration's own body was checked to its end" | "present for a `proc` or a test that has a body and whose own body was checked to its end"; "present, even when empty, exactly where the declaration has a body and its own body was checked to its end" | step 37 review, RB-10 |
| Index records, after the span record, after "so an empty `applications` is a body checked whole that applies nothing." | none | "A body is the `do` section or the initializer that the witness covers as the declaration's own text: a `fn` or `proc` with a `do` section, a test, a module value, and a type whose `where` operand is an anonymous `fn` have one; an abstract member, an interface, any other type, a case, an associated type, and an external declaration have none, so their `facts` have no body side." | step 37 review, RB-10 |
| Workspace queries, after "`applications` also holds constructions, projections, collection lookups, and the building of plans." | none | "An application applies a declaration when its `callee` is that declaration or its `dispatch.member` is, so a call through an interface applies the interface member whatever its selection; at a member of an `impl` block, which no application names, `calls` and `applications` are `unavailable`." | step 37 review, RB-21 |
| Workspace queries, after "at a member of an `impl` block, which no application names, `calls` and `applications` are `unavailable`." | none | "They hold the applications of every body of the local package, the bodies of `impl` members included, though the index states the applications of such a body in no record." | step 37 review, RB-07, RB-21, Q66 |
| Index records, after the span record, the sentence on the `declarations` expansion | "The `declarations` expansion is decided per declaration, so an error elsewhere, a name error included, leaves the records of the sound declarations stated." | "The `declarations` expansion is decided per declaration, so an error of resolution or of checking elsewhere leaves the records of the sound declarations stated. A module that does not parse leaves no list over the package known: its declarations are not known, so beside it the index and every expansion are `unavailable`, never a shorter list, and no record states a claim or a witness identity. What is decided without that module's declarations is stated as beside any other broken module: the subject's identity, the resolution facts and the position facts of a sound module, and the entry's claim, where its closure holds no module that does not parse. The closure is what the claim reads: the entry's module, the module of each interface the target's `effects` names, and every module those import, directly or through others. An entry whose closure holds such a module has no claim, so its approval is `@stale` with a `@claim` cause. The syntax diagnostics say why." | step 37 review, RB-08, Q67 |
| Transactional edit plans, the cases under `complete` | "the state before had no snapshot (`postconditions` and `voids` are empty), or a write installed an object that is not the staged one." | "the state before had no snapshot (`postconditions` and `voids` are empty), the state before or the staged one holds a module that does not parse (its syntax diagnostics are the `resultingDiagnostics`, `postconditions` and `voids` are empty), or a write installed an object that is not the staged one." | step 37 review, RB-19, Q67 |
| Versioned envelope and results, the outcome table, the row of the output bound | "the result would exceed `outputBytes`: nothing written" | "the largest result the write can end with would exceed `outputBytes`, for a preview as for the write: nothing written" | step 37 review, RB-15 |
| Transactional edit plans, the paragraph on `edit rename` | "an equal atom, an equal string, and a name bound to another declaration are left alone." | the same, then "A target's `entry` atom and each atom of its `effects` resolve to the declaration they name, as a `use` locator does, so each is a token bound to its identity; an equal atom left alone is an atom value, which names nothing." | step 37 review |
| Index records, the paragraph on references | "A name token is a reference exactly when what it names has an identity, and a reference is recorded where resolution binds the name, its `to` the declaration named." | "A name token is a reference exactly when what it names has an identity, and a reference is recorded where resolution binds the name in a module, its `to` the declaration named; an atom of a project file is no reference record." | step 37 review |
| Transactional edit plans, the paragraph on operations | "are composed in canonical order whatever the order of the list." | the same, then "The slot an operation names is decided by the operation, never by whether it changes anything: an `insert` names the place its items go in the container, so an insert of a `use` names the module's import block and an insert of other forms a place among the module's declarations; organizing imports names the import block; canonical format names none, being the print every plan ends with; a rename and a fix name the tokens and the slots they rewrite." | step 37 review |
| Transactional edit plans, "Coordination", after "progress under contention is not guaranteed." | none | "A refused hold read nothing, so its answer states nothing of the tree, whatever the command: `@project.busy` is its one diagnostic, `workspaceRevision` is `null`, `approvals` is empty, and the payload is the empty payload `{}`. A fault of the command line decided from the arguments alone whose answer is `@command.invalidInput`, such as a `TARGET` that is not an atom, a selector that is not well formed, or a `NEWNAME` that is no identifier, states nothing of the tree either: it is that answer whatever the packages' state, and it is decided before the hold is asked for. Every other answer is decided on the capture, after the hold, so over a held package it is `@project.busy`: one that needs the tree, as a `TARGET` that names no local target does, and one that states anything of the tree, as the `@module.pathEscape` of a `..` in the `PATH` of `fmt` does, with the tree's revision." | step 44 exit audit, Q68 |
| Command payloads, the paragraph on the endings of `run` with the empty payload | "Two endings of `run` carry the empty payload `{}` instead of a `run` payload." | "Beside a refused hold, whose answer Transactional edit plans states under "Coordination", two endings of `run` carry the empty payload `{}` instead of a `run` payload." | step 44 exit audit, Q68 |
| Index records, the index implementation record | "in this order: `implementation` (an [implementation record](../../../spec/06-runtime.md#open-signatures): its binders, its positional interface key `contract`, its `receiver`, and its `choices`); `source` (a span record); `text` (`Str`); `members` (list, in written order, of the block's members, its choices among them, each `{member: Str source: S signature: G text: Str}`, where `member` is the identity of the contract member it implements, for a choice the associated type it chooses, `S` a span record, and `G` an optional signature record over the implementation's binders, absent for a choice as it is for an associated type)" | "in this order: `id` (`Str`, the identity of the `impl` block); `implementation` (an [implementation record](../../../spec/06-runtime.md#open-signatures): its binders, its positional interface key `contract`, its `receiver`, and its `choices`); `source` (a span record); `text` (`Str`); `members` (list, in written order, of the block's members, its choices among them, each `{id: Str member: Str source: S signature: G text: Str facts: F}`, where `id` is the identity of the member or choice, the block's identity, `.`, and its name, `member` is the identity of the contract member it implements, for a choice the associated type it chooses, `S` a span record, `G` an optional signature record over the implementation's binders, absent for a choice as it is for an associated type, and `F` the optional record `{effects applications}`, the body side of a `facts` record for the member's body by the same rule, absent for a choice, which has no body; an entry states no claim and no witness identity, which are its owner's)" | Q66 |
| Index records, the paragraph on references, its last sentence | "No member of an `impl` block, a choice included, is a record of `declarations`: each is an entry of its implementation's `members`." | "No member of an `impl` block, a choice included, is a record of `declarations`: each is an entry of its implementation's `members`, which states its identity as `id`, and the implementation record states its block's identity as `id`." | Q66 |
| Index records, after the paragraph on references | none | "The index holds referential integrity: it is a relation, and each field whose value is a declaration's identity is a foreign key. Every such identity it states that names a declaration of the local package, a reference's `from` and `to`, an `owner`, an application's `callee`, a dispatch fact's `contract`, `member`, and `selected`, an entry's `member`, and the `seed` of a declared type, an interface key, or a row's entity, is an identity a record of the same index states: the `id` of a declaration record, of an index implementation record, or of an entry of its `members`. An identity of another package is outside the index. Every value `from` takes names the local package. A name is stated exactly where the thing named exists, so a reference written inside an `impl` member or a choice joins to its entry, and through it to its block, by identity. Each `id` is the identity `query` states at that slot and the one an edit's subject names, and an entry's `id` is the `from` of every reference written in its text and the `selected` of every application whose selection chose that member." | Q66 |
| Application fact, the item on `dispatch` | "`dispatch` is `null` or `{contract, member, receiver, selection, destination}`." | "`dispatch` is `null` or `{contract, member, receiver, selection, destination, selected}`." | Q66 |
| Application fact, the item on `dispatch`, after "`destination` is `true` for a member with no receiver slot that was chosen by the expected type." | none | "`selected` is the identity of the member the selection executes where that member is declared: for `static` with an implementation written in an `impl` block, the member of that block, in whatever package it is declared; for `default`, the interface's own member, equal to `member`. It is `null` for a structural selection, whose generated member is declared nowhere, and for `closed` and `dynamic`, where the activation's evidence or the value decides the implementation at run time." | Q66 |
| Workspace queries, the paragraph on `calls` and `applications`, after "`applications` also holds constructions, projections, collection lookups, and the building of plans." | "An application applies a declaration when its `callee` is that declaration or its `dispatch.member` is, so a call through an interface applies the interface member whatever its selection; at a member of an `impl` block, which no application names, `calls` and `applications` are `unavailable`. They hold the applications of every body of the local package, the bodies of `impl` members included, though the index states the applications of such a body in no record." | "An application applies a declaration when its `callee` is that declaration, its `dispatch.member` is, or its `dispatch.selected` is, so a call through an interface applies the interface member whatever its selection, and a member of an `impl` block exactly where a selection names it. At a member of an `impl` block `calls` lists the applications whose selection chose it, and `applications` every application that applies it; only a contract application carries a dispatch, so the two lists are equal there. An application whose selection is `closed` or `dynamic` applies the interface member alone and is listed there with its selection stated, which is how a client finds the executions no static fact names. It is the same as a function passed as a value: `calls` never claims every execution. No application applies an `impl` block or a choice, so at either both lists are empty. They hold the applications of every body of the local package, the bodies of `impl` members included, which the index states in the `facts` of each member's entry." | Q66, Q34 |
| Index records, the dispatch fact | "in this order: `contract` (`Str`, the interface's identity); `member` (`Str`, the member's identity); `receiver` (an open type encoding); `selection` (`@static`, `@default`, `@dynamic`, or `@closed`); `destination` (`Bool`, `true` for a member with no receiver slot chosen by the expected type)" | "in this order: `contract` (`Str`, the interface's identity); `member` (`Str`, the member's identity); `receiver` (an open type encoding); `selection` (`@static`, `@default`, `@dynamic`, or `@closed`); `destination` (`Bool`, `true` for a member with no receiver slot chosen by the expected type); `selected` (optional `Str`, the identity of the member the selection executes: present for `@static` with an implementation written in an `impl` block and for `@default`, where it equals `member`; absent for a structural selection and for `@closed` and `@dynamic`)" | Q66 |
| Transactional edit plans, the paragraph on rename, what edits reach | "Edits reach the modules and project files of the local packages, a `@path` dependency beneath the root included, and syntax-only formatting reaches a confined `.vib` or `.vibon` file that is no module, no project file, no approval, and no lock, which enters no snapshot and voids no approval; no edit reaches a vendored tree, the lock, or an approval." | "Edits reach the modules and project files of the local packages, a `@path` dependency beneath the root included wherever its directory lies, and syntax-only formatting reaches a confined `.vib` or `.vibon` file that is no module, no project file, no approval, and no lock, which enters no snapshot and voids no approval; no edit reaches a vendored tree, the lock, or an approval. What is local is decided by what the project files declare, never by how a path is spelled: a module of a unit of the snapshot is local wherever it lies, for every command, and any other file belongs to the package of the nearest `project.vibon` above it. The workspace's own `dep/` is where vendored trees go: a file under it is local exactly when its package is one a project file declares by `@path` and is in the command's package set, and any other file under it is closed as a vendored tree is. A file under the workspace's own `approvals/` is closed; a directory named `dep` or `approvals` anywhere else is an ordinary directory." | Q63, Q64 |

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
vibra [GLOBAL...] mcp [SERVER-PERMISSION...]
vibra [GLOBAL...] help
```

### Versioned envelope and results, the matrix

A mutating command's outcome is one of these; `written`, per document,
states the commit and the result states the verdict. `fmt` and `approve`
write one document and carry `written` beside `path`; an edit plan carries
`written` in each entry of `documents`, and its `applied` is `true` exactly
when every document is written:

| Outcome | Result | Exit | Status | Documents `written` |
| --- | --- | --- | --- | --- |
| written, with warnings only or none | `@command.ok` | 0 | `passed` | every one; `applied: true` |
| written, with resulting errors | `@command.diagnostics` | 1 | `refuted` | every one; `applied: true` |
| refused before the first move: `@tool.stalePlan`, `@tool.actionDenied`, `@tool.invalidPlan`, `@project.staleApproval`, a syntax rejection of the text | `@command.diagnostics` | 1 | `refuted` | none |
| the result would exceed `outputBytes`: nothing written | `@command.diagnostics` | 1 | `unknown` | none |
| a package another vibra command holds; a failure before the first move | `@command.operationalFailure` | 3 | `unknown` | none |
| a move that failed after another succeeded | `@command.operationalFailure` | 3 | `unknown` | those before the failure, as `documents[].written` says; `applied: false`; the report describes the plan and not the tree |
| a directory flush that failed after a move, or a destination that does not name the staged object after its rename | `@command.operationalFailure` | 3 | `unknown` | every document moved so far; the one whose flush failed `durable: false`; `applied` as `written` derives it |
| an ill-formed operand or subject | `@command.invalidInput` | 2 | `unknown` | none |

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
digests are placeholders (this sentence and the fence are step 03's, since
`selection` spells an atom with a string part):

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
formatter; and parses the printed document again, which MUST equal the
composed tree in the formatter's canonical form: the node at the slot, and
every subtree the composition did not touch, equal by canonical text, with
comments by attachment. No text is
spliced into text, and no edit produces a document the reader rejects. A
text whose parse fails or that is not consumed whole (an unterminated
string or doc string, a closer, a section keyword, a second declaration or
operand, a trailing token), and a composed document the reader rejects, is
a syntax rejection of the operation: `@command.diagnostics` with the syntax
diagnostics located in the text and `plan: null`, distinct from a checker
rejection of the result. A slot that selects nothing, a required section
removed, an insert into something that is not a container, a subject in
`@std` or under a vendored tree, or an operand that is not a VIBON string is
invalid input. A subject that names the root's project file as a whole
(`@"project.vibon"`) resolves from the document's bytes, so a project
record that does not decode can be replaced; the staged result is then
captured, validated, and reported as any plan is, with
`workspaceRevision: null` for the state that had no snapshot. Arbitrary
syntax patterns, free text replacement, and patch languages are not
compiler operations.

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
`{path, change, revision, written, durable}`, with `change` one of
`@changed`, `@created`, `@removed`, `revision` the `sha256:` digest of the
document's exact bytes, absent for a created document, `written` the
commit indicator: `false` in a preview, `true` once the document's move
returned, and `durable` the durability statement: `true` once the
document's directory was flushed after its move, `false` otherwise. An
edit has a confined path, a half-open UTF-8
byte span, replacement text, the expected syntax identity
(`<sourceId>#<start>-<end>` with the node's kind atom), and a source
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
`voids` lists, as `{target, identity, causes}`, every approval current for
the snapshot before that the result would void, `causes` every
independently known cause as `{kind, subject}`, the one list of causes an
approval's state uses: `kind` one of `@file`, `@binding`, `@claim`,
`@selection`, `@toolchain`, in that order, and the file, the leaf, the
entry, the selector, or the toolchain digest as `subject`. `complete` is
`false` when the plan's semantic facts are unavailable: a project edit
prevented a complete staged capture (the capture's diagnostics are then
the `resultingDiagnostics`, `postconditions` is empty, and `voids` keeps
the causes the captured bytes alone decide), the state before had no
snapshot (`postconditions` and `voids` are empty), or a write installed an
object that is not the staged one. Every field of the report is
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
2. capture, compute the plan, and render the largest result the write can
   end with (the report with every document's bits, the revision, and one
   bounded failure record), refusing when it exceeds the output bound;
3. verify the expected revision and admit the pin on the pre-state and on
   the result;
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
LINK(packages chapter, 04-programs-and-packages.md#discovery-and-the-source-snapshot)
keeps a target root out of another package's directory, so one lock per
package is one lock per file; a syntax-only file is held through its own
package, which MUST be in the set. A command that takes a
snapshot holds the file of every package of its set shared, from before its
first read until its capture is complete, and creates nothing; a command
given `--write` holds the file of every package of its set exclusive, from
before its first read until its last move, and computes its plan inside
that hold. Locks are acquired in the byte order of the packages' real root
paths; a set that discovery finds larger than what is held is released and
acquired again, a bounded number of times. The lock ends with the handle or
the process, so no lock is ever stale. A command that cannot take its hold
within two seconds is `@project.busy` (`@command.operationalFailure`), with
nothing changed, and is retried by its caller; progress under contention is
not guaranteed. Every workspace-reading command therefore reads the tree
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

Rename rejects discards, generated nodes, keywords, and a new name that is
a reserved word or a prelude name; a collision, a shadowing, or a private
access the new name causes is a resulting diagnostic. A rename edits the
renamed declaration's name and every token bound to its identity, and no
other; an equal atom, an equal string, and a name bound to another declaration
are left alone. Edits reach the modules and project files of the local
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

### Index records, the example

The example indexes the package `hello` of version `0.1.0`, whose one
target is the library `@hello` with its root at `src/hello`, and whose one
module, `src/hello/main.vib`, is:

```vibra
use @std.process.ExitCode enduse

proc main
  returns code: ExitCode
  do
    return ExitCode(0u8)
endproc
```

The `id` of `main` is the declaration identity test vector of the
LINK(type chapter, 02-type-system.md#declared-types), which matches its module
and name. The module's record has no `access` and no `facts`. `main` has a
claim and a witness, so its record has `facts`, and each `ExitCode` it
writes is a reference to the library's type:

```vibon
{
  format: @index.v2
  revision: "sha256:0075c06eb6f96f9fa0cefbf0c54b96e74fc03452dfddc89767ef88c7912fcb7c"
  declarations: [
    {
      id: "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      kind: @proc
      module: @hello.main
      access: @private
      source: {sourceId: "src/hello/main.vib" start: 34u64 end: 106u64}
      text: "proc main returns code: ExitCode do return ExitCode(0u8) endproc"
      facts: {
        signature: {
          binders: []
          typeInfo: {
            kind: @proc
            parameters: []
            labels: [:]
            result: {
              kind: @declared
              path: @std.process.ExitCode
              seed: "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
              arguments: []
            }
            effects: {roots: []}
          }
        }
        ceiling: {roots: []}
        effects: {roots: []}
        errors: []
        applications: [
          {
            source: {sourceId: "src/hello/main.vib" start: 85u64 end: 98u64}
            kind: @constructor
            callee: "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
            positional: [@u8]
            labels: [:]
            resultType: {
              kind: @declared
              path: @std.process.ExitCode
              seed: "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
              arguments: []
            }
          }
        ]
        contracts: []
        claimIdentity: "sha256:49815f192b7130ecc3f3251f0df5644b869838d8030e14eb59c0f7281a7f118c"
        witnessIdentity: "sha256:88c5b55f43833ad739719f7038b81994712ad116d4e075d302213df6b9e22fc7"
      }
    }
    {
      id: "sha256:41feaa245bda2bfdfb22c9683000aaeb9063b7641f409a8d08713ac38d89adb5"
      kind: @module
      module: @hello.main
      source: {sourceId: "src/hello/main.vib" start: 0u64 end: 107u64}
      text: "use @std.process.ExitCode enduse proc main returns code: ExitCode do return ExitCode(0u8) endproc"
    }
  ]
  implementations: []
  references: [
    {
      from: "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      written: "ExitCode"
      source: {sourceId: "src/hello/main.vib" start: 60u64 end: 68u64}
      to: "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
    }
    {
      from: "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      written: "ExitCode"
      source: {sourceId: "src/hello/main.vib" start: 85u64 end: 93u64}
      to: "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934"
    }
  ]
}
```
## 06 Runtime

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Open signatures, the signature record table, the `typeInfo` row | "an open type encoding \| a callable's type with its row, a type's representation, or a module value's type" | "optional open type encoding \| a callable's type with its row, the representation type of a type declared with `of`, or a module value's type; absent for an interface and for a variant type": an interface is no type and a variant type has no representation type, so their contract and cases are in the claim's `members` | step 08 report |

## 07 Diagnostics and conformance

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| The registry table | no rows for the three codes | after `@project.staleLock`: "`@project.staleApproval` \| `@error`" and "`@project.busy` \| `@error`"; after `@tool.stalePlan`: "`@tool.invalidPlan` \| `@error`" | Q9, Q56, Q42 |
| Availability, discovery and resolution, the table | none | after the `@project.staleLock` row: "the approval the caller pinned with `--expect-approval` is missing, has another identity, or is stale: its entry claim, pinned files, selection, or toolchain no longer match the snapshot \| `@project.staleApproval`, the approval's `format` field when the document exists, else no location; related to each voiding cause and, for a pinned file, offset 0 of that file"; "a local package whose coordination file another vibra command holds for longer than the bound, or whose coordination file is no regular file with one link \| `@project.busy`, no location (`@project.ioError` at the file for the second); nothing was read or changed, and the caller retries" | Q9, Q56 |
| Availability, discovery and resolution, the reserved-name row | "a target or dependency named `tests` or `std`" | "a target or dependency named `tests`, `std`, or `workspace`", as chapter 04 says | step 01 report, Q48 |
| Availability, discovery and resolution, the collision row | "a `.vib` file beside a directory of the same name" | "a `.vib` file beside a directory of the same name that holds a module", as chapter 04 says | step 01 report, Q52 |
| Persistent observations, `@types.v2`, the paragraph after the table | "The document is produced whenever every type is known: when the check has no error, or when every error is a contract diagnostic (`@contract.*`), `@tool.unavailable`, or `@tool.limitExceeded`." | "The document is produced whenever the workspace resolves. It holds the records of the local declarations whose header is decided and of the implementations written in them, and the obligations of the sound declarations (LINK(identity, 05-tooling.md#snapshot-claim-and-witness-identity)): what rests on an error the checker recovered from is left out with it, and nothing else is." | step 32 report |
| Runtime and tool failures, `@module.ioError` and `@project.ioError` | the two rows as they stand | each row gains "a move of a write that failed after another succeeded, related to the document and the system's reason, the documents before it written; a directory flush that failed after a move, related to the directory, the moved document written and not durable; a destination that does not name the staged object after its rename, related to the document" | Q47 |
| Runtime and tool failures, the table | "an MCP or tool action the server's permissions deny \| `@tool.actionDenied`, no location" | "an MCP or tool action the server's permissions, or an approval the caller pinned, deny \| `@tool.actionDenied`, no location; for a pinned approval, related to every voiding cause in the order of the approval's `causes` list"; new row after `@tool.stalePlan`: "a plan that is ambiguous or overlapping: two operations whose slots nest or overlap, or a subject one of whose parts selects several candidates and no ordinal settles which \| `@tool.invalidPlan`, no location; for an ambiguous subject, one related span per candidate in source order" | Q10, Q42 |
| Runtime and tool failures, `@tool.limitExceeded` | "a tool limit reached, with an unknown, incomplete status \| `@tool.limitExceeded`; the predicate …; for source nesting …; otherwise no location" | the same row with "for a test item that exhausts its work, attributed to the item" added before "otherwise no location" | Q27 |
| Case operations and inputs, the table | no `eval`, no `edit` | after `interpret`: "`eval` \| the same tree, a subject, `arguments`: files each holding one `@value.v2` document \| the canonical result document, or an observation error, or the diagnostics of a refused or limited evaluation"; after `query`: "`edit` \| a captured workspace, `operations`: one file holding the VIBON operation list \| the edit plan, previewed" | Q31 |
| Case operations and inputs, the `eval` row | "the same tree" | "one confined tree with its `project.vibon`", the inputs `tree` and `project` of Q31 | step 01 report, Q31 |
| Case operations and inputs, the bullets | "The keys of a `query` case's subject, offset, and options are not defined." | "A `query` case names `subject` (an atom, a position, or `@workspace`), `include`, and `expand` under `inputs`; its expectation `query` is the VIBON projection of the payload, and `index` an `@index.v2` document. An `edit` case names `operations`; its expectation `edit` is the projection of the `edit` payload. An `eval` case names `subject` and `arguments`; its expectation `eval` is a `@value.v2` document. The VIBON projection of a JSON document is a function of the JSON text alone, on the lexical domain the tool's documents use: an object with at least one member whose every key is a non-empty identifier that is not a reserved word is a record, any other object a dict from `Str`, the empty object included, the fields or entries of either sorted by the UTF-8 bytes of their keys; an array a list; a string a string; a number written as an integer with no fraction and no exponent within `-9007199254740991` to `9007199254740991` is mapped by its value to the `u64` literal when non-negative and to the `i64` literal when negative, and any other number is outside the domain and refused, the case reported malformed; `true` and `false` the booleans; `null` the atom `@null`. A projected expectation is compared as decoded values." | Q30, Q31, Q60 |
| Conformance profiles, the table | `interpreterV2` … `interpret`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query` | `interpreterV2` … `interpret`, `eval`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query`, `edit` | Q31 |
| Conformance profiles, after the table | "`help` offers no case operation; its own operation `help` belongs to `toolingV2`, whose CLI contract covers it." | "`help` and `reference` offer no case operation; their own operations `help` and `reference` belong to `toolingV2`, whose CLI contract covers them." | Q38 |
| Persistent observations, the `@testRun.v2` example | `name: "@tests.notes::\"counts the lines of a note\""` | `name: @tests.notes."counts the lines of a note"` (an atom, as the `name` field's type becomes `Atom`); this fence is step 03's, since the current reader cannot read it | Q59 |
| Required coverage 14 | "stale and replaced plans, changed policy, and a dirty tree rejected; tampering with a protected test body, helper, fixture, or selection rejected, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; atomic edits across files; interrupted application; vendored and escaping paths denied; MCP permissions make no grant." | "stale and replaced plans and a dirty tree rejected; a changed policy, test body, helper, fixture, or selection stated as voiding the approval that pinned it, and refused under a pin, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; edits across files written document by document under one exclusive hold, each replacement atomic, every vibra command reading before or after; an interrupted write reported with each document's `written` and `durable`, never as applied when a move failed; vendored and escaping paths denied; MCP permissions make no grant." | Q10, Q15, Q47 |
| Type and interface diagnostics, the table | none | after the row of an argument that does not fit its slot: "a tuple pattern or a record pattern whose shape is not that of the subject's type \| `@type.mismatch`, the pattern" | step 36 report |
| Case operations and inputs, the bullets | "An `eval` case names `subject` and `arguments`; its expectation `eval` is a `@value.v2` document." | "An `eval` case names `subject` and `arguments`; its expectation `eval` is a `@value.v2` document, or, for a result that cannot be shown, its expectation `observationError` is the observation error record of a test record." | step 15 report |
| Contract, effect and authority diagnostics, the row of a row or a target's `effects` list that names one interface twice | "`@effect.duplicateRoot`, the second entry, related to the first" | "`@effect.duplicateRoot`, each later entry, related to the first": every entry that repeats an earlier one has its diagnostic and its fix, so one `lint --write` repairs the row | step 37 review, RB-24 |
| Diagnostics are a language surface, the registry paragraph | "Only `@safe` permits an automatic fix; there is no "review needed" level between them." | the same, then "A diagnostic of a `@safe` code offers its fix exactly when the text the fix writes is determined and binds no name the module already binds; otherwise its `fixes` is empty." | step 37 review |
