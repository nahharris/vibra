# v0.0.2 M3: specification batch

Every sentence of chapters 01 to 07 that a ruling of the
[question list](spec-questions.md) changes or adds, with the current
sentence, the replacement, and the question that rules it. Step
[01](steps/01-spec-batch.md) applies this file to the chapters and is the
only step that edits them; a builder of a later step cites the chapters as
this file leaves them. A replacement that is a table or a block follows its
row under the heading the row names. "none" in the current column marks an
addition. A link inside a quoted sentence is written `LINK(text, target)`,
the target relative to the chapter; step 01 writes it as the chapter's own
Markdown link.

## 03 Effects

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Implementation status | "The Windows file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on a local NTFS volume, as its feasibility record shows." | "The file-scope adapter that LINK(Filesystem policies, #filesystem-policies) requires meets the contract on Windows (a local NTFS volume, as its feasibility record shows), on Linux, and on macOS; the differences between the three are recorded in the M3 architecture." | Q16 |

## 04 Programs and packages

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| Startup order, last paragraph | "In this release `@host.fs.directory` has a driver on Windows only, so on every other platform admission refuses a target with a directory leaf." | "`@host.fs.directory` has a driver on Windows, Linux, and macOS; on a platform with none, admission refuses a target with a directory leaf." | Q16 |
| Dependencies and lock, second paragraph | "Local dependencies are not copied and are fingerprinted in every snapshot." | "Local dependencies are not copied and are fingerprinted in every snapshot. Their modules and project files are the workspace's own code: the tooling chapter's edits reach them as they reach the root project's." | Q44 |

