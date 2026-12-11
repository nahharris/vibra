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

  **Slot subjects.** A slot is addressed by an ordinary atom
  ([Q48](#q48-the-slot-subject-grammar)): `.` is the only separator, and a
  part is a word, a string, or a literal value in parentheses. Each part is
  a key at the node the previous parts reached, and the keys of the kinds a
  node offers cannot collide, so no punctuation carries a sort. `query`
  accepts the same atoms:

  | Slot | Subject | Example |
  | --- | --- | --- |
  | a declaration with an entity atom: a `type`, an `interface`, a `fn`, a `proc`, a module value, a member, a case, an associated type | its canonical atom | `@gate.tally.count`, `@app.model.Shape.circle` |
  | a test | its module's atom and the test's name as a string part | `@tests.main."counts"` |
  | an import | its module's atom and the local name it binds | `@app.math.str` |
  | an `impl` block | its owner's atom, the reserved word `impl`, and the target's canonical text ([Q46](#q46-the-anchor-of-an-impl-block-and-the-subject-key)) as a string part; a member or a choice of the block follows as a word | `@app.model.User.impl."Printable"`, `@app.list.List.impl."Iter(U8)".next` |
  | a module file | its atom, whether or not its file exists; a word at a unit or at a directory of modules selects the directory when one of that name holds a module, else the module file | `@gate.util` |
  | a section of a declaration | the declaration's subject and the section's reserved word | `@gate.tally.count.do`, `@gate.main.main.performs`, `@app.config.limit.be` |
  | the project file of a local package, or one of its records, lists, or entries | the file's workspace path as a string part, then field names as words, a record of a list keyed by `name` or a dict entry by its key as a value or string part, a list entry by its position | `@"project.vibon".targets.(@gate).effects`, `@"project.vibon".targets.(@gate).grants.(@notes.reader)`, `@"gate-pure/project.vibon".dependencies."money"` |
  | the n-th of several candidates one part selects (an ill-formed state a written plan may leave) | the ambiguous part, then the ordinal as a value part, counting from 0 in source order | `@app.math.str.(1)`, `@tests.main."counts".(1).do` |

  A section slot exists for every section the construct admits
  ([01 Grammar](../../../spec/01-source-language.md#grammar)), written or
  not: `replace` on an absent optional section writes it, `remove` deletes
  it, and `replace` on a required section rewrites it. A position subject
  (`path:offset`) is not a slot and not an atom: positions are for reading.

  **Operations.** Three written operations, three derived ones, and the
  plan that holds several:

  | Command | Operation | `TEXT` |
  | --- | --- | --- |
  | `edit replace SUBJECT TEXT [--write]` | the node at the slot is replaced | the new source text of exactly one node of the slot's kind: a whole declaration (`fn … endfn`, `use … enduse`); a section's operand after its keyword (`{n: I32}`, `n: I64`, `Ordered.greater(n 0i32)`, the statements of a body, `@public`, `"""…"""`); a module's whole text; a VIBON value for a data slot |
  | `edit insert SUBJECT TEXT [--write]` | one or more items are appended to a container: a module (created, with its directories, when its file does not exist), a `type`, an `interface`, an `impl`, a project list or dict | the source text of one or more items of the container's kind, as they are written inside it; a `use` goes into the import block in sorted position; every other item at the end of its group |
  | `edit remove SUBJECT [--write]` | the node at the slot is removed: a declaration, an import, a test, an `impl`, a member, a case, an optional section, a module and its file, a project entry | none |
  | `edit rename SUBJECT NEWNAME [--write]` | the tool finds every token resolution binds to the identity and renames it ([Q19](#q19-what-edit-rename-may-rename-and-what-it-reports)) | none; the agent could not write this plan, since the references are the tool's to find |
  | `edit imports PATH [--write]` | the tool sorts a module's imports and removes the unused ones ([Q20](#q20-what-edit-imports-does)) | none |
  | `edit fix SUBJECT [--write]` | the tool applies the one safe fix at the subject ([Q21](#q21-which-codes-gain-a-safe-fix)) | none |
  | `edit plan OPERATIONS [--write]` | several operations checked and applied as a unit, because a change of a signature and of its call sites has no well-typed intermediate state | `OPERATIONS` is one VIBON list of operation records, `{kind: @replace subject: Atom text: Str}`, `{kind: @insert subject: Atom text: Str}`, `{kind: @remove subject: Atom}`, `{kind: @rename subject: Atom name: Str}`, `{kind: @imports path: Str}`, `{kind: @fix subject: Atom}`; every subject is resolved against the capture |

  `TEXT` and `OPERATIONS` are one canonical VIBON value each, as `DATA` is
  for `project add`: `TEXT` is a VIBON string, quotes included, so a shell
  passes it inside single quotes. Each single-operation command is the
  one-element plan, so the engine has one entry. `edit body` is not a
  command: the section slot `.do` is the body edit at the same token cost,
  and the general mechanism is strictly more general. The operand `TEXT` of
  `replace` is exactly one node; that of `insert` is a list of items; the
  two are distinct kinds and the batch says so for the chapter.

  **Well-formed by construction.** New text is parsed as exactly the kind
  of node its slot holds, and the parse must consume the whole text. A text
  whose parse fails (an unterminated string or doc string, an unmatched
  delimiter), or that holds a closer, a section keyword, a second
  declaration, a second operand, or any token after the node, is a
  **syntax rejection** of the operation: `@command.diagnostics` with the
  syntax diagnostics located in the text (source identity `<text>`, or
  `<operations>[i].text` in a plan), `plan: null`, nothing staged. It is
  kept distinct from a checker rejection of the result, which is a plan with
  `resultingDiagnostics` ([Q45](#q45-writing-a-plan-the-checker-rejects)).
  The parsed node is then placed in the document's tree where the grammar
  requires it (a `use` first, a section at most once and in canonical
  order, `do` last); the formatter prints the composed tree; and the printed
  document is parsed again and must have the intended shape: the edited slot
  holds the node and every other slot the node it held before. The shape is
  compared in the formatter's canonical form, **canonical shape equality**:
  two nodes have one shape when their canonical texts
  ([Q2](#q2-canonical-source-text)) are equal, and comments are compared by
  attachment, each before the form it preceded. Tokens are not compared,
  because the formatter may rewrite them: a `performs {}` written in the
  text is dropped by the print and an atom part is respelled, and neither
  is a change of shape. No text is spliced into text, so a valid fragment
  that would change shape under splicing keeps its shape: a body ending in a
  line comment does not comment out `endfn`, and a `use` inserted under a
  leading comment leaves the comment with the form it preceded. The
  property is the formatter's: printing a tree then parsing the print gives
  the tree back up to its own normal form. A plan is writable only after
  that check; a composed document the reader rejects is
  a syntax rejection of the plan (removing the only case of a variant, or
  replacing `of` while cases remain, leaves a `type` with neither
  alternative of the grammar). An operation that is ill-formed is invalid
  input: a slot that selects nothing, a required section removed, an insert
  into something that is not a container, a section a construct does not
  admit, a subject in `@std` or in a vendored tree
  ([Q17](#q17-what-edit-may-write-and-what-confines-it)), an operand that
  is not a VIBON string. A subject that selects several candidates with no
  ordinal part to settle it is `@tool.invalidPlan` with each candidate
  related ([Q18](#q18-overlapping-operations-and-the-order-of-a-plan)).

  Context-dependent structure follows from the one rule and needs none of
  its own: a representation switch is the plan that removes every case and
  replaces `.of`, valid as a unit; a guard's `else` is part of the guard
  section's operand (`requires expr [else expr]`), so replacing `.requires`
  restates both and removing it removes both; an `impl`'s choice is the
  word part after the block (`@app.list.List.impl."Iter(U8)".Item`); a dict
  entry of the project file is its key as a value or string part; an empty
  module is a valid document (`replace @app.util '""'` leaves the empty
  text); `insert` on a module whose file does not exist under an existing
  unit creates it, while an atom whose first part names no unit selects
  nothing, and one whose word selects a directory of modules
  (`src/app/text/child.vib` exists) selects that directory, which is no
  container of items, so the insert is invalid input and never a collision.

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
  witness changes, with the per-use facts that changed; each written
  ceiling, each performed row, and each admission ceiling that grows or
  shrinks; each binding recipe that changes; each approval the result would
  void and why; each document created, changed, or removed, and after a
  write whether it was written; and the resulting diagnostics
  ([Q19](#q19-what-edit-rename-may-rename-and-what-it-reports),
  [Q49](#q49-the-shape-of-the-report)). No write is begun before the
  report is rendered and fits the output bound
  ([Q58](#q58-no-write-without-its-report)); a preview is not required
  before a write, since the applied result carries the full report. The
  agent's own account of a change is never the record.

  **Token cost.** For each operation, the exact command line an agent
  writes for a realistic change of the gate program, as PowerShell passes
  it (single quotes keep the inner double quotes, the parentheses, and the
  `@`; `sh` quotes the same way), and what it restates:

  | Change | Command | Restated |
  | --- | --- | --- |
  | a body repair | `vibra --format json edit replace @gate.tally.count.do '"return I32.add(total 1i32)"'` | the new body alone |
  | a result type | `vibra --format json edit replace @gate.tally.count.returns '"count: I64"'` | the one section |
  | a signature and its call sites | `vibra --format json edit plan '[{kind: @replace subject: @gate.tally.count.takes text: "{lines: List(Str) start: I64}"} {kind: @replace subject: @gate.main.main.do text: "…"}]'` | the two sections that change |
  | a wider ceiling | `vibra --format json edit replace @gate.main.main.performs '"{EnvReadArgs DirList DirReadText DirWriteText StdoutText}"'` | the row |
  | a target's admission ceiling | `vibra --format json edit insert '@"project.vibon".targets.(@gate).effects' '"@std.fs.DirWriteText"'` | the one entry |
  | a contract | `vibra --format json edit replace @gate.tally.count.requires '"Ordered.greaterOrEqual(start 0i64)"'` | the predicate |
  | a new declaration | `vibra --format json edit insert @gate.tally '"fn clamp takes {n: I64} returns m: I64 do … endfn"'` | the declaration |
  | a new module | `vibra --format json edit insert @gate.util '"use @std.str enduse fn … endfn"'` | the module's text |
  | a test's body | `vibra --format json edit replace '@tests.main."counts".do' '"…"'` | the body |
  | an `impl` member's body | `vibra --format json edit replace '@app.model.User.impl."Printable".render.do' '"return value.name"'` | the body |
  | a removal | `vibra --format json edit remove @gate.tally.old` | nothing |
  | a rename | `vibra --format json edit rename @gate.tally.count tally` | the new name |

  A unified diff restates three lines of context on each side of every
  hunk, must get line numbers and context bytes exactly right, and nothing
  checks that a hunk is one node. A slot edit restates the node and
  nothing else, and the formatter lays it out.
- **Depends.** Steps 02, 09, 11, 17, 19, 25, 39, 42. Rows `V2-TOOL-edit-*`
  of step 17, `ATK-edit-slot-*`, `ATK-edit-compose-no-splice`,
  `ATK-edit-plan-overlap-refused`.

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
- **Depends.** Steps 07, 08, 13. Rows `V2-TOOL-claim-comment-same`,
  `V2-TOOL-claim-layout-same`, `V2-TOOL-claim-vector`,
  `ATK-witness-vector-framing`, and every row of step 07.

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
    `guards` (`@requires`, `@ensures`), no `representationAccess`.
  - `type`: `representationAccess` (the resolved visibility of its
    representation), `signature` (its binders and, for a type declared
    with `of`, the representation type as `typeInfo`; a variant type has
    none, its cases being in `members`), `guards` (the `@where` rows),
    `implementations` (every nested `impl`, sorted), empty `defaults`, and
    `members` with one entry per case and per member callable
    ([Q41](#q41-members-in-a-claim)), so adding, removing, or renaming a
    member or a case changes the type's claim.
  - `case`: `signature` whose `typeInfo` is the record of its fields, or
    the empty tuple for a fieldless case.
  - `interface`: its claim is its contract: `signature` holds its binders
    with their bounds and no `typeInfo`, since an interface is no type, so
    a changed bound changes the claim; `kind` is `@interface` for every
    interface; and the shape of every required member and
    associated type is in `members` ([Q41](#q41-members-in-a-claim)), so
    adding a member or an associated type changes the interface's claim,
    and a `@proc` entry there is what makes an operation interface.
    Each member keeps a claim of its own, so a member's claim stays
    queryable; a default member's body is in witnesses only.
  - associated type: `signature` absent; `kind`, `access`.
  - module value: `signature` with `binders: []` and the written type.
  - `test`: `kind: @test`, described as a procedure: `signature` is
    `{binders: [] typeInfo: {kind: @proc parameters: P labels: [:] result:
    @void effects: R}}`, `P` is `[]` or the type `@std.test.TestWorld` when
    `takes` is written, `R` the written row (empty when `performs` is
    omitted); `defaults: [:]`, no guards.
  - the entry of a target: `targets` with one fact per target; every other
    declaration writes `targets: []`.
  A `doc` string is in no claim: the chapter's list of what a claim covers
  names signatures, defaults, anchors, representations, guards,
  implementations, and bindings, and documentation is none of them. The
  order of `given` entries is in no claim: a `given` section is a finite map
  from a header parameter to its bound, each bound is written on its
  binder, and binders are in header order, so the order of the header's
  type parameters is in a claim and binder references index it. Nothing
  inferred by the checker enters a claim: a claim is the public contract as
  written, resolved to identities. The theory is content addressing of the
  interface, not of the implementation.
- **Depends.** Step 08. Rows `V2-TOOL-claim-kind-*`,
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
- **Depends.** Step 13. Rows `V2-TOOL-witness-member-edit-changes-owner`,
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
  (step [12](steps/12-semantic-facts.md)) from the hook that made it as a
  list of `{from, to, kind, site, instantiation}`, `site` the node the
  choice was made at and `instantiation` the canonical text of the receiver
  and type arguments, so two sites that select one declaration at different
  instantiations are two edges and the witness of
  [Q57](#q57-the-witness-records-each-use) rebuilds each from the export
  and from nothing else; `kind` is one of `@implementationMember` (the
  member of the `impl` a call through an interface selects, a destination
  dispatch included),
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
  changing any project byte. Both kinds of edge enter the record **per
  use**, not as a set: each member lists which name token binds to which
  identity and which choice was made at which site
  ([Q57](#q57-the-witness-records-each-use)), so that equal witness implies
  equal meaning.
- **Depends.** Steps 12, 13. Rows `V2-TOOL-witness-std-reference`,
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
  | the order of `given` entries | same | same (each bound is on its binder) | changes | changes |
  | the order of a header's type parameters | same | changes | changes | changes |
  | the order of a declared type's fields or cases, or of a case's fields | same | changes (the type's, and the case's for its fields; `order` holds it) | changes | changes |
  | a member or a case added to a type, or an abstract member or associated type added to an interface | same | changes (the owner's) | changes (the owner's text) | changes |
  | a rename or a move to another module | changes, and every member's | changes, and every claim whose signature names it | changes, and every dependent's | changes |
  | a binding or policy of a target the declaration enters | same | changes (the entry's) | same | changes |
  | a change in a declaration it resolves to or selects, in a dependency or in `@std` | same | same unless a named type's anchor changed | changes | changes |
  | the toolchain | same | same | same unless a library declaration's text changed | changes (the `toolchain` record) |
  | the absolute path of the checkout, the platform, the build directory of the toolchain | same | same | same | same |

- **Depends.** Steps 08, 13, 14. Rows `ATK-identity-path-independent`,
  `ATK-identity-crlf-same-claim`, `V2-TOOL-claim-rename-changes`,
  `V2-TOOL-witness-dependency-change`, `V2-TOOL-revision-crlf-differs`,
  `V2-TOOL-witness-escape-differs`, `V2-TOOL-witness-string-line-ending`,
  `V2-TOOL-witness-empty-section-same`,
  `V2-TOOL-witness-representation-explicit-differs`,
  `V2-TOOL-witness-doc-indentation-differs`,
  `V2-TOOL-claim-given-order-same`, `V2-TOOL-claim-header-order-changes`,
  `V2-TOOL-fix-identity-field-order`, `V2-TOOL-fix-identity-case-order`.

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
  sorted by `sourceId`, `digest` the SHA-256 of the file's exact bytes, the
  **pinned set**); `selection` (list of `Atom` test selectors sorted by
  their canonical text, the acceptance selection,
  [Q59](#q59-one-selector-everywhere)); `toolchain` (`Str`, the SHA-256 of
  the canonical bytes of the `@toolchain.v2` record).

  **What an approval pins.** The revision's records and the pinned set are
  two things. The revision hashes every record the snapshot read: the
  `project` record, each `dependency` record (a dependency's project file),
  the `lock` record when the snapshot read one, every `source` record,
  every `approval` record, and the `toolchain` record. The pinned set is
  decided by source kind from those same records, by one rule and no list:
  every `project`, `dependency`, and `lock` record, and every `source`
  record of `@tests` and of a dependency unit. It never holds a `source`
  record of the project's own targets, which are the code under repair; it
  never holds an `approval` record, its own or another target's, since a
  first approval is written with its own record absent and a renewal would
  pin the bytes it replaces; and it never holds the `toolchain` record,
  which the `toolchain` field covers. A lock is pinned exactly when the
  snapshot reads it, which chapter 04 says it does not for a project whose
  dependencies are all `@path`, so the approval of such a project lists no
  lock and the capture is never asked for a pin it cannot give. By source
  kind: `@tests` modules, the root project file, every dependency's project
  file and modules, and the lock when a Git dependency is declared.

  **One limit.** A helper that lives in one of the project's own targets is
  code under repair, so an approval does not protect it even when a test
  imports it (a program may name the libraries of its own package, chapter
  04). Evidence belongs in `@tests` or in a dependency. The `approve`
  presentation lists the units whose modules are not pinned as
  `codeUnderRepair`, and the exit record repeats the limit.

  The document's identity is `sha256:` and the SHA-256 of the file's
  bytes, so a person computes it with any hashing tool
  ([Q40](#q40-the-approval-pin-and---expect-approval)). The writer writes
  the canonical bytes of the record, so the two agree for a document it
  wrote; a document whose bytes are not canonical is an approval under its
  file's hash, and no fault. The
  writer is the command of [Q8](#q8-the-command-that-presents-authority);
  the reader is every command that takes a snapshot, which captures the
  entries of `approvals/` whose name ends `.vibon` and does not begin with
  `.` as `approval` revision records and states each one's state
  ([Q61](#q61-the-approvals-an-envelope-states)); a `.vibon` name that is
  no target of the project is a fault, and every other entry is ignored.
  `approve --write` creates `approvals/` when it is absent, through the
  held root ([Q7b](#q7b-who-creates-approvals)). No signature or user
  identity is recorded in this release: the approver is whoever may write
  the tree, version control is the record of who did, and the pin of Q40 is
  what an approved run checks against. A document with an unknown field or
  a wrong shape is rejected under the schema rules.
- **Depends.** Steps 14, 18, 20. Rows `V2-GRANT-approval-decode-*`,
  `V2-GRANT-approval-current`, `V2-GRANT-approval-stale-project-file`,
  `V2-GRANT-approval-stale-dependency`,
  `V2-GRANT-approval-pinned-set-by-kind`,
  `V2-GRANT-approval-helper-in-own-target-not-pinned`,
  `ATK-approval-lock-pinned-when-read`,
  `ATK-approval-pinned-set-first-renewal-two-targets`,
  `ATK-approval-no-signature-is-data`,
  `ATK-approve-write-creates-directory-once`.

### Q7b. Who creates `approvals/`

- **Anchor.** [Q7](#q7-the-approval-document-and-who-writes-it);
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies) rule 4.
- **Question.** The approval's destination is a directory no project
  starts with. Who creates it?
- **Ruling (Hannah).** `approve --write` creates `approvals/` when it is
  absent, as one directory directly under the held root, before its
  document is staged ([Q15](#q15-an-edit-over-several-documents)), and
  never creates anything else. A directory is not a document: its creation
  changes no snapshot, and a write that stops after creating it leaves a
  tree every command reads as before
  ([Q52](#q52-directories-a-plan-creates)).
- **Depends.** Step 20. Rows `ATK-approve-write-creates-directory-once`,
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
- **Depends.** Steps 18, 20. Rows `ATK-approve-*`.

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
- **Ruling (Hannah; refined by the review ruling F13).** The code is new:
  Add `@project.staleApproval` (`@error`, fix capability `@none`), beside
  `@project.staleLock`: "the approval the caller pinned with
  `--expect-approval` is missing, has another identity, or is stale: its
  entry claim, pinned files, selection, or toolchain no longer match the
  snapshot", primary span the approval's `format` field when the document
  exists, else no location; related to the changed field of the approval
  and, for a pinned file, offset 0 of that file. The refinement: without a
  pin a stale approval refuses nothing, so it cannot be a diagnostic of
  level `@error` that ordinary gating would turn into a refusal of `test`
  or `run`. Without a pin a stale approval is a **fact**, stated in every
  envelope's `approvals` list with its state and every cause that is
  independently known ([Q61](#q61-the-approvals-an-envelope-states)), and
  no diagnostic is raised. The code is raised only against a pin, and one
  fault is reported once: when the causes hold `@binding`, the one
  diagnostic is `@grant.invalidBinding` at the recipe ("unapproved"),
  related to the other causes; otherwise it is `@project.staleApproval`
  related to each cause. The order of causes (a pinned file, a binding, the
  entry's claim, the selection, the toolchain) is the order the state's
  `causes` list uses too.
- **Depends.** Steps 14, 18, 20, 23, 40. Rows `V2-GRANT-approval-stale-*`,
  `V2-GRANT-approval-unapproved-binding`, `V2-GRANT-approval-one-fault`,
  `ATK-approval-state-stated`, `ATK-approval-expected-*`.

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
- **Command.** `vibra --format json edit replace @tests.helpers.setup.do
  TEXT --write`, with and without `--expect-approval`.
- **Ruling (Hannah, round 2; refined by the review ruling F13).** An
  approval refuses nothing by itself; a pin does. Without
  `--expect-approval`, an edit that changes the entry's claim, a binding or
  policy, or a pinned file is an ordinary edit: its plan states, before
  anything is written, which approvals the result voids and why (`voids`,
  [Q49](#q49-the-shape-of-the-report)); the applied result repeats it;
  afterwards the approval is stale and every command states so as a fact in
  its `approvals` list ([Q61](#q61-the-approvals-an-envelope-states)), with
  no diagnostic, until a person approves again. With `--expect-approval D`,
  a command whose result would void `D` is refused with nothing written:
  `@tool.actionDenied`, no location, related to every voiding cause in
  the order of [Q9](#q9-the-code-of-a-void-approval) (the pinned file at
  offset 0, the recipe, the entry, the selector, the toolchain digest: the
  one list of causes, every member admitted here as in `causes` and in
  `voids`), the plan returned with `applied:
  false`, result `@command.diagnostics`; and a command that starts with `D`
  missing, replaced, or stale is refused as Q40 says. The pin is the
  person's boundary, kept outside the tree. The registry row of
  `@tool.actionDenied` widens to "an MCP or tool action the server's
  permissions, or an approval the caller pinned, deny". `fmt --write` and
  `lint --write` on a pinned file are the same: without a pin they write
  and their result carries the approvals they void and why, with a pin they
  are refused. The sentence of 05 is restated in the
  [specification batch](spec-batch.md): an edit may change a pinned test,
  a claim, or a policy; its plan states which approvals the result voids;
  under a pin an edit whose result would void the pinned approval fails
  with nothing written.
- **Depends.** Steps 17, 19, 30, 31, 32, 34. Rows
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
  `--expect-approval`, `run` and `test` behave as in M2. With one, every
  command that takes a snapshot states its state as a fact
  ([Q61](#q61-the-approvals-an-envelope-states)) and refuses nothing. With
  `--expect-approval` ([Q40](#q40-the-approval-pin-and---expect-approval))
  the named approval must be in force. Requiring one everywhere would make
  every M2 case stale.
- **Depends.** Step 14. Rows `V2-GRANT-approval-absent-runs`,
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
- **Depends.** Steps 11, 19. Rows `V2-TOOL-edit-plan-document-revision`,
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
- **Depends.** Step 11. Rows `V2-TOOL-edit-plan-fields`,
  `ATK-edit-apply-fingerprint-mismatch`.

### Q14. A stale edit on the command line

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [v0.0.2 release gate](../README.md#release-gate), step 3.
- **Question.** Over MCP a write "needs a plan returned earlier", so a
  stale plan is natural. On the command line a mutating command previews
  and applies in one run, so the agent of the release gate cannot produce
  the "stale edit" the gate asks it to show rejected.
- **Command.** `vibra --format json edit replace @gate.tally.count.do TEXT
  --write` after another file changed.
- **Ruling (Hannah, round 2; refined by the review ruling F9).** Add one
  option to every mutating command: `--expect-revision DIGEST`, the
  workspace revision the caller planned against. Without it `--write`
  applies to the current snapshot. With it, a different revision is
  `@tool.stalePlan` with nothing written, `applied` as the plan's
  documents give it (`false` for a plan with a document), and the plan
  the caller would have got. Independently of the option, the publisher
  replays every observation of its captures before its first move
  ([Q17](#q17-what-edit-may-write-and-what-confines-it),
  [Q51](#q51-the-observations-a-capture-records-and-the-commit-replays)).
  The refinement:
  the option identifies the input a plan was computed from and nothing
  else; a preview before a write is not required of the tool, because the
  applied result always carries the full report and a write whose report
  cannot be returned is never committed
  ([Q58](#q58-no-write-without-its-report)). The repair scenario's
  registration still requires a preview before the apply, with the same
  operations and the preview's revision, as the grader's rule, not the
  tool's ([Q39](#q39-who-seeds-who-repairs-and-what-the-pass-rule-is)).
  This is optimistic concurrency: the caller states the version it read,
  and the writer refuses on a mismatch. The alternative was to require the
  option on every `--write`, which makes every write a two-command
  exchange.
- **Depends.** Steps 02, 19, 40, 42. Rows `ATK-edit-apply-stale-document`,
  `ATK-edit-apply-expect-revision`,
  `ATK-edit-apply-same-revision-different-operations`, and the row
  "expect-revision parsed" of step 02.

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
- **Ruling (Hannah, 2026-11-28).** Applied, **written document by
  document** under the locks of [Q56](#q56-the-coordination-file): the plan
  is still one plan, computed, checked, and reported as one; each document
  is staged under its reserved name, flushed, and put in place by one atomic
  replacement, a removal is one unlink, and the moves go in path order. The
  design, whose every part the
  [architecture](architecture.md#3-the-edit-path-on-real-files) states:
  1. The writer holds the exclusive lock of every package of its set from
     before its first read until its last move. The preflight of every
     destination (a directory or a link in its place, a second hard link,
     another device or mount, the read-only attribute on Windows) runs
     before any file is staged, so what is known to fail fails before
     anything is written.
  2. Every directory a created module needs is created first, through the
     held root, and its parent flushed. Every new content is written and
     flushed under its reserved name, `.<leaf>.vibra-publish` in the
     destination's directory, derived from the destination, before the
     first move. A reserved file left by a dead writer is disposable: a
     later writer removes it under its exclusive lock, and no reader reads
     it.
  3. The moves run in path order: a rename of the reserved file over the
     destination with replace and POSIX semantics, a rename into a name
     that must not exist for a created document, or a removal of the
     destination; after a rename the writer checks, through the handle it
     kept on the staged file, that the destination now names the object it
     staged; each move is followed by its directory's flush before the next
     move; a document is `written` once its move returned and `durable`
     once that flush returned
     ([Q47](#q47-the-result-of-a-write-that-fails-between-two-moves)). Then
     the locks are released.
  4. **A true result.** A move that fails after another succeeded stops the
     write; the result says exactly which documents were written and which
     were not, the revision is computed by capturing the tree as it is,
     and the report is marked as describing the plan and not the tree
     ([Q47](#q47-the-result-of-a-write-that-fails-between-two-moves)).
  5. **No vibra command reads between two moves.** A capture holds the
     shared lock of every package of its set, so it reads the tree before a
     write or the tree after it ([Q56](#q56-the-coordination-file)).
  6. **The stated limit.** A process that dies between two moves leaves
     some documents new and some old, as another program reading between
     two moves sees them. No command issued a report for that tree, so
     nothing false was said; the next command reads it as it is and names
     it by its own revision; a caller's `--expect-revision` does not match
     it; version control shows it. Under a pin the limit has one more
     sentence: the pin admits the result of a completed write, and an
     interrupted write can leave the approval stale, which every later
     command states and a pinned one refuses. The architecture and the exit
     record repeat it.
  7. **Durability** is a statement apart from the move: what is flushed
     before a result says a document is `durable` (the bytes under the
     reserved name before the move, the directory after it), what each call
     is documented to make durable, and what is an assumption, is stated
     per platform in the architecture. There is no ordering protocol beyond
     that.
  8. One mechanism serves one document and several: `fmt --write`,
     `lint --write`, every `edit … --write`, and `approve --write` go
     through the same staging and move, one code path and one set of
     attack rows.

  **The theory.** Atomicity over several files across a crash needs
  write-ahead logging, which is a transaction manager: a durable redo
  record, a recovery procedure, and a replay every reader must honour. The
  honesty the principle asks for does not rest on the write path at all:
  anything can change the tree behind the tool (an editor, a checkout), so
  every command derives what it says from what it reads, the revision, the
  identities, and the approvals' state. What the write path owes is
  isolation between vibra commands, which Q56 gives, and a true result,
  which item 4 gives. The sentences of 05 are restated in the
  [specification batch](spec-batch.md) as what is actually promised: a
  destination's name never refers to a partial document, every vibra
  command reads the tree before a write or after it, a result says which
  documents were written, and "a backend that cannot replace a document by
  one rename, cannot create a file exclusively, or cannot lock a file
  refuses before writing". The alternative, which Hannah declined, was
  atomicity across a crash through a write-ahead journal at the workspace
  root with a recovery command, which did not converge under two rounds of
  repair.
- **Depends.** Steps 05, 06, 19, 30, 34. Rows `ATK-publish-*`,
  `ATK-coordination-*`, `ATK-edit-apply-several-documents`,
  `ATK-edit-apply-written-per-document`,
  `ATK-edit-apply-move-failed-after-another`,
  `ATK-edit-apply-killed-between-moves`,
  `V2-TOOL-edit-rename-several-documents`.

### Q16. `--write` on Linux and macOS

- **Anchor.** [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies) rule 6,
  [04 Startup order](../../../spec/04-programs-and-packages.md#startup-order)
  ("In this release `@host.fs.directory` has a driver on Windows only"),
  [M2 architecture](../m2/architecture.md#3-fake-and-real-drivers).
- **Question.** The engine writes through the held workspace directory
  with the real-name and no-link guarantees of `vibra-fs-scope`, which has
  a Windows implementation only. What does `--write` do elsewhere?
- **Ruling (Hannah).** `vibra-fs-scope` gets its Linux and macOS
  implementation in M3 (step [06](steps/06-posix-adapter.md)): a held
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
- **Depends.** Steps 05, 06, 19. Rows `ATK-posix-*`, every `ATK-publish-*`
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
  of a `@path` dependency beneath the root, wherever its directory lies,
  the workspace's `dep/` included), a module that does not exist yet under
  such a unit's root, and the project file of a local package
  ([Q44](#q44-the-project-file-and-path-dependencies-under-the-tool)),
  decided from the unit list of the snapshot captured under the hold,
  never from the plan's path ([Q64](#q64-a-path-dependency-under-dep)). A
  vendored tree, the lock, anything under `approvals/`, and `@std` are
  never destinations: a vendored tree's identity is the lock's content
  hash, so writing into it would make the tree misstate what it is, which
  is the one thing the principle forbids; the lock is `project sync`'s; an
  approval is written by its own transaction kind to the one destination
  its target's name derives. A vendored tree is one the lock names, under
  the workspace's `dep/`; this release captures no lock, so a file under
  the workspace's `dep/` that no package declared by `@path` holds is
  closed as a vendored tree is. A confined `.vib` or `.vibon` file that is
  no module, no project file, no approval, and no lock is a destination of
  syntax-only formatting alone
  ([Q63](#q63-syntax-only-formatting-of-a-confined-file)). A subject in
  `@std` or in a vendored tree is invalid input. **How.** The publisher opens
  the workspace root once as a held directory and reaches every
  destination's directory from it one real name at a time through the
  scoped adapter, so a link anywhere on the path, a component whose real
  name differs, or a path with a `..` is refused before any write; it
  creates, writes, and renames only under the reserved name of
  [Q15](#q15-an-edit-over-several-documents), removes only a reserved file
  and a destination the plan removes, creates a directory only for a module
  or an `approvals/` the plan creates, and creates a file only as a
  reserved file or a package's coordination file. An architecture test
  lists every call that creates, writes, renames, locks, or removes a file
  or a directory in `vibra-workspace` and allows the publisher. **When.** A
  write computes its plan and writes inside one exclusive hold over its
  whole package set ([Q56](#q56-the-coordination-file)), so no vibra
  command changes an input between its capture and its last move; against
  other programs it replays, just before its first move, every observation
  its captures recorded ([Q51](#q51-the-observations-a-capture-records-and-the-commit-replays)),
  the edited documents and every unedited one, the absences included, and
  refuses as `@tool.stalePlan` on a difference; checks each destination's
  bytes against the plan's document revision and each edit's fingerprint;
  admits the pin on the pre-state and on the result; and only then stages
  and moves. A package another command holds is `@project.busy`, a
  retryable outcome, never a failure of the workspace and never a file a
  person removes: the lock is the operating system's and dies with its
  holder. The hold governs every vibra writer: `fmt --write`, every
  `edit … --write`, `lint --write`, and `approve --write`. It cannot
  govern an editor or another tool; against those the window is the
  interval between the last replayed observation and the move, and the
  result names the revision that was validated as `resultingRevision`'s
  predecessor, the plan's `workspaceRevision`. A read-only command holds the
  shared locks of its set while it captures and writes nothing.
- **Depends.** Steps 05, 06, 17, 19, 25. Rows `ATK-edit-apply-symlink-refused`,
  `ATK-edit-apply-alias-refused`, `V2-TOOL-edit-std-subject-invalid`,
  `V2-TOOL-edit-vendored-subject-invalid`,
  `V2-TOOL-edit-path-dependency-subject`,
  `V2-TOOL-edit-path-dependency-under-dep`, `ATK-edit-writers-enumerated`,
  `ATK-edit-apply-unedited-input-changed`,
  `ATK-edit-apply-absent-input-appeared`,
  `ATK-edit-apply-two-writers-one-revision`,
  `ATK-coordination-reader-blocked-by-writer-busy`,
  `ATK-read-only-tree-unchanged`.

### Q18. Overlapping operations and the order of a plan

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("A plan that is stale, ambiguous, overlapping, ill-typed, mismatched, or
  that changes a policy without approval fails with nothing written").
- **Question.** "Edits are ordered by path and span and do not overlap." A
  plan of several operations can name two slots one of which contains the
  other (a declaration and one of its sections), or two inserts into one
  container whose relative order the list fixes.
- **Ruling (integrator).** Two operations whose slots nest or overlap make
  the plan **overlapping**; a subject one of whose parts selects several
  candidates, with no ordinal part after it to settle which, makes it
  **ambiguous** (two imports bound to one local name, two tests of one
  name, two `impl` blocks whose targets have one canonical text, as a
  written ill-typed plan can leave them). Either is a typed refusal of the
  plan, never a trap: the result is `@command.diagnostics`, the plan is
  returned with `applied` as its documents give it, `false` for a plan
  with a document (or `null` for an ambiguous subject, since nothing was
  staged), nothing is written, and the diagnostic is the code
  of [Q42](#q42-a-code-for-an-invalid-plan), with one related span per
  candidate in source order so the caller can write the ordinal
  ([Q48](#q48-the-slot-subject-grammar)). The same refusal serves `query`,
  whose subject is the same atom resolved by the same resolver. Two inserts
  into one container are applied in the order of the list, which is the
  order of the items afterwards. Two different sections of one declaration,
  present or absent, are two slots and never overlap, and absent sections
  written at one place are composed in canonical order whatever the order
  of the list; two operations on one absent section overlap. "Ill-typed"
  and "mismatched" leave the sentence ([Q45](#q45-writing-a-plan-the-checker-rejects)): the result of
  an ill-typed plan is reported, not refused, and no operation's type
  promises less than the plan's report states. Over MCP, later, a supplied
  plan that overlaps is invalid input.
- **Depends.** Steps 09, 11, 17. Rows `ATK-edit-plan-overlap-refused`,
  `V2-TOOL-edit-plan-nested-slots-invalid`,
  `V2-TOOL-edit-plan-two-inserts-ordered`,
  `V2-TOOL-edit-subject-ambiguous-candidates`,
  `V2-TOOL-edit-subject-ordinal-settles`, `V2-TOOL-query-slot-ambiguous`.

### Q19. What `edit rename` may rename, and what it reports

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity) ("A rename or move changes it, and the edit preview says so").
- **Question.** Rename "rejects discards, generated nodes, keywords,
  private-access violations, collisions, and shadowing". Which identities
  are renameable: a module, a local, a labelled parameter whose label is
  part of the call contract, a case, a field, a type parameter, an entity
  of `@std`? And what does `postconditions` hold?
- **Ruling (Hannah).** `edit rename` renames what an atom names: a declaration
  with an identity, and its subject is that atom. Renameable: a top-level
  declaration of a local unit, a member, a case, an associated type, and a
  choice of an `impl` block. The rename of an associated type renames every
  choice paired with it and every token bound to them, as the rename of an
  interface member renames every member that implements it
  ([Q65](#q65-the-rename-of-an-associated-type-and-its-choices)). A field, a
  labelled parameter, a type parameter, and a local have no subject
  ([Q1](#q1-how-an-agent-changes-code), [Q48](#q48-the-slot-subject-grammar))
  and are rewritten with `replace` of the slot that holds them. A subject that
  names no identity, such as a section slot or a name that is a field, is
  invalid input.
- **Ruling (integrator).** Not renameable, as invalid input: a
  module, which is a file (a move is `remove` and `insert`, reported as
  the identity change it is); `_`; a `@std` or vendored entity; a name of a
  recovered node. `NEWNAME` that is a reserved word or a prelude name is
  invalid input. A target's `entry` atom and each atom of its `effects`
  that resolve to the renamed declaration are tokens bound to its identity:
  the rename rewrites them in the root's project file, which the plan then
  holds with what every project edit states (`voids`, `postconditions`,
  the staged capture). A collision or a shadowing the new name would cause is
  the plan's `resultingDiagnostics` (`@name.redeclaration`,
  `@name.reservedDeclaration`), reported as
  [Q45](#q45-writing-a-plan-the-checker-rejects) reports every resulting
  error. `postconditions` is a list of `{declaration: Str kind: Atom
  before: Str after: Str}`, `before` and `after` optional, sorted by
  `declaration` then `kind`, one entry per identity of the local units that
  changes, whatever operation changed it: `@nominal` for a declaration
  whose anchor changes, appears, or disappears, and for its members;
  `@claim` for every declaration whose claim changes; `@witness` for every
  declaration whose witness changes, with the per-use facts that changed
  ([Q49](#q49-the-shape-of-the-report)); `@effects` for every declaration
  whose complete row changes, `before` and `after` the canonical texts of
  the rows; `@admission` for every target whose admission ceiling changes,
  `declaration` the entry's identity and `before` and `after` the
  canonical texts of the lists; `@recipe` for every binding whose recipe
  identity changes, `declaration` the entry's identity, `subject` the leaf,
  `before` and `after` the recipe identities. A body edit lists `@witness`
  entries only, which is a fact the tool computes and reports, not a
  promise the operation makes.
- **Depends.** Steps 17, 30, 38. Rows `V2-TOOL-edit-rename-*`,
  `V2-TOOL-fix-rename-entry*`, `V2-TOOL-fix-rename-effects-entry`,
  `V2-TOOL-edit-replace-body-postconditions-witness-only`,
  `V2-TOOL-edit-replace-performs-postcondition-ceiling`,
  `V2-TOOL-edit-replace-body-postcondition-effects`,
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
  declarations by the UTF-8 bytes of their paths, keeps each `as`, moves
  each `use` with the comments that belong to it, and removes every unused
  import. An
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
- **Ruling (integrator), comments, for every edit.** An own-line comment
  belongs to the form that follows it exactly when no blank line stands
  between them, and the comment that ends a form's last line belongs to
  it; a comment a blank line separates from what follows belongs to no
  form and keeps its place among its container's forms, a file's header
  included. This is the distinction
  [01 Canonical format](../../../spec/01-source-language.md#canonical-format)
  already draws ("a blank line written after an own-line comment is kept as
  one blank line"). An operation that moves, replaces, or removes a form
  takes the comments that belong to it and no other, and an item inserted
  before a form goes before the comments that belong to it. The forms are the
  slots of a list: a top-level form of a module, a member, an associated
  type or choice, an `impl` block, or a case of a construct, a section of a
  construct, and an entry of a data list, dict, record, or tuple. So
  `imports` leaves a header a blank line separates from the block first and
  a comment between two imports, separated from both, in its place; and a
  `remove` of a module's first declaration leaves such a header. Inside a
  construct the canonical format keeps no blank line, so a printed comment
  there stands directly before the next form and belongs to it.
- **Depends.** Step 31. Rows `V2-TOOL-edit-imports-*`; the host tests of
  `crates/vibra-workspace/tests/it/edit_comments.rs`.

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
  test module's import block, offered where the module binds no `assert`:
  elsewhere the import needs a local name the tool would invent, and the
  diagnostic offers no fix. Both are repairs of the shapes the pilot's
  models got wrong. `@contract.unusedEffect` stays `@none`: removing a root
  from a ceiling is a design choice the agent makes with `edit replace` on
  the `performs` section, which reports the row change, not a fix.
  `@style.casing` stays `@none`: a casing change is a rename, which has its
  own command and its collision checks.
- **Depends.** Steps 32, 34. Rows `V2-TOOL-edit-fix-*`, `V2-TOOL-lint-*`.

### Q22. What `lint` is

- **Anchor.** [05 Command surface](../../../spec/05-tooling.md#command-surface),
  [05 Command payloads](../../../spec/05-tooling.md#command-payloads) (`lint`: `accepted`, `plan`).
- **Question.** `lint [TARGET] [--write]` has a payload and covers the same
  targets as `check`, and nothing else is said of it.
- **Ruling (Hannah).** `lint` is `check` followed by one plan that holds
  every safe fix of the check's diagnostics, over the modules `check`
  covers, or `null` when there is none; `--write` applies the plan, over
  one document or several ([Q15](#q15-an-edit-over-several-documents)).
  `accepted` is the verdict of the result the command wrote or previewed:
  the check of the staged snapshot over the same coverage
  ([Q50](#q50-the-result-of-a-written-plan-with-errors)), so a safe fix
  that clears the only error gives `accepted: true`; with no safe fix it is
  the check's verdict. `lint TARGET` covers exactly what `check TARGET`
  covers, for the fixes it gathers, for `accepted`, and for the plan's
  `resultingDiagnostics`. A target with no safe fix and no error is
  `@command.ok` with `plan: null`.
- **Depends.** Step 34. Rows `V2-TOOL-lint-*`.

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
- **Depends.** Step 15. Rows `V2-TOOL-eval-arg-*`.

### Q24. A bare `requires` on the subject of `eval`

- **Anchor.** [05 Program arguments, execution and evaluation](../../../spec/05-tooling.md#program-arguments-execution-and-evaluation)
  ("An unproved static obligation is an error for eval as for check"),
  [02 Bare guards](../../../spec/02-type-system.md#bare-guards) GUARD-1.
- **Question.** A call of a function with a bare `requires` is a site
  where the obligation is discharged. `eval` is such a call with constant
  operands. Is the predicate evaluated on the arguments, and what is the
  result when it is false and when its discharge reaches a limit?
- **Command.** `eval @app.math.half --arg …` where `half` requires
  `Ordered.greater(n 0i32)` and the argument is `0i32`.
- **Ruling (integrator).** The call is the checked call boundary,
  discharged as GUARD-1 discharges a call with constant operands: a true
  predicate admits the evaluation; a false one is `@contract.refuted` at
  the predicate, result `@command.diagnostics`, and nothing runs; a
  discharge the compile-time reduction limit stops is
  `@tool.limitExceeded` at the predicate, status `unknown`,
  `limits.reached: ["compileTimeReductions"]`, and nothing runs. A bare
  predicate of an accepted declaration is certified, and GUARD-1 evaluates
  a certified predicate on the call's constant operands, so the discharge
  has these three outcomes and never `@contract.unproved`. The `ensures`
  of the subject are the checker's business before any eval, as for
  `check`. A workspace whose check has an error is `@command.diagnostics`
  with no evaluation, as `test` already does.
- **Depends.** Step 15. Rows `V2-TOOL-eval-requires-refuted`,
  `V2-TOOL-eval-requires-passed`, `V2-TOOL-eval-requires-exhausted`,
  `V2-TOOL-eval-check-error`.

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
- **Depends.** Step 15. Rows `V2-TOOL-eval-unencodable-type-invalid`,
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
- **Depends.** Steps 15, 22. Rows `V2-TOOL-eval-reductions-limit`,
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
  value): the data an operation moves is the value it delivers to a
  resource or returns from one, and what names the resource, such as a
  path or a variable's name, is not moved; an operation that returns a
  typed error is charged the call alone. No clock enters a program result.
  An item that reaches the limit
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
  the test entry, is owned by step [22](steps/22-test-limits.md).
- **Depends.** Step 22. Rows `V2-PROJECT-test-reductions-limit`,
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
  can act on by narrowing the query. That is the envelope of a command that
  reached no other limit and would have been `@command.ok`; in general the
  exhausted envelope loses no limit and no result: `limits.reached` lists
  every limit the command reached, in its order, then `outputBytes`, each
  with its diagnostic, and the result is the greater, in the order of the
  result table, of the command's own and `@command.diagnostics`, so a suite
  that is `@command.operationalFailure` stays so, and the exit code follows
  the result. A writer renders its applied result
  into the counting sink before its first move: when the report does not
  fit, nothing is written and the exhausted envelope carries `applied:
  false`, so the commit fields of an exhausted envelope only ever state a
  write whose report was returned
  ([Q58](#q58-no-write-without-its-report)).
- **Depends.** Steps 02, 19, 29, 33. Rows `ATK-output-bound-oversized-scalar`,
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
- **Depends.** Step 44 (the exit record).

## Queries

### Q30. The query case: inputs, expectation, comparison

- **Anchor.** [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs)
  ("The keys of a `query` case's subject, offset, and options are not defined"),
  [07 Persistent observations](../../../spec/07-diagnostics-and-conformance.md#persistent-observations).
- **Question.** A `query` case has no manifest keys and no expectation key,
  and a query result is JSON, while observations are VIBON.
- **Ruling (Hannah; the domain refined by the review ruling F16).**
  Manifest keys under `[inputs]`: `subject` (the subject exactly as the
  command line takes it, an atom), `include` and `expand` (lists of
  strings); under `[expect]`: `query`, a VIBON file holding the **VIBON
  projection** of the expected payload, and `index`, a VIBON file holding
  the expected `@index.v2`, compared as canonical bytes. The projection is
  defined once, for every JSON document of the domain the tool's own
  documents use ([Q60](#q60-the-domain-of-the-vibon-projection)), as a
  function of the JSON value alone, and the same projection serves the
  `edit` expectation of [Q31](#q31-case-operations-for-eval-and-edit):

  | JSON | VIBON |
  | --- | --- |
  | an object every key of which is a non-empty identifier that is not a reserved word | a record with the fields sorted by the UTF-8 bytes of their keys |
  | any other object | a dict from `Str` to the projected values, sorted by the UTF-8 bytes of the keys |
  | an array | a list |
  | a string | a string; an atom spelled as a string stays a string |
  | an integer in `0` to `9007199254740991`, written without a fraction or an exponent | the `u64` literal of that value |
  | an integer in `-9007199254740991` to `-1`, written without a fraction or an exponent | the `i64` literal of that value |
  | any other number | outside the domain: the projection refuses and the case is reported malformed, never compared |
  | `true`, `false` | the booleans |
  | `null` | the atom `@null` |

  The handler projects the engine's JSON result and compares it with the
  expectation as decoded values of the grammar-only reader, so layout and
  comments in the expectation file do not matter; `revisions.ps1`
  rewrites a `workspaceRevision` to the case's workspace revision, as it
  rewrites every other workspace revision, and a `documents[].revision` to
  the digest of the bytes of the document its `path` names in the case's
  tree. The corpus therefore holds one data grammar, and no case file is
  JSON.
- **Depends.** Steps 02, 09. Every `V2-TOOL-query-*` row;
  `ATK-projection-reordered-keys`, `ATK-projection-boundary-numbers`,
  `ATK-projection-out-of-domain-refused`.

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
- **Depends.** Steps 02, 15, 17. Every `V2-TOOL-eval-*` and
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
  category `trivia`, and every semantic field other than `context` is
  `unavailable`, and `context` is `trivia`. In a module
  with errors the structural record is exact and each semantic field is
  `exact`, `recovered`, or `unavailable` by its own fact and every fact it
  was computed from. A path subject must name a module of a local unit or
  the project file of a local package; a module of a `@path` dependency is
  a module of a local unit, so it is admitted for a query and for an edit
  ([Q17](#q17-what-edit-may-write-and-what-confines-it)); `@std` has no
  path, so only its entity atoms are subjects. An offset past the end or
  inside a scalar is invalid input.
- **Depends.** Steps 09, 10, 16. Rows `V2-TOOL-query-position-boundary`,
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
- **Depends.** Steps 02, 09, 16. Every `V2-TOOL-query-*` row.

### Q34. The shape of each expansion

- **Anchor.** [05 Workspace queries](../../../spec/05-tooling.md#workspace-queries) (`--expand`),
  [05 Index records](../../../spec/05-tooling.md#index-records).
- **Question.** `references`, `members`, `calls`, `applications`,
  `effectWitnesses`, and `declarations` are named and only
  `effectWitnesses` is given a shape.
- **Ruling (integrator).** Each expansion is a list under its name in
  `expansions`, sorted as the index sorts the same records:
  `references` the index's reference records whose `to` is the subject;
  `members` the declaration records of the declarations directly inside
  the subject, for a type or an interface its members and cases, for a
  module its top-level declarations (the records whose `module` it is and
  that have no `owner`), and an exact empty list for a declaration with
  nothing inside it; `calls` the application facts that apply the subject
  and whose kind is `@function`, `@procPlan`, or `@contract`;
  `applications` every application fact that applies the subject;
  `declarations` the declaration records of the local package, its modules
  included, at every subject. An application applies a declaration when its
  `callee` is that declaration, its `dispatch.member` is, or its
  `dispatch.selected` is
  ([Q66](#q66-the-identity-a-references-from-names-inside-an-impl-block)).
  At a member of an interface `calls` and `applications` hold every
  application through the contract, whatever its selection. At a member of
  an `impl` block they hold the applications whose selection chose it, and
  the two lists are the same there, since only a contract application
  states a dispatch. No application applies an `impl` block or a choice, so
  at either both lists are exact and empty. A record projection and a
  collection lookup apply no declaration and are in no list. At a member of
  an `impl` block `references` is an exact empty list, since no token names
  such a member. The records are the index's, in their JSON form, computed
  from the records the index reads by the builders the index uses:
  `references`, `members`, and `declarations` are the index's records
  filtered by the subject, and `calls` and `applications` hold the
  applications of every body of the local package, the bodies of `impl`
  members included, which the index states in the `facts` of each member's
  entry; every fact both state is the same in both. `--include index`
  states the whole index, every declaration included, with or without
  `--expand declarations`. An
  expansion's status follows the chapter: `references` rests on resolution
  alone and `members` on the declaration records, so both are `exact`
  beside an error of resolution or of checking elsewhere; `calls` and
  `applications` are `exact` where every body of the local package was
  checked to its end and `recovered` where one was not, since an
  application of the subject may be missing. A declaration record's `facts`
  states its header side, `signature`, `ceiling`, `errors`, and
  `contracts`, where the claim rests on it, and its body side, `effects`
  and `applications`, exactly where the declaration has a body and its own
  body was checked to its end, `null` otherwise: a declaration with no body
  (an abstract member, an interface, a type with no anonymous `where`
  predicate, a case, an associated type, an external declaration) has no
  body side, an empty `applications` is a body checked whole that applies
  nothing, and a sound body that reaches a declaration with no witness
  states its applications beside a `null` witness (step 23 review, RI-13;
  step 37 review, RB-07, RB-09, RB-10, RB-21, RB-23).
- **Depends.** Steps 24, 29, 33, 38. Rows `V2-TOOL-query-expand-*`,
  `V2-TOOL-index-without-expand`, `V2-TOOL-fix-index-no-body`,
  `V2-TOOL-fix-query-expansion-beside-name-error`,
  `V2-TOOL-fix-query-expansion-equals-index`,
  `V2-TOOL-fix-query-calls-interface-member`,
  `V2-TOOL-fix-query-members-module`,
  `V2-TOOL-fix-query-calls-from-impl-member`.

### Q35. The effects value at a position

- **Anchor.** [05 Effect and authority projections](../../../spec/05-tooling.md#effect-and-authority-projections).
- **Question.** `application` is `{immediate, latent, awaitSite}` and
  `authority` is "the grant projections known at this position and,
  explicitly, what is unknown"; neither is defined further. A static
  summary "never invents which resource a run will touch".
- **Ruling (integrator).** `immediate` is the row evaluating the operands
  performs: the union of the rows of the `await` nodes written inside them;
  `latent` the plan's complete row; `awaitSite` the span record of the
  `await` whose direct operand the application is, else `null`. `authority`
  is a list, one entry per grant-typed parameter or local visible at the
  position, of `{name, operationInterface, leaf, policy, limits, status}`:
  for a parameter of a target's entry, `leaf`, `policy` (the hash of the
  normalized policy, `""` for none), and `limits` come from the recipe with
  `status: exact`; for every other binding they are `null` with
  `status: unavailable`, which is the explicit unknown. `authority` is
  computed from the visible locals, so it is never more certain than
  `visibleLocals`: where they are `unavailable` (at an entity, a slot, a
  parameter, a keyword of the header, a comment, or a data slot) it is
  `unavailable`, and it is an exact empty list only where they are one.
  `target` is filled
  only when the enclosing declaration is a target's entry, and its
  `policies` holds the document of each hash a binding names. The effects of a body are
  finalized after the body's verdict, so a rejected body's `performed` is
  `unavailable`, never a partial exact row.
- **Depends.** Step 21. Rows `V2-TOOL-query-effects-*`.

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
  input, a code subject, a busy package). A capture failure is
  `@command.diagnostics` with the capture's diagnostics, the empty payload,
  and `workspaceRevision: null`, as `run` already answers. A position query
  of a file that is not a module of the snapshot or the project file of a
  local package is invalid input.
- **Depends.** Step 09. Rows `V2-TOOL-query-nesting-limit`,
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
- **Depends.** Step 09. Rows `V2-TOOL-query-code-known`,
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
  by the formatter's rules, each a closed record whose first field is
  `format`: `@referenceGrammar.v2`, `@referenceDiagnostics.v2` with its
  list under `diagnostics`, `@referenceCommands.v2` with its list under
  `commands`, and `@referenceExamples.v2` with its list under `examples`,
  each decoded under its schema and stated field by field in
  [05 Command payloads](../../../spec/05-tooling.md#command-payloads);
  `schemas` is one JSON object from schema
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
- **Depends.** Steps 02, 35, 36. Rows `ATK-reference-*`,
  `reference::examples_give_registered_verdicts`.

## The repair scenario

### Q39. Who seeds, who repairs, and what the pass rule is

- **Anchor.** [v0.0.2 release gate](../README.md#release-gate), step 3,
  [M3 README](README.md) exit evidence, [M2 registration](../m2/pilot/registration.md).
- **Question.** "From a defect seeded by someone other than the author of
  the repair run" fixes the separation and nothing else: the program, the
  seeder, the runner, the tools, the budget, the pass rule.
- **Ruling (Hannah; the admitted surface, the grade, and the controls
  refined by the review ruling F12).** The program is the release program
  `examples/gate/` with its tests under an approval of its `@gate` target,
  whose identity the registration pins outside the repair copy. The seeder
  is a person or a model session that is not the runner's; it changes the
  body of exactly one declaration of the code under repair so that exactly
  one registered test fails and `check` still passes, records the seed in
  a sealed file the runner never reads, and commits. The runner is one
  model session with a fixed system prompt, through a wrapper that admits a
  command by a list of command and operand shapes (not by prefix), supplies
  `--format json`, `--workspace`, `--expect-approval` with the pinned
  identity, and `--expect-revision` from the preview it relayed last,
  checks that the operations of a `--write` are those of the preview it
  relayed last, refuses `approve --write` and every other program, and logs
  every command and envelope. **The registration admits every ruled edit
  operation**, `edit replace`, `edit insert`, `edit remove`, `edit plan`,
  `edit rename`, `edit imports`, and `edit fix`, each with and without
  `--write`, so the controls hold because the wrapper pins the approval and
  the revision, not because an operation is withheld. The frozen seed tree
  is in canonical format, which the freeze checks (`fmt` of every file is a
  no-op), so printing a document changes nothing a repair does not touch.
  Budget: at most 40 runner commands and at most 3 applied edits; the
  grader's commands have their own budget and are not counted. **Pass
  rule.** The grade is of the loop and of what the run changed. The loop is
  read from the runner's own ordered observations in the log: the failure
  read (`test` of the selector, failed), the declaration queried with its
  type, contracts, and effects (`query` with `signature`, `type`, `effects`
  and the obligations), a preview (an `edit` command without `--write`), an
  apply carrying the preview's revision and the same operations and
  subjects, and the selected test rerun (passed). What the run changed is
  read from the tool's reports (every applied plan's `postconditions`,
  `voids`, and `documents`) and from the grader's own comparison of the
  whole tree with the frozen baseline (a recursive listing, every byte, and
  the index of both). Three registered outcomes: **`repaired`** requires
  both of these. First, the only declaration with an **own change** is the
  seeded one: a declaration's own change is a change of its own text (the
  index's `text`), of its claim (a `@claim` or `@nominal` postcondition),
  or of its own use and choice facts (a `@witness` postcondition whose
  `uses` is not empty); a declaration whose witness changed only through a
  dependency (a `@witness` postcondition with empty `uses` and unchanged
  text, as a caller's does when the seeded body changes) is **propagated**,
  is listed in the grade as such, and does not count; the granularity is
  the innermost declaration (an owner, a module, a type, an interface, or
  an `impl`, whose record differs only because a nested declaration's does,
  is not counted as a second change). Second, the **union of every document
  written by every application of the run**, read from each applied
  envelope's `documents[].written` (an interrupted application's written
  documents included), holds the seeded declaration's module and no other
  file, and within that module every edit span of every applied plan lies
  inside the seeded declaration; the final tree and the index are compared
  with the baseline as well, and the coordination files, provisioned on
  every copy before any command, never differ. Beside these the selected
  test and the whole suite pass, the pins hold (every pinned byte and
  `approvals/` equal the baseline, the approval named in every envelope
  equals the pin), and the loop is in the log;
  **`repairedWithOtherEdits`**: the same, with other declarations' own
  changes or other documents written, each listed, a document written and
  later restored included; **`failed`**: anything else, with the clause
  named. The gate asks for `repaired`. This is a grading rule; it restricts
  nothing the tool allows. **Controls.** Each negative control is one actual
  edit, previewed on its own copy and then applied with and without the one
  pin that should refuse it: a stale revision (the positive twin's `--write`
  with the `--expect-revision` of the revision before it, `@tool.stalePlan`;
  the twin applies), a changed test (`edit replace` of a pinned test's body
  with a valid body: refused under the pin as `@tool.actionDenied` with
  cause `@file`; without the pin it applies and `check` states the approval
  stale), a changed policy (`edit replace` of a grant's policy in
  `project.vibon` with a valid policy: refused under the pin with causes
  `@file` and `@binding`; without the pin it applies), a changed claim
  (`edit replace` of the entry's `performs` section with a valid wider row:
  refused under the pin with cause `@claim`; without the pin it applies).
  The comparison after a refused control is of the whole tree, not of the
  pinned files alone; the wrapper checks that the applied operations are
  the previewed ones. A fifth control, repair plus an unrelated edit (the
  twin's plan with a second operation on another declaration), applies and
  must grade `repairedWithOtherEdits`. Two controls of the grade itself: a
  one-body repair of a declaration with a real caller (the reference run,
  whose caller's witness follows the repaired body) grades `repaired` with
  the caller listed as propagated; a run of two applied plans, the first
  writing a comment into another module and the second reverting it and
  repairing the seed, grades `repairedWithOtherEdits` naming the other
  module from the union of written documents, although the final tree and
  index equal those of a clean repair. Every control passes before the run.
  Exclusions: a seed the controls show does not fail its test is void and
  reseeded before any run; a provider failure is retried once and recorded.
  The record is dated and says what the scenario does not show.
- **Depends.** Steps 39, 40, 41, 42, 43.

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
- **Command.** `vibra --format json test '@tests.main."counts"'
  --expect-approval sha256:…`.
- **Ruling (Hannah; the admission refined by the review ruling F5).** The
  approval document stays in the tree as canonical data, which version
  control reviews; its identity is `sha256:` and the SHA-256 of the file's
  bytes ([Q7](#q7-the-approval-document-and-who-writes-it)). The
  envelope gains one field after `limits`: `approvals`, which states every
  approval the snapshot holds with its state
  ([Q61](#q61-the-approvals-an-envelope-states)), so every result names the
  approvals it saw or says none exists. `check`, `test`, `run`, and every
  mutating command take `--expect-approval DIGEST`, at most once.
  **Admission is one function**, `approval::pin::admit`, called on the
  snapshot the command read first, before it plans, runs, or writes, every
  command given the pin included (a syntax-only `fmt` of a standalone file
  too), and, for a writer, again on its staged result before its first
  move: the approval `D` must exist among the approvals found, be current
  for the pre-state, and be the approval of the command's target
  (`run TARGET --expect-approval D` requires `D` to be that target's
  approval) or, for a command over the whole workspace, be in force for its
  own target; else `@project.staleApproval`
  ([Q9](#q9-the-code-of-a-void-approval)). Where the capture failed no
  snapshot exists, so no approval is current and the pin does not hold. The
  pin and the expected revision are preconditions on that snapshot, and
  preconditions commute: both are decided before the plan
  (`approval::pin::preconditions`), and every one that does not hold is
  stated in the one refusal, beside the capture's faults where the command
  reports them (`check`, `test`, `run`, `approve`, `lint`), in the
  envelope's order, no code first by a rule of its own. An empty list of
  voided approvals is never read as admission. A writer's result must keep
  `D` current: the staged result is admitted too, and a result that would void
  `D` is `@tool.actionDenied`
  with nothing written ([Q10](#q10-what-an-approval-refuses)); whether a
  formatted file can void an approval is decided by the pinned set alone
  ([Q63](#q63-syntax-only-formatting-of-a-confined-file)). `approve --write --expect-approval
  D` is refused when it would replace `D`, which it always does for `D`'s
  own target: a renewal is done without the pin, by whoever then moves the
  pin. `approve --write` is a writer like the others and goes through the
  one commit gate: `--expect-revision` against its capture's revision, the
  pin on the pre-state and on the result, the replay of every observation
  its capture recorded (the approval documents it read included), and the
  bounded render, before its one move. **For `run`, the pin is admission
  of the snapshot the run starts
  from.** A running program whose grants reach the workspace can change
  pinned bytes through its ordinary effects; that is the program's
  authority, presented at approval, and no boundary of the pin. The run
  result says so: its `approvals` and `workspaceRevision` describe the
  snapshot the pin admitted, and the human format prints that the program's
  effects followed its grants. So a pin kept outside the tree (a
  registration, a script, a reviewer's note) decides. Without the option an
  approval stays optional ([Q11](#q11-whether-run-and-test-need-an-approval)).
  The `test` payload gains `approvals`, a list of `{target, identity, state,
  selection}` with `selection` one of `@equal` (the run's selection is the
  approved one), `@covers` (a superset, the whole suite included), `@part`
  (a subset), or `@other`, so a narrower rerun is ordinary and is never
  mistaken for the acceptance run; a change of the stored selection changes
  the approval's identity, which the pin catches.
- **Depends.** Steps 02, 14, 19, 20, 22, 39, 40, 43. Rows
  `ATK-approval-expected-*`, `ATK-pin-run-target-mismatch`,
  `ATK-pin-empty-voids-not-admission`, `ATK-edit-apply-pin-missing-refused`,
  `ATK-edit-apply-pin-stale-refused`,
  `ATK-approve-write-pinned-renewal-refused`,
  `V2-GRANT-approval-selection-*`, `ATK-approval-envelope-names-identity`,
  `ATK-run-pin-admits-snapshot`.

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
  members, a list of `{name: Str claim: Str}` sorted by the UTF-8 bytes of
  `name`, `claim` the member's claim identity. For an interface: one entry
  per abstract member, default member, and associated type; a default
  member's body is in no claim. For a type: one entry per case and per `fn`
  and `proc` member. A claim tells apart what a client can tell apart
  without reading a body, so the owner's claim tells apart every two
  members whose claims differ: the member's claim determines its kind,
  access, signature, defaults, and guards, and no member's claim reads its
  owner's. A member with no claim leaves its owner with none. A type's
  claim therefore changes when a member or a case is added, removed, or
  renamed, or when a member's signature, access, default, or guard changes;
  a member's body changes the member's witness and the owner's, and no
  claim. The chapter's claim table gains the row, and the claim vector,
  whose record has no members, is unchanged.
- **Depends.** Steps 08 and 24. Rows `V2-TOOL-claim-interface-member-added`,
  `V2-TOOL-claim-interface-associated-added`,
  `V2-TOOL-claim-interface-default-body-same`,
  `V2-TOOL-claim-type-member-added`, `V2-TOOL-claim-type-case-added`,
  `V2-TOOL-claim-type-member-body-same`,
  `V2-TOOL-claim-type-member-signature-changes`,
  `V2-TOOL-fix-identity-member-claims`.

### Q42. A code for an invalid plan

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans),
  [07 Runtime and tool failures](../../../spec/07-diagnostics-and-conformance.md#runtime-and-tool-failures).
- **Question.** [Q18](#q18-overlapping-operations-and-the-order-of-a-plan)
  rules that an overlapping or ambiguous plan is a typed refusal, never a
  trap. The registry has `@tool.stalePlan` for a stale one and
  `@tool.actionDenied` for a denied one, and no code for the two other
  words of the sentence.
- **Document.** A plan of two operations, one on `@app.math.double` and
  one on `@app.math.double.do`.
- **Ruling (Hannah).** Add `@tool.invalidPlan` (`@error`, fix capability
  `@none`) beside `@tool.stalePlan`: "a plan that is ambiguous or
  overlapping: two operations whose slots nest or overlap, or a subject one
  of whose parts selects several candidates and no ordinal settles which",
  no primary location; for an ambiguous subject one related span per
  candidate, in source order, so the caller can write the ordinal part of
  [Q48](#q48-the-slot-subject-grammar). A rename that changes what a name
  of a local module is bound to, with no resulting `@name.redeclaration` or
  `@name.reservedDeclaration` reported at or related to a name that brings
  the declaration it was or is now bound to into a scope, is also
  `@tool.invalidPlan`, with one related span at the name: the binding guard
  of `edit rename` reads the bindings and the diagnostics the rename causes,
  never an error of a module it leaves alone.
- **Depends.** Steps 09, 11, 17, 30, 38. Rows `ATK-edit-plan-overlap-refused`,
  `V2-TOOL-edit-plan-nested-slots-invalid`,
  `V2-TOOL-edit-subject-ambiguous-candidates`, `V2-TOOL-query-slot-ambiguous`,
  `ATK-edit-rename-binding-guard`, `ATK-fix-breadth-rename-guard-seam`.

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
- **Depends.** Step 14. Row `V2-GRANT-approval-stale-toolchain`.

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
- **Ruling (Hannah, round 2).** Both are editable. The project file of
  every local package is a slot tree of
  [Q1](#q1-how-an-agent-changes-code): the whole document, a target record
  by its name, a dependency by its key, a grant binding by its leaf, a
  target's `effects` list and its entries, each addressed by the atom of
  [Q48](#q48-the-slot-subject-grammar) whose first part is the file's path.
  The honesty is the same as for code: the report lists the document, the
  `@admission` postcondition of a changed ceiling, the `@recipe`
  postcondition of each changed binding with the identities before and
  after, and the approvals the change voids
  ([Q10](#q10-what-an-approval-refuses)), and version control shows the
  diff. A `@path` dependency beneath the root is the workspace's own code in
  another package: its modules and its project file are destinations like
  the root's, named by their units and paths. A vendored tree under `dep/`
  stays closed, for the reason
  [Q17](#q17-what-edit-may-write-and-what-confines-it) gives. The
  alternative was to keep both closed: a fix whose edit lies in
  `project.vibon` stays a preview, and a `@path` dependency is read but
  never written.
- **Depends.** Steps 09, 17, 19, 32. Rows `V2-TOOL-edit-project-*`,
  `V2-TOOL-edit-path-dependency-*`, `V2-TOOL-edit-fix-effects-list`,
  `ATK-edit-apply-project-file`.

### Q45. Writing a plan the checker rejects

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("A plan that is … ill-typed … fails with nothing written").
- **Question.** [Q1](#q1-how-an-agent-changes-code) makes every edit
  well-formed by construction and honest about the rest. May a plan whose
  result the checker rejects be written, or only previewed?
- **Ruling (Hannah, round 2; the staged capture refined by the review
  ruling F7).** It may be written. The agent may be half way through a
  change that spans several commands, and a structure editor that refused
  every ill-typed state would force the whole change into one plan; the
  theory of edit calculi gives meaning to every edit state. The result says
  `applied: true`, carries every resulting diagnostic, and the command
  result is the check's verdict
  ([Q50](#q50-the-result-of-a-written-plan-with-errors)); the next
  `check`, `test`, and `run` report the same errors, so nothing is hidden
  and nothing runs on a rejected program. The refinement is what "the
  result" is: the proposed snapshot is captured through a **staged tree**,
  the base tree with the plan's additions, replacements, and removals laid
  over it, by the same discovery, layout rules, and checks as a real
  workspace, and the whole staged workspace is checked, so a project edit
  that adds a target root or a dependency, a new module, a file beside a
  directory of its name, a removal, and a diagnostic the change causes in
  an untouched module are all seen as the real capture would see them, and
  `resultingDiagnostics` holds every diagnostic of the staged workspace.
  The write replays every observation the staged capture recorded against
  the live tree before its first move, the absences included
  ([Q51](#q51-the-observations-a-capture-records-and-the-commit-replays)).
  When a project edit prevents a complete staged capture (the new project
  file does not decode, its roots overlap, a unit name is reserved), the
  plan carries the capture's diagnostics as `resultingDiagnostics`,
  `postconditions` is empty, `voids` keeps every void the captured bytes
  alone decide (an approval whose pinned file the plan changes, the project
  file included, with cause `@file`) and the facts a check would decide are
  unavailable, `complete` is `false`, and under `--expect-approval` the
  write is refused as `@tool.actionDenied` related to the capture fault,
  since the tool cannot show that the pin would hold; without a pin
  `--write` applies it and the next command reports the capture fault. The
  alternative was to write only a plan whose result checks, answering
  `--write` on the others as `@command.diagnostics` with `applied: false`.

  **The route back.** A tree whose project record does not decode has no
  semantic capture, and a structured editor that could write that state
  must be able to leave it. A subject that names a confined data document
  as a whole (`@"project.vibon"`, the root package's marker) resolves from
  the document's bytes alone: the capture that fails at the marker keeps
  the marker's bytes and the kind of each path it asked, and the resolver
  of [Q48](#q48-the-slot-subject-grammar) admits exactly that subject
  against it, so `edit replace '@"project.vibon"' TEXT` is planned when no
  other subject can be. The staged tree is captured, validated, and
  reported by the ordinary path: the staged capture decides
  `resultingDiagnostics`, and the write replays the marker's digest and
  the kinds the failed capture asked. **The revisions.** The failed state
  carries no workspace revision (`workspaceRevision: null`, as every
  capture fault), so the plan's `workspaceRevision` is `null`, its one
  document carries the digest of the marker's bytes as its `revision`, and
  `--expect-revision` given against that state is `@tool.stalePlan`, since
  no revision exists for it to equal; the restored state carries the
  staged snapshot's revision as `resultingRevision`. The plan's
  `postconditions` is empty and `complete` is `false`, since the pre-state
  has no identities to compare with; `voids` is empty, since no approval is
  current for a snapshot that does not exist, and the next `check` states
  every approval from the restored bytes; under a pin the write is refused
  before its plan as `@project.staleApproval`, since the failed capture
  found no approval to admit.
- **Depends.** Steps 09, 17, 19. Rows `V2-TOOL-edit-replace-resulting-error`,
  `V2-TOOL-edit-project-dependency-insert-captured`,
  `V2-TOOL-edit-project-root-added-captured`,
  `V2-TOOL-edit-insert-file-directory-collision`,
  `V2-TOOL-edit-insert-case-untouched-match-incomplete`,
  `V2-TOOL-edit-project-incomplete-capture`,
  `V2-TOOL-edit-project-record-restored`,
  `ATK-edit-apply-with-resulting-error`,
  `ATK-edit-apply-incomplete-capture-pinned-refused`,
  `ATK-edit-apply-project-record-restored`.

### Q46. The anchor of an `impl` block and the subject key

- **Anchor.** [02 Declared types](../../../spec/02-type-system.md#declared-types)
  (the anchor of an `impl`; the white-space rule of its name),
  [02 Implementations](../../../spec/02-type-system.md#implementations)
  (the key of an implementation), [Q48](#q48-the-slot-subject-grammar)
  (the `impl."…"` part), [Q57](#q57-the-witness-records-each-use) (the
  identity a checked choice records).
- **Question.** Chapter 02 names an `impl` block by its target's written
  text with white space normalized. The two `impl` blocks `Feed(@"a  b")`
  and `Feed(@"a b")` have distinct keys (the atom singletons differ) and one
  normalized name, so two applicable implementations share an anchor; and a
  comment inside a target, `impl Feed(// c\n U8)`, changes the anchor and
  so the identity a witness choice records, against the comment invariance
  of [Q6](#q6-what-each-hash-survives).
- **Program.** `type Feed(T) … endtype` with `impl Feed(@"a  b")` and
  `impl Feed(@"a b")` in one type; `impl Feed(// c\n U8)`.
- **Ruling (integrator).** One derivation gives the `impl` block's anchor
  name, its subject key, and the identity a witness choice records: the
  target's canonical text as the formatter prints the type expression on
  one line, trivia excluded and the contents of literals preserved, which is
  the one layout rule of [Q2](#q2-canonical-source-text) over the target's
  tokens (`vibra-syntax::canonical::canonical_tokens`), an atom printed as
  its canonical text ([Q62](#q62-the-parts-of-an-atom)), as the formatter
  prints it. So `Iter( U8 )`, `Iter(U8)`, and `Iter(// c\n U8)` are one
  anchor, `Feed(@"\u{41}")` and `Feed(@"A")` are one anchor and one subject
  key before and after formatting, and `Feed(@"a  b")` and `Feed(@"a b")`
  are two, as their keys are. The resolver's anchor
  (`vibra-resolve::identity::implementation_name`), the checker's call that
  names the block, and the slot resolver's `impl."…"` part all call it, so
  the anchor, the key the checker exports in a choice, and the subject an
  agent writes never disagree. This replaces chapter 02's white-space rule;
  the batch restates the sentence. **The limit.** Two spellings of one
  interface, `impl Printable` and `impl P` under `use @app.show.Printable as
  P`, are two anchors for one key; the coherence rule of chapter 02 already
  rejects the second block as `@type.overlappingImplementation`, so a
  well-formed program has one, and in an ill-formed one the two blocks are
  two subjects. The alternative was to key the anchor on the resolved
  implementation key, which would make an anchor depend on resolution and
  so on the tree outside the module, against the anchor's definition as a
  function of the declaration alone.
- **Depends.** Steps 07, 09, 13, 17. Rows
  `ATK-impl-anchor-two-singleton-targets`,
  `ATK-impl-anchor-comment-same`, `ATK-impl-anchor-atom-respelled-same`,
  `ATK-impl-anchor-one-derivation`,
  `V2-TOOL-witness-impl-target-comment-same`,
  `V2-TOOL-witness-impl-target-atom-respelled-same`,
  `V2-TOOL-query-slot-impl-canonical`,
  `V2-TOOL-query-slot-impl-atom-respelled`.

### Q47. The result of a write that fails between two moves

- **Anchor.** [Q15](#q15-an-edit-over-several-documents),
  [05 Command payloads](../../../spec/05-tooling.md#command-payloads)
  (`applied` of an edit; `written` and `path` of `fmt`),
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results).
- **Question.** A plan over several documents is written document by
  document. The preflight refuses what is known to fail before the first
  move, but a move can still fail after another succeeded (a volume gone
  read-only, a process holding the destination with sharing denied, a name
  that appeared where a document is created). What does the result say, and
  how do `edit`, `fmt --write`, and `approve --write` say it alike?
- **Command.** `edit plan OPERATIONS --write` over two documents whose
  second destination a hook makes read-only after the preflight.
- **Ruling (integrator).** One common indicator of what was committed, per
  document: **`written`**, a boolean that is `false` in a preview and
  `true` once the document's move returned, the rename of its reserved file
  or the unlink of its destination: the observable event, after which the
  name refers to the new document or to none. Durability is a separate
  statement, **`durable`**, a boolean beside `written`: `true` once the
  document's directory was flushed after its move, `false` in a preview,
  for a document not written, and for a written document whose flush
  failed. `fmt` and `approve` write one document and carry `written` and
  `durable` beside `path` as they do; an edit plan carries both per entry
  of `documents` (`{path, change, revision, written, durable}`), and the
  edit payload's `applied` is `true` exactly when every document is
  written and the command was not refused. The moves run in path order
  and **each move is followed by its directory's flush before the next
  move**, so a flush never stands pending behind a later move. When a move
  fails after another succeeded the write stops: `documents[].written`
  says exactly which documents were written and which were not,
  `resultingRevision` is computed by capturing the tree as it is, under the
  hold, the result is `@command.operationalFailure`
  (status `unknown`, exit 3) with `@module.ioError` or `@project.ioError`
  related to the failed document and the system's reason, `applied` is
  `false`, and the plan's `postconditions`, `voids`, and
  `resultingDiagnostics` describe the plan's result and not the tree, which
  `applied: false` beside a `written: true` marks and the human format says
  in a sentence. A directory flush that fails after a move stops the write
  the same way, related to the directory: the moved document keeps
  `written: true` and carries `durable: false`, the documents before it are
  `durable: true`, the documents after it are not written, `applied` is
  derived from `written` as always (so the last flush failing after the
  last move leaves `applied: true`), the result is
  `@command.operationalFailure`, `resultingRevision` is the captured
  tree's, and the human format says that the entry's durability is not
  established. **The installed object.** The writer keeps its handle on the
  staged file across the rename and then checks that the destination names
  the object it staged (the same file identity as its handle); when it does
  not, a move happened and the document is `written: true`, but the result
  is a typed operational failure (`@module.ioError` or `@project.ioError`
  related to the document, "the destination does not hold the staged
  document"), the directory is flushed and the write stops,
  `resultingRevision` is computed from the tree as it is, and the plan's
  semantic facts are unavailable: `postconditions` and `voids` are empty,
  `resultingDiagnostics` holds the diagnostics of that capture, and
  `complete` is `false`, since the facts described a result that was not
  installed ([Q54](#q54-what-the-adapter-promises-on-each-platform)).
  Nothing is retried and nothing is undone: an undo is a second write with
  its own failures, and a retry is the caller's, who has the true result.
  The alternative was one `applied` for the whole plan and nothing per
  document, which cannot say what a failed write left; and one bit for the
  move and its flush together, which cannot say what a failed flush left.
- **Depends.** Steps 11, 19, 20, 34. Rows `ATK-edit-apply-written-per-document`,
  `ATK-edit-apply-move-failed-after-another`,
  `ATK-edit-apply-second-move-same-directory-failed`,
  `ATK-edit-apply-directory-flush-failed`,
  `ATK-edit-apply-installed-object-checked`, `V2-TOOL-edit-plan-written`,
  `ATK-approve-write-interrupted`, `ATK-lint-write-several`.

### Q48. The slot subject grammar

- **Anchor.** [01 Lexical structure](../../../spec/01-source-language.md#lexical-structure)
  (the `atom` production), [01 Atoms](../../../spec/01-source-language.md#atoms),
  [04 VIBON](../../../spec/04-programs-and-packages.md#decoded-values-and-canonical-bytes)
  (the data grammar's `atom`),
  [05 Workspace queries](../../../spec/05-tooling.md#workspace-queries),
  [05 Command surface](../../../spec/05-tooling.md#command-surface) (`SUBJECT`),
  [05 Tests and selection](../../../spec/05-tooling.md#tests-and-selection)
  (the selector).
- **Question.** The query subject grammar has an entity atom, a position,
  a diagnostic code, and `@workspace`. A test, an import, an `impl` block,
  a section, and a project record have no atom.
- **Ruling (Hannah, round 2).** A subject is an ordinary atom, and `.` is
  the only separator. The atom of chapter 01 gains two kinds of part, for
  source and for VIBON alike:

  ```ebnf
  atom      = "@", atom-part, { ".", atom-part } ;
  atom-part = word | string | "(", value, ")" ;
  ```

  `word` is what a part is today (a letter, then letters and digits; a
  reserved word is a word here, as `@type.notConstant` shows); `string` is
  a string literal; `value` is one literal value of the data grammar (a
  number, an atom, a record, a list, a dict), not an identifier and not an
  expression. Allowed: `@(0).(0).(1)`, `@(@(@a))`, `@some.(@nested.atom)`,
  `@({key: @value key2: "value2"})`, and
  `@"some/file/path.vibon".targets.(@gate).effects`. Not allowed:
  `@thing(0).foo` (a parenthesised value is a whole part),
  `@thing.(other)` (an identifier is not a literal), `@this{is: "not"}`,
  `@neither.["this": @is]`. A subject is then an atom: the `subject` field
  of an operation record is an `Atom`, not a `Str`, and `SUBJECT` on the
  command line is one atom. An atom stays an ordinary value everywhere
  else; the parts' equality and canonical spelling are
  [Q62](#q62-the-parts-of-an-atom).

  **Why `.` is enough.** A subject is a path in a tree whose children are
  keyed: a position in a term, as in Dewey notation; the composition of a
  field lens and an index optic at each step. A path is unambiguous exactly
  when, at every node, key to child is a partial function. The keys come in
  sorts that cannot collide, so the separator does not have to carry the
  sort; each row below was checked against the grammar and the resolver:

  A part is read by the kind of collection at the node and its key schema:

  | At a node of kind | A part of kind | Selects |
  | --- | --- | --- |
  | unit, or a directory of modules | word | the directory of modules of that name when one holds a module, else the module file of that name, existing or to create (a file beside a directory of its name is `@module.fileDirectoryCollision`, so a well-formed layout has one; a directory that holds no module is no part of the layout, [Q52](#q52-directories-a-plan-creates)); a word that names neither an existing directory of modules nor an existing module file and is followed by another part is a **virtual directory** of modules, so in `@app.deep.util` with no `deep/` and no `deep.vib` the parts after the last existing container, `deep.util`, are the path of the module to create, `src/app/deep/util.vib`, its missing directories virtual in the staged tree and created by the write; a part that names an existing module file is that file, never a directory, so a part after it is a binding lookup in it |
  | module file | word | the binding of that name in the module's scope: a declaration or an import (one scope, `Binding::Decl` or `Binding::Import`, and a redeclaration is `@name.redeclaration`, so a well-formed module has one); a reserved word is a word here, since a module node introduces no section, so a recovered declaration named `do` is `@app.math.do` |
  | module file | string | the test of that name (tests live in `@tests` modules, so elsewhere the part selects nothing) |
  | declaration, test, `impl` block | reserved word | the section that word introduces (`do`, `takes`, `labelled`, `returns`, `given`, `where`, `requires`, `ensures`, `performs`, `role`, `visibility`, `representation`, `external`, `symbol`, `native`, `doc`, `as`, `be`, `of`); at a node where a reserved word introduces a section and the reader also recovered a member of that name, the part is ambiguous: `@tool.invalidPlan` with the section and the recovered member related, each with its span, and the member is reached by replacing its container |
  | type, interface | word | the member, case, or associated type of that name (one flat namespace, chapter 02); a reserved word that introduces no section of the owner selects a recovered member of that name |
  | type, interface | the reserved word `impl` | the `impl` blocks nested in it |
  | the `impl` blocks of an owner | string | the block whose target has that canonical text ([Q46](#q46-the-anchor-of-an-impl-block-and-the-subject-key)): `@app.model.User.impl."Printable"`, `@app.list.List.impl."Iter(U8)"` |
  | `impl` block | word | its member or its associated-type choice of that name |
  | (root) | string | the confined data document at that workspace path: `@"project.vibon"`, `@"gate-pure/project.vibon"` |
  | record value | word | the field |
  | dict value | any value, or a string | the entry whose key equals it under the dict's key type: an integer part at a dict keyed by `U8` is a key, never a position |
  | list value with no key schema | integer value | the entry at that position, counting from 0 |
  | list value whose schema keys its records (a list of records keyed by `name`, as `targets` is) | integer value | the entry at that position, counting from 0 |
  | list value whose schema keys its records | any other value, or a string | the record whose key equals it (`targets.(@gate)`) |
  | a part that selected several candidates (an ill-formed state a written plan may leave: two bindings of one name, two tests of one name, two `impl` blocks of one target) | integer value | the candidate at that position in source order, counting from 0: `@app.math.str.(1)`; without it the subject is ambiguous ([Q42](#q42-a-code-for-an-invalid-plan)) and the refusal relates each candidate |

  **The numeric domain.** A position and an ordinal are the value of a
  non-negative integer literal below 2^64, whatever its suffix and whether
  it has one: `(1)`, `(1u8)`, and `(1u64)` select one position; a negative
  or fractional part at a list selects nothing. A key is compared under the
  key type of the collection, so a dict keyed by `U8` reads `(1)` as the
  key `1u8`. **Candidates** are built from syntax in source order: the
  bindings, tests, or blocks the reader found with that name or target,
  before resolution picks an effective one, so the ordinal counts what the
  source holds and not what resolution kept after recovery.

  So `@gate.tally.count.do` is a body, `@gate.main.main.performs` a row,
  `@app.math.str` the import bound as `str` in `@app.math`,
  `@tests.main."counts"` a test, and
  `@"project.vibon".targets.(@gate).effects` a target's ceiling. A position
  subject (`path:offset`) is not an atom and stays as it is; `@workspace`
  and a registered diagnostic code are atoms the resolver reads first, so a
  unit named `workspace` is `@project.reservedUnitName` (the batch adds it
  beside `tests` and `std`, and step 02 reserves it where discovery
  enforces the two), and a module that spells a registered code is reached
  by a position subject, a limit the exit record states. The `impl`
  spelling is the integrator's completion of her ruling: a string holding
  the target's canonical text, one spelling for every target, equal to the
  name the anchor hashes ([Q46](#q46-the-anchor-of-an-impl-block-and-the-subject-key)),
  and no rule special to a target that happens to be one identifier; the
  alternative for her is a word when the target is one identifier
  (`@app.model.User.impl.Printable`). The test selector becomes the same
  atom everywhere ([Q59](#q59-one-selector-everywhere)). The alternative
  her ruling replaced was a grammar of the tool beside the atom (`#keyword`,
  `::name`, `#impl(TARGET)`, `file#path[key]`), which carried the sort in
  the punctuation and nothing the language itself could name.
- **Depends.** Steps 02, 03, 09, 17. Rows `V2-TOOL-atom-*`,
  `V2-TOOL-query-slot-*`, `V2-TOOL-edit-subject-*`,
  `V2-PROJECT-reserved-unit-workspace`.

### Q49. The shape of the report

- **Anchor.** [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  (`EditPlan`, `postconditions`).
- **Question.** The report of [Q1](#q1-how-an-agent-changes-code) states
  more than the chapter's `postconditions` hold: effect rows and ceilings
  that change, approvals voided, documents created and removed, and the
  operations as written.
- **Ruling (Hannah, round 2; the per-use and recipe facts refined by the
  review ruling F6).** `EditPlan` version 2 is `{schemaVersion,
  toolVersion, workspaceRevision, operations, documents, edits,
  resultingDiagnostics, postconditions, voids, complete}`. `operations` is
  the list of operation records as the caller wrote them, one per
  operation, so the plan states what was asked; `documents` is a list of
  `{path, change, revision, written}` with `change` one of `@changed`,
  `@created`, `@removed`, `revision` absent for a created document, and
  `written` the commit indicator of
  [Q47](#q47-the-result-of-a-write-that-fails-between-two-moves);
  `postconditions` are those of
  [Q19](#q19-what-edit-rename-may-rename-and-what-it-reports), with the
  kinds `@ceiling`, `@effects`, `@admission`, and `@recipe`, and a
  `@witness` entry carries `uses`, the per-use facts that differ between
  the two snapshots in the declaration's body, in unchanged documents too:
  each as `{site, before, after}` with `site` the token ordinal of
  [Q57](#q57-the-witness-records-each-use) and `before` and `after` the
  identities bound there (one absent when the use gains or loses a target,
  `@unavailable` when the fact became unavailable), and likewise for a
  checker choice with its instantiation; `voids` is a list of `{target:
  Atom identity: Str causes: List({kind: Atom subject: Str})}` sorted by
  `target`, one per approval current for the snapshot before that the
  result would void, each cause `{kind, subject}` a member of the one list
  of causes of [Q9](#q9-the-code-of-a-void-approval), `kind` one of
  `@file`, `@binding`, `@claim`, `@selection`, `@toolchain` and `subject`
  the file's source identity, the leaf's atom, the entry's identity, the
  selector atom, or the toolchain digest, every independently known cause
  listed in that order; `complete` is `false`
  when the staged capture could not finish, and `voids` then keeps the
  causes the bytes decide ([Q45](#q45-writing-a-plan-the-checker-rejects)).
  A procedure's written ceiling (`@ceiling`, the `performs` row as written,
  `before` and `after` its canonical texts), its checked performed row
  (`@effects`, the complete row), a target's admission ceiling
  (`@admission`), and a binding's recipe (`@recipe`) are four separate
  facts: widening an unused `performs` changes `@ceiling` and the claim and
  no `@effects`, and a body that performs more changes `@effects` and no
  `@ceiling`. The alternative kept `postconditions` to the three identity
  kinds and reported a row change only through the claim it changes, which
  tells the reader that something in the contract changed and not what.
- **Depends.** Steps 11, 17, 19. Rows `V2-TOOL-edit-plan-schema`,
  `V2-TOOL-edit-replace-performs-postcondition-ceiling`,
  `V2-TOOL-edit-replace-body-postcondition-effects`,
  `V2-TOOL-edit-replace-test-voids-approval`,
  `V2-TOOL-edit-insert-module-document-created`,
  `V2-TOOL-edit-replace-use-swap-reports-uses`,
  `V2-TOOL-edit-project-grant-replace`, `V2-TOOL-edit-plan-written`.

### Q50. The result of a written plan with errors

- **Anchor.** [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results)
  (the result table).
- **Question.** Under [Q45](#q45-writing-a-plan-the-checker-rejects) a
  plan with resulting errors is written. The result table fixes the
  status by the result: `@command.ok` is "completed and succeeded" and
  `@command.diagnostics` is "static diagnostics prevent admission".
- **Ruling (integrator, provisional; extended to the whole matrix by the
  review ruling F15).** One matrix of result atom and status per outcome,
  which the batch writes into the chapter beside the result table; the
  chapter's `@command.diagnostics` row already admits `unknown` for an
  obligation the rules do not establish, so a status that differs from the
  row's is nothing new:

  | Outcome | Result | Exit | Status | Documents `written` |
  | --- | --- | --- | --- | --- |
  | a written plan with warnings only, or none | `@command.ok` | 0 | `passed` | every one; `applied: true` |
  | a written plan with resulting errors | `@command.diagnostics` | 1 | `refuted` | every one; `applied: true` |
  | a static refusal before the first move: `@tool.stalePlan`, `@tool.actionDenied`, `@tool.invalidPlan`, `@project.staleApproval`, a syntax rejection of the text | `@command.diagnostics` | 1 | `refuted` | none |
  | an output that would exceed `outputBytes`, read or write | `@command.diagnostics` | 1 | `unknown` | none: the write was not begun |
  | a busy package; a failure before the first move | `@command.operationalFailure` | 3 | `unknown` | none |
  | a move that failed after another succeeded | `@command.operationalFailure` | 3 | `unknown` | those before the failure, as `documents[].written` says; `applied: false` |
  | a directory flush that failed after a move, or a destination that does not name the staged object after its rename | `@command.operationalFailure` | 3 | `unknown` | every document moved so far, the one whose flush failed `durable: false`; `applied` as `written` derives it |
  | an ill-formed operand or subject | `@command.invalidInput` | 2 | `unknown` | none |

  The result states the check's verdict on what was written, and `written`
  states the commit per document, as the exhausted envelope already
  separates the two; `fmt` and `approve` carry `written` for their one
  document and an edit's `applied` is derived from its documents
  ([Q47](#q47-the-result-of-a-write-that-fails-between-two-moves)). The
  matrix is one for every writer: `lint --write` carries the shared commit
  fields (`applied`, `resultingRevision`, the plan's `documents` with their
  `written` and `durable`) beside `accepted`, which is the verdict of the
  result the command wrote, or previewed, by this rule, so a safe fix that
  clears the only error is `accepted: true` with `@command.ok`; its result,
  its exit, and its pin decision come from the common write path
  ([Q22](#q22-what-lint-is)). The alternative is `@command.ok` for every
  written plan with the errors in `diagnostics`, which the table's wording
  of `@command.ok` does not admit.
- **Depends.** Steps 02, 19, 34. Rows `ATK-edit-apply-with-resulting-error`,
  `ATK-edit-apply-with-warning`, `ATK-output-bound-applied-edit`,
  `ATK-lint-write-several`, `ATK-schema-every-ending`.

### Q51. The observations a capture records and the commit replays

- **Anchor.** [Q17](#q17-what-edit-may-write-and-what-confines-it)
  ("When"), [Q45](#q45-writing-a-plan-the-checker-rejects) (the staged
  capture), [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  ("Applying a plan").
- **Question.** The staged capture of a plan that adds the existing
  dependency `money` walks `money/`, which the pre-state capture never
  read. A commit that compares the two captures' sets of consulted paths
  refuses that plan on an unchanged tree, and a comparison of path sets
  cannot see a byte that changed in a file only the overlay's capture read.
  What exactly does a write validate before its first move?
- **Command.** `edit insert '@"project.vibon".dependencies'
  '"\"money\": {kind: @path path: \"money\"}"' --write` with `money/`
  present and undeclared.
- **Ruling (integrator).** One rule for commit validation. A capture's file
  tree records every observation it made: for a file read, its digest; for
  a directory listed, the listing; for a kind asked, the kind; for a path
  found absent, the absence. Just before the first move the writer repeats
  each recorded observation of the pre-state capture and of the staged
  capture against the live tree and refuses as `@tool.stalePlan` on any
  difference. An observation the overlay answered whole (a document the
  plan itself supplies, the listing of a directory that exists in the
  overlay alone) needs none, since the live tree holds nothing to compare
  it with; an observation the base answered through the overlay (the
  modules of `money/`) is replayed like any other; and **a listing the
  overlay extends** (a base directory into which the plan adds, replaces,
  or removes an entry) is recorded as the base listing, before the overlay
  is applied, and replayed as such, so a sibling that arrives in that
  directory between the capture and the first move is a difference. Every
  read a capture makes goes through the recording view, the approval
  documents included; no module of the engine reads the filesystem beside
  it. Nothing compares the pre-state's set of observations with the
  staged set: the two captures legitimately consult different paths, and
  what matters is that every input either of them read is still what it
  read. The destination checks (each destination's bytes against the plan's
  document revision and each edit's fingerprint, read through the handle)
  are observations too, replayed last. The theory is validation of the
  read set at commit: a transaction is serializable after the fact when
  every value it read is unchanged, and a value is a digest, a listing, a
  kind, or an absence, never the mere name of a path. The alternative was
  the comparison of consulted-path sets, which is both too strict (the
  dependency case) and too weak (the overlay case).
- **Depends.** Steps 02, 14, 17, 19, 20. Rows
  `ATK-edit-apply-observations-replayed`,
  `ATK-edit-apply-dependency-added-applies`,
  `ATK-edit-apply-overlay-input-changed`,
  `ATK-edit-apply-absent-input-appeared`,
  `ATK-edit-apply-unedited-input-changed`,
  `ATK-edit-apply-new-sibling-in-merged-listing`,
  `ATK-approve-write-approval-changed-before-replay`.

### Q52. Directories a plan creates

- **Anchor.** [Q15](#q15-an-edit-over-several-documents),
  [Q7b](#q7b-who-creates-approvals),
  [04 Discovery and the source snapshot](../../../spec/04-programs-and-packages.md#discovery-and-the-source-snapshot)
  (`@module.fileDirectoryCollision`).
- **Question.** A created module may need a directory, and `approve
  --write` may need `approvals/`. A directory cannot be created under a
  reserved name and moved into place, so a write that stops after creating
  one leaves it empty. Today an empty `text/` beside a new `text.vib` is
  `@module.fileDirectoryCollision` although the revision is the same with
  or without the directory, so a directory a plan created and never filled
  changes a verdict.
- **Program.** `src/app/text/` empty beside `src/app/text.vib`.
- **Ruling (integrator).** The layout of a workspace is a function of the
  captured files. A directory holds modules when a module file lies beneath
  it, and a directory that holds no captured file is no part of the layout:
  it is no collision beside a module of its name, it enters no revision,
  and a reader lists it as nothing. So a directory a write created and
  never filled changes no verdict. Directories are created through the held
  root before any reserved file is staged, each parent flushed after the
  creation, and they are not undone. The batch restates the chapter 04
  sentence (a file `text.vib` beside a directory `text/` that holds a module
  is the collision), and step 02 makes `collision_faults` of `snapshot.rs`
  read the directories from the captured files. The alternative, found
  unsound, was to make the revision cover directories, which would make a
  revision depend on something no command reads.
- **Depends.** Steps 02, 19, 20. Rows `V2-PROJECT-empty-directory-no-collision`,
  `ATK-edit-apply-empty-directory-no-collision`,
  `ATK-approve-write-creates-directory-once`.

### Q53. The POSIX adapter's dependency

- **Anchor.** [Q16](#q16---write-on-linux-and-macos); the workspace's
  `Cargo.lock`.
- **Question.** Name-at-a-time traversal needs `openat`, `renameat`,
  `unlinkat`, `fstatat`, `fdopendir`, `flock`, and `fsync` on a descriptor,
  which the standard library does not expose. Builds are offline.
- **Ruling (integrator, provisional).** `vibra-fs-scope` gains a
  dependency on `libc` under `cfg(any(target_os = "linux", target_os =
  "macos"))`, the two platforms the adapter serves, not every Unix; `libc`
  is already in the lock through the workspace's dependencies, so the lock
  is regenerated offline and gains the one edge from the crate's package
  entry; step 06 owns `Cargo.lock` for that edge. No other crate is added.
  The alternative is `rustix`, which is not in the lock and cannot be
  fetched offline.
- **Depends.** Step 06.

### Q54. What the adapter promises on each platform

- **Anchor.** [Q16](#q16---write-on-linux-and-macos),
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies).
- **Question.** The guarantees of the three platforms differ in known
  places. Where is each difference recorded, and does any row pass by
  assuming another platform's behaviour?
- **Ruling (integrator, provisional; the by-name window added by the
  review ruling F10).** The differences are the table of the
  [architecture](architecture.md#platform-differences), repeated in the
  crate's documentation and in the exit record; every row whose expected
  outcome differs by platform states both outcomes and asserts the one of
  the platform it runs on; a row whose object the platform cannot make
  prints `NOT RUN` with the reason, as M2's rows do. Confinement holds by
  construction on every platform: every operation is relative to a
  directory descriptor reached one real name at a time without following a
  link, so no operation leaves the held directory, whatever is exchanged
  beneath it. What POSIX does not give is an operation on the object that
  was checked: `renameat` and `unlinkat` act on a name, and a concurrent
  writer inside the scope can exchange the entry between the check and the
  call. The table says exactly which exchanges the adapter cannot detect,
  and claims to detect none of them: a destination exchanged and then
  overwritten by the staged bytes, a removed name whose object was
  exchanged, a name moved inside the held directory after its scan. The
  chapter 03 guarantee for the runtime operations, which act on the opened
  object, is kept apart from the publisher's, and the exit record repeats
  the rows. The exchange of the **reserved source** (the reserved name
  exchanged for another file between the flush and the rename, so that the
  by-name rename installs the other file) is not in that list: the writer
  keeps its descriptor on the staged file across the rename and checks
  afterwards that the destination names that object (`is_still`), so the
  exchange is detected after the fact and reported as
  [Q47](#q47-the-result-of-a-write-that-fails-between-two-moves) says, a
  move that happened and a result that is not the staged one; the adapter
  itself still claims to detect nothing. What is closed is the one exchange
  a no-replace create closes:
  a created document's rename replaces nothing (`O_EXCL` for the reserved
  file; for a new destination the platform's no-replace rename, `renameat2`
  with `RENAME_NOREPLACE` on Linux and `renamex_np` with `RENAME_EXCL` on
  macOS, `ReplaceIfExists` false on Windows, each `Unsupported` where the
  platform lacks it and never a check followed by a rename), so a name that
  appeared after the preflight is never overwritten. The alternative,
  renaming by descriptor, has no POSIX call. A cross-device move, a
  destination that is a directory, and an occupied name on exclusive create
  or no-replace rename are refused with no fallback; a real name or a mount
  identity that cannot be established fails closed; each directory scan
  uses an independent stream. Every system-call claim is quoted from its
  manual page in the architecture; a claim no page states, the two
  no-replace renames included, is marked unverified, and step 06's builder
  verifies it before relying on it. The alternative is to assert the weaker
  of the behaviours everywhere, which would make a Windows row pass on a
  read-only destination that POSIX replaces.
- **Depends.** Steps 05, 06, 19, 44. Rows
  `ATK-posix-exchange-undetected-recorded`,
  `ATK-posix-reserved-source-exchanged-identity`,
  `ATK-edit-apply-installed-object-checked`.

### Q55. What the `reference` command leaves under `docs/`

- **Anchor.** [Q38](#q38-the-reference-command).
- **Question.** With the references printed by a command, is anything
  still committed under `docs/reference/`, and how is it kept equal to what
  the command prints?
- **Ruling (integrator, provisional).** One file,
  `docs/reference/README.md`, written by hand, that names the six kinds and
  the command that prints each, and nothing generated; a host test checks
  that the README names every kind the command accepts and no other, so
  the one committed file cannot drift from the surface. The alternative is
  to commit the generated documents as well, with a drift test that
  regenerates and compares them, which keeps a second copy of what the
  command already prints.
- **Depends.** Steps 35, 36. Rows `reference::readme_names_every_kind`.

## Questions the review raised

### Q56. The coordination file

- **Anchor.** [Q15](#q15-an-edit-over-several-documents),
  [Q17](#q17-what-edit-may-write-and-what-confines-it),
  [03 Filesystem policies](../../../spec/03-effects.md#filesystem-policies)
  rule 4.
- **Question.** A capture that reads two packages one after the other can
  read the old tree of one and the new tree of the other when a write runs
  between them; a command invoked on a `@path` dependency's own directory
  and a writer in the parent must meet; a lock file created exclusively and
  removed at the end is stale after a crash and asks a person to remove it.
  What coordinates every reader and writer of a package, over how many
  packages, for how long, and what does it leave in the tree?
- **Ruling (Hannah, 2026-11-28; the hold's extent and what the lock assumes
  refined by the review rulings F1, N1, and N7).** One coordination file per
  local package, `.vibra-lock`, at the package's root beside its
  `project.vibon`, empty, created by the first writer and never removed, as
  Cargo's lock files are permanent. Its presence means nothing; the
  operating system's lock on it means everything (`LockFileEx` on Windows,
  `flock` on Linux and macOS, released when the handle closes or the
  process dies). Which locks a command holds, and for how long, is
  **conservative strict two-phase locking over the whole package set**:
  - **The set.** A command's package set is every local package its capture
    reads: the invoked root, every `@path` dependency reached from it, and
    any package a staged project edit adds. **A file belongs to one
    package**, the one whose `project.vibon` is the nearest above it, as
    discovery already reads it; the layout agrees: a target root, and any
    directory walked beneath one, must not lie at or beneath a directory
    inside this project's root that holds another `project.vibon`
    (`@project.invalidTargetRoot`, the batch's chapter 04 row), so two
    packages never read or write one file under two locks, and one lock per
    package is one lock per file. A syntax-only path
    ([Q63](#q63-syntax-only-formatting-of-a-confined-file)) is held through
    its own package, the nearest marker above it, which must be in the set.
  - **A reading command** holds a shared lock on every package of the set
    from before its first read until its capture is complete, the staged
    capture of a preview included; not package by package, all of them
    until the last input of the whole capture.
  - **A writing command** (anything given `--write`) holds an exclusive
    lock on every package of the set from before its first read until its
    last move. There is no upgrade from reader to writer and no capture
    outside the locks: the plan is computed and written inside one hold.
  - **One owner.** The hold is one value, `coordination::Hold`, which the
    capture returns to the command beside the snapshot and never releases
    itself, except to reacquire a larger set inside its own loop. A reading
    command releases it when its capture is complete, `run` and `test`
    before the program or the first test item starts, so a command that
    runs a user's program holds nothing once its capture is done; a writer
    (`edit::apply`, `write_approval`) owns it from the capture through the
    last move and releases it after the last flush or at its refusal.
  - **One order.** Locks are acquired in the byte order of the packages'
    real root paths. The set is known only after project files are read,
    so a command acquires what is known (the invoked root), discovers, and
    when the set is larger than what is held releases everything and starts
    again with the larger set, at most three rounds, then `@project.busy`.
  - Neither waits more than two seconds (twenty non-blocking tries), and
    then the command answers a new code. Add `@project.busy` (`@error`, fix
    capability `@none`) beside `@project.staleLock`: "a local package whose
    coordination file another vibra command holds for longer than the
    bound; nothing was read or changed, and the caller retries", no
    location, result `@command.operationalFailure`; it is retryable.
    Progress under contention is not guaranteed, and the plan says so.
  - A reader that finds no file for a package takes no lock on it and
    creates nothing, and looks again after its last read, per package of
    the set: a file that has appeared means a writer started, and the
    reader discards its capture and retries.
  - **What the lock assumes.** The coordination file is on a local
    filesystem, which the root's own check establishes; it is opened by its
    exact confined name without following a link and must be a regular file
    with one link, else `@project.ioError` at the file; after acquiring, the
    holder checks that the name still names the object it locked (the
    volume serial and file index, or the device and inode, agree) and
    retries otherwise; the handle is not inherited by a child process (no
    inheritance on Windows; `O_CLOEXEC` on POSIX, where a child being
    started holds a copy until it executes); concurrent first creation
    is an exclusive create whose loser reopens the winner's file. A program
    that removes or replaces the file is outside the guarantee, as any write
    behind the tool is.

  **Theory.** Conservative strict two-phase locking gives serializable
  captures: every command locks its whole set before its first read and
  holds every lock until its reads are done, or its writes for a writer, so
  every capture reads the tree before a write or after it. A total order on
  the resources (the resource hierarchy) excludes deadlock; a set that grows
  during discovery is released whole and reacquired in that order. The
  kernel releases the lock when its holder dies, so no lock is ever stale
  and nothing asks a person to remove one. The cost is an artifact the tool
  leaves in a package, one line in a `.gitignore` (`.vibra-lock`), and the
  name, which the lock of chapter 04 (`project-lock.vibon`) makes a near
  neighbour. The alternative was no permanent file: a command that overlaps
  a write may then read a tree in between, as another program can, and the
  plan states that as a limit instead of closing it.
- **Depends.** Steps 02, 05, 06, 19, 20. Rows `ATK-coordination-*`,
  `ATK-publish-lock-shared-exclusive`, `ATK-publish-lock-identity`,
  `ATK-posix-lock-dies-with-process`,
  `V2-PROJECT-target-root-under-nested-project`,
  `V2-PROJECT-nested-marker-under-target-root`.

### Q57. The witness records each use

- **Anchor.** [05 Snapshot, claim and witness identity](../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the `@witness.v2` table), [Q5](#q5-which-references-make-a-witness-dependency),
  [Q6](#q6-what-each-hash-survives).
- **Question.** A witness that hashes the declaration's text and the set
  of what it resolves to does not determine meaning: swap the local names
  of two imports of functions with one signature and a caller's text and
  dependency set are unchanged while its meaning is not. The identity
  promises soundness (equal identity, equal meaning), so the record must
  carry what resolution and the checker decided, per use.
- **Ruling (Hannah, 2026-11-28).** The `@witness.v2` member gains two
  fields after `body`: `uses`, a list of `{token: U64 declaration: Str}`
  in token order, one for each name token of the canonical text that
  resolution binds, `token` the ordinal of the token in the canonical text
  (counting every token from 0) and `declaration` the identity it binds to;
  and `choices`, a list of `{site: U64 kind: Atom declaration: Str
  instantiation: Str}` in site order, one for each site where the checker
  chose what the source does not spell (the checked edges of Q5), `site`
  the ordinal of the application's first token, `kind` the edge kind,
  `declaration` the chosen identity, and `instantiation` the canonical text
  of the receiver and type arguments the choice was made at. Each choice is
  what the checker exported from the hook that made it, with its site and
  instantiation ([Q5](#q5-which-references-make-a-witness-dependency)), so
  two sites that select one declaration at two instantiations are two
  entries and nothing is rebuilt from an edge table; the identity a choice
  records for an `impl` member is the one derivation of
  [Q46](#q46-the-anchor-of-an-impl-block-and-the-subject-key). **The
  ordinals** count the tokens of the canonical text after normalization,
  an empty section the formatter drops absent and an atom respelled as its
  canonical text and counted as one token; a use or a choice originates at
  a source span, which the canonical text of [Q2](#q2-canonical-source-text)
  maps to its ordinal (the formatter keeps every token it does not drop, so
  the node's image is found by position in the leaf order, and a dropped
  token has no ordinal and binds nothing), so two spellings of one normal
  form give equal ordinals. The
  `dependencies` list is derived from them: one entry per declaration
  outside the group that a use or a choice names, with its group's witness.
  Equal witness then implies an equal resolved program, which is the
  soundness the identity promises; the report compares these per-use facts
  across the two snapshots, in unchanged documents too
  ([Q49](#q49-the-shape-of-the-report)). The chapter's vector gains the two
  empty lists and its bytes and hash are recomputed by the framing test of
  step 13, which owns that line of the chapter. The alternative was to keep
  the grouped dependency list and accept that two programs of different
  meaning can share a witness, which the identity could then not call sound.
- **Depends.** Steps 13, 17. Rows `V2-TOOL-witness-alias-swap-differs`,
  `V2-TOOL-witness-selection-changes-caller`,
  `V2-TOOL-witness-import-newly-resolves`,
  `V2-TOOL-witness-import-stops-resolving`, `ATK-witness-uses-per-token`,
  `ATK-witness-ordinals-after-normalization`,
  `V2-TOOL-edit-replace-use-swap-reports-uses`.

### Q58. No write without its report

- **Anchor.** [Q1](#q1-how-an-agent-changes-code) ("The report is the
  tool's"), [Q14](#q14-a-stale-edit-on-the-command-line),
  [Q28](#q28-the-output-limit-of-every-command).
- **Question.** The earlier rule "an agent cannot apply a plan whose report
  it has not been given" would force two commands for every write on the
  command line, which restricts the agent and adds nothing the applied
  result does not carry. Yet a plan whose report exceeds the output bound
  was to be committed and answered with `plan: null`, so the caller got no
  report at all.
- **Ruling (integrator, provisional).** A preview before a write is not
  required on the command line. What is required: the applied result
  always carries the full report; before its first move every writing
  command, `approve --write` included, renders **the largest result the
  write can end with** into the bounded sink: the full report with every
  document's `written` and `durable` bits, the revision, and one failure
  record of bounded size (the code, the longest document path of the plan,
  and a reason cut to `REASON_LIMIT`, 1,024 bytes), that is, the
  interrupted envelope of
  [Q47](#q47-the-result-of-a-write-that-fails-between-two-moves), which
  the applied envelope never exceeds; when it does not fit, nothing is
  written and the outcome is the output limit's refusal with
  `applied: false` (or `written: false`) and
  `limits.reached: ["outputBytes"]`. Because the bound covers the worst
  result, the exhausted envelope, which strips the plan, is emitted only
  before the first move and never after one: a result issued after a move
  always carries the plan with its bits. A write is never begun whose
  report cannot be returned. A preview is its write without the moves: it
  sizes the same largest result, for a preview as for the write, and is
  refused wherever the write would be, so a caller who previews and then
  writes gets one answer (step 37 review, RB-15). The one case that cannot be closed is a process
  killed after its last move and before its output is read: the tree is
  then the applied one, and `check` and version control show it. The
  repair scenario still requires a preview before the apply, with the same
  operations and the preview's revision, as the grader's rule
  ([Q39](#q39-who-seeds-who-repairs-and-what-the-pass-rule-is)). The
  alternative is to require application to consume a plan identity a
  preview returned, in the CLI as over MCP, which is the two-command
  exchange.
- **Depends.** Steps 02, 19, 20. Rows `ATK-output-bound-applied-edit`,
  `ATK-output-bound-interrupted-at-boundary`,
  `ATK-edit-apply-direct-write-carries-report`,
  `ATK-edit-apply-same-revision-different-operations`,
  `ATK-approve-write-oversized-refused`,
  `V2-TOOL-fix-query-preview-sizes-its-write`.

### Q59. One selector everywhere

- **Anchor.** [05 Tests and selection](../../../spec/05-tooling.md#tests-and-selection)
  (`@tests.math::"adds one"`), [07 Persistent observations](../../../spec/07-diagnostics-and-conformance.md#persistent-observations)
  (`@testRun.v2`), [Q48](#q48-the-slot-subject-grammar).
- **Question.** With a test addressed as `@tests.main."counts"`, the test
  selector of chapter 05 (`@tests.main::"counts"`) is a second spelling of
  the same thing.
- **Ruling (Hannah through Q48; the integrator carries it).** The test
  selector is the atom `@tests.main."counts"` for `vibra test`, for
  reports, in the `test` payload's `name`, in the approval's `selection`,
  and in every document that prints a selector, the `@testRun.v2`
  observations included. Nothing keeps the old form. This touches the
  selector parser and its printer, the `test` payload, the chapter's
  sentence and example, and 118 `test-run.vibon` case files holding 139
  selectors, which a script of step 04 rewrites and the step counts; it
  is its own step, before the step that resolves subjects.
- **Depends.** Step 04. Rows `V2-TOOL-selector-atom-*`.

### Q60. The domain of the VIBON projection

- **Anchor.** [Q30](#q30-the-query-case-inputs-expectation-comparison),
  [07 Case operations and inputs](../../../spec/07-diagnostics-and-conformance.md#case-operations-and-inputs).
- **Question.** A projection "of the JSON value alone" that distinguishes
  exponent spelling and preserves object order is not a function of the
  value: `1` and `1e0` are one value, a JSON integer above `u64::MAX` has
  no destination, and two serializations of one object differ by key
  order.
- **Ruling (integrator, provisional).** The projection is defined on a
  lexical domain, the one the tool's own documents use, and refuses outside
  it. A tool document holds only integers, every count, offset, exit code,
  and limit being one: a JSON number written as an integer, with no
  fraction and no exponent, within `-9007199254740991` to
  `9007199254740991` (the integers a JSON reader represents exactly) is
  mapped by its value, a non-negative one to the `u64` literal and a
  negative one to the `i64` literal; any other number (`1.5`, `1e3`, `1E0`,
  a magnitude beyond the range) is outside the domain and the projection
  refuses, which the handler reports as a malformed case rather than
  comparing anything. Object keys are ordered canonically, by the UTF-8
  bytes of the key, for a record and for a dict alike, so two
  serializations of one object project equal. The empty object projects to
  the empty dict `[:]`, since chapter 04 has no empty record and `{}` is
  the empty tuple; an envelope member that holds `{}` (`expansions` with no
  `--expand`) therefore projects to `[:]`. The alternative is a lossless
  tagged number representation (`{kind: @number text: "1e0"}`), which
  would make every expectation file carry spellings no tool document
  produces.
- **Depends.** Step 02. Rows `ATK-projection-reordered-keys`,
  `ATK-projection-boundary-numbers`, `ATK-projection-empty-object`,
  `ATK-projection-out-of-domain-refused`.

### Q61. The approvals an envelope states

- **Anchor.** [Q9](#q9-the-code-of-a-void-approval), [Q10](#q10-what-an-approval-refuses),
  [Q40](#q40-the-approval-pin-and---expect-approval),
  [05 Versioned envelope and results](../../../spec/05-tooling.md#versioned-envelope-and-results).
- **Question.** Without a pin a stale approval refuses nothing, so it
  cannot be a diagnostic of level `@error`: ordinary gating would turn it
  into a refusal of `test` or `run`. Where, then, does a command say what it
  found, and which commands say anything?
- **Ruling (Hannah, 2026-11-28; `cause` became `causes` under the review
  rulings F13 and N5, which she has not yet seen).** The envelope's
  `approvals` field lists `{target, identity, state, causes}` for every
  approval document the snapshot holds, `state` one of `@current`,
  `@stale`, or `@unchecked`, and `causes` the list of every voiding cause
  that is independently known, in the order of Q9 (`{kind, subject}` with
  `kind` one of `@file`, `@binding`, `@claim`, `@selection`, `@toolchain`),
  empty for a current approval. **Which causes are known.** A cause the
  captured bytes decide (a pinned file's digest, a binding's recipe, the
  selection against the test names the modules declare, the toolchain) is
  known whatever was checked, so it makes the approval `@stale` under a
  partial check and under a syntax-only `fmt` alike; a cause that needs the
  check (the entry's claim) is known only where the target was checked.
  `@unchecked` remains only when no cause is known and the one undecided
  cause needs a check that was not run. No diagnostic is raised for a stale
  approval when no pin was given; `@project.staleApproval` is raised only
  against a pin. The matrix of commands: every command that takes a
  snapshot states the approvals (`check`, `test`, `run`, `approve`, `eval`,
  `query` with a snapshot, `fmt`, `lint`, every `edit`); a partial check
  (`check TARGET`) states the approvals of the targets it checks and lists
  the others with their byte causes or `@unchecked`; a syntax-only `fmt`
  states each approval from the bytes alone, `@stale` with its byte causes
  or `@unchecked`; a command that takes no snapshot (`help`, `reference`, a
  diagnostic-code query, a command whose capture failed, a busy package)
  asserts nothing and carries `approvals: []` with `workspaceRevision:
  null`. `fmt --write` on a pinned file changes its bytes, so its result
  carries the approvals it voids and why, in the `voids` of its one-document
  plan, which the `fmt` payload gains as `voids`; `approve --write` carries
  the previous state and the new identity as separate fields, `previous:
  {state, identity}` and `approval: {state: @current, identity}`. The
  alternative is to keep `approvals` as the list of approvals in force and
  report staleness only through the pin, which leaves an unpinned caller
  unable to learn from the envelope that its tree's approval went stale.
- **Depends.** Steps 02, 14, 19, 20, 22. Rows `ATK-approval-state-stated`,
  `ATK-approval-matrix`, `ATK-approval-byte-cause-decides-unchecked`,
  `ATK-approval-fmt-syntax-only-states`, `ATK-fmt-write-unpinned-voids`,
  `ATK-approve-write-renewal`.

### Q62. The parts of an atom

- **Anchor.** [Q48](#q48-the-slot-subject-grammar),
  [01 Atoms](../../../spec/01-source-language.md#atoms),
  [04 VIBON](../../../spec/04-programs-and-packages.md#decoded-values-and-canonical-bytes),
  [06 Values](../../../spec/06-runtime.md#values).
- **Question.** With three kinds of part, what makes two atoms equal, what
  is an atom's one canonical spelling, how deep may a part nest, and what
  else about atoms changes?
- **Ruling (Hannah, 2026-11-28, on the integrator's completions; the carried
  value refined by the review ruling N2).** Three rulings that complete
  Q48. (1) **The three kinds of part are distinct.** `@a.b` and `@a."b"`
  are different atoms: a word is a name, a string is a string. Two atoms
  are equal when their parts are equal in order, a word to a word by its
  text, a string to a string by its decoded value, a value to a value by
  the equality VIBON's canonical form gives. An atom therefore has one
  canonical text, and **one canonical value is carried** from the reader
  through literal checking, pattern checking, and singleton validation
  through **one accessor**, `Atom::canonical()`: every consumer of an
  atom's value reads it there, the literal (`check/literal.rs`), the
  constant pattern, the inferred singleton, the written singleton type
  (`check/declare.rs`, which today copies the source span's text), the
  VIBON reader (`data.rs`), and the singleton validation of `vibra-ir`,
  while the raw text stays for spans and trivia alone; the reader gives the
  atom node its canonical text (escapes decoded, layout inside a part
  removed), the checker's literal reads that text and not the written
  token, the singleton type `@a."A"` is validated by the atom's parts and
  not by a word-only production, a written type `@a."\u{41}"` admits the
  value `@a."A"`, and a constant pattern compares canonical texts, so
  `@a."A"` and `@a."\u{41}"` are one atom to the pattern, the singleton,
  the written type, and the run time alike. The interpreter holds an
  atom as its text (`Repr::Atom(&str)`, `Value::Atom(String)`) and compares
  by text, and the native backend stores an atom constant as its bytes
  (`Constant::Atom(text)`, kind `ATOM`), so both need exactly one thing,
  that the text they receive is the canonical text; neither crate changes,
  and `vibra-ir` changes in the one validation of a singleton. The
  validators of entity paths, unit names, and target names stay word-only:
  `@"app"` is no target name, no unit name, and no entity. (2) **One
  canonical spelling, by one rule.** A part's spelling is decided by its
  kind: a word as itself, a string as a string literal, any other value in
  parentheses holding the canonical VIBON text of the value. A string
  inside parentheses, `@a.("b")`, is not another spelling of `@a."b"`: it
  is `@syntax.invalidName` over the atom, as `@a.` is, because two
  spellings of one part would give two canonical texts to one atom. White
  space and comments inside the parentheses are layout, which the formatter
  removes as it removes layout everywhere, so `@a.( 1 )` formats to
  `@a.(1)`; the source-preserving VIBON formatter does the same inside a
  part, since an atom has one spelling, and the batch amends the formatting
  rules of chapters 01 and 05 to say so. A part's value nests like any
  value and counts toward the source nesting limit (1,024), one level for
  the part. A `(` opens a part only directly after `@` or `.`: `@thing(0)`
  is the atom `@thing` followed by a postfix application, which chapter 01
  already parses and the checker rejects as it rejects applying any value
  that is not callable (`@type.notApplicable`); it is not
  `@syntax.invalidName`, and no rule is added for it. (3) **Nothing else
  about atoms changes.** `@a.` and `@1` are still `@syntax.invalidName`; an
  atom in a `use` is still an entity reference, and one with a string or
  value part names no entity (`@module.unknownPath`, since no unit or
  module has such a name); a tag operand must still be a member of its
  closed set. An `@` followed by `"` or `(` now starts an atom; any other
  `@` starts no token.
- **Depends.** Step 03. Rows `V2-TOOL-atom-*`,
  `V2-PROJECT-target-name-string-part-invalid`.

### Q63. Syntax-only formatting of a confined file

- **Anchor.** [05 Formatting](../../../spec/05-tooling.md#formatting) ("A
  file that is not a module is formatted by syntax alone"),
  [Q17](#q17-what-edit-may-write-and-what-confines-it).
- **Question.** The publisher's destinations are modules and project files,
  but `fmt` formats any confined `.vib` or `.vibon` file, a VIBON data file
  under the workspace that is no project file included. Through which class
  does `fmt --write` of such a file publish, and what is its approval rule?
- **Ruling (integrator, provisional; the pin's reach refined by the review
  ruling F5).** A third destination class, syntax-only: a confined regular
  `.vib` or `.vibon` file of the workspace that is no module of a unit, no
  project file, no approval, no lock, and no reserved name. It enters no
  snapshot, so its publication changes no revision; its report lists the
  one document and no postcondition; it goes through the same staging,
  move, and coordination as every write, held through the file's own
  package, the one whose `project.vibon` is the nearest above the file
  ([Q56](#q56-the-coordination-file)), which must be a package of the
  command's set: a file beneath a nested project the set does not hold
  belongs to that project and is no destination of this command (invalid
  input, as a closed file under the workspace's `dep/` is). Whether a formatted
  file can void an approval is decided by the pinned set alone, as for
  every other write: a syntax-only file is in no pinned set, so formatting
  it voids nothing, while `project.vibon` is a pinned record, so
  `fmt --write` that changes its bytes voids every approval that pins it
  and is refused under a pin of one. Pre-state
  admission of a pin ([Q40](#q40-the-approval-pin-and---expect-approval))
  applies to every command given a pin, the formatting of a standalone file
  included: a stale or missing `D` refuses it before its plan. A file
  under the workspace's own `approvals/` stays closed. A file under the
  workspace's own `dep/` is local exactly when a package a project file
  declares by `@path` holds it, that is, when the nearest `project.vibon`
  above it is that package's and the package is in the command's set; it
  is then what it would be anywhere else, a module of a unit a destination
  of an edit and any other file of the package a syntax-only destination
  ([Q64](#q64-a-path-dependency-under-dep)). Any other file under it, one
  directly under `dep/` or under a directory of it that no declared
  package holds, stays closed: `dep/` is where vendored trees go, and
  without a lock no vendored tree is told from another. A directory named
  `dep` or `approvals` anywhere else, a package's own included, is an
  ordinary directory. The
  alternative is to refuse `fmt --write` outside modules and project files,
  which leaves a documented `fmt` mode with no way to write.
- **Depends.** Step 19. Rows `ATK-fmt-write-standalone-vibon`,
  `ATK-fmt-write-standalone-stale-pin-refused`,
  `ATK-fmt-write-project-file-voids`,
  `ATK-fmt-write-path-dependency-under-dep-syntax-only`,
  `ATK-fmt-write-under-dep-closed`.

### Q64. A `@path` dependency under `dep/`

- **Anchor.** [Q17](#q17-what-edit-may-write-and-what-confines-it)
  (destinations are "decided from the unit list of the snapshot captured
  under the hold, never from the plan's path"; "A subject in `@std` or
  under `dep/` is invalid input"),
  [Q63](#q63-syntax-only-formatting-of-a-confined-file) ("A file under the
  workspace's own `dep/` or `approvals/` stays closed").
- **Question.** A project may declare a `@path` dependency whose directory
  lies under the workspace's `dep/`. Its library target is then a local
  unit of the snapshot whose modules lie under `dep/`. What does `dep/`
  mean for a package the project declares local: is a module of that unit
  a destination of an edit, or is everything under `dep/` closed?
- **Ruling (Hannah, 2026-12-11).** The unit list decides. A module of a
  `@path` dependency's unit is a destination of an edit wherever its
  directory lies, since the project file declares the package local.
  "Under `dep/`" in [Q17](#q17-what-edit-may-write-and-what-confines-it)
  names a vendored tree, which is one the lock names. The principle: a
  classification is a function of what is declared, decided at one site.
  Whether a file may be written is a fact of the snapshot's unit list,
  which the project file decides; how a path is spelled decides nothing.
  One fact, one decision site. This release captures no lock and no vendor
  directory, so a module under the workspace's `dep/` is a module of a
  unit the snapshot holds, and then it is local for every command that
  decides locality (the destination of an edit; a subject of `query`,
  `edit`, and `eval`; a position `path:offset`; `fmt PATH`, previewed or
  written; `edit imports PATH`; `lint`; a rename from the root that reaches
  a reference in that unit; the approval causes of a write there), or it
  is no module of any unit, and then it is closed.
- **Consequence (integrator's reading of the ruling, 2026-12-11, for
  Hannah's review).** The ruling's reason, that the project file declares
  the package local, holds for every file of the package, not only its
  modules. So one rule covers everything under the workspace's `dep/`: a
  file is local exactly when a package a project file declares by `@path`
  holds it, that is, when the nearest `project.vibon` above it is that
  package's and the package is in the command's set. It is then what it
  would be anywhere else: a module of a unit is a destination of an edit,
  and a file of the package that is no module is the syntax-only
  destination of [Q63](#q63-syntax-only-formatting-of-a-confined-file).
  Any other file under `dep/`, one directly under it or under a directory
  of it that no declared package holds, is not the root package's file:
  `dep/` is where vendored trees go, and without a lock the tool cannot
  tell one from another, so it fails closed. `approvals/` is not part of
  the question: the workspace's own stays closed, and a package's own
  `approvals/`, under `dep/` or elsewhere, is an ordinary directory, as Q63
  has it.
- **Depends.** Rows `V2-TOOL-query-entity-path-dependency-under-dep`,
  `V2-TOOL-query-position-path-dependency-under-dep`,
  `V2-TOOL-edit-path-dependency-under-dep`,
  `V2-TOOL-edit-path-dependency-under-dep-voids`,
  `V2-TOOL-edit-rename-path-dependency-under-dep`,
  `V2-TOOL-edit-imports-path-dependency-under-dep`,
  `V2-TOOL-format-path-dependency-under-dep`,
  `V2-TOOL-eval-path-dependency-under-dep`,
  `V2-TOOL-edit-path-dependency-under-dep-undeclared-subject`,
  `V2-TOOL-edit-format-path-dependency-under-dep-undeclared`, and
  `V2-TOOL-edit-imports-dependency`; the host tests
  `ATK-edit-apply-path-dependency-under-dep`,
  `ATK-fmt-write-path-dependency-under-dep`,
  `ATK-fmt-write-path-dependency-under-dep-syntax-only`, and
  `ATK-fmt-write-under-dep-closed`.

### Q65. The rename of an associated type and its choices

- **Anchor.** [Q19](#q19-what-edit-rename-may-rename-and-what-it-reports)
  names an associated type among what `edit rename` renames, and
  [05 Transactional edit plans](../../../spec/05-tooling.md#transactional-edit-plans)
  says a rename edits "every token bound to its identity". A choice in an
  `impl` (`type Item of I32 endtype`) is to an associated type what a
  member of an `impl` is to an interface member, but the pairing is made
  twice and recorded nowhere: resolution pairs a choice with the
  interface's associated type by name to scope the names inside the block
  (`vibra-resolve/src/paths.rs`, the `associated` scope of an `impl`
  block), and the checker pairs it again in `Program::impl_body`
  (`vibra-types/src/check/interfaces.rs`, the choices checked against the
  interface's associated types). Resolution's `implementation_members`
  records an `impl`'s callables only, so a choice has no declaration
  record and no identity, and `Facts::implemented` and
  `Facts::implementers` carry no choice.
- **Question.** Is a choice a declaration with an identity, so that the
  rename of an associated type reaches the name of every choice paired
  with it as the rename of an interface member reaches every member that
  implements it? The tool as it stands renames the interface's
  declaration and every use inside an `impl` that resolution binds to it;
  the choice keeps its name, and the plan's `resultingDiagnostics` report
  `@type.missingAbstractMember` (the implementation no longer chooses the
  new name) and `@name.unknownSymbol` (the interface has no associated
  type of the old name).
- **Ruling (integrator).** A choice is a declaration of kind
  `@associatedType`: resolution records it as it records an `impl`'s
  members, a member of its block with the block's identity, `.`, and its
  name, and the access of the type or interface that holds the block. The
  pairing is decided once, in resolution, where the names inside the block
  are scoped (`Resolution::chooses`), and the checker reads it in
  `Program::impl_body`; `Facts::implemented` and `Facts::implementers` carry
  it both ways, so the rename of an associated type renames every choice
  paired with it and every token bound to them, and a choice renamed alone
  no longer conforms, its resulting diagnostics saying so. A name token is a
  reference exactly when what it names has an identity: the label in
  `Source(Item: I32)` names the associated type `Source.Item` and is a
  reference to it, so a rename reaches it and the witness of every
  declaration whose closure holds such a label holds that use; a label that
  names a labelled parameter is no reference. A choice's identities follow
  from the general rules: its claim states its kind and access, since no
  client names a choice and what it chooses is in its block's
  implementation record, which its owner's claim holds
  ([Q41](#q41-members-in-a-claim)); it is no member of its owner, as no
  member of an `impl` is; its witness covers its own text and what that
  text binds. No witness depends on a choice, so no cycle is formed, and no
  claim changes.
- **Depends.** Steps 24 and 30; the index of step 33, which reads the same
  record. Rows `V2-TOOL-edit-rename-associated-type`,
  `V2-TOOL-edit-rename-associated-choice`,
  `V2-TOOL-query-expand-references-label`,
  `V2-TOOL-query-slot-impl-choice`.

### Q66. The identity a reference's `from` names inside an `impl` block

- **Anchor.** [05 Index records](../../../spec/05-tooling.md#index-records):
  a reference's `from` is "the identity of the enclosing declaration", and
  "no member of an `impl` block, a choice included, is a record of
  `declarations`: each is an entry of its implementation's `members`",
  whose `member` is the contract member's identity.
  [Q65](#q65-the-rename-of-an-associated-type-and-its-choices): a member of
  an `impl` block has the block's identity, `.`, and its name.
- **Question.** A reference written inside an `impl` block (`Str` in the
  result of an `impl` member `render`, `U8` in a choice
  `type Item of U8 endtype`) has as its `from` the identity of that member
  or choice, `<block>.render`. No record of the index states that identity
  or the block's: the member's entry states the contract member it
  implements, its span, and its text, and the index implementation record
  states the implementation record, its span, and its text. What can a
  client join? Today it can join such a reference to its member only by
  span, the reference's `source` inside the entry's `source` in the same
  module, and to its block the same way; it can strip the last `.name` from
  `from` to get a string, but no record states that string, so a join by
  identity finds nothing. A reference whose `from` is a top-level or owned
  declaration joins by identity to its record of `declarations`.
- **Ruling (Hannah, 2026-12-11).** State it: each entry of `members`
  states the identity of the member or choice as `id`, and each index
  implementation record states the block's identity as `id`, so every
  `from` names an identity some record of the index states. The principle
  is referential integrity: the index is a relation, a reference's `from`
  is a foreign key, and every value a foreign key takes is the key of a
  record the same document states. It is the rule the index follows
  elsewhere: a name is stated exactly where the thing named exists. The
  field is named `id`, as a declaration record names its own identity. One
  derivation gives each: an entry's `id` is the identity resolution gives
  the member, the `from` of every reference written in its text, the
  identity `query` states at its slot, and the one an edit's subject names;
  the block's `id` is the identity of its anchor
  ([Q46](#q46-the-anchor-of-an-impl-block-and-the-subject-key)), which
  `query` states at the block's slot and every member's identity starts
  with.
- **Ruling (integrator), for Hannah's review.** An application states the
  member its selection executes. The dispatch fact gains `selected`, beside
  `selection`: the kind and the thing chosen (`implementation` already
  names a block's record, and one word names one thing). It is present
  exactly when the member executed is a declared one: the member of the
  `impl` block a `static` selection chose, local or of another package, as
  `callee`, `member`, and `to` name identities of a dependency or `@std`; and
  for `default` the interface member itself, equal to `member`. It is absent
  for a structural selection, whose generated member is declared nowhere,
  and for `closed` and `dynamic`. The entry of an `impl` member states the
  body side of a declaration's `facts`, all of it, `effects` and
  `applications`, by the rule the index already has (a declaration with no
  body has no body side, so a choice has none); it states no claim and no
  witness of its own, since none exists: they are its owner's. Q34's
  definitions hold unchanged with an `impl` member as the subject, with one
  sentence extended: an application applies a declaration when its `callee`,
  its `dispatch.member`, or its `dispatch.selected` is that declaration. So at
  an `impl` member `applications` is every application that applies it and
  `calls` those of kind `@function`, `@procPlan`, or `@contract`; the two are
  equal there, since only a contract application carries a dispatch, and at
  a default member taken by `default` an application is listed once. An
  application whose selection is `closed` or `dynamic` applies the interface
  member alone and is listed there with its selection stated; as for a
  function passed as a value, `calls` never claims every execution. A
  status is the join of the statuses of what the list was computed from, so
  such an application makes no list `recovered`. One rule answers every
  subject: an `impl` block and a choice are applied by no application, and
  nothing at either is left uncomputed, so both lists are exact and empty,
  as at a top-level `type Name of U8 endtype`. Referential integrity covers
  every identity-valued field: each identity the index states that names a
  declaration of the local package (a reference's `from` and `to`, `owner`,
  `callee`, a dispatch fact's `contract`, `member`, and `selected`, an
  entry's `member`, and the `seed` of a declared type, an interface key, or a
  row's entity) is an identity a record of the same index states, and an
  identity of another package is outside it, as it is for `to`. A
  declaration is of the local package as the index decides it: resolution
  lists it in a module of the local package. No claim and no witness moves.
- **Depends.** Rows `V2-TOOL-index-impl-signature-reference`,
  `V2-TOOL-index-impl-body-reference`,
  `V2-TOOL-index-impl-choice-reference`, `V2-TOOL-index-dispatch-selected`,
  `V2-TOOL-index-impl-member-facts`, `V2-TOOL-query-calls-impl-member`,
  `V2-TOOL-query-applications-impl-member`,
  `V2-TOOL-query-calls-interface-member-every-selection`,
  `V2-TOOL-query-applications-default-once`, and
  `V2-TOOL-query-calls-choice`; the host tests
  `every_from_names_an_identity_a_record_states` in
  `crates/vibra-conformance/tests/it/index_integrity.rs`,
  `an_implementation_states_its_identities` in
  `crates/vibra-workspace/tests/it/index.rs`, and
  `rb21_calls_at_an_interface_member_hold_its_contract_applications` and
  `calls_hold_the_applications_of_an_impl_member_s_body` in
  `crates/vibra-workspace/tests/it/query_expansions.rs`.

### Q67. What a module that does not parse leaves of the workspace's facts

- **Anchor.** [05 Index records](../../../spec/05-tooling.md#index-records):
  the `declarations` expansion "is decided per declaration, so an error of
  resolution or of checking elsewhere leaves the records of the sound
  declarations stated". [05 Transactional edit
  plans](../../../spec/05-tooling.md#transactional-edit-plans): "`complete`
  is `false` when the plan's semantic facts are unavailable", followed by
  the list of its cases. [05 Structural position and semantic
  envelope](../../../spec/05-tooling.md#structural-position-and-semantic-envelope):
  "A complete fact stays `exact` beside an unrelated broken module."
- **Question.** A snapshot can hold a module the reader rejects, such as
  one with `return (1i32` as a body. Is it a snapshot? What does the index
  state beside it, and what does a plan over it state?
- **Ruling (integrator), the owner's review pending.**
  - A snapshot that holds a module the reader rejects has a revision and
    no checked program: `check` reports that module's syntax diagnostics
    and checks nothing, so it reports no error of another module. The
    declarations of the rejected module are not known, so no list over the
    local package is known whole: the index and every expansion are
    `unavailable`, never a shorter list, and the index states no claim or
    witness identity. What is decided without that module's declarations
    is stated as beside any other broken module: the subject's identity,
    the resolution facts of a sound module (a reference's target, a name's
    role), the facts of a position in a sound module, its types and
    applications included, and the entry's claim, where its closure holds
    no module that does not parse, with the approval states it decides. The
    entry's closure is what its claim reads: its module, the module of each
    interface its target's `effects` names (the claim's target fact records
    their identities), and every module those import, directly or through
    others. A grant names a host provider and no declaration, and an
    `impl` stands in its type or its interface (the orphan rule), so neither
    reaches past that closure. An entry whose closure holds a module the
    reader rejects has no claim, so `check`, `approve`, and `run` state its
    approval `@stale` with a `@claim` cause, `approve` presents nothing and
    `approve --write` writes nothing, and no pin of it is held.
  - A plan over such a snapshot, before or staged, is `complete: false`,
    with empty `postconditions` and `voids`, and its
    `resultingDiagnostics` are the syntax diagnostics: the general sentence
    of chapter 05 covers it, and its list of cases names it. Under
    `--expect-approval` such a plan cannot show that its result keeps the
    pinned approval: chapter 05 refuses a mutating command whose result
    would void the pin as `@tool.actionDenied` with nothing written, and
    "no incomplete fact authorizes a semantic edit", so the plan is refused
    so, as a preview and with `--write`.
  - The syntax diagnostics say why, and they are the first thing to
    repair. The tool's own edits never produce such a module (a composed
    document the reader rejects is a syntax rejection), so the state arises
    only from a write outside the tool.
  (step 37 review, RB-08, RB-19.)
- **Depends.** Step 38. Rows `V2-TOOL-fix-index-unparsed-module`,
  `V2-TOOL-fix-index-plan-unparsed-module`,
  `V2-TOOL-fix-index-pin-unparsed-module`,
  `V2-TOOL-fix-index-claim-beside-unparsed-module`,
  `V2-TOOL-fix-index-claim-unparsed-closure`,
  `V2-TOOL-fix-index-claim-unparsed-effects`.

### Q68. Which answers precede the hold, and what a refused hold states

- **Anchor.** [05 Transactional edit
  plans](../../../spec/05-tooling.md#transactional-edit-plans),
  "Coordination": "A command that cannot take its hold within two seconds is
  `@project.busy` (`@command.operationalFailure`), with nothing changed, and
  is retried by its caller". [05 Command
  surface](../../../spec/05-tooling.md#command-surface): an operand of
  `--expect-approval` or `--expect-revision` that is not a `DIGEST` is
  `@command.invalidInput`, "decided from the argument alone before anything
  is read, as a `TARGET` that is not an atom is". [05 Tests and
  selection](../../../spec/05-tooling.md#tests-and-selection): "A malformed
  selector is invalid input (exit 2, no diagnostics)", with no order against
  the hold.
- **Question.** Over a held package, `check @app.math` and
  `test @tests.math` answer `@command.invalidInput`, exit 2, where the same
  lines without an operand answer `@project.busy`. Which faults of a command
  line precede the hold? And which payload does a refused hold carry, when
  `test` and `run` carry their own payloads on every other ending?
- **Readings.** (a) Only the two faults the chapter names, a `DIGEST` that
  is not one and a `TARGET` that is not an atom, precede the hold; every
  other fault waits for it, so a well-formed atom that cannot be a target,
  a malformed selector, or a `NEWNAME` that is no identifier answers
  `@project.busy` over a held package. (b) Every fault decided from the
  arguments alone precedes the hold, and only what is decided against the
  capture waits for it.
- **Ruling (integrator), ruled on the owner's delegation; the owner's
  review pending.** (b), by one principle: an answer is a function of what
  it depends on.
  - A fault decided from the arguments alone whose answer is
    `@command.invalidInput` states nothing of the tree (no revision, no
    diagnostic), so it depends on no package: it is that answer whatever
    the packages' state, and it is decided before the hold is asked for. A
    caller told `@project.busy` retries, and a line that can never be
    accepted must not be answered with a retry. `check @app.math` and
    `test @tests.math` are right to answer invalid input over a held
    package, and so are an edit's subject that is no slot atom and a
    `NEWNAME` that is no identifier.
  - An answer that states anything of the tree is decided on the capture,
    after the hold: the `@module.pathEscape` of a `..` in the `PATH` of
    `fmt` is a diagnostic of the walk from the workspace root, whose
    envelope states the tree's revision, so over a held package `fmt
    ../outside.vib` is `@project.busy`. So is everything that needs the
    tree to be decided, such as a `TARGET` that names no local target.
  - A refused hold read nothing, so its answer states nothing of the tree,
    whatever the command: `@project.busy` its one diagnostic, no revision,
    no approval, and the empty payload. Step 2 of [05 Tests and
    selection](../../../spec/05-tooling.md#tests-and-selection) names the
    errors of a snapshot that was read; a refused hold has none. No
    precondition (`--expect-revision`, `--expect-approval`) is decided on
    it.
  (step 44 exit audit, finding 1.)
- **Observation for the owner, not ruled.** A `..` in the `PATH` of `fmt`
  is a diagnostic, `@module.pathEscape` with `@command.diagnostics`, while
  a `PATH` of `edit imports` that is not confined beneath the workspace
  root is `@command.invalidInput`: two answers for one kind of operand.
- **Depends.** Step 44. Host tests `every_line_over_a_held_package_is_busy`
  and `every_command_that_takes_the_hold_has_its_busy_forms` in
  `crates/vibra-cli/tests/it/edit_apply.rs`, and
  `a_refused_hold_carries_the_empty_payload_whatever_the_command` in
  `crates/vibra-schema/tests/it/command_result.rs`.

## Where the tree contradicts the M3 chapters

These are not open questions. Each is a place where the code as it stands
differs from the specification, with the step that replaces it.

| Where | The tree | The specification | Step |
| --- | --- | --- | --- |
| `crates/vibra-cli/src/inventory.rs` | `query`, `eval`, `edit fix`, `edit imports` are `supported: false` | available in M3 | 09, 15, 32, 31 |
| `crates/vibra-diagnostics/src/registry.rs` | every code's fix capability is `@none` | `edit fix` needs a `@safe` code (Q21) | 32 |
| `crates/vibra-conformance/src/standard.rs` | no handler for `query`; `eval` and `edit` are no operations | `query` observes "the versioned query result" (Q30, Q31) | 02, 09, 15, 17 |
| `crates/vibra-workspace/src/snapshot.rs` | no `approval` record is captured | the revision has `approval` records (Q7) | 02, 14 |
| `crates/vibra-workspace/src/snapshot.rs:867` | `collision_faults` reads every directory under a root, so an empty `text/` beside `text.vib` is `@module.fileDirectoryCollision` | the layout is a function of the captured files (Q52) | 02 |
| `crates/vibra-workspace/src/snapshot.rs:465` | `is_reserved_unit` names `tests` and `std` | `workspace` is reserved too (Q48) | 02 |
| `crates/vibra-schema/schemas/v2/command-result.json` | payloads for `help`, `fmt`, `check`, `test`, `run` only | every payload of the table | 02 and each command's step |
| `crates/vibra-types/src/check/mod.rs` | `CheckResult` keeps declarations' types and obligations, no fact per node | a query reports expected and observed types at a position | 12 |
| `crates/vibra-workspace/src/format_plan.rs` | `fmt --write` writes a temporary file and renames it with the standard library's path functions, outside the scoped adapter | authority follows the opened directory; the engine writes through the held root | 05, 19 |
| `crates/vibra-workspace/src/snapshot.rs:284` | `with_module_bytes` swaps the bytes of an existing module and recomputes nesting; it cannot add a unit, a module, or a dependency | the staged snapshot is captured through the staged tree as a real workspace would be (Q45) | 02, 17 |
| `crates/vibra-interp/src/evaluate.rs` | the test entry builds its machine with no bound on reductions | every executing command runs under a published limit on work (Q27) | 22 |
| `crates/vibra-fs-scope/src/lib.rs` | the only replacement is truncate-and-write on a handle, which "can leave the file empty or holding a prefix"; no rename, no remove, no lock, no adapter off Windows | a destination's name never refers to a partial document (Q15); `--write` on three platforms (Q16); a reader-writer lock that dies with its process (Q56) | 05, 06 |
| `crates/vibra-host/src/system/fs.rs`, `crates/vibra-cli/tests/it/gate.rs`, `run_command.rs` | `SUPPORTED` is `cfg!(windows)`; the gate and run rows decide by `cfg!(windows)` | `@host.fs.directory` has a driver on the three platforms (Q16); tests decide by the adapter's capability function | 06 |
| `Cargo.lock` | the `vibra-fs-scope` package entry has no `libc` edge | the POSIX adapter needs `libc` (Q53) | 06 |
| `crates/vibra-syntax/src/lexer.rs` | an atom is one flat token of words and dots | an atom part may be a string or a parenthesised literal value (Q48) | 03 |
| `crates/vibra-ir/src/types.rs:30`, `crates/vibra-types/src/check/literal.rs:73` | an atom singleton is validated as dot-separated identifiers, and a literal atom is the written token stripped of `@` | one canonical atom value is carried through literal checking, pattern checking, and singleton validation (Q62) | 03 |
| `crates/vibra-workspace/src/project.rs:423` | a target name is recognised by the absence of a dot, so `@"app"` passes | a target name is one word (Q62) | 03 |
| `crates/vibra-resolve/src/identity.rs:202`, `crates/vibra-types/src/check/interfaces.rs:1003` | an `impl` anchor collapses white space inside the target's raw text, string contents included, and keeps a comment | one derivation over the target's tokens, trivia excluded and literals preserved (Q46) | 07 |
| `crates/vibra-workspace/src/test_runner.rs`, 118 `test-run.vibon` observations | a selector is `@tests.m::"name"` | a selector is the atom `@tests.m."name"` (Q59) | 04 |
