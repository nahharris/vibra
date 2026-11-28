# v0.0.2 M3: specification questions

Each question is a place where the specification is silent, says two things,
or decides an observable behaviour by a sentence that can be read two ways.
A step guide never settles one by choosing. A question is in one of two
states:

- **Ruled.** Its entry carries a **Ruling** and names who ruled it: Hannah,
  for language design, the security model, and the shape of a published
  format or command surface; the integrator, for the rest. A ruling of the
  integrator that Hannah has not yet seen is marked **provisional** and is
  listed for her in the plan's report. The rows under **Depends** are
  written against the ruling.
- **Open.** Its entry carries a **recommended answer** and the alternative
  in one sentence; the rows under **Depends** are written against the
  recommendation and name the question, so a different ruling changes
  exactly those rows.

The principle every edit-related ruling is tested against is at the top of
the [architecture](architecture.md#the-principle): the tool does not
restrict what an agent may change; it makes hiding or misstating a change
impossible. Every sentence of chapters 01 to 07 that a ruling changes or
adds is in the [specification batch](spec-batch.md), which step
[01](steps/01-spec-batch.md) applies.

Chapters: [01 source](../../../spec/01-source-language.md),
[02 types](../../../spec/02-type-system.md),
[03 effects](../../../spec/03-effects.md),
[04 programs](../../../spec/04-programs-and-packages.md),
[05 tooling](../../../spec/05-tooling.md),
[06 runtime](../../../spec/06-runtime.md),
[07 diagnostics](../../../spec/07-diagnostics-and-conformance.md).

## The edit surface

### Q1. How an agent changes code

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [05 Command surface](../../../spec/05-tooling.md#command-surface),
  [v0.0.2 release gate](../README.md#release-gate), step 3.
- **Question.** The supported edits are canonical format, safe diagnostic
  fix, rename, and organize imports; "free text replacement" is not a
  compiler operation. The release gate asks an agent to repair a seeded
  defect through machine-mode CLI alone. None of the four edits changes a
  body, a signature, a contract, a ceiling, or a declaration's existence, so
  an agent that must do any of those has no command and a person edits the
  file.
- **Command.** `vibra --format json edit fix @gate.tally.count`, where the
  defect is a wrong literal and no diagnostic points at it.
- **Ruling (Hannah).** `vibra edit` replaces the free-text diff editing that
  models do with structured operations that can make any change to the
  source of the workspace's own code. The surface is the smallest complete
  one over **slots**.

  **Theory.** An edit script over an ordered labelled tree is complete with
  three operations: insert a subtree, delete a subtree, replace a subtree
  (Tai's tree-to-tree correction; Zhang and Shasha). A structure editor is
  a program whose every operation maps a well-formed tree to a well-formed
  tree, which it gets by parsing new text as exactly the kind of node the
  slot holds. The module tree of a Vibra unit has, at every level the
  grammar makes variable, a list of children of one kind (the top-level
  forms of a module, the items of a `type`, an `interface`, or an `impl`,
  the cases of a variant, the entries of a project list or dict) and, at
  every declaration, a fixed set of named sections, each present at most
  once. A **slot** is one such child or one such section. Replacing a slot
  whole covers every change; replacing a section restates only the part
  that changes, which is what keeps the common repair cheap in tokens.

  **Slot subjects.** A slot is addressed by a query subject of the
  [tooling chapter](../../../spec/05-tooling.md#workspace-queries) extended
  by four forms, which `query` accepts as well
  ([Q48](#q48-the-slot-subject-grammar)):

  | Slot | Subject | Example |
  | --- | --- | --- |
  | a declaration with an entity atom: a `type`, an `interface`, a `fn`, a `proc`, a module value, a member, a case, an associated type | its canonical atom | `@gate.tally.count`, `@app.model.Shape.circle` |
  | a test | its selector | `@tests.main::"counts"` |
  | an import | its module's atom, `::`, and its local name | `@app.math::str` |
  | an `impl` block | its owner's atom, `#impl(`, its target as the [anchor](../../../spec/02-type-system.md#declared-types) spells it, `)`; a member or a choice of the block follows with `.` | `@app.model.User#impl(Printable)`, `@app.model.User#impl(Printable).render` |
  | a module | its atom, whether or not its file exists | `@gate.util` |
  | a section of a declaration | the declaration's subject, `#`, and the section's keyword | `@gate.tally.count#do`, `@gate.main.main#performs`, `@app.config.limit#be` |
  | the project file of a local package, or one of its records, lists, or entries | `project.vibon` (the root's) or the file's workspace path, then `#` and a path of field names, with a key in brackets after a list keyed by `name` or a dict | `project.vibon#targets[@gate].effects`, `project.vibon#targets[@gate].grants[@notes.reader]`, `gate-pure/project.vibon#dependencies` |

  A section slot exists for every section the construct admits
  ([01 Grammar](../../../spec/01-source-language.md#grammar)), written or
  not: `replace` on an absent optional section writes it, `remove` deletes
  it, and `replace` on a required section rewrites it. A position subject
  is not a slot: positions are for reading.

  **Operations.** Three written operations, three derived ones, and the
  plan that holds several:

  | Command | Operation | `TEXT` |
  | --- | --- | --- |
  | `edit replace SUBJECT TEXT [--write]` | the node at the slot is replaced | the new source text of the node alone: a whole declaration (`fn … endfn`, `use … enduse`); a section's operand after its keyword (`{n: I32}`, `n: I64`, `Ordered.greater(n 0i32)`, the statements of a body, `@public`, `"""…"""`); a module's whole text; a VIBON value for a data slot |
  | `edit insert SUBJECT TEXT [--write]` | one or more items are appended to a container: a module (created, with its directories, when its file does not exist), a `type`, an `interface`, an `impl`, a project list or dict | the items as they are written inside the container; a `use` goes into the import block in sorted position; every other item at the end of its group |
  | `edit remove SUBJECT [--write]` | the node at the slot is removed: a declaration, an import, a test, an `impl`, a member, a case, an optional section, a module and its file, a project entry | none |
  | `edit rename SUBJECT NEWNAME [--write]` | the tool finds every token resolution binds to the identity and renames it ([Q19](#q19-what-edit-rename-may-rename-and-what-it-reports)) | none; the agent could not write this plan, since the references are the tool's to find |
  | `edit imports PATH [--write]` | the tool sorts a module's imports and removes the unused ones ([Q20](#q20-what-edit-imports-does)) | none |
  | `edit fix SUBJECT [--write]` | the tool applies the one safe fix at the subject ([Q21](#q21-which-codes-gain-a-safe-fix)) | none |
  | `edit plan OPERATIONS [--write]` | several operations checked and applied as a unit, because a change of a signature and of its call sites has no well-typed intermediate state | `OPERATIONS` is one VIBON list of operation records, `{kind: @replace subject: Str text: Str}`, `{kind: @insert subject: Str text: Str}`, `{kind: @remove subject: Str}`, `{kind: @rename subject: Str name: Str}`, `{kind: @imports path: Str}`, `{kind: @fix subject: Str}`; every subject is resolved against the capture |

  `TEXT` and `OPERATIONS` are one canonical VIBON value each, as `DATA` is
  for `project add`. Each single-operation command is the one-element plan,
  so the engine has one entry. `edit body` is not a command: the section
  slot `#do` is the body edit at the same token cost, and the general
  mechanism is strictly more general.

  **Well-formed by construction.** New text is parsed as exactly the kind
  of node its slot holds, and the parse must consume the whole text: a
  body text that holds a closer, a section keyword, or a second
  declaration, a section operand that is not one operand, a declaration
  text that is not one declaration, a data value that is not one value, is
  invalid input. The engine then places the node where the grammar
  requires it (a `use` first, a section at most once and in canonical
  order, `do` last), so no edit produces a document the reader rejects;
  the staged snapshot is formatted and checked, never repaired. An
  operation that is ill-formed is invalid input: a slot that does not
  exist, a required section removed, an insert into something that is not
  a container, a section a construct does not admit, a subject in `@std`
  or under `dep/` ([Q17](#q17-what-edit-may-write-and-what-confines-it)).

  **Honest about the rest.** A plan whose result the checker rejects is
  still a valid plan: the agent may be half way through a larger change,
  and a structure editor owes meaning to every edit state, well typed or
  not (Hazel's edit calculi). With `--write` it is written, the result
  carries `applied: true` and every resulting diagnostic, and the command
  result is the check's verdict ([Q45](#q45-writing-a-plan-the-checker-rejects),
  [Q50](#q50-the-result-of-a-written-plan-with-errors)). Nothing is hidden.

  **The report is the tool's.** Every plan states, computed by the engine
  from the snapshot before and the staged snapshot after, never from the
  agent's description: each declaration whose nominal identity, claim, or
  witness changes; each effect row and each admission ceiling that grows
  or shrinks; each approval the result would void and why; each document
  created, changed, or removed; and the resulting diagnostics
  ([Q19](#q19-what-edit-rename-may-rename-and-what-it-reports),
  [Q49](#q49-the-shape-of-the-report)). No write happens before the report
  is computed, the preview and the applied result carry the same report,
  and over MCP a write needs the plan returned earlier. The agent's own
  account of a change is never the record.

  **Token cost.** For each operation, the exact command line an agent
  writes for a realistic change of the gate program and what it restates:

  | Change | Command | Restated |
  | --- | --- | --- |
  | a body repair | `vibra --format json edit replace @gate.tally.count#do "return I32.add(total 1i32)"` | the new body alone |
  | a result type | `vibra --format json edit replace @gate.tally.count#returns "count: I64"` | the one section |
  | a signature and its call sites | `vibra --format json edit plan '[{kind: @replace subject: "@gate.tally.count#takes" text: "{lines: List(Str) start: I64}"} {kind: @replace subject: "@gate.main.main#do" text: "…"}]'` | the two sections that change |
  | a wider ceiling | `vibra --format json edit replace @gate.main.main#performs "{EnvReadArgs DirList DirReadText DirWriteText StdoutText}"` | the row |
  | a target's admission ceiling | `vibra --format json edit insert "project.vibon#targets[@gate].effects" "@std.fs.DirWriteText"` | the one entry |
  | a contract | `vibra --format json edit replace @gate.tally.count#requires "Ordered.greaterOrEqual(start 0i64)"` | the predicate |
  | a new declaration | `vibra --format json edit insert @gate.tally "fn clamp takes {n: I64} returns m: I64 do … endfn"` | the declaration |
  | a new module | `vibra --format json edit insert @gate.util "use @std.str enduse fn … endfn"` | the module's text |
  | a removal | `vibra --format json edit remove @gate.tally.old` | nothing |
  | a rename | `vibra --format json edit rename @gate.tally.count tally` | the new name |

  A unified diff restates three lines of context on each side of every
  hunk, must get line numbers and context bytes exactly right, and nothing
  checks that a hunk is one node. A slot edit restates the node and
  nothing else, and the formatter lays it out.
- **Depends.** Steps 02, 07, 09, 15, 17, 23, 37, 40. Rows `V2-TOOL-edit-*`
  of step 15, `ATK-edit-slot-*`, `ATK-edit-plan-overlap-refused`.

### Q2. Canonical source text

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity),
  [01 Canonical format](../../../spec/01-source-language.md#canonical-format).
- **Question.** A claim records "the canonical source text" of a default
  and of a guard, and a witness "the canonical source text of the whole
  declaration". The witness vector writes
  `proc main returns code: ExitCode do return ExitCode(0u8) endproc` on one
  line, while the formatter lays a `proc` out over several lines. Which text
  is canonical?
- **Program.** The vector's `proc main`, written with a comment, a doc
  string, and the sections on separate lines.
- **Ruling (Hannah).** The canonical source text of a node is the
  formatter's token sequence for that node, with every comment dropped and
  the layout between tokens replaced by one rule: one space between two
  adjacent tokens, except none after an opener `(`, `[`, `{`, none before a
  closer `)`, `]`, `}`, none before `:` and one after it, and none between a
  postfix operand and its application `(` or its `.`, so that
  `code: ExitCode`, `ExitCode(0u8)`, `f(g(x) y)`, and `user.name` read as
  written. Every token keeps the spelling the formatter gives it, a doc
  string and a string literal included, so a line ending inside a string or
  a doc string is data and stays; the text has no line ending outside a
  token. The text ends at the node's closer. The identity therefore
  promises exactly the equivalences of this normal form, no more
  ([Q6](#q6-what-each-hash-survives)).
- **Depends.** Steps 05, 06, 11. Rows `V2-TOOL-claim-comment-same`,
  `V2-TOOL-claim-layout-same`, `V2-TOOL-claim-vector`,
  `ATK-witness-vector-framing`, and every row of step 05.

## Identity

### Q3. What a claim contains for each kind of declaration

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity),
  [06 Open signatures](../../../spec/06-runtime.md#open-signatures).
- **Question.** The `@claim.v2` record has one optional `signature`, a
  `defaults` dict, `guards`, `implementations`, and `targets`. Which fields
  a `type` with a `where`, an `interface`, an `impl` member, a module value,
  a `case`, and a `test` fill is not stated, nor whether an inferred or
  default part is in it: an omitted `performs` is the empty row, an omitted
  `representation` is the declaration's visibility, an omitted `given`
  is the bound `Any`.
- **Program.** `type Positive of I32 where Ordered.greater(value 0i32)
  visibility @public impl Equatable … endtype`; `interface AuditLog`;
  `test "t" takes {w: TestWorld} performs {TestWorld}`.
- **Ruling (integrator).** Fill by kind, every omitted part written as the
  value it stands for, so two spellings of one documented default hash
  alike:
  - `fn`, `proc`, member `fn` and `proc`: `signature` (the signature record
    with the row, empty when omitted, and the receiver slot), `defaults`,
    `guards` (`@requires`, `@ensures`), no `representation`.
  - `type`: `representation` (the resolved visibility), `signature` (its
    binders and the representation type as `typeInfo`), `guards` (the
    `@where` rows), `implementations` (every nested `impl`, sorted), empty
    `defaults`, and `members` with one entry per case and per member
    callable ([Q41](#q41-members-in-a-claim)), so adding, removing, or
    renaming a member or a case changes the type's claim.
  - `case`: `signature` whose `typeInfo` is the record of its fields, or
    the empty tuple for a fieldless case.
  - `interface`: its claim is its contract: `signature` holds its binders
    with their bounds and, as `typeInfo`, the interface's own type, so a
    changed bound changes the claim; `kind` tells an operation interface
    from a plain one; and the shape of every required member and
    associated type is in `members` ([Q41](#q41-members-in-a-claim)), so
    adding a member or an associated type changes the interface's claim.
    Each member keeps a claim of its own, so a member's claim stays
    queryable; a default member's body is in witnesses only.
  - associated type: `signature` absent; `kind`, `access`.
  - module value: `signature` with `binders: []` and the written type.
  - `test`: `kind: @test`, `signature` with `Fn({} Void)` or
    `Fn({TestWorld} Void)` and the written row as `effects`, no guards.
  - the entry of a target: `targets` with one fact per target; every other
    declaration writes `targets: []`.
  A `doc` string is in no claim: the chapter's list of what a claim covers
  names signatures, defaults, anchors, representations, guards,
  implementations, and bindings, and documentation is none of them. The
  order of `given` bounds is in a claim: the signature record lists binders
  "in written order" and binder references index that list. Nothing
  inferred by the checker enters a claim: a claim is the public contract as
  written, resolved to identities. The theory is content addressing of the
  interface, not of the implementation.
- **Depends.** Step 06. Rows `V2-TOOL-claim-kind-*`,
  `V2-TOOL-claim-omitted-row-equals-empty`,
  `V2-TOOL-claim-omitted-representation`,
  `V2-TOOL-claim-interface-bound-changes`,
  `V2-TOOL-claim-interface-member-added`,
  `V2-TOOL-claim-interface-associated-added`,
  `V2-TOOL-claim-interface-default-body-same`,
  `V2-TOOL-claim-type-member-added`, `V2-TOOL-claim-type-case-added`,
  `V2-TOOL-claim-type-member-body-same`.

### Q4. What a witness covers and when a member is hashed twice

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity).
- **Question.** A witness member's `body` is "the canonical source text of
  the whole declaration". A `type` declaration's text holds its members
  and `impl` blocks, each of which is a declaration with a witness of its
  own. Is a member's body in two witnesses, and does a member edit change
  the type's witness?
- **Program.** `type Box of {n: I32} fn twice takes {self: Self} returns r:
  I32 do … endfn endtype`, then an edit of `twice`'s body.
- **Ruling (integrator).** Yes on both counts, by the sentence as written:
  a declaration's text is its whole form, members included, so an edit of
  a member body changes the member's witness and the owner's. The owner
  resolves to nothing through its members' bodies unless its own text does,
  so `dependencies` lists only what the hashed text resolves to, which for
  an owner includes its members' references. No exception is added: one
  rule, "the whole declaration".
- **Depends.** Step 11. Rows `V2-TOOL-witness-member-edit-changes-owner`,
  `V2-TOOL-witness-member-own-group`.

### Q5. Which references make a witness dependency

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  ("A dependency is pinned by its witness, so a change to the body of
  anything a declaration resolves to, however far, changes the
  declaration's witness"),
  [04 The standard library](../../../spec/04-programs-and-packages.md#the-standard-library).
- **Question.** A dependency is "one per declaration outside the group that
  a member's body resolves to". The resolver's references bind a written
  path to a declaration. A call through an interface resolves, in source,
  to the interface's member, while the checker selects an implementation's
  member, an instantiated default member, or a conformance a bound relies
  on. Does the selected body count as something the caller resolves to?
- **Program.** `fn f takes {s: Str} returns n: U64 do return Str.length(s)
  endfn`; `fn show(T) takes {x: T} given {T: Display} returns t: Str do
  return Display.render(x) endfn` applied at `I32`.
- **Ruling (integrator).** The witness graph has two kinds of edge, and
  both count. First, every reference the hashed text contains that
  resolution binds to a declaration, in the signature, the guards, and the
  body, to a local declaration, a dependency package, or `@std` alike.
  Second, every **checked edge**: a choice the checker makes that the
  source does not spell, exported by the checker's facts
  (step [10](steps/10-semantic-facts.md)) as a list of `{from, to, kind}`
  with `kind` one of `@implementationMember` (the member of the `impl` a
  call through an interface selects, a destination dispatch included),
  `@defaultMember` (a default member instantiated for a receiver),
  `@conformance` (the `impl` a bound of the caller's signature relies on),
  and `@generatedMember` (a member the checker supplies without source).
  The group is the strongly connected component of the union of the two
  edge sets, found by an iterative algorithm, so a cycle closed only by a
  checked edge is one group, and a change to a selected body changes the
  caller's witness. A library change therefore changes the witness of
  everything that names or selects the library, as "however far" implies.
  No set of declarations is exempt. The approval pins the toolchain
  separately only because a toolchain change may change a witness without
  changing any project byte.
- **Depends.** Steps 10, 11. Rows `V2-TOOL-witness-std-reference`,
  `V2-TOOL-witness-dependency-package`,
  `V2-TOOL-witness-signature-reference`,
  `V2-TOOL-witness-selected-body-changes-caller`,
  `V2-TOOL-witness-default-member-edge`,
  `V2-TOOL-witness-conformance-edge`,
  `V2-TOOL-witness-checked-edge-cycle`.

### Q6. What each hash survives

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity),
  [02 Declared types](../../../spec/02-type-system.md#declared-types).
- **Question.** The chapters say what an anchor, a claim, and a witness
  cover. They do not list, in one place, what each survives: formatting, a
  comment, a rename, a move between modules, a change in a dependency, a
  change in the standard library, a change of toolchain, a change of line
  endings, a change of the file's absolute path or of the platform, two
  spellings of one literal.
- **Program.** One module, hashed after each change.
- **Ruling (Hannah).** A hash of a normal form identifies programs up to
  the congruence the normal form decides. It must be sound (equal identity,
  equal meaning) and cannot be complete, so the contract promises exactly
  the equivalences of the normal form of [Q2](#q2-canonical-source-text)
  and no other: comments, layout between tokens, and whatever the canonical
  formatter rewrites. Every other difference of spelling may change a
  witness, and the table says so with a row each; a claim additionally
  writes documented defaults as their values
  ([Q3](#q3-what-a-claim-contains-for-each-kind-of-declaration)). An empty
  `takes {}`, `labelled {}`, `given {}`, or `performs {}` is removed by the
  formatter ([01 Grammar](../../../spec/01-source-language.md#grammar)), so
  it is layout and changes no identity; a `representation` equal to the
  visibility is kept by the formatter, so it changes a witness.

  | Change | Anchor | Claim | Witness | Workspace revision |
  | --- | --- | --- | --- | --- |
  | a comment; layout between tokens; a line ending between tokens | same | same | same | changes (exact bytes, by design) |
  | a body edit | same | same | changes, and every dependent's | changes |
  | a signature, bound, default, guard, representation, or `impl` choice | same | changes | changes | changes |
  | an escape against the character it denotes, in a string or character literal | same | changes where the literal is in a default or a guard | changes | changes |
  | a line ending inside a string or a doc string | same | changes where the literal is in a default or a guard | changes | changes |
  | an empty `takes {}`, `labelled {}`, `given {}`, or `performs {}` against the omitted section | same | same | same (the formatter removes the section) | changes |
  | an explicit `representation` equal to the visibility against the omitted section | same | same (the default is written as its value) | changes (the formatter keeps the section) | changes |
  | the indentation of a doc string, with equal processed text | same | same (no claim holds a doc string) | changes | changes |
  | the order of `given` bounds | same | changes | changes | changes |
  | a member or a case added to a type, or an abstract member or associated type added to an interface | same | changes (the owner's) | changes (the owner's text) | changes |
  | a rename or a move to another module | changes, and every member's | changes, and every claim whose signature names it | changes, and every dependent's | changes |
  | a binding or policy of a target the declaration enters | same | changes (the entry's) | same | changes |
  | a change in a declaration it resolves to or selects, in a dependency or in `@std` | same | same unless a named type's anchor changed | changes | changes |
  | the toolchain | same | same | same unless a library declaration's text changed | changes (the `toolchain` record) |
  | the absolute path of the checkout, the platform, the build directory of the toolchain | same | same | same | same |

- **Depends.** Steps 06, 11, 12. Rows `ATK-identity-path-independent`,
  `ATK-identity-crlf-same-claim`, `V2-TOOL-claim-rename-changes`,
  `V2-TOOL-witness-dependency-change`, `V2-TOOL-revision-crlf-differs`,
  `V2-TOOL-witness-escape-differs`, `V2-TOOL-witness-string-line-ending`,
  `V2-TOOL-witness-empty-section-same`,
  `V2-TOOL-witness-representation-explicit-differs`,
  `V2-TOOL-witness-doc-indentation-differs`,
  `V2-TOOL-claim-given-order-changes`.

## Approvals and pinned evidence

### Q7. The approval document and who writes it

- **Anchor.** [05 One workspace engine](../../../spec/05-tooling.md#one-workspace-engine) ("Formats"),
  [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity) (the last paragraphs),
  [M3 README](README.md) "Protected evidence".
- **Question.** Approval documents are "canonical `.vibon` data" and a
  revision has `approval` records, but no chapter gives the document a
  schema, a place in the tree, a writer, or a reader. The command surface
  has no command that creates one.
- **Document.** None exists.
- **Ruling (Hannah).** One `@approval.v2` record per approved target, at
  `approvals/<target>.vibon` under the project root, with these fields in
  this order: `format`; `target` (atom); `entry` (`Str`, the entry's
  declaration identity); `claim` (`Str`, the entry's claim identity, which
  covers its signature, row, and every binding and policy through the
  target facts); `bindings` (list of `{leaf: Atom recipe: Str}` sorted by
  leaf, the recipe identities, repeated here so a changed binding is
  reported at its recipe); `files` (list of `{sourceId: Str digest: Str}`
  sorted by `sourceId`, `digest` the SHA-256 of the file's exact bytes, one
  per file the snapshot captures **except the modules of the project's own
  targets**: every module of `@tests`, the project file, the lock when one
  exists, and every file of every dependency, its project file and its
  modules); `selection` (list of `Str` test selectors sorted by UTF-8
  bytes, the acceptance selection); `toolchain` (`Str`, the SHA-256 of the
  canonical bytes of the `@toolchain.v2` record). The pinned evidence is
  one general rule: everything a run relies on that is not the code under
  repair is pinned, and the code under repair is exactly the modules of the
  project's own targets. The document's identity is `sha256:` and the
  SHA-256 of its canonical bytes, which are the file's bytes, so a person
  computes it with any hashing tool
  ([Q40](#q40-the-approval-pin-and---expect-approval)). The writer is the
  command of [Q8](#q8-the-command-that-presents-authority); the reader is
  `check`, which captures the entries of `approvals/` whose name ends
  `.vibon` and does not begin with `.` as `approval` revision records and
  validates each against the snapshot; a `.vibon` name that is no target of
  the project is a fault, and every other entry is ignored. `approve
  --write` creates `approvals/` when it is absent, through the held root
  ([Q7b](#q7b-who-creates-approvals)). No signature or user identity is
  recorded in this release: the approver is whoever may write the tree,
  version control is the record of who did, and the pin of Q40 is what an
  approved run checks against. A document with an unknown field or a wrong
  shape is rejected under the schema rules.
- **Depends.** Steps 12, 16, 18. Rows `V2-GRANT-approval-decode-*`,
  `V2-GRANT-approval-current`, `V2-GRANT-approval-stale-project-file`,
  `V2-GRANT-approval-stale-dependency`,
  `ATK-approval-no-signature-is-data`,
  `ATK-approve-write-creates-directory-once`.

### Q7b. Who creates `approvals/`

- **Anchor.** [Q7](#q7-the-approval-document-and-who-writes-it);
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies) rule 4.
- **Question.** The approval's destination is a directory no project
  starts with. Who creates it?
- **Ruling (Hannah).** `approve --write` creates `approvals/` when it is
  absent, as one directory directly under the held root, before the
  publication's journal exists ([Q15](#q15-an-edit-over-several-documents)),
  and never creates anything else. A directory is not a document: its
  creation changes no snapshot, and a crash that leaves it empty leaves a
  tree every command reads as before.
- **Depends.** Step 18. Rows `ATK-approve-write-creates-directory-once`,
  `ATK-approve-write-through-publisher`.

### Q8. The command that presents authority

- **Anchor.** [03 Target admission](../../../spec/03-effects.md#target-admission),
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies) ("Two limits of this design"),
  [07 Required coverage](../../../spec/07-diagnostics-and-conformance.md#required-coverage) 11,
  [M2 exit](../m2/exit.md#what-stays-unavailable) F8.
- **Question.** A target's authority "MUST be presentable in plain terms
  from the project file alone", two design limits "MUST appear in what a
  user is shown when approving a target", and coverage 11 asks that they
  be "shown at approval". No command of the surface shows them.
- **Command.** None exists.
- **Ruling (Hannah).** Add `vibra [GLOBAL...] approve TARGET [--write]` to
  the surface, between `run` and `eval`. Without `--write` it presents: the
  entry and its claim; for each leaf, in startup order, the interface, the
  provider, the resource as written, the startup read it needs (the
  `source` leaf), the normalized policy as a list of rules in plain terms
  and its hash, the limits, and `after`; the two design limits as the atoms
  `@authorityFollowsOpenedDirectory` and `@hardLinkReplaceDenied` with
  their sentences; and the state of the existing approval (`@none`,
  `@current`, or `@stale` with what changed) with its identity. With
  `--write`, after a check in which every error but the approval
  diagnostics of this target refuses, it writes the approval document of
  [Q7](#q7-the-approval-document-and-who-writes-it) through the publisher,
  to the one destination derived from the target's name. Creating or
  replacing an approval is its own operation: it is never implied by a
  plan's `--write`, and over MCP, in a later milestone, it is its own
  permission, never implied by `--allow-write`. The command acquires
  nothing and creates no grant: the payload is data about recipes, as a
  grant projection is. The payload is `{target, entry, claim, bindings,
  designLimits, approval, written, path}`. The human format prints the same
  facts as text whose wording is not a contract. Capability presentation is
  the theory: an approval names exactly the authority it grants, and the
  presentation is computed from the same `BindingPlan` admission reads.
- **Depends.** Steps 16, 18. Rows `ATK-approve-*`.

### Q9. The code of a void approval

- **Anchor.** [07 Diagnostics are a language surface](../../../spec/07-diagnostics-and-conformance.md#diagnostics-are-a-language-surface),
  [07 Contract, effect and authority diagnostics](../../../spec/07-diagnostics-and-conformance.md#contract-effect-and-authority-diagnostics).
- **Question.** An approval "is void when the test, the policy, or the
  claim changes". The registry has `@grant.invalidBinding` for "a missing,
  extra, ill-typed, or unapproved grant binding", which covers a changed
  policy, and `@tool.stalePlan` for a plan whose revision no longer
  matches. No code names an approval whose pinned files, claim, or
  toolchain changed, or an approval that is not the one a caller expected.
- **Document.** An approval whose `files` digest differs from a module's
  bytes.
- **Ruling (Hannah).** Add `@project.staleApproval` (`@error`, fix
  capability `@none`), beside `@project.staleLock`: "an approval whose
  entry claim, pinned files, selection, or toolchain no longer match the
  snapshot, or an approval that is not the one the caller expected:
  missing, replaced, or void under `--expect-approval`", primary span the
  approval's `format` field when the document exists, else no location;
  related to the changed field of the approval and, for a pinned file,
  offset 0 of that file. A changed binding is reported once, as
  `@grant.invalidBinding` at the recipe ("unapproved"), and the claim
  mismatch and the project file's changed digest it also causes are not
  reported again. Check reports both codes, so `test`, `run`, and every
  edit inherit the report.
- **Depends.** Steps 12, 16, 18, 21, 38. Rows `V2-GRANT-approval-stale-*`,
  `V2-GRANT-approval-unapproved-binding`, `V2-GRANT-approval-one-fault`,
  `ATK-approval-expected-*`.

### Q10. What an approval refuses

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("No fix or format may alter a protected claim, test, or policy outside
  its approval workflow"), [07 Runtime and tool failures](../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures),
  [Q40](#q40-the-approval-pin-and---expect-approval).
- **Question.** The sentence of 05 can be read as "the tool refuses to
  change what an approval pins while the approval is in force". Under that
  reading an approval lying in the tree stops an agent from doing its job,
  while Q40 says an approval in the tree proves nothing by itself. The only
  code for a denied tool action is `@tool.actionDenied`, whose row says "an
  MCP or tool action the server's permissions deny".
- **Command.** `vibra --format json edit replace @tests.helpers.setup#do
  TEXT --write`, with and without `--expect-approval`.
- **Ruling (Hannah, as the plan reads it).** An approval refuses nothing by
  itself; a pin does. Without `--expect-approval`, an edit that changes the
  entry's claim, a binding or policy, or a pinned file is an ordinary edit:
  its plan states, before anything is written, which approvals the result
  voids and why (`voids`, [Q49](#q49-the-shape-of-the-report)); the
  applied result repeats it; afterwards the approval is stale and every
  command says so (`@project.staleApproval`) until a person approves again.
  With `--expect-approval D`, a command whose result would void `D` is
  refused with nothing written: `@tool.actionDenied`, no location, related
  to the first voiding cause in the order of
  [Q9](#q9-the-code-of-a-void-approval) (the pinned file at offset 0, the
  entry, or the recipe), the plan returned with `applied: false`, result
  `@command.diagnostics`; and a command that starts with `D` missing,
  replaced, or void is refused as Q40 says. The pin is the person's
  boundary, kept outside the tree. The registry row of `@tool.actionDenied`
  widens to "an MCP or tool action the server's permissions, or an approval
  the caller pinned, deny". `fmt --write` and `lint --write` on a pinned
  file are the same: without a pin they write and void, with a pin they
  are refused. The sentence of 05 is restated in the
  [specification batch](spec-batch.md): an edit may change a pinned test,
  a claim, or a policy; its plan states which approvals the result voids;
  under a pin an edit whose result would void the pinned approval fails
  with nothing written.
- **Depends.** Steps 15, 17, 28, 29, 30, 32. Rows
  `V2-TOOL-edit-replace-test-voids-approval`,
  `V2-TOOL-edit-rename-into-tests-voids`,
  `ATK-edit-apply-pinned-approval-denied`,
  `ATK-edit-apply-unpinned-approval-voided`,
  `ATK-fmt-write-pinned-denied`, `ATK-fmt-write-unpinned-voids`.

### Q11. Whether `run` and `test` need an approval

- **Anchor.** [03 Target admission](../../../spec/03-effects.md#target-admission),
  [M3 README](README.md) exit evidence.
- **Question.** The exit asks that a changed claim "under an old approval"
  be rejected. Nothing says a target must have an approval to run or test.
- **Command.** `vibra run` on a project with no `approvals/` directory.
- **Ruling (integrator).** An approval is optional. With none, and without
  `--expect-approval`, `run` and `test` behave as in M2. With one, the
  rules of [Q9](#q9-the-code-of-a-void-approval) report its state in every
  command. With `--expect-approval`
  ([Q40](#q40-the-approval-pin-and---expect-approval)) the named approval
  must be in force. Requiring one everywhere would make every M2 case
  stale.
- **Depends.** Step 12. Rows `V2-GRANT-approval-absent-runs`,
  `V2-GRANT-approval-body-edit-current`,
  `ATK-approval-expected-absent-without-option`.

## Edit plans

### Q12. The document revision of a plan

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [07 Diagnostic documents and spans](../../../spec/07-diagnostics-and-conformance.md#diagnostic-documents-and-spans) (`fixes[].expectedRevision`).
- **Question.** A plan's `documents` list `{path, revision}` and a fix has
  an `expectedRevision`. Neither chapter defines a document revision.
- **Document.** A plan over `src/app/main.vib`.
- **Ruling (integrator).** A document revision is `sha256:` and the SHA-256
  of the document's exact bytes, the same preimage a `source` revision
  record contributes, so a plan's documents are verified by the bytes the
  snapshot holds and the formula needs no new domain tag. A document the
  plan creates has no revision, and its record says `change: @created`
  ([Q49](#q49-the-shape-of-the-report)). The workspace revision stays the
  identity of the whole snapshot.
- **Depends.** Steps 09, 17. Rows `V2-TOOL-edit-plan-document-revision`,
  `ATK-edit-apply-stale-document`.

### Q13. The expected syntax identity and the source fingerprint of an edit

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans).
- **Question.** An edit has "the expected syntax identity, and a source
  fingerprint". Neither is defined.
- **Ruling (integrator).** `syntaxIdentity` is the `nodeId` of the replaced
  node, `<sourceId>#<start>-<end>`, with its `syntaxKind` atom, as the
  position query spells them; `fingerprint` is `sha256:` and the SHA-256 of
  the replaced bytes. An edit that creates a document has the identity
  `<sourceId>#0-0` and the fingerprint of the empty byte string. Applying
  checks both against the recaptured document, so a plan computed against
  one revision never edits another's bytes.
- **Depends.** Step 09. Rows `V2-TOOL-edit-plan-fields`,
  `ATK-edit-apply-fingerprint-mismatch`.

### Q14. A stale edit on the command line

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [v0.0.2 release gate](../README.md#release-gate), step 3.
- **Question.** Over MCP a write "needs a plan returned earlier", so a
  stale plan is natural. On the command line a mutating command previews
  and applies in one run, so the agent of the release gate cannot produce
  the "stale edit" the gate asks it to show rejected.
- **Command.** `vibra --format json edit replace @gate.tally.count#do TEXT
  --write` after another file changed.
- **Ruling (integrator, provisional; Hannah has not answered).** Add one
  option to every mutating command: `--expect-revision DIGEST`, the
  workspace revision the caller planned against. Without it `--write`
  applies to the current snapshot. With it, a different revision is
  `@tool.stalePlan` with nothing written, `applied: false`, and the plan
  the caller would have got. Independently of the option, the publisher
  validates the whole read set at the commit point
  ([Q17](#q17-what-edit-may-write-and-what-confines-it)). The repair
  scenario's registration requires the option of the runner, and the
  grader checks that the applied command carried the revision of the
  preview. This is optimistic concurrency: the caller states the version it
  read, and the writer refuses on a mismatch. The alternative is to require
  the option on every `--write`, which makes every write a two-command
  exchange.
- **Depends.** Steps 02, 17, 38, 40. Rows `ATK-edit-apply-stale-document`,
  `ATK-edit-apply-expect-revision`, and the row "expect-revision parsed"
  of step 02.

### Q15. An edit over several documents

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("publish all files, or none"; "A backend that cannot write several
  files atomically MUST refuse before writing"; "An interrupted
  application is never reported as applied").
- **Question.** No platform the toolchain runs on offers a multi-file
  commit: no documented API makes two replacements visible in one step. A
  rename of a public declaration, a signature change with its call sites,
  and a `lint` over a project each touch several documents. Is such a plan
  refused, or applied document by document?
- **Command.** `edit rename @app.model.User Person --write` with references
  in two other modules.
- **Ruling (Hannah).** Applied, through a **journal** that finishes the job
  after a crash. The design, whose every part the
  [architecture](architecture.md#3-the-edit-path-on-real-files) states and
  defends:
  1. Every new content is written and flushed under its reserved name,
     `.<leaf>.vibra-publish` in the destination's directory, before the
     journal exists; a directory a created module needs is created first,
     through the held root.
  2. The journal, `.vibra-journal.vibon` at the workspace root, one
     `@editJournal.v2` record, is created exclusively and flushed after
     the last reserved file and before the first move. It records the
     plan's `workspaceRevision`, the expected `resultingRevision`, and one
     move per destination: `{path, reserved, kind, before, after}` with
     `kind` one of `@replace`, `@create`, `@remove`, `before` the digest
     of the destination's bytes (absent for a create) and `after` the
     digest of the reserved file's bytes (absent for a remove).
  3. The moves run in path order: a rename of the reserved file over the
     destination with replace and POSIX semantics, or a removal of the
     destination. Then the journal is removed, then the lock.
  4. A crash at any point leaves either nothing changed (no journal: the
     destinations are untouched, at most reserved files and empty
     directories remain) or a journal from which the remaining moves are
     completed: **roll forward**, by `edit recover --write`
     ([Q47](#q47-the-recovery-command)).
  5. **No vibra command reads through a pending journal.** Every command
     that would take a snapshot looks for the journal first; one that finds
     it takes no snapshot and answers `@command.operationalFailure` with
     `@project.pendingPublication` ([Q46](#q46-the-code-of-a-pending-journal))
     at the journal's `format` field, `workspaceRevision: null`, and the
     human format names `edit recover --write`. A read-only command writes
     nothing, so it does not recover.
  6. Another program, an editor or version control, can observe the tree
     between two moves. That is a stated limit, written in the architecture
     and repeated in the exit record, not something the tool hides.
  7. One mechanism serves one document and several: a one-document plan
     and `fmt --write` go through the same journal, which costs them one
     created and one removed file and buys one code path and one set of
     attack rows ([Q51](#q51-one-journal-for-one-document)).
  The sentences of 05 are restated in the
  [specification batch](spec-batch.md) as what is actually promised:
  all-or-nothing with respect to every vibra command and across a crash,
  with the limit of item 6; and "a backend that cannot replace a document
  by one rename, or cannot create a file exclusively, refuses before
  writing".
- **Depends.** Steps 03, 04, 17, 28, 32. Rows `ATK-publish-*`,
  `ATK-journal-*`, `ATK-edit-apply-several-documents`,
  `ATK-recover-*`, `V2-TOOL-edit-rename-several-documents`.

### Q16. `--write` on Linux and macOS

- **Anchor.** [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies) rule 6,
  [04 Startup order](../../../spec/04-programs-and-packages.md#startup-order)
  ("In this release `@host.fs.directory` has a driver on Windows only"),
  [M2 architecture](../m2/architecture.md#3-fake-and-real-drivers).
- **Question.** The engine writes through the held workspace directory
  with the real-name and no-link guarantees of `vibra-fs-scope`, which has
  a Windows implementation only. What does `--write` do elsewhere?
- **Ruling (Hannah).** `vibra-fs-scope` gets its Linux and macOS
  implementation in M3 (step [04](steps/04-posix-adapter.md)): a held
  directory descriptor, name-at-a-time traversal with `openat` and
  `O_NOFOLLOW`, the real name of every opened component read back from its
  parent's entries, exclusive creation with `O_CREAT | O_EXCL`, `fsync` of
  the file and of its directory (`F_FULLFSYNC` on macOS), `renameat` over
  the destination, `unlinkat`, a remote volume and a mount crossing
  refused. `--write` therefore works on the three platforms, and the
  adapter also serves M2's directory leaves: a target with a directory leaf
  stops being unavailable off Windows, and M2's attack rows that print
  `NOT RUN` there run. Where the platforms differ (a read-only destination,
  the aliases a volume has, what durability each call promises) the
  difference is recorded in the crate's documentation, in the architecture,
  and in the exit record, and no row passes by assuming the other
  platform's behaviour. Builders work on Windows; the pull request's
  checks on `ubuntu-latest` and `macos-latest` validate the adapter.
- **Depends.** Steps 03, 04, 17. Rows `ATK-posix-*`, every `ATK-publish-*`
  and `ATK-edit-apply-*` on the three platforms, the M2 rows `ATK-fs-*`
  and `ATK-run-*` on Linux and macOS.

### Q17. What `edit` may write, and what confines it

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("Edits reach local modules and never vendored dependencies"; "A plan
  that is stale … fails with nothing written"),
  [05 MCP server](../../../spec/05-tooling.md#mcp-server) (paths confined).
- **Question.** A `@path` dependency lies beneath the workspace root and is
  not vendored. May an edit reach it? Through which path check are writes
  confined, given that discovery follows no link below a root? And against
  which writers is a plan's revision check sound?
- **Ruling (integrator, Hannah on the first rule through Q44).** Three
  rules. **What.** Source publication admits as a destination a module of a
  local unit (a target of the root project, `@tests`, or the library target
  of a `@path` dependency beneath the root), a module that does not exist
  yet under such a unit's root, and the project file of a local package
  ([Q44](#q44-the-project-file-and-path-dependencies-under-the-tool)),
  decided from the unit list of the snapshot captured at the commit point,
  never from the plan's path. A vendored tree under `dep/`, the lock,
  anything under `approvals/`, and `@std` are never destinations: a
  vendored tree's identity is the lock's content hash, so writing into it
  would make the tree misstate what it is, which is the one thing the
  principle forbids; the lock is `project sync`'s; an approval is written by
  its own entry point to the one destination its target's name derives. A
  subject in `@std` or under `dep/` is invalid input. **How.** The publisher
  opens the workspace root once as a held directory and reaches every
  destination's directory from it one real name at a time through the
  scoped adapter, so a link anywhere on the path, a component whose real
  name differs, or a path with a `..` is refused before any write; it
  creates, writes, and renames only under the reserved name of
  [Q15](#q15-an-edit-over-several-documents), removes only a reserved file,
  a destination the plan removes, the journal, and the lock, and creates a
  directory only for a module or an `approvals/` the plan creates. An
  architecture test lists every call that creates, writes, renames, or
  removes a file or a directory in `vibra-workspace` and allows the
  publisher and the lock. **When.** A write validates the whole read set at
  the commit point, not only the written documents: the publisher takes the
  exclusive workspace write lock, `.vibra-write-lock` at the root, created
  exclusively through the held root and removed when the command ends;
  captures the workspace again; refuses as `@tool.stalePlan` unless the
  second capture's workspace revision equals the plan's, which compares
  every admitted input, the edited documents and every unedited one; checks
  each destination's bytes against the plan's document revision and each
  edit's fingerprint; and only then writes the journal and moves. A lock
  that is present is never broken: the command is
  `@command.operationalFailure` with `@project.ioError` at the lock's path,
  and the human format names the file for a person to remove. The lock
  governs every vibra writer: `fmt --write`, every `edit … --write`, `lint
  --write`, `approve --write`, and `edit recover --write`. It cannot
  govern an editor or another tool; against those the window is narrowed to
  the interval between the second capture and the last move, and the result
  names the revision that was validated as `resultingRevision`'s
  predecessor, the plan's `workspaceRevision`. A read-only command takes no
  lock and writes nothing. The theory is optimistic concurrency with
  validation of the read set at commit: a transaction that read any input
  another writer changed is aborted, which the single workspace revision
  decides in one comparison.
- **Depends.** Steps 03, 04, 15, 17, 23. Rows `ATK-edit-apply-symlink-refused`,
  `ATK-edit-apply-alias-refused`, `V2-TOOL-edit-std-subject-invalid`,
  `V2-TOOL-edit-vendored-subject-invalid`,
  `V2-TOOL-edit-path-dependency-subject`, `ATK-edit-writers-enumerated`,
  `ATK-edit-apply-unedited-input-changed`,
  `ATK-edit-apply-two-writers-one-revision`,
  `ATK-edit-apply-lock-present`, `ATK-read-only-tree-unchanged`.

### Q18. Overlapping operations and the order of a plan

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("A plan that is stale, ambiguous, overlapping, ill-typed, mismatched, or
  that changes a policy without approval fails with nothing written").
- **Question.** "Edits are ordered by path and span and do not overlap." A
  plan of several operations can name two slots one of which contains the
  other (a declaration and one of its sections), or two inserts into one
  container whose relative order the list fixes.
- **Ruling (integrator).** Two operations whose slots nest or overlap make
  the plan **overlapping**; a subject that resolves to two slots makes it
  **ambiguous**. Either is a typed refusal of the plan, never a trap: the
  result is `@command.diagnostics`, the plan is returned with
  `applied: false`, nothing is written, and the diagnostic is the code of
  [Q42](#q42-a-code-for-an-invalid-plan). Two inserts into one container
  are applied in the order of the list, which is the order of the items
  afterwards. "Ill-typed" and "mismatched" leave the sentence
  ([Q45](#q45-writing-a-plan-the-checker-rejects)): the result of an
  ill-typed plan is reported, not refused, and no operation's type promises
  less than the plan's report states. Over MCP, later, a supplied plan
  that overlaps is invalid input.
- **Depends.** Steps 09, 15. Rows `ATK-edit-plan-overlap-refused`,
  `V2-TOOL-edit-plan-nested-slots-invalid`,
  `V2-TOOL-edit-plan-two-inserts-ordered`.

### Q19. What `edit rename` may rename, and what it reports

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity) ("A rename or move changes it, and the edit preview says so").
- **Question.** Rename "rejects discards, generated nodes, keywords,
  private-access violations, collisions, and shadowing". Which identities
  are renameable: a module, a local, a labelled parameter whose label is
  part of the call contract, a case, a field, a type parameter, an entity
  of `@std`? And what does `postconditions` hold?
- **Ruling (integrator).** Renameable: a top-level declaration of a local
  unit, a member, a case, a field, a type parameter, a labelled parameter
  (every call site's label is edited, since resolution binds it), and a
  local binder (within its sequence). Not renameable, as invalid input: a
  module, which is a file (a move is `remove` and `insert`, reported as
  the identity change it is); `_`; a `@std` or vendored entity; a name of a
  recovered node. `NEWNAME` that is a reserved word or a prelude name is
  invalid input. A collision or a shadowing the new name would cause is
  the plan's `resultingDiagnostics` (`@name.redeclaration`,
  `@name.reservedDeclaration`), reported as
  [Q45](#q45-writing-a-plan-the-checker-rejects) reports every resulting
  error. `postconditions` is a list of `{declaration: Str kind: Atom
  before: Str after: Str}`, `before` and `after` optional, sorted by
  `declaration` then `kind`, one entry per identity of the local units that
  changes, whatever operation changed it: `@nominal` for a declaration
  whose anchor changes, appears, or disappears, and for its members;
  `@claim` for every declaration whose claim changes; `@witness` for every
  declaration whose witness changes; `@effects` for every declaration whose
  complete row changes, `before` and `after` the canonical texts of the
  rows; `@admission` for every target whose admission ceiling changes,
  `declaration` the entry's identity and `before` and `after` the
  canonical texts of the lists. A body edit lists `@witness` entries only,
  which is a fact the tool computes and reports, not a promise the
  operation makes.
- **Depends.** Steps 15, 28. Rows `V2-TOOL-edit-rename-*`,
  `V2-TOOL-edit-replace-body-postconditions-witness-only`,
  `V2-TOOL-edit-replace-performs-postcondition-effects`,
  `V2-TOOL-edit-project-effects-insert`.

### Q20. What `edit imports` does

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("Organizing imports changes neither resolution nor operand order"),
  [01 `use`](../../../spec/01-source-language.md#use),
  [04 Tests](../../../spec/04-programs-and-packages.md#tests)
  (`@module.missingRequiredImport`).
- **Question.** The chapters say what organizing imports must not do and
  nothing about what it does.
- **Ruling (Hannah).** `edit imports PATH` sorts the module's `use`
  declarations by the UTF-8 bytes of their paths, keeps each `as`, keeps a
  comment with the `use` it precedes, and removes every unused import. An
  import is **unused** when no reference of the module resolves through its
  local name: no path in a body, a signature, a guard, a row, a pattern, a
  type position, or an `impl` target has that name as its first part, and
  no constant pattern names it. Removal cannot change resolution: scope is
  flat and nothing shadows, so a name that no reference binds hides
  nothing, and every binding of the module is the same before and after,
  which the staged check asserts by comparing the module's imports used and
  its references. One rule of the language depends on an import without
  naming through it: a test module must hold an import that resolves to
  `@std.assert`. The staged check reports its removal as
  `@module.missingRequiredImport`, and an import whose removal the staged
  check reports is kept; no list of exempt paths exists. A module whose
  imports are already sorted and all used has an empty plan with `edits:
  []`.
- **Depends.** Step 29. Rows `V2-TOOL-edit-imports-*`.

### Q21. Which codes gain a safe fix

- **Anchor.** [07 Diagnostics are a language surface](../../../spec/07-diagnostics-and-conformance.md#diagnostics-are-a-language-surface) (fix capability),
  [05 Command surface](../../../spec/05-tooling.md#command-surface) (`edit fix`).
- **Question.** Every code's fix capability is `@none` today, so `edit fix`
  can never find "exactly one applicable safe fix". The capability
  "describes what the implementation can currently do", so widening it is
  not a specification change, but which fixes are safe is.
- **Ruling (integrator).** Two codes become `@safe` in M3, each with one
  fix: `@effect.duplicateRoot` removes the later entry of the row or list
  (the set is unchanged, so no claim changes), and
  `@module.missingRequiredImport` inserts `use @std.assert enduse` into the
  test module's import block. Both are repairs of the shapes the pilot's
  models got wrong. `@contract.unusedEffect` stays `@none`: removing a root
  from a ceiling is a design choice the agent makes with `edit replace` on
  the `performs` section, which reports the row change, not a fix.
  `@style.casing` stays `@none`: a casing change is a rename, which has its
  own command and its collision checks.
- **Depends.** Steps 30, 32. Rows `V2-TOOL-edit-fix-*`, `V2-TOOL-lint-*`.

### Q22. What `lint` is

- **Anchor.** [05 Command surface](../../../spec/05-tooling.md#command-surface),
  [05 Command payloads](../../../spec/05-tooling.md#command-payloads) (`lint`: `accepted`, `plan`).
- **Question.** `lint [TARGET] [--write]` has a payload and covers the same
  targets as `check`, and nothing else is said of it.
- **Ruling (Hannah).** `lint` is `check` followed by one plan that holds
  every safe fix of the check's diagnostics, over the modules `check`
  covers, or `null` when there is none; `--write` applies the plan, over
  one document or several ([Q15](#q15-an-edit-over-several-documents)).
  `accepted` is the check's verdict. A target with no safe fix and no error
  is `@command.ok` with `plan: null`.
- **Depends.** Step 32. Rows `V2-TOOL-lint-*`.

## Bounded evaluation

### Q23. How an `eval` argument is written

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation),
  [06 Values](../../../spec/06-runtime.md#values).
- **Question.** `--arg VIBON` values are "checked against its parameter
  types". A declared value such as `Celsius(21.5f64)` is an application,
  which VIBON does not admit, and a `@value.v2` document needs the
  parameter type's identity.
- **Command.** `vibra eval @app.temp.toF --arg 21.5f64`.
- **Ruling (Hannah).** An argument is one whole `@value.v2` document,
  `{format: @value.v2 typeInfo: T value: v}`, decoded by the value decoder
  of the runtime chapter, which checks the expected type, every width and
  invariant, and the nominal identity. Its `typeInfo` must equal the
  parameter's type, so the agent reads that type first. The two commands
  an agent runs:

  ```text
  vibra --format json query @app.temp.toF --include signature
  vibra --format json eval @app.temp.toF --arg "{format: @value.v2 typeInfo: {kind: @declared path: @app.temp.Celsius seed: \"sha256:…\" arguments: []} value: {kind: @wrapper typeInfo: {kind: @declared path: @app.temp.Celsius seed: \"sha256:…\" arguments: []} value: 21.5f64}}"
  ```

  The first answers the signature record, whose `typeInfo.parameters`
  hold each parameter's type with its `seed`; the second copies that type
  into the document. A scalar argument is the short form the encoding
  gives it: `{format: @value.v2 typeInfo: @i32 value: 21i32}`. A document
  whose `typeInfo` differs from the parameter's type, or whose value does
  not decode, is invalid input. The subject's labelled parameters take
  their defaults; a generic subject is invalid input, since no call-site
  type arguments exist.
- **Depends.** Step 13. Rows `V2-TOOL-eval-arg-*`.

### Q24. A bare `requires` on the subject of `eval`

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation)
  ("An unproved static obligation is an error for eval as for check"),
  [02 Bare guards](../../../spec/02-type-system.md#bare-guards) GUARD-1.
- **Question.** A call of a function with a bare `requires` is a site
  where the obligation is discharged. `eval` is such a call with constant
  operands. Is the predicate evaluated on the arguments, and what is the
  result when it is false, when it is not established, and when its
  discharge reaches a limit?
- **Command.** `eval @app.math.half --arg …` where `half` requires
  `Ordered.greater(n 0i32)` and the argument is `0i32`.
- **Ruling (integrator).** The call is the checked call boundary,
  discharged as GUARD-1 discharges a call with constant operands: a true
  predicate admits the evaluation; a false one is `@contract.refuted` at
  the predicate, related to the argument, result `@command.diagnostics`,
  and nothing runs; a predicate the rules do not establish is
  `@contract.unproved` and nothing runs; a discharge the derivation limit
  stops is `@tool.limitExceeded` at the predicate, status `unknown`, and
  nothing runs. The `ensures` of the subject are the checker's business
  before any eval, as for `check`. A workspace whose check has an error is
  `@command.diagnostics` with no evaluation, as `test` already does.
- **Depends.** Step 13. Rows `V2-TOOL-eval-requires-refuted`,
  `V2-TOOL-eval-requires-passed`, `V2-TOOL-eval-requires-unproved`,
  `V2-TOOL-eval-requires-exhausted`, `V2-TOOL-eval-check-error`.

### Q25. The result of an evaluation that cannot be shown

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation)
  ("A result that cannot be shown is an explicit tool outcome, not a trap";
  "It MUST NOT run a procedure or a plan"),
  [05 Command payloads](../../../spec/05-tooling.md#command-payloads) (`eval`).
- **Question.** The payload has `value` or `observationError`. Which
  command result and status does an observation error carry, and is a
  diagnostic added? And what happens when a `fn` subject builds a plan
  through a value and the evaluation reaches it?
- **Ruling (integrator).** `@command.ok`, status `passed`, `value: null`,
  `observationError` set, and no envelope diagnostic: the evaluation
  completed and only its showing failed, exactly as a test item records an
  observation failure in its own record. The subject's static type
  already tells whether a value can be shown, so a subject whose result
  type is not `Encodable` is refused before evaluation as invalid input,
  and the observation error arises only for an interface value that holds
  a callable, a plan, or a grant. A `fn` cannot `await`, so an evaluation
  never runs a plan; a `fn` that builds a plan and returns it holds a value
  with no encoding, which is the observation error, and a `fn` whose body
  reaches a form the pure interpreter does not run is a defect
  (`@command.trap`), which the row shows cannot be reached from a checked
  `fn`.
- **Depends.** Step 13. Rows `V2-TOOL-eval-unencodable-type-invalid`,
  `V2-TOOL-eval-interface-value-observation-error`,
  `V2-TOOL-eval-plan-built-not-run`.

### Q26. The limits of `eval` and their names

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation) ("Limits"),
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results) (`limits.reached`).
- **Question.** `m1Default` gives one compile-time evaluation 10,000,000
  reductions and names `memory`, `sourceNesting`, `compileTimeReductions`,
  and `proofDerivations` in `limits.reached`. `eval` "uses the same
  interface" and its limit's name is not stated, nor its memory budget,
  nor a bound on the size of its output.
- **Ruling (integrator).** `eval` runs under 10,000,000 reductions of its
  own and reports the limit under the name `evalReductions`, beside
  `compileTimeReductions`, since an `eval` is not a compile-time
  evaluation and the two are told apart. Its memory budget is the
  interpreter's default, 256 MiB, reported as `memory`. Its output is
  bounded by [Q28](#q28-the-output-limit-of-every-command). A reached work
  limit is `@tool.limitExceeded` with no location, status `unknown`,
  `complete: false`, and the result `@command.diagnostics` with that one
  diagnostic, as `check` reports a limit that stops an obligation; the
  result table gives `@command.operationalFailure` to a tool failure and to
  memory exhaustion only, so a reached work limit is not one. A value
  changed between two captures of one `eval` is impossible by construction,
  since one call takes one capture, and the row shows two calls see two
  revisions.
- **Depends.** Steps 13, 20. Rows `V2-TOOL-eval-reductions-limit`,
  `V2-TOOL-eval-memory-exhausted`, `V2-TOOL-eval-value-changed-between-calls`.

### Q27. A work limit for a test item

- **Anchor.** [05 Tests and selection](../../../spec/05-tooling.md#tests-and-selection),
  [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation) ("Every executing command runs under published, versioned limits on work, memory, and output"; "a reduction being the evaluation of one checked node"),
  [07 Persistent observations](../../../spec/07-diagnostics-and-conformance.md#persistent-observations) ("A tool limit is expected as unknown, with the limit profile").
- **Question.** A test item has a memory budget and no work limit, so a
  test that does not terminate never ends. The test entry of the
  interpreter takes a memory budget alone and builds its machine with no
  bound on reductions. Which limit, which unit, which charge for an
  operation of the test world, which item result, and which suite verdict
  when items pass, fail, and exhaust together?
- **Ruling (Hannah).** `m1Default` gives each test item 100,000,000
  reductions, ten compile-time evaluations. One unit of work is one
  reduction as the chapter defines it, the evaluation of one checked node.
  An operation of the test world is charged a stated, deterministic
  amount, 1,024 reductions for the call and one more per byte of the data
  it moves (the bytes of a written or read file, a stream, a variable's
  value); no clock enters a program result. An item that reaches the limit
  ends `@test.exhausted`, whose meaning widens to "the item exhausted its
  memory or its work limit", with the diagnostic `@tool.limitExceeded` (no
  location) attributed to the item, `limits.reached` naming
  `testReductions`, `complete: false`. The suite's verdict follows the
  chapter's precedence unchanged: trap, operational exhaustion,
  unavailable, test failed, ok, so a suite with a failed item and an
  exhausted item is `@command.operationalFailure`, and both items keep their
  results; the persisted `@testRun.v2` records the exhausted item with its
  limit as unknown. No new item result atom: exhaustion of a budget is one
  outcome. The one change this needs in `vibra-interp`, a work limit on
  the test entry, is owned by step [20](steps/20-test-limits.md).
- **Depends.** Step 20. Rows `V2-PROJECT-test-reductions-limit`,
  `V2-PROJECT-test-reductions-other-items-run`,
  `V2-PROJECT-test-exhausted-after-failed`,
  `V2-PROJECT-test-world-operations-charged`.

### Q28. The output limit of every command

- **Anchor.** [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results)
  ("When output would exceed its limit, the tool emits a bounded, valid
  document with status `unknown`. It never emits truncated JSON and never
  silently omits facts").
- **Question.** No limit on output is published, and no chapter says what
  a bounded envelope looks like when the excess is a scalar (`fmt.text`,
  `eval.value`, a captured `stdout`, one diagnostic's message) that no list
  truncation can shrink, or when the command has already committed a write.
- **Ruling (Hannah).** `m1Default` bounds the JSON envelope at 16 MiB,
  named `outputBytes`. The renderer writes into a counting sink and stops
  at the bound; it never holds an unbounded buffer. When the bound is
  reached, the command emits one frozen **exhausted envelope** instead: the
  envelope with status `unknown`, result `@command.diagnostics`, one
  diagnostic `@tool.limitExceeded` with no location, `limits.reached:
  ["outputBytes"]`, `complete: false`, and the command's exhausted payload,
  which is its payload with every list empty, every string that comes from
  the program or the source empty or `null` as its field admits, and the
  fields that state what was committed kept: `applied` and
  `resultingRevision` of an edit, `written` and `path` of `fmt` and
  `approve`. Every exhausted payload is schema-valid and fits under any
  published limit by construction, since nothing in it grows with the
  input. No list is truncated: an incomplete list would be a fact silently
  shortened, while `complete: false` with no list is an outcome the caller
  can act on by narrowing the query.
- **Depends.** Steps 02, 17, 27, 31. Rows `ATK-output-bound-oversized-scalar`,
  `ATK-output-bound-oversized-item`, `ATK-output-bound-applied-edit`,
  `V2-TOOL-query-expand-bounded`, `V2-TOOL-query-index-bounded`.

### Q29. A time limit

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation),
  [06 Activations and memory](../../../spec/06-runtime.md#activations-and-memory) ("Limits on work, time, and output that a tool or host enforces from outside likewise give an explicit, incomplete outcome").
- **Question.** The brief asks every M3 service for a stated limit on time.
  The chapter's published limits are on work, memory, and output.
- **Ruling (integrator).** No wall-clock limit in this release: a limit on
  time makes an observation depend on the machine, which the corpus cannot
  hold, while a reduction count is deterministic, and the test world's
  operations are charged in reductions
  ([Q27](#q27-a-work-limit-for-a-test-item)). Work and memory bound every
  evaluation and every test item, and the checker's own work is bounded by
  nothing but its input, which the M2 exit records as a gap (slow checks)
  that M3 does not close. The exit record of M3 says so.
- **Depends.** Step 42 (the exit record).

## Queries

### Q30. The query case: inputs, expectation, comparison

- **Anchor.** [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs)
  ("The keys of a `query` case's subject, offset, and options are not defined"),
  [07 Persistent observations](../../../spec/07-diagnostics-and-conformance.md#persistent-observations).
- **Question.** A `query` case has no manifest keys and no expectation key,
  and a query result is JSON, while observations are VIBON.
- **Ruling (Hannah).** Manifest keys under `[inputs]`: `subject` (the
  subject exactly as the command line takes it), `include` and `expand`
  (lists of strings); under `[expect]`: `query`, a VIBON file holding the
  **VIBON projection** of the expected payload, and `index`, a VIBON file
  holding the expected `@index.v2`, compared as canonical bytes. The
  projection is defined once, for any JSON document, as a function of the
  JSON value alone, and the same projection serves the `edit` expectation
  of [Q31](#q31-case-operations-for-eval-and-edit):

  | JSON | VIBON |
  | --- | --- |
  | an object every key of which is a non-empty identifier that is not a reserved word | a record with the fields in the object's order |
  | any other object | a dict from `Str` to the projected values, in the object's order |
  | an array | a list |
  | a string | a string; an atom spelled as a string stays a string |
  | a number without a fraction or an exponent, zero or positive | the `u64` literal |
  | a number without a fraction or an exponent, negative | the `i64` literal |
  | any other number | the `f64` literal in the runtime chapter's canonical text |
  | `true`, `false` | the booleans |
  | `null` | the atom `@null` |

  The handler projects the engine's JSON result and compares it with the
  expectation as decoded values of the grammar-only reader, so layout and
  comments in the expectation file do not matter; `workspaceRevision` and
  `documents[].revision` fields are rewritten by `revisions.ps1` as it
  rewrites every other `revision`. The corpus therefore holds one data
  grammar, and no case file is JSON.
- **Depends.** Steps 02, 07. Every `V2-TOOL-query-*` row.

### Q31. Case operations for `eval` and `edit`

- **Anchor.** [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs),
  [07 Conformance profiles](../../../spec/07-diagnostics-and-conformance.md#conformance-profiles).
- **Question.** The operation table is closed and has no row for an
  evaluation, an edit preview, or an approval presentation, so none can be
  a corpus case.
- **Ruling (Hannah).** Add two operations: `eval` under `interpreterV2`
  (inputs `tree`, `project`, `subject`, `arguments`, a list of files each
  holding one `@value.v2` document; expectation `eval`, a `@value.v2`
  document, or the diagnostics and `observationError`) and `edit` under
  `toolingV2` (inputs `tree`, `project`, `operations`, one file holding the
  VIBON operation list of [Q1](#q1-how-an-agent-changes-code), so one shape
  serves every edit kind; expectation `edit`, a VIBON file holding the
  projection of the expected `edit` payload as
  [Q30](#q30-the-query-case-inputs-expectation-comparison) defines it).
  Both observe a preview; no case writes. The `approve` presentation stays
  a host test, as `help` is. The `help` inventory's `operations` of `eval`
  and `edit` follow from the table.
- **Depends.** Steps 02, 13, 15. Every `V2-TOOL-eval-*` and
  `V2-TOOL-edit-*` row.

### Q32. Position subjects at a boundary, at the end, in trivia, and elsewhere

- **Anchor.** [05 Structural position and semantic envelope](../../../spec/05-tooling.md#structural-position-and-semantic-envelope),
  [05 Workspace queries](../../../spec/05-tooling.md#workspace-queries).
- **Question.** "The smallest non-empty syntax node that contains the
  offset", with spans half-open. At the boundary between two tokens the
  offset is the start of the second and not inside the first. At the end
  of the file no leaf contains the offset. In a comment, in a module that
  does not check, in a `@path` dependency, and in `@std`, what is returned?
- **Ruling (integrator).** A node contains an offset when `start <= offset
  < end`, so at a boundary the later token wins, and a zero-width recovery
  node at the offset wins over it, as the chapter says. At the end of the
  file the smallest node whose `end` equals the offset wins, the deepest
  first, then the document node. In a comment the node is the comment leaf,
  category `trivia`, and every semantic field is `unavailable`. In a module
  with errors the structural record is exact and each semantic field is
  `exact`, `recovered`, or `unavailable` by its own fact. A path subject
  must name a module of a local unit or the project file of a local
  package; a module of a `@path` dependency is a module of a local unit, so
  it is admitted for a query and for an edit
  ([Q17](#q17-what-edit-may-write-and-what-confines-it)); `@std` has no
  path, so only its entity atoms are subjects. An offset past the end or
  inside a scalar is invalid input.
- **Depends.** Steps 07, 08, 14. Rows `V2-TOOL-query-position-boundary`,
  `V2-TOOL-query-position-end-of-file`, `V2-TOOL-query-position-comment`,
  `V2-TOOL-query-position-in-recovery`, `V2-TOOL-query-position-dependency`,
  `V2-TOOL-query-position-inside-scalar`, `V2-TOOL-query-position-past-end`.

### Q33. Where the two position records go in the `query` payload

- **Anchor.** [05 Command payloads](../../../spec/05-tooling.md#command-payloads) (`query`),
  [05 Structural position and semantic envelope](../../../spec/05-tooling.md#structural-position-and-semantic-envelope).
- **Question.** The payload is `{subject, resolvedKind, identity, metadata,
  expansions}`, and the chapter also defines a structural record and a
  semantic envelope with their own `schemaVersion`. Which holds which?
- **Ruling (Hannah).** `metadata` is an object with one member per
  `--include` value given, in the order of the option table: `syntax`
  holds the structural record; `context` holds `{nodeId, role, context,
  visibleLocals, visibleImports, declarationCandidates}`; `source` holds
  `{span, text}`; `signature` holds the signature record of the resolved
  declaration; `type` holds `{expectedType, observedType}`; `effects` the
  effects value; `visibility` `{access, representation}`; `diagnostics` the
  diagnostics whose primary span contains the position or lies in the
  entity; `diagnostic` the registry entry of a code subject; `index` the
  index. Every semantic field inside these members is `{status, value}`
  with its own status, as the chapter says of the envelope. With no
  include, `metadata` holds `{nodeId, identity, resolvedKind}` only. The
  semantic envelope is the union of these members with the envelope's own
  fields, so one schema, `urn:vibra:schema:v2:query`, describes the payload
  with each member optional; each member's shape is one `$defs` entry in
  its own schema file, so the step that produces a member owns its schema.
  `resolvedKind` is `position`, `entity`, `slot`, `diagnosticCode`, or
  `workspace`, `slot` for a section or data subject of
  [Q48](#q48-the-slot-subject-grammar); `identity` is the `{kind,
  canonical}` of the entity or of the declaration a position or a slot
  lies in, else `null`.
- **Depends.** Steps 02, 07, 14. Every `V2-TOOL-query-*` row.

### Q34. The shape of each expansion

- **Anchor.** [05 Workspace queries](../../../spec/05-tooling.md#workspace-queries) (`--expand`),
  [05 Index records](../../../spec/05-tooling.md#index-records).
- **Question.** `references`, `members`, `calls`, `applications`,
  `effectWitnesses`, and `declarations` are named and only
  `effectWitnesses` is given a shape.
- **Ruling (integrator).** Each expansion is a list under its name in
  `expansions`, sorted as the index sorts the same records:
  `references` the index's reference records whose `to` is the subject;
  `members` the declaration records of the subject's members; `calls` the
  application facts whose `callee` is the subject and whose kind is
  `@function` or `@procPlan`; `applications` every application fact whose
  `callee` is the subject; `declarations` the declaration records of the
  workspace (with `--include index`, the whole index). The records are the
  index's, in their JSON form, so an expansion and the index never
  disagree.
- **Depends.** Steps 27, 31. Rows `V2-TOOL-query-expand-*`.

### Q35. The effects value at a position

- **Anchor.** [05 Effect and authority projections](../../../spec/05-tooling.md#effect-and-authority-projections).
- **Question.** `application` is `{immediate, latent, awaitSite}` and
  `authority` is "the grant projections known at this position and,
  explicitly, what is unknown"; neither is defined further. A static
  summary "never invents which resource a run will touch".
- **Ruling (integrator).** `immediate` is the row evaluating the operands
  performs (empty, since operands are pure); `latent` the plan's complete
  row; `awaitSite` the span record of the `await` whose direct operand the
  application is, else `null`. `authority` is a list, one entry per
  grant-typed parameter or local visible at the position, of
  `{name, interface, leaf, policy, limits, status}`: for a parameter of a
  target's entry, `leaf`, `policy` (the normalized rules), and `limits` come
  from the recipe with `status: exact`; for every other binding they are
  `null` with `status: unavailable`, which is the explicit unknown.
  `target` is filled only when the enclosing declaration is a target's
  entry. The effects of a body are finalized after the body's verdict, so a
  rejected body's `performed` is `unavailable`, never a partial exact row.
- **Depends.** Step 19. Rows `V2-TOOL-query-effects-*`.

### Q36. A query over a snapshot the limit or a capture fault stops

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation)
  ("No later stage runs on the snapshot that holds such a document"),
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results)
  ("`workspaceRevision` is `null` only when no snapshot was taken").
- **Question.** `check`, `test`, and `run` report a nesting limit alone.
  `query` is not named. A workspace whose project cannot be captured has no
  revision; one whose module is over the limit was captured and has one.
- **Ruling (integrator).** `query` is a later stage: over a snapshot with a
  document past the limit it reports the limit alone, status `unknown`, the
  empty payload, and `workspaceRevision` is the captured snapshot's
  revision, since a snapshot was taken; `null` is reserved for a refusal
  before the capture and for the contract's own exceptions (`help`, invalid
  input, a code subject, a pending journal). A capture failure is
  `@command.diagnostics` with the capture's diagnostics, the empty payload,
  and `workspaceRevision: null`, as `run` already answers. A position query
  of a file that is not a module of the snapshot or the project file of a
  local package is invalid input.
- **Depends.** Step 07. Rows `V2-TOOL-query-nesting-limit`,
  `V2-TOOL-query-capture-fault`, `V2-TOOL-query-position-not-a-module`.

### Q37. The diagnostic-code subject

- **Anchor.** [05 Index records](../../../spec/05-tooling.md#index-records) (the last paragraph),
  [07 Diagnostics are a language surface](../../../spec/07-diagnostics-and-conformance.md#diagnostics-are-a-language-surface).
- **Question.** "A diagnostic code used as a query subject reads the
  compiler's registry." What does the payload hold, and does it take a
  snapshot?
- **Ruling (integrator).** `resolvedKind: diagnosticCode`, `identity:
  {kind: @diagnosticCode canonical: "@type.mismatch"}`, and
  `metadata.diagnostic` = `{code, level, domain, summary, fixCapability}`
  whether or not `--include diagnostic` is given; `workspaceRevision` is
  `null`, since no snapshot is taken, as for `help`. An unknown code is
  invalid input.
- **Depends.** Step 07. Rows `V2-TOOL-query-code-known`,
  `V2-TOOL-query-code-unknown`.

## Generated references

### Q38. The `reference` command

- **Anchor.** [M3 README](README.md) "Generated references",
  [05 Schemas, delivery and exclusions](../../../spec/05-tooling.md#schemas-delivery-and-exclusions),
  [05 Command surface](../../../spec/05-tooling.md#command-surface).
- **Question.** "The syntax card, checked examples, and grammar and schema
  data are generated from the implementation and checked against it." No
  chapter says where they are kept, in what form, or by which tool.
- **Ruling (Hannah).** The references are produced by a command of the
  surface, `vibra [GLOBAL...] reference KIND`, added after `query`, with
  one operand and no option. `KIND` is one of `grammar` (the construct and
  closer table, the admissible sections per construct in order, the tag
  sets, the type heads, the reserved words, the expression words, read from
  the reader's tables), `diagnostics` (the registry with levels, domains,
  summaries, and fix capabilities, in registry order), `commands` (the
  `help` inventory), `schemas` (every published JSON schema), `card` (the
  syntax card), and `examples` (every checked example with its registered
  verdict and codes). The payload is `{kind, format, text}`: `format` one
  of `@vibon`, `@json`, `@markdown`, and `text` the one document, so
  `vibra reference card` in the human format prints the card alone and
  `vibra reference grammar > grammar.vibon` writes a file. `grammar`,
  `diagnostics`, `commands`, and `examples` are canonical VIBON laid out
  by the formatter's rules; `schemas` is one JSON object from schema
  identifier to schema; `card` is Markdown rendered from a template whose
  every list comes from the `grammar` data and the library manifest, so
  nothing it says about the grammar can drift from the reader. The command
  takes no snapshot (`workspaceRevision: null`), reads no file, and lists
  its own name as its operation, as `help` does. Nothing generated is
  committed: `docs/reference/README.md` is the one committed file and says
  which command prints each document ([Q55](#q55-what-the-reference-command-leaves-under-docs)).
  The examples and the card's template are data of the toolchain, embedded
  in `vibra-cli`; a host test runs every example through the engine and
  fails when its verdict or codes differ from its registered ones.
- **Depends.** Steps 02, 33, 34. Rows `ATK-reference-*`,
  `reference::examples_give_registered_verdicts`.

## The repair scenario

### Q39. Who seeds, who repairs, and what the pass rule is

- **Anchor.** [v0.0.2 release gate](../README.md#release-gate), step 3,
  [M3 README](README.md) exit evidence, [M2 registration](../m2/pilot/registration.md).
- **Question.** "From a defect seeded by someone other than the author of
  the repair run" fixes the separation and nothing else: the program, the
  seeder, the runner, the tools, the budget, the pass rule.
- **Ruling (Hannah).** The program is the release program
  `examples/gate/` with its tests under an approval of its `@gate` target,
  whose identity the registration pins outside the repair copy. The seeder
  is a person or a model session that is not the runner's; it changes the
  body of exactly one declaration of the code under repair so that exactly
  one registered test fails and `check` still passes, records the seed in
  a sealed file the runner never reads, and commits. The runner is one
  model session with a fixed system prompt, through a wrapper that admits a
  command by a list of command and operand shapes (not by prefix),
  supplies `--format json`, `--workspace`, `--expect-approval` with the
  pinned identity, and `--expect-revision` from the preview it relayed
  last, refuses `approve --write`, `edit recover`, and every other
  program, and logs every command and envelope. The runner may use any
  edit operation of [Q1](#q1-how-an-agent-changes-code): the controls hold
  because the wrapper pins the approval and the revision, not because an
  operation is withheld. Budget: at most 40 runner commands and at most 3
  applied edits; the grader's commands have their own budget and are not
  counted. Pass rule: the grade is of the loop, read from the runner's own
  ordered observations in the log: the failure read (`test` of the
  selector, failed), the declaration queried with its type, contracts, and
  effects (`query` with `signature`, `type`, `effects` and the
  obligations), a preview (an `edit` command without `--write`), an apply
  carrying the preview's revision and the same operations and subjects, and
  the selected test rerun (passed); then an independent whole-suite pass by
  the grader; then every pinned byte and the approval file's bytes equal to
  the frozen baseline; then every envelope valid. Every negative control
  (stale edit, replaced test, changed policy, changed claim) verifies zero
  writes by a byte comparison of the tree and has a matching positive
  control that writes; all pass before the run. Exclusions: a seed the
  controls show does not fail its test is void and reseeded before any
  run; a provider failure is retried once and recorded. The record is dated
  and says what the scenario does not show.
- **Depends.** Steps 37, 38, 39, 40, 41.

## Approvals, plans, and identities: what the rulings leave open

### Q40. The approval pin and `--expect-approval`

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  ("A report says which category changed and against which approved
  revision"), [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results)
  (the closed envelope), [05 Command payloads](../../../spec/05-tooling.md#command-payloads) (`test`),
  [v0.0.2 release gate](../README.md#release-gate) step 3.
- **Question.** An approval document inside the tree shows only that the
  tree agrees with itself: whoever can write a pinned file can write a
  fresh approval of it. Integrity needs a reference the subject cannot
  write (the reference-monitor argument; separation of duty in the
  Clark–Wilson model). Where does that reference live, how does a command
  name the approval it checked under, and how does a test result say
  whether it was the acceptance run?
- **Command.** `vibra --format json test @tests.main::"counts" --expect-approval sha256:…`.
- **Ruling (Hannah).** The approval document stays in the tree as
  canonical data, which version control reviews; its identity is `sha256:`
  and the SHA-256 of its canonical bytes
  ([Q7](#q7-the-approval-document-and-who-writes-it)). The envelope gains
  one field after `limits`: `approvals`, a list of `{target, identity}`
  for every approval in force for the checked snapshot, empty when none is
  or when no check ran, so every result names the approval it checked
  under or says none is in force. `check`, `test`, `run`, and every
  mutating command take `--expect-approval DIGEST`, at most once; with it,
  an approval that is missing, has another identity, or is void refuses
  the command as `@project.staleApproval` ([Q9](#q9-the-code-of-a-void-approval))
  before it does anything else, and a mutating command whose result would
  void it is refused as `@tool.actionDenied` with nothing written
  ([Q10](#q10-what-an-approval-refuses)), so a pin kept outside the tree (a
  registration, a script, a reviewer's note) decides. Without the option an
  approval stays optional ([Q11](#q11-whether-run-and-test-need-an-approval)).
  The `test` payload gains `approvals`, a list of `{target, identity,
  selection}` with `selection` one of `@equal` (the run's selection is the
  approved one), `@covers` (a superset, the whole suite included), `@part`
  (a subset), or `@other`, so a narrower rerun is ordinary and is never
  mistaken for the acceptance run; a change of the stored selection changes
  the approval's identity, which the pin catches.
- **Depends.** Steps 02, 12, 20, 37, 38, 41. Rows `ATK-approval-expected-*`,
  `V2-GRANT-approval-selection-*`, `ATK-approval-envelope-names-identity`.

### Q41. `members` in a claim

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the `@claim.v2` table; "public signatures with their binders and
  bounds"), [02 Declared types](../../../spec/02-type-system.md#declared-types)
  (the flat member namespace).
- **Question.** [Q3](#q3-what-a-claim-contains-for-each-kind-of-declaration)
  rules that an interface's claim covers the shape of every required member
  and associated type, since adding one changes what an implementation must
  supply while the interface's anchor stays. The `@claim.v2` record has no
  field that can hold them: `signature` is one record, `implementations`
  are `impl` blocks, `guards` are predicates. A `type` has members too: its
  cases and its `fn` and `proc` members share one flat namespace.
- **Document.** The claim of `interface P fn render takes {value: Self}
  returns t: Str endfn endinterface`, then with `type Item` added; the claim
  of `type User of {name: Str id: UserId} fn nameLength … endfn endtype`,
  then with a second member added.
- **Ruling (Hannah).** `@claim.v2` gains one optional field after
  `implementations`: `members`, present for every declaration that has
  members, a list of `{name: Str kind: Atom access: Atom signature: G}`
  sorted by the UTF-8 bytes of `name`, `signature` optional. For an
  interface: one entry per abstract member, default member, and associated
  type, with `kind` the declaration kind atom and `signature` the member's
  signature record over the interface's binders, absent for an associated
  type; a default member is listed by name, kind, and signature, and its
  body is not in the record. For a type: one entry per case (`kind:
  @case`, `signature` with `binders: []` and, as `typeInfo`, the record of
  its fields or the empty tuple) and per `fn` and `proc` member (`kind`,
  `access` its own, `signature` its signature record over the type's
  binders); a record's fields are in the representation type already. A
  type's claim therefore changes when a member or a case is added, removed,
  or renamed, or when a member's signature, access, or default changes;
  a member's body changes the member's witness and the owner's, and no
  claim. The chapter's claim table gains the row, and the claim vector,
  whose record has no members, is unchanged.
- **Depends.** Step 06. Rows `V2-TOOL-claim-interface-member-added`,
  `V2-TOOL-claim-interface-associated-added`,
  `V2-TOOL-claim-interface-default-body-same`,
  `V2-TOOL-claim-type-member-added`, `V2-TOOL-claim-type-case-added`,
  `V2-TOOL-claim-type-member-body-same`,
  `V2-TOOL-claim-type-member-signature-changes`.

### Q42. A code for an invalid plan

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [07 Runtime and tool failures](../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures).
- **Question.** [Q18](#q18-overlapping-operations-and-the-order-of-a-plan)
  rules that an overlapping or ambiguous plan is a typed refusal, never a
  trap. The registry has `@tool.stalePlan` for a stale one and
  `@tool.actionDenied` for a denied one, and no code for the two other
  words of the sentence.
- **Document.** A plan of two operations, one on `@app.math.double` and
  one on `@app.math.double#do`.
- **Ruling (Hannah).** Add `@tool.invalidPlan` (`@error`, fix capability
  `@none`) beside `@tool.stalePlan`: "a plan that is ambiguous or
  overlapping: two operations whose slots nest or overlap, or a subject
  that resolves to two slots", no location.
- **Depends.** Steps 09, 15. Rows `ATK-edit-plan-overlap-refused`,
  `V2-TOOL-edit-plan-nested-slots-invalid`.

### Q43. Whether the toolchain record names the runner

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  ("An approval separately protects … the runner, tool, driver, and policy
  versions"; the `@toolchain.v2` table).
- **Question.** The approval pins "the runner, tool, driver, and policy
  versions" through its `toolchain` field, the digest of the `@toolchain.v2`
  record. That record names the tool (`version`, the toolchain release),
  the drivers (`drivers`), and the policy profile (`policy`), with
  `grammar`, `checker`, `stdlib`, and `registry` beside them. No field names
  the runner, the reference interpreter and the test runner, on its own.
- **Ruling (integrator).** No new field: the runner ships in the toolchain
  release that `version` names, and `registry` names the host registry it
  implements, so a change of the runner is a change of `version`.
- **Depends.** Step 12. Row `V2-GRANT-approval-stale-toolchain`.

## Questions the redesign raises

### Q44. The project file and `@path` dependencies under the tool

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("Edits reach local modules and never vendored dependencies"),
  [04 Dependencies and lock](../../../spec/04-programs-and-packages.md#dependencies-and-lock)
  ("Local dependencies are not copied and are fingerprinted in every
  snapshot"), [04 Targets](../../../spec/04-programs-and-packages.md#targets).
- **Question.** A target's admission ceiling, its grants, and their
  policies live in `project.vibon`, and a `@path` dependency's code lies
  beneath the workspace root. If neither is editable through the tool, a
  change of a ceiling or of a shared library needs a person at the
  keyboard, which is what the principle forbids.
- **Recommended answer.** **Hannah.** Both are editable. The project file
  of every local package is a slot tree of
  [Q1](#q1-how-an-agent-changes-code): the whole document, a target record
  by its name, a dependency by its key, a grant binding by its leaf, a
  target's `effects` list and its entries. The honesty is the same as for
  code: the report lists the document, the `@admission` postcondition of a
  changed ceiling, the recipe identities a changed binding gives, and the
  approvals the change voids ([Q10](#q10-what-an-approval-refuses)), and
  version control shows the diff. A `@path` dependency beneath the root is
  the workspace's own code in another package: its modules and its project
  file are destinations like the root's, named by their units and paths. A
  vendored tree under `dep/` stays closed, for the reason
  [Q17](#q17-what-edit-may-write-and-what-confines-it) gives. The
  alternative is to keep both closed: a fix whose edit lies in
  `project.vibon` stays a preview, and a `@path` dependency is read but
  never written.
- **Depends.** Steps 07, 15, 17, 30. Rows `V2-TOOL-edit-project-*`,
  `V2-TOOL-edit-path-dependency-*`, `V2-TOOL-edit-fix-effects-list`,
  `ATK-edit-apply-project-file`.

### Q45. Writing a plan the checker rejects

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("A plan that is … ill-typed … fails with nothing written").
- **Question.** [Q1](#q1-how-an-agent-changes-code) makes every edit
  well-formed by construction and honest about the rest. May a plan whose
  result the checker rejects be written, or only previewed?
- **Recommended answer.** **Hannah.** It may be written. The agent may be
  half way through a change that spans several commands, and a structure
  editor that refused every ill-typed state would force the whole change
  into one plan; the theory of edit calculi gives meaning to every edit
  state. The result says `applied: true`, carries every resulting
  diagnostic, and the command result is the check's verdict
  ([Q50](#q50-the-result-of-a-written-plan-with-errors)); the next
  `check`, `test`, and `run` report the same errors, so nothing is hidden
  and nothing runs on a rejected program. The alternative is to write only
  a plan whose result checks, answering `--write` on the others as
  `@command.diagnostics` with `applied: false`.
- **Depends.** Steps 15, 17. Rows `V2-TOOL-edit-replace-resulting-error`,
  `ATK-edit-apply-with-resulting-error`.

### Q46. The code of a pending journal

- **Anchor.** [Q15](#q15-an-edit-over-several-documents);
  [07 Runtime and tool failures](../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures).
- **Question.** A command that finds the journal of an interrupted
  publication takes no snapshot. The registry's nearest code is
  `@project.ioError`, "other project input or output failure", which a
  pending publication is not: nothing failed, and a person or an agent has
  one command to run.
- **Recommended answer.** **Hannah.** Add `@project.pendingPublication`
  (`@error`, fix capability `@none`), beside `@project.staleLock`: "a
  publication journal is pending at the workspace root; no snapshot is
  taken until `edit recover --write` completes it", primary span the
  journal's `format` field. The result is `@command.operationalFailure`
  with `workspaceRevision: null`. The alternative is `@project.ioError` at
  the journal's path, with the recovery command in the message, whose
  wording is not a contract.
- **Depends.** Steps 02, 17. Rows `ATK-journal-blocks-every-command`,
  `ATK-journal-blocks-read-only-command`.

### Q47. The recovery command

- **Anchor.** [Q15](#q15-an-edit-over-several-documents),
  [05 Command surface](../../../spec/05-tooling.md#command-surface).
- **Question.** Recovery writes, so it belongs to a writing entry point.
  Which?
- **Recommended answer.** **Hannah.** A command of its own, `vibra
  [GLOBAL...] edit recover [--write]`. Without `--write` it reads the
  journal and returns it as a plan: `documents` with each move's `path`,
  `change`, and digests, `applied: false`; with `--write` it takes the
  lock, verifies each move (a destination whose bytes have the move's
  `before` digest and a reserved file with its `after` digest is pending; a
  destination with the `after` digest and no reserved file is done;
  anything else makes the journal one a person must look at, refused as
  `@data.invalidValue` at that move with nothing changed), completes the
  pending moves in path order, removes the journal, releases the lock, and
  answers the `edit` payload with `applied: true` and the journal's
  `resultingRevision`. It also refuses a journal that names a destination
  the publisher could not have written
  ([Q17](#q17-what-edit-may-write-and-what-confines-it)). The recovery is
  visible as its own command with its own report, which is what honesty
  asks. The alternative is that every writing command first rolls a
  pending journal forward under its lock and then does its own work, with
  the recovery reported in a field the envelope would have to gain.
- **Depends.** Steps 02, 17. Rows `ATK-recover-*`.

### Q48. The slot subject grammar

- **Anchor.** [05 Workspace queries](../../../spec/05-tooling.md#workspace-queries),
  [05 Command surface](../../../spec/05-tooling.md#command-surface) (`SUBJECT`).
- **Question.** The query subject grammar has an entity atom, a position,
  a diagnostic code, and `@workspace`. A test, an import, an `impl` block,
  a section, and a project record have no atom.
- **Recommended answer.** **Hannah.** The four forms of
  [Q1](#q1-how-an-agent-changes-code): a test by its selector; an import by
  its module's atom, `::`, and its local name; an `impl` block by its
  owner's atom and `#impl(TARGET)`, its members and choices with `.`; a
  section by `#` and its keyword; and a data slot by the project file's
  path, `#`, and a field path with keys in brackets. `query` accepts them
  too, so `query @gate.tally.count#do --include source` reads a body alone,
  and the structural and semantic members answer at the slot's node. The
  alternative is to accept a declaration identity (`sha256:…`) as a
  subject for whatever has no atom, which addresses everything at thirty
  tokens a subject and nothing a person can read.
- **Depends.** Steps 07, 15. Rows `V2-TOOL-query-slot-*`,
  `V2-TOOL-edit-subject-*`.

### Q49. The shape of the report

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  (`EditPlan`, `postconditions`).
- **Question.** The report of [Q1](#q1-how-an-agent-changes-code) states
  more than the chapter's `postconditions` hold: effect rows and ceilings
  that change, approvals voided, documents created and removed, and the
  operations as written.
- **Recommended answer.** **Hannah.** `EditPlan` version 2 is
  `{schemaVersion, toolVersion, workspaceRevision, operations, documents,
  edits, resultingDiagnostics, postconditions, voids}`. `operations` is
  the list of operation records as the caller wrote them, one per
  operation, so the plan states what was asked; `documents` is a list of
  `{path, change, revision}` with `change` one of `@changed`, `@created`,
  `@removed` and `revision` absent for a created document; `postconditions`
  are those of [Q19](#q19-what-edit-rename-may-rename-and-what-it-reports),
  with the kinds `@effects` and `@admission`; `voids` is a list of
  `{target: Atom identity: Str kind: Atom subject: Str}` sorted by
  `target`, one per approval in force that the result would void, `kind`
  one of `@file`, `@claim`, `@binding` and `subject` the file's source
  identity, the entry's identity, or the leaf's atom, in the order of
  [Q9](#q9-the-code-of-a-void-approval). The alternative keeps
  `postconditions` to the three identity kinds and reports a row change
  only through the claim it changes, which tells the reader that
  something in the contract changed and not what.
- **Depends.** Steps 09, 15, 17. Rows `V2-TOOL-edit-plan-schema`,
  `V2-TOOL-edit-replace-performs-postcondition-effects`,
  `V2-TOOL-edit-replace-test-voids-approval`,
  `V2-TOOL-edit-insert-module-document-created`.

### Q50. The result of a written plan with errors

- **Anchor.** [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results)
  (the result table).
- **Question.** Under [Q45](#q45-writing-a-plan-the-checker-rejects) a
  plan with resulting errors is written. The result table fixes the
  status by the result: `@command.ok` is "completed and succeeded" and
  `@command.diagnostics` is "static diagnostics prevent admission".
- **Recommended answer.** **Integrator, confirm.** The result is
  `@command.diagnostics`, exit 1, status `refuted`, with `applied: true`
  and `resultingRevision` set: the result states the check's verdict on
  what was written, and `applied` states the commit, as the exhausted
  envelope already separates the two. A written plan with warnings alone
  is `@command.ok`. The alternative is `@command.ok` for every written
  plan with the errors in `diagnostics`, which the table's wording of
  `@command.ok` does not admit.
- **Depends.** Step 17. Rows `ATK-edit-apply-with-resulting-error`,
  `ATK-edit-apply-with-warning`.

### Q51. One journal for one document

- **Anchor.** [Q15](#q15-an-edit-over-several-documents).
- **Question.** For one document the rename alone is all-or-nothing. Does
  a one-document plan, and `fmt --write`, go through the journal?
- **Recommended answer.** **Integrator, confirm.** Yes: one mechanism. The
  journal costs a one-document plan one created and one removed file, and
  it gives one code path, one recovery, and one set of attack rows; a
  second path for one document would need its own rows and its own crash
  argument. The alternative is a direct rename for a one-document plan.
- **Depends.** Step 17. Rows `ATK-journal-one-document`.

### Q52. Directories a plan creates

- **Anchor.** [Q15](#q15-an-edit-over-several-documents), [Q7b](#q7b-who-creates-approvals).
- **Question.** A created module may need a directory, and `approve
  --write` may need `approvals/`. A directory cannot be created under a
  reserved name and moved into place.
- **Recommended answer.** **Integrator, confirm.** Directories are created
  through the held root before the journal exists and are not undone: a
  crash may leave an empty directory the tool created, which is not a
  document, enters no snapshot, and changes what no command reads. The
  architecture and the exit record state it. The alternative is to record
  created directories in the journal and remove them when a plan is
  refused after creating them.
- **Depends.** Steps 17, 18. Rows `ATK-journal-created-directory-stays`.

### Q53. The POSIX adapter's dependency

- **Anchor.** [Q16](#q16---write-on-linux-and-macos); the workspace's
  `Cargo.lock`.
- **Question.** Name-at-a-time traversal needs `openat`, `renameat`,
  `unlinkat`, `fstatat`, `fdopendir`, and `fsync` on a descriptor, which
  the standard library does not expose. Builds are offline.
- **Recommended answer.** **Integrator, confirm.** `vibra-fs-scope` gains a
  `cfg(unix)` dependency on `libc`, which is already in the lock through
  the workspace's dependencies, so the lock is regenerated offline; no
  other crate is added. The alternative is `rustix`, which is not in the
  lock and cannot be fetched offline.
- **Depends.** Step 04.

### Q54. What the adapter promises on each platform

- **Anchor.** [Q16](#q16---write-on-linux-and-macos),
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies).
- **Question.** The guarantees of the three platforms differ in known
  places. Where is each difference recorded, and does any row pass by
  assuming another platform's behaviour?
- **Recommended answer.** **Integrator, confirm.** The differences are the
  table of the [architecture](architecture.md#platform-differences),
  repeated in the crate's documentation and in the exit record; every row
  whose expected outcome differs by platform states both outcomes and
  asserts the one of the platform it runs on; a row whose object the
  platform cannot make prints `NOT RUN` with the reason, as M2's rows do.
  The alternative is to assert the weaker of the behaviours everywhere,
  which would make a Windows row pass on a read-only destination that
  POSIX replaces.
- **Depends.** Steps 03, 04, 17, 42.

### Q55. What the `reference` command leaves under `docs/`

- **Anchor.** [Q38](#q38-the-reference-command).
- **Question.** With the references printed by a command, is anything
  still committed under `docs/reference/`, and how is it kept equal to what
  the command prints?
- **Recommended answer.** **Integrator, confirm.** One file,
  `docs/reference/README.md`, written by hand, that names the six kinds and
  the command that prints each, and nothing generated; a host test checks
  that the README names every kind the command accepts and no other, so
  the one committed file cannot drift from the surface. The alternative is
  to commit the generated documents as well, with a drift test that
  regenerates and compares them, which keeps a second copy of what the
  command already prints.
- **Depends.** Steps 33, 34. Rows `reference::readme_names_every_kind`.

## Where the tree contradicts the M3 chapters

These are not open questions. Each is a place where the code as it stands
differs from the specification, with the step that replaces it.

| Where | The tree | The specification | Step |
| --- | --- | --- | --- |
| `crates/vibra-cli/src/inventory.rs` | `query`, `eval`, `edit fix`, `edit rename`, `edit imports`, `lint` are `supported: false` | available in M3 | 07, 13, 30, 28, 29, 32 |
| `crates/vibra-diagnostics/src/registry.rs` | every code's fix capability is `@none` | `edit fix` needs a `@safe` code (Q21) | 30 |
| `crates/vibra-conformance/src/standard.rs` | no handler for `query`; `eval` and `edit` are no operations | `query` observes "the versioned query result" (Q30, Q31) | 02, 07, 13, 15 |
| `crates/vibra-workspace/src/snapshot.rs` | no `approval` record is captured | the revision has `approval` records (Q7) | 02, 12 |
| `crates/vibra-schema/schemas/v2/command-result.json` | payloads for `help`, `fmt`, `check`, `test`, `run` only | every payload of the table | 02 and each command's step |
| `crates/vibra-types/src/check/mod.rs` | `CheckResult` keeps declarations' types and obligations, no fact per node | a query reports expected and observed types at a position | 10 |
| `crates/vibra-workspace/src/format_plan.rs` | `fmt --write` writes a temporary file and renames it with the standard library's path functions, outside the scoped adapter | authority follows the opened directory; the engine writes through the held root | 03, 17 |
| `crates/vibra-interp/src/evaluate.rs` | the test entry builds its machine with no bound on reductions | every executing command runs under a published limit on work (Q27) | 20 |
| `crates/vibra-fs-scope/src/lib.rs` | the only replacement is truncate-and-write on a handle, which "can leave the file empty or holding a prefix"; no rename, no remove, no adapter off Windows | an interrupted application is never reported as applied (Q15); `--write` on three platforms (Q16) | 03, 04 |
| `crates/vibra-host/src/system/fs.rs` | `SUPPORTED` is `cfg!(windows)` | `@host.fs.directory` has a driver on the three platforms (Q16) | 04 |