## 05 Tooling

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| One workspace engine, "Formats" | "Persistent project, lock, approval, policy, and build documents are canonical `.vibon` data." | "Persistent project, lock, approval, journal, policy, and build documents are canonical `.vibon` data." | Q15 |
| Command surface, the block | the lines `edit fix SUBJECT [--write]`, `edit rename SUBJECT NEWNAME [--write]`, `edit imports PATH [--write]`; no `approve`, no `reference` | the block below | Q1, Q8, Q38, Q47 |
| Command surface, the operand table | `SUBJECT`: "a LINK(query subject, #workspace-queries)"; no `TEXT`, `OPERATIONS`, `KIND`, `DIGEST` | `SUBJECT`: "a LINK(query subject, #workspace-queries), the slot subjects included"; new rows: `TEXT`, "one canonical VIBON string holding the source text of exactly one node of the kind the slot holds, as LINK(Transactional edit plans, #transactional-edit-plans) states"; `OPERATIONS`, "one canonical VIBON list of operation records"; `KIND`, "one of `grammar`, `diagnostics`, `commands`, `schemas`, `card`, `examples`"; `DIGEST`, "`sha256:` and 64 lower-case hexadecimal digits" | Q1, Q38, Q40 |
| Command surface, the bullets | none | "Every mutating command takes `--expect-revision DIGEST` at most once, the workspace revision the caller planned against; with it a different revision is `@tool.stalePlan` with nothing written. `check`, `test`, `run`, and every mutating command take `--expect-approval DIGEST` at most once; with it an approval that is missing, has another identity, or is void refuses the command as `@project.staleApproval` before it does anything else, and a mutating command whose result would void it is refused as `@tool.actionDenied` with nothing written." | Q14, Q40, Q10 |
| Command surface, the bullets | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity, and checks collisions before planning. A subject that matches nothing, or several things, is invalid input. No tool guesses an edit." | "`edit fix` needs exactly one applicable safe fix. `edit rename` needs one resolved renameable identity. A subject that matches nothing, or several things, is invalid input; a plan whose operations name slots that nest or overlap is `@tool.invalidPlan`. No tool guesses an edit. `edit recover` acts on a pending publication journal and on nothing else. `reference` takes no snapshot and reads no file of the workspace." | Q1, Q18, Q38, Q47 |
| Program arguments, execution and evaluation, "Eval" | "`SUBJECT`, with `--arg` values that are checked against its parameter types." | "`SUBJECT`, with one `--arg` per positional parameter, each one `@value.v2` document whose `typeInfo` is the parameter's type and whose value the LINK(value decoder, 06-runtime.md#values) accepts; labelled parameters take their defaults." | Q23 |
| Program arguments, execution and evaluation, "Limits", last sentence | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, and the derivation limit of the discharge of an obligation is `proofDerivations`." | "the reduction limit of a compile-time evaluation is `compileTimeReductions`, of an `eval` `evalReductions`, and of one test item `testReductions`; the derivation limit of the discharge of an obligation is `proofDerivations`; the bound on the JSON envelope is `outputBytes`. `m1Default` allows an `eval` 10,000,000 reductions, a test item 100,000,000, and an envelope 16 MiB, and charges an operation of the test world 1,024 reductions and one more per byte it moves." | Q26, Q27, Q28 |
| Tests and selection, item results | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`" | "`@test.exhausted` \| the item exhausted its memory, the host event `@runtime.memoryExhausted`, or its work limit, `@tool.limitExceeded` naming `testReductions`" | Q27 |
| Versioned envelope and results, the envelope | the object without `approvals` | the object with `"approvals": []` after `limits`; the bullet: "`approvals` lists `{target, identity}` for every approval in force for the checked snapshot, and is empty when none is or no check ran." | Q40 |
| Versioned envelope and results, `workspaceRevision` | "`workspaceRevision` is `null` only when no snapshot was taken (help, a command-line error, or failed discovery) and for invalid input." | "`workspaceRevision` is `null` only when no snapshot was taken (help, `reference`, a command-line error, failed discovery, or a pending publication journal) and for invalid input." | Q15, Q38, Q46 |
| Versioned envelope and results, `limits.reached` | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, and `\"proofDerivations\"` for the limits of …" | "`\"memory\"` for the memory limit, and `\"sourceNesting\"`, `\"compileTimeReductions\"`, `\"evalReductions\"`, `\"testReductions\"`, `\"proofDerivations\"`, and `\"outputBytes\"` for the limits of …" | Q26 to Q28 |
| Versioned envelope and results, output | "When output would exceed its limit, the tool emits a bounded, valid document with status `unknown`. It never emits truncated JSON and never silently omits facts." | "When output would exceed its limit, `outputBytes`, the tool emits the exhausted envelope instead: the envelope with status `unknown`, result `@command.diagnostics`, one `@tool.limitExceeded`, `complete: false`, and the command's exhausted payload, in which every list is empty, every string from the program or the source is empty or `null`, and the fields that state what was committed (`applied`, `resultingRevision`, `written`, `path`) are kept. It never emits truncated JSON and never silently omits facts." | Q28 |
| Command payloads, the table | the `edit` row; no `approve`, no `reference`; the `test` row | `project add`, `project remove`, every `edit`: "`plan`: `EditPlan` or null; `applied`: boolean; `resultingRevision`: digest or null" (unchanged words; `EditPlan` as below); new rows `approve`: "`target`: atom string; `entry`: `Identity`; `claim`: digest; `bindings`: `PresentedBinding[]`; `designLimits`: `{atom, sentence}[]`; `approval`: `{state, identity}`, `state` one of `@none`, `@current`, `@stale`; `written`: boolean; `path`: confined path or null"; `reference`: "`kind`: string; `format`: one of `@vibon`, `@json`, `@markdown`; `text`: string"; `test`: "…; `tests`: `TestItem[]`; `approvals`: `{target, identity, selection}[]`, `selection` one of `@equal`, `@covers`, `@part`, `@other`" | Q8, Q38, Q40, Q49 |
| Command payloads, `CommandCapability` | "the [case operations] whose observation a supported command produces, and its own name for `help`" | "the [case operations] whose observation a supported command produces, and its own name for `help` and `reference`" | Q38 |
| Snapshot, claim and witness identity, the `@claim.v2` table | no `members` row | after `implementations`: "`members` \| optional list of `{name: Str kind: Atom access: Atom signature: G}` sorted by the UTF-8 bytes of `name`, `signature` optional \| present for a declaration that has members: for an interface one entry per abstract member, default member, and associated type; for a type one entry per case and per `fn` and `proc` member; `signature` the member's signature record over the owner's binders, absent for an associated type" | Q41 |
| Snapshot, claim and witness identity, the approval paragraph | "An approval separately protects the test bodies it selected, their helper code and data, the selection, and the runner, tool, driver, and policy versions. A manifest MUST distinguish the code under repair from the protected test code: pinning every body would make repair impossible. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. A report says which category changed and against which approved revision." | "An approval is one `@approval.v2` document per target at `approvals/<target>.vibon`, written by `approve --write` and read by every check. It pins the entry's claim and bindings, the selection, the toolchain, and every file the snapshot captures except the modules of the project's own targets: the `@tests` unit, the project file, the lock, and every dependency's files. The modules of the project's own targets are the code under repair: pinning every body would make repair impossible. An approval is void when anything it pins changes, which every command reports as `@project.staleApproval` (a changed binding as `@grant.invalidBinding`) until a person approves again; the pin a caller gives with `--expect-approval` is what an approved run checks against. Changing a guard, a consequence, a test, or an implementation's choice is never a witness-only change. An edit's plan says which approvals its result voids and why, against which approved identity." Then the `@approval.v2` table and example below. | Q7, Q7b, Q9, Q10, Q40 |
| Workspace queries, first paragraph | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), a canonical entity atom, a registered diagnostic code, or `@workspace`." | "`query SUBJECT` accepts `path:offset` (a UTF-8 byte offset into a confined source), a canonical entity atom, a registered diagnostic code, `@workspace`, or a **slot subject**: a test by its selector; an import by its module's atom, `::`, and its local name; an `impl` block by its owner's atom and `#impl(TARGET)`, a member or choice of it with `.`; a module by its atom; a section of a declaration by the declaration's subject, `#`, and the section's keyword; the project file of a local package, or a record, list, or entry of it, by the file's path, `#`, and a path of field names with a key in brackets after a list keyed by `name` or a dict." | Q48 |
| Command payloads, `query` | "`resolvedKind`: string or null" | "`resolvedKind`: one of `position`, `entity`, `slot`, `diagnosticCode`, `workspace`, or null" | Q33, Q48 |
| Transactional edit plans, the whole section | the section as written | the section below | Q1, Q10, Q12, Q13, Q15, Q17, Q18, Q19, Q20, Q44, Q45, Q47, Q49 |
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

### Snapshot, claim and witness identity: the `@approval.v2` record

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@approval.v2` | required |
| `target` | atom | the approved target |
| `entry` | `Str` | the entry's declaration identity |
| `claim` | `Str` | the entry's claim identity |
| `bindings` | list of `{leaf: Atom recipe: Str}` sorted by the UTF-8 bytes of `leaf` | the recipe identity of every leaf |
| `files` | list of `{sourceId: Str digest: Str}` sorted by `sourceId` | every file the snapshot captures except the modules of the project's own targets; `digest` is `sha256:` and the SHA-256 of the file's exact bytes |
| `selection` | list of `Str` sorted by UTF-8 bytes | the acceptance selection, as test selectors |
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
  selection: ["@tests.main::\"prints\""]
  toolchain: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
}
```

### Transactional edit plans, the section

An edit is one or more **operations** over **slots**. A slot is one child of
a list the grammar makes variable (a top-level form of a module, an item of
a `type`, an `interface`, or an `impl`, a case of a variant, an entry of a
project list or dict) or one named section of a declaration, present at
most once. The written operations are `replace` (the node at the slot is
replaced), `insert` (one or more items are appended to a container: a
module, created with its directories when its file does not exist; a
`type`, an `interface`, an `impl`; a project list or dict), and `remove`
(the node at the slot is removed: a declaration, an import, a test, an
`impl`, a member, a case, an optional section, a module and its file, a
project entry). The derived operations are canonical format, safe
diagnostic fix, rename, and organize imports; the tool computes their
edits. `edit plan` applies several operations as one unit. Each operation
names a slot and, for `replace` and `insert`, the source text of exactly
the kind of node the slot holds, which the tool parses as that kind,
consuming the whole text, and places where the grammar requires it, so no
edit produces a document the reader rejects. A text that is not one node of
the slot's kind, a slot that does not exist, a required section removed, an
insert into something that is not a container, or a subject in `@std` or
under a vendored tree is invalid input. Arbitrary syntax patterns, free
text replacement, and patch languages are not compiler operations.

**`EditPlan`, version 2:** `{schemaVersion, toolVersion, workspaceRevision,
operations, documents, edits, resultingDiagnostics, postconditions, voids}`.
`operations` lists the operation records as the caller wrote them.
`documents` lists each affected input as `{path, change, revision}`, with
`change` one of `@changed`, `@created`, `@removed`, and `revision` the
`sha256:` digest of the document's exact bytes, absent for a created
document. An edit has a confined path, a half-open UTF-8 byte span,
replacement text, the expected syntax identity (`<sourceId>#<start>-<end>`
with the node's kind atom), and a source fingerprint (the `sha256:` digest
of the replaced bytes). Edits are ordered by path and span and do not
overlap. `postconditions` lists, as `{declaration, kind, before, after}`
sorted by `declaration` then `kind`, every identity of the local units the
result changes: `@nominal`, `@claim`, `@witness`, `@effects` (a
declaration's complete row, with the rows' canonical texts), and
`@admission` (a target's admission ceiling, under its entry's identity).
`voids` lists, as `{target, identity, kind, subject}`, every approval in
force that the result would void, with `kind` one of `@file`, `@claim`,
`@binding` and the file, entry, or leaf as `subject`. Every field of the
report is computed by the engine from the snapshot before and the staged
snapshot after; the caller's text is never the record.

A mutating command previews unless `--write` is given; over MCP, writing
needs the write permission and a plan returned earlier. Applying a plan:

1. verify the workspace revision and every document revision;
2. stage every operation in memory;
3. parse and check the affected modules again;
4. format, without reordering operands;
5. compute the postconditions and the approvals the result voids;
6. publish every document, or none, as every vibra command observes it.

A plan that is stale, ambiguous, or overlapping fails with nothing written;
so does one whose result would void an approval the caller pinned with
`--expect-approval`. A plan whose result the checker rejects is written when
`--write` is given, and its result carries `applied: true` and the resulting
diagnostics; the command result is the check's verdict. A publication
writes every new content under a reserved name, records every move in a
journal, `.vibra-journal.vibon` at the workspace root, one `@editJournal.v2`
record, and only then moves the documents into place. No vibra command
takes a snapshot while the journal exists: it answers
`@project.pendingPublication` until `edit recover --write` completes the
remaining moves, which `edit recover` previews as a plan. A crash therefore
leaves either nothing changed or a journal from which the publication is
completed, and an interrupted application is never reported as applied.
Another program may observe the tree between two moves. A backend that
cannot replace a document by one rename, or cannot create a file
exclusively, MUST refuse before writing.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@editJournal.v2` | required |
| `revision` | `Str` | the plan's workspace revision |
| `resultingRevision` | `Str` | the workspace revision the moves produce |
| `moves` | list of `{path: Str reserved: Str kind: Atom before: Str after: Str}` sorted by `path`, `before` and `after` optional | one per destination: `kind` one of `@replace`, `@create`, `@remove`; `before` the `sha256:` digest of the destination's bytes, absent for a create; `after` the digest of the reserved file's bytes, absent for a remove |

```vibon
{
  format: @editJournal.v2
  revision: "sha256:5fdc01744c45544c5765d4ec386b7a45bb990bc4b4c0ca415493546c7f36c8ec"
  resultingRevision: "sha256:65c20520d3bde9ee2d53288d20df389fec9bce119c15722e95628d3005cf220f"
  moves: [
    {
      path: "src/hello/main.vib"
      reserved: "src/hello/.main.vib.vibra-publish"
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
packages, a `@path` dependency beneath the root included, and never a
vendored tree, the lock, or an approval. Organizing imports sorts a
module's imports and removes every import no reference of the module
resolves through, keeping one whose removal the check would report; it
changes neither resolution nor operand order. An edit may change a pinned
test, a claim, or a policy: its plan states which approvals the result
voids, and under `--expect-approval` an edit whose result would void the
pinned approval fails with nothing written. Creating or replacing an
approval is `approve --write` and is never implied by a plan's `--write`.

## 07 Diagnostics and conformance

| Where | Current | Replacement | Rules |
| --- | --- | --- | --- |
| The registry table | no rows for the three codes | after `@project.staleLock`: "`@project.staleApproval` \| `@error`" and "`@project.pendingPublication` \| `@error`"; after `@tool.stalePlan`: "`@tool.invalidPlan` \| `@error`" | Q9, Q46, Q42 |
| Availability, discovery and resolution, the table | none | after the `@project.staleLock` row: "an approval whose entry claim, pinned files, selection, or toolchain no longer match the snapshot, or an approval that is not the one the caller expected under `--expect-approval`: missing, replaced, or void \| `@project.staleApproval`, the approval's `format` field when the document exists, else no location; related to the changed field and, for a pinned file, offset 0 of that file"; "a publication journal pending at the workspace root \| `@project.pendingPublication`, the journal's `format` field; no snapshot is taken" | Q9, Q46 |
| Runtime and tool failures, the table | "an MCP or tool action the server's permissions deny \| `@tool.actionDenied`, no location" | "an MCP or tool action the server's permissions, or an approval the caller pinned, deny \| `@tool.actionDenied`, no location; for a pinned approval, related to the first voiding cause"; new row after `@tool.stalePlan`: "a plan that is ambiguous or overlapping: two operations whose slots nest or overlap, or a subject that resolves to two slots \| `@tool.invalidPlan`, no location" | Q10, Q42 |
| Runtime and tool failures, `@tool.limitExceeded` | "a tool limit reached, with an unknown, incomplete status \| `@tool.limitExceeded`; the predicate …; for source nesting …; otherwise no location" | the same row with "for a test item that exhausts its work, attributed to the item" added before "otherwise no location" | Q27 |
| Case operations and inputs, the table | no `eval`, no `edit` | after `interpret`: "`eval` \| the same tree, a subject, `arguments`: files each holding one `@value.v2` document \| the canonical result document, or an observation error, or the diagnostics of a refused or limited evaluation"; after `query`: "`edit` \| a captured workspace, `operations`: one file holding the VIBON operation list \| the edit plan, previewed" | Q31 |
| Case operations and inputs, the bullets | "The keys of a `query` case's subject, offset, and options are not defined." | "A `query` case names `subject`, `include`, and `expand` under `inputs`; its expectation `query` is the VIBON projection of the payload, and `index` an `@index.v2` document. An `edit` case names `operations`; its expectation `edit` is the projection of the `edit` payload. An `eval` case names `subject` and `arguments`; its expectation `eval` is a `@value.v2` document. The VIBON projection of a JSON document is a function of the JSON value alone: an object whose every key is a non-empty identifier that is not a reserved word is a record with the fields in the object's order, any other object a dict from `Str`, an array a list, a string a string, a number without a fraction or exponent the `u64` or, when negative, the `i64` literal, any other number the `f64` literal in the runtime chapter's canonical text, `true` and `false` the booleans, and `null` the atom `@null`. A projected expectation is compared as decoded values." | Q30, Q31 |
| Conformance profiles, the table | `interpreterV2` … `interpret`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query` | `interpreterV2` … `interpret`, `eval`, `workspaceRun`, `workspaceTest`; `toolingV2` … `format`, `query`, `edit` | Q31 |
| Conformance profiles, after the table | "`help` offers no case operation; its own operation `help` belongs to `toolingV2`, whose CLI contract covers it." | "`help` and `reference` offer no case operation; their own operations `help` and `reference` belong to `toolingV2`, whose CLI contract covers them." | Q38 |
| Required coverage 14 | "stale and replaced plans, changed policy, and a dirty tree rejected; tampering with a protected test body, helper, fixture, or selection rejected, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; atomic edits across files; interrupted application; vendored and escaping paths denied; MCP permissions make no grant." | "stale and replaced plans and a dirty tree rejected; a changed policy, test body, helper, fixture, or selection reported as voiding the approval that pinned it, and refused under a pin, while the code under repair stays editable; no identity change on a body edit, and a visible one on rename or move; edits across files all-or-nothing for every vibra command and across a crash, with recovery; interrupted application never reported applied; vendored and escaping paths denied; MCP permissions make no grant." | Q10, Q15 |
