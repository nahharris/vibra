# v0.0.2 M3: architecture

The design record of M3. The [step table](README.md#step-table) and the
guides under [steps/](steps/) implement it; the
[specification questions](spec-questions.md) list what it assumes, and the
[specification batch](spec-batch.md) holds every sentence of the chapters
the rulings change. The specification is the authority: where this record
and a chapter disagree, the chapter wins and the disagreement is a finding.

## The principle

Every edit-related decision of this plan is tested against three
sentences, which Hannah set:

- The tool does not restrict what an agent may change. `vibra edit` is to
  replace the free-text diff editing that models do, with structured
  commands that can make any change to a program: a body, a signature, a
  contract, an effect ceiling, a test, a new declaration, a removal.
- The safety property is honesty: neither an agent nor a third-party
  library can hide or misstate what its code does or what a change did.
  The tool computes and states what changed; the agent's own description
  is never the record.
- A refusal is justified by something a person fixed from outside (an
  approval the caller pinned, a revision the caller expected), by the
  workspace being in a state the tool cannot read consistently, or by the
  operation being ill-formed. It is never justified by "an agent should
  not be able to do this".

So an edit may change a claim, a ceiling, a test, or a policy; its plan
says which identities, rows, ceilings, approvals, and documents the result
changes, computed from the snapshots before and after; and the only
refusals are a pin the result would void (`@tool.actionDenied`), a
revision that moved (`@tool.stalePlan`), a tree with a pending publication
or a held lock (`@project.pendingPublication`, `@project.ioError`), and an
ill-formed operation (`@command.invalidInput`, `@tool.invalidPlan`).

## 1. Where each mechanism lives

### Crates and edges

M3 adds no crate. It adds one dependency edge, in step 02:
`vibra-workspace` → `vibra-fs-scope`, so that the edit engine writes through
the held workspace directory with the guarantees the M2 drivers have.
`vibra-host` already depends on `vibra-fs-scope`, so the graph stays acyclic
and the architecture test gains one permitted arrow. `vibra-fs-scope`
gains a `cfg(unix)` dependency on `libc`, which the lock already holds
([Q53](spec-questions.md#q53-the-posix-adapters-dependency)).

```text
vibra-diagnostics ← vibra-syntax ← vibra-ir ← vibra-interp ← vibra-types
        ↑               ↑                                          ↑
   vibra-schema     vibra-fmt        vibra-fs-scope ← vibra-host ← vibra-workspace
        ↑                                   ↑                           ↑
        └──────────────── vibra-cli ────────┴───── vibra-conformance ───┘
```

`vibra-workspace` is the one workspace engine of the tooling chapter: it
holds the snapshot, the revision, the identities, the approvals, the query
projections, the slots, the edit plans, the publisher and its journal, the
evaluator entry, and the presentation of authority. `vibra-cli` and
`vibra-conformance` are adapters: they parse a command line or a case, call
the engine, and render. Neither computes a fact of its own, which is the
rule "no second checker or second symbol index". `vibra-schema` renders and
validates the JSON contracts and depends on `vibra-diagnostics` only, as
before. The `reference` command reads the reader's tables, the registry,
the inventory, and the schemas, which `vibra-cli` already depends on.

The language crates (`vibra-syntax`, `vibra-resolve`, `vibra-ir`,
`vibra-interp`, `vibra-types`) change in five places only, each a module
that records or exposes a fact the reader, the checker, or the interpreter
already has:

| Crate | Module | What it gives the engine |
| --- | --- | --- |
| `vibra-syntax` | `position` | the smallest node that contains an offset, the node's grammar category, and the forms and labels the grammar permits there |
| `vibra-syntax` | `slot` | the parse of new text as exactly one node of a named kind, consuming the whole text: a declaration, a section operand, a module fragment, a container's items, a VIBON value ([Q1](spec-questions.md#q1-how-an-agent-changes-code)) |
| `vibra-fmt` | `fragment` | the canonical source text of one node ([Q2](spec-questions.md#q2-canonical-source-text)) |
| `vibra-types` | `check/facts` | one fact per checked node, each semantic field with its own status; the checked edges of every choice the checker makes; the final verdict of each body |
| `vibra-interp` | `evaluate` | the test entry takes a work limit beside its memory budget, the one change step 20 makes there |

`vibra-fs-scope` gains the publish primitive of step 03 on Windows
(exclusive creation under a reserved name, flush, rename over the
destination relative to the held directory, removal of a regular file,
creation of one directory) and the whole adapter on Linux and macOS in step
04 ([Q16](spec-questions.md#q16---write-on-linux-and-macos)). `vibra-host`
changes in one line, in step 04: the directory driver's `SUPPORTED` stops
being `cfg!(windows)`. `vibra-ir` and the rest of `vibra-interp` and
`vibra-host` are not changed by M3. The claim uses the signature and
implementation records `vibra-ir` already encodes; the witness uses the
references `vibra-resolve` already produces and the choices the checker
already makes; `eval` calls `vibra_interp::evaluate` as the checker does at
compile time; the presentation of authority reads the `BindingPlan` and the
recipe identity of `vibra-host`. This is also what keeps M3 clear of M4,
whose work on the native track may run beside it. M3 must not restructure:
`crates/vibra-ir/` (every module), the modules of `crates/vibra-interp/`
other than `evaluate.rs` (`machine.rs`, `host.rs`, `plan.rs`, `lib.rs`),
`crates/vibra-host/` other than the one constant of `system/fs.rs`,
`crates/vibra-lower/`, `crates/vibra-exec/`, `crates/vibra-codegen/`,
`crates/vibra-native/`, `crates/vibra-nexus*/`, `crates/vibra-build/`,
`crates/vibra-actors/`, the five `-v1` crates, and `stdlib/`. A guide that
needs a change there stops and reports it.

### Mechanisms

| Mechanism | Crate and module | Machine document | Step |
| --- | --- | --- | --- |
| The specification batch applied to chapters 01 to 07 | `docs/spec/` | the chapters | 01 |
| The publish primitive on Windows: create under a reserved name, flush, rename over, remove a regular file, create one directory | `vibra-fs-scope::windows` | none | 03 |
| The scoped adapter on Linux and macOS, the same surface | `vibra-fs-scope::posix`; `vibra-host::system::fs` (one constant) | none | 04 |
| Canonical source text of a node | `vibra-fmt::fragment` | none; the text is hashed | 05 |
| Claim identity, `@claim.v2` with `members` | `vibra-workspace::identity::claim` | `@claim.v2` (VIBON, hashed) | 06 |
| Query subjects, the slot subject grammar, the `query` command, the code subject | `vibra-workspace::query::subject`, `vibra-cli::query`, `vibra-schema::query_payload` | `urn:vibra:schema:v2:query` | 07 |
| Structural position record | `vibra-syntax::position`, `vibra-workspace::query::structural` | `sourcePositionQuery` v2, a `$def` of the query schema | 08 |
| Edit plan data and schema: operations, documents, edits, postconditions, voids | `vibra-workspace::edit::plan`, `vibra-schema::edit_plan` | `urn:vibra:schema:v2:edit-plan` | 09 |
| Facts per node, checked edges, body verdicts | `vibra-types::check::facts` | none | 10 |
| Witness identity, recursive groups, `@witness.v2` | `vibra-workspace::identity::witness` | `@witness.v2` (VIBON, hashed) | 11 |
| Approvals, `@approval.v2`, their validation at `check`, the pin, test-run admission, the voiding report | `vibra-workspace::approval` | `@approval.v2` (VIBON); the `approvals` field of the envelope and of the `test` payload | 12 |
| Bounded evaluation, `eval` | `vibra-workspace::eval`, `vibra-cli::eval`, `vibra-schema::eval_payload` | the `eval` payload | 13 |
| Semantic envelope, entity subjects | `vibra-workspace::query::semantic` | `workspacePositionQuery` v2, a `$def` of the query schema | 14 |
| Slots, the written operations `replace`, `insert`, `remove`, the plan of several, the report | `vibra-syntax::slot`, `vibra-workspace::edit::slot`, `edit::operations`, `vibra-cli::edit::{replace,insert,remove,plan}` | `EditPlan` | 15 |
| Presentation of authority, `approve` preview | `vibra-workspace::present`, `vibra-cli::approve`, `vibra-schema::approve_payload` | the `approve` payload | 16 |
| The publisher: the write lock, the commit point, the journal, recovery, confinement; `--write` of `fmt` and `edit`; `edit recover` | `vibra-workspace::edit::{apply,journal,recover}`, `vibra-cli::edit::{write,recover}` | `@editJournal.v2` on disk; the `edit` payload's `applied` and `resultingRevision` | 17 |
| Approval writing, `approve --write` | `vibra-workspace::approve_write`, `vibra-cli::approve::write` | `@approval.v2` on disk | 18 |
| Effects projection, `effectWitnesses` | `vibra-workspace::query::effects` | the `effects` member of the query payload | 19 |
| Test work limit, limit names, the test entry's limit | `vibra-workspace::test_runner`, `vibra-interp::evaluate`, `vibra-cli::test` | the `test` payload | 20 |
| Expansions | `vibra-workspace::query::expansions` | the `expansions` member | 27 |
| `edit rename` | `vibra-workspace::edit::rename` | `EditPlan` | 28 |
| `edit imports` | `vibra-workspace::edit::imports` | `EditPlan` | 29 |
| `edit fix`, fix capabilities | `vibra-workspace::edit::fix`, `vibra-diagnostics::registry` | `EditPlan`, `fixes[]` of a diagnostic | 30 |
| The index, `@index.v2` | `vibra-workspace::query::index`, `vibra-schema::index` | `@index.v2`, `urn:vibra:schema:v2:index` | 31 |
| `lint` | `vibra-workspace::edit::lint`, `vibra-cli::lint` | the `lint` payload | 32 |
| `reference grammar`, `diagnostics`, `commands`, `schemas` | `vibra-cli::reference::data`, `vibra-schema::reference_payload` | the `reference` payload | 33 |
| `reference card`, `reference examples` | `vibra-cli::reference::{card,examples}` | the `reference` payload | 34 |
| The `query`, `eval`, `edit` case handlers and the VIBON projection | `vibra-conformance::{query,eval,edit,projection}` | case expectations | 02, 07, 13, 15 |
| Output bound of every command, the exhausted envelope | `vibra-cli::render` | every envelope | 02 |

### The seams of step 02

M2's lesson is that parallel steps collide in shared files. Step 02 puts a
seam everywhere two M3 steps would otherwise edit one file, before any
feature lands, and changes no observable behaviour:

| Shared file | Seam |
| --- | --- |
| `crates/vibra-workspace/src/lib.rs` | `mod` lines and re-exports for `identity`, `approval`, `approve_write`, `present`, `eval`, `query`, `edit`; each new module is an empty file a later step owns |
| `crates/vibra-workspace/src/snapshot.rs` | one call, `approval::capture(root)`, that returns no record until step 12; one call, `journal::pending(root)`, that answers "none" until step 17, before any file is read |
| `crates/vibra-workspace/src/semantic.rs` | one call, `approval::admit(&snapshot, &check, &expectations)`, that returns no diagnostic and an empty approvals list until step 12; `check_snapshot` takes the `Expectations` of the command line |
| `crates/vibra-workspace/src/test_runner.rs` | one call, `approval::admit_test_run(&snapshot, selector, &check, &expectations)`, on the path that checks a selection (`check_selection`), returning no diagnostic and an empty list until step 12; `TestRun` carries the list |
| `crates/vibra-types/src/check/expr.rs`, `pattern.rs`, `declare.rs`, `mod.rs` | one call each into `check::facts`: an expression's fact with its dispatch inputs, a pattern's, a header's, and `finish_body(declaration, verdict)` where a body's checking ends; each records nothing until step 10; `CheckResult::facts()` and `CheckResult::checked_edges()` return empty tables |
| `crates/vibra-syntax/src/lib.rs`, `crates/vibra-fmt/src/lib.rs` | `mod position;`, `mod slot;`, `mod fragment;`, each an empty module |
| `crates/vibra-cli/src/lib.rs` | one dispatch arm per new command (`query`, `eval`, `approve`, `lint`, `reference`, `edit replace`, `edit insert`, `edit remove`, `edit plan`, `edit recover`, `edit rename`, `edit imports`, `edit fix`) into a module that answers `@command.unavailable` until its step lands; `edit/` is a directory with one module per subcommand and `write.rs` for the common `--write` path |
| `crates/vibra-cli/src/inventory.rs` | `supported` is read from each command module's `SUPPORTED` constant, so a step flips its own module only; `OPERATION_PROFILES` gains `eval`, `edit`, and `reference` (its own name, as `help`) |
| `crates/vibra-cli/src/args.rs` | the operands and options of every new command, `--expect-revision` and `--expect-approval` included, parsed into `Invocation` now, with `Invocation::expectations()`; an unavailable command's operands are not validated, as the chapter says |
| `crates/vibra-cli/src/check.rs`, `run.rs`, `test.rs`, `fmt.rs` | each passes `invocation.expectations()` to the engine's hook; no behaviour changes until step 12 |
| `crates/vibra-cli/src/render.rs` | the output bound of [Q28](spec-questions.md#q28-the-output-limit-of-every-command): the counting sink, `OUTPUT_LIMIT`, the limit name `outputBytes`, the exhausted envelope, and each payload's `exhausted()` form |
| `crates/vibra-schema/src/envelope.rs` | one `Payload` variant per new payload, each a `Box` of a struct in a module the command's step owns; the envelope field `approvals`, empty until step 12 |
| `crates/vibra-schema/schemas/v2/command-result.json` | the payload alternatives move to one file each under `schemas/v2/payloads/`, referenced by `$ref`, so a step edits its own payload schema; the `approvals` field |
| `crates/vibra-schema/schemas/v2/payloads/query.json` | the payload with one optional member per include and expansion, each a `$ref` to its own file under `schemas/v2/query/`, so the step that produces a member owns its schema and no two parallel steps edit one file |
| `crates/vibra-workspace/src/query/mod.rs` | the dispatcher: a table from each include and expansion name to a `fn(&WorkspaceCapture, &Resolved) -> Member` in the member's own module, each answering the unavailable status until its step; a step fills its module and flips its table entry |
| `crates/vibra-workspace/src/edit/mod.rs` | the operation table: one entry per operation kind (`replace`, `insert`, `remove`, `rename`, `imports`, `fix`, `format`, `recover`) to a planner in the kind's own module, each answering unavailable until its step; the plan of several operations walks the table, so the conformance handler and the CLI dispatch through it and no later step edits them |
| `crates/vibra-conformance/src/profile.rs`, `standard.rs`, `manifest.rs` | the operations `eval` and `edit` ([Q31](spec-questions.md#q31-case-operations-for-eval-and-edit)), the manifest keys of [Q30](spec-questions.md#q30-the-query-case-inputs-expectation-comparison) and Q31, three handlers (`query`, `eval`, `edit`) that answer unavailable until their steps, and the VIBON projection of a JSON document (`projection.rs`) |
| every `tests/it/main.rs` of the tooling crates | the `mod` line of every test file a later step owns |

After step 02 no M3 step owns `lib.rs`, `snapshot.rs`, `semantic.rs`,
`expr.rs`, `pattern.rs`, `declare.rs`, `check/mod.rs`, `args.rs`,
`render.rs`, `check.rs`, `run.rs`, `envelope.rs`, `command-result.json`,
`payloads/query.json`, `query/mod.rs`, `edit/mod.rs`, `profile.rs`,
`standard.rs`, `manifest.rs`, or a `main.rs`; `test_runner.rs`,
`vibra-cli/src/test.rs`, and the test payload are owned by step 20 after
02, and step 12 touches none of them.

### Boundary types

These are proposals, not claims that the APIs exist. Two agents build the
two sides of each boundary against these shapes; a change to one is a change
to both.

**The scoped adapter** (`vibra-fs-scope`, steps 03 and 04, one surface on
three platforms):

```rust
impl ScopedFile {
    /// The data and the file's own metadata are on the disk when it returns:
    /// FlushFileBuffers; fsync (Linux); fsync then F_FULLFSYNC (macOS).
    pub fn flush(&mut self) -> Result<(), ScopeError>;
    /// Renames this file to `leaf` in `parent`'s held directory, replacing an
    /// existing regular file. Handles others hold on the replaced file stay
    /// valid and read the old bytes; a later open of the name reads this file.
    /// SetFileInformationByHandle(FileRenameInfoEx, POSIX semantics) with
    /// RootDirectory = the held parent; renameat(2) on POSIX.
    pub fn rename_into(self, parent: &ScopedParent<'_>, leaf: &str) -> Result<(), ScopeError>;
}
impl ScopedParent<'_> {
    /// Removes the regular file `leaf` of the held directory, following no
    /// link: FileDispositionInfoEx on the opened handle; fstatat(AT_SYMLINK_NOFOLLOW)
    /// then unlinkat(2) on POSIX.
    pub fn remove_file(&self, leaf: &str) -> Result<(), ScopeError>;
    /// Creates the directory `leaf` in the held directory, exclusively.
    pub fn create_directory(&self, leaf: &str) -> Result<(), ScopeError>;
    /// The directory's entries are on the disk when it returns: a no-op on
    /// Windows, where no call is documented to promise it; fsync of the
    /// directory descriptor on POSIX.
    pub fn flush(&self) -> Result<(), ScopeError>;
}
```

**Identity** (`vibra-workspace::identity`, steps 05, 06, 11):

```rust
// vibra-fmt/src/fragment.rs
/// The canonical source text of one node: the formatter's tokens, comments
/// dropped, laid out by the one rule of Q2.
pub fn canonical_text(document: &Document, node: &CstNode) -> Option<String>;

// vibra-workspace/src/identity/mod.rs
pub struct Identities {
    /// Every declaration of the local units and of their dependencies, by
    /// declaration identity.
    pub declarations: BTreeMap<String, DeclarationIdentities>,
}
pub struct DeclarationIdentities { pub claim: String, pub witness: String, pub group: usize }
pub fn identities(snapshot: &SourceSnapshot, resolution: &Resolution,
                  check: &WorkspaceCheck) -> Result<Identities, IdentityError>;

// vibra-workspace/src/identity/claim.rs
pub struct ClaimRecord { /* the fields of @claim.v2 in order, `members` included (Q41) */ }
impl ClaimRecord {
    pub fn canonical_bytes(&self) -> String;
    pub fn identity(&self) -> String;   // sha256 of vibraClaimIdentityV2, 0, bytes
}
pub fn claim_of(declaration: &ResolvedDeclaration, check: &WorkspaceCheck,
                targets: &[TargetFact]) -> Result<ClaimRecord, IdentityError>;

// vibra-workspace/src/identity/witness.rs
pub struct Group { pub members: Vec<String>, pub dependencies: BTreeSet<usize> }
/// Strongly connected components of the union of the resolver's references
/// and the checker's checked edges, by an iterative Tarjan over an explicit
/// stack, in a deterministic order.
pub fn groups(resolution: &Resolution, edges: &[CheckedEdge]) -> Vec<Group>;
pub struct WitnessRecord { /* the fields of @witness.v2 in order */ }
```

**Facts** (`vibra-types::check::facts`, step 10):

```rust
pub struct Fact<T> { pub status: FactStatus, pub value: Option<T> }  // Exact | Recovered | Unavailable
pub struct Facts { nodes: BTreeMap<NodeKey, NodeFact>, edges: Vec<CheckedEdge>, verdicts: BTreeMap<String, BodyVerdict> }
pub struct NodeKey { pub source_id: Arc<str>, pub span: ByteSpan }
pub struct NodeFact {
    pub role: Fact<Role>,                 // the nine roles of the chapter
    pub context: Fact<Context>,           // the fifteen contexts
    pub expected: Fact<(Type, bool)>,     // the type and whether it was written
    pub observed: Fact<Type>,
    pub identity: Fact<Identity>,         // Declaration(id) | Local(binder:…); `_` has none
    pub application: Fact<ApplicationFact>,
    pub pattern: Fact<PatternFact>,
    pub enclosing: Option<String>,        // the declaration identity
}
pub struct CheckedEdge { pub from: String, pub to: String, pub kind: EdgeKind }
pub enum EdgeKind { ImplementationMember, DefaultMember, Conformance, GeneratedMember }
impl CheckResult {
    pub fn facts(&self) -> &Facts;
    pub fn checked_edges(&self) -> &[CheckedEdge];
}
```

A fact is recorded where the checker decides it, from the checked tree,
never from syntax alone: `expr.rs` records an expression's fact when its
type is final, with the inputs of its dispatch; `pattern.rs` a pattern's;
`declare.rs` a header's; `check/mod.rs` calls `finish_body` with the body's
final verdict, after which the body's effect facts are finalized and a
rejected body's rows are marked unavailable. Each field has its own
status: at a call that fails to type, the role and context are `exact`,
the result type `recovered`, and the dispatch `unavailable`. A query
projects these; it computes nothing.

**Query and slots** (`vibra-workspace::query`, steps 07 to 19, 27, 31):

```rust
pub enum Subject {
    Position { source_id: String, offset: u64 },
    Entity(String),                 // a canonical entity atom
    Test(TestSelector),             // @tests.m::"name"
    Import { module: String, name: String },        // @app.math::str
    Impl { owner: String, target: String, member: Option<String> },  // @app.model.User#impl(Printable).render
    Module(String),                 // @gate.util, existing or not
    Section(Box<Subject>, Keyword), // SUBJECT#do, #takes, #performs, …
    Data { path: String, fields: Vec<DataPart> },   // project.vibon#targets[@gate].effects
    DiagnosticCode(DiagnosticCode),
    Workspace,
}
pub struct QueryOptions { pub include: Vec<Include>, pub expand: Vec<Expand> }
pub struct QueryResult {
    pub subject: String,
    pub resolved_kind: Option<ResolvedKind>,   // position | entity | slot | diagnosticCode | workspace
    pub identity: Option<Identity>,
    pub metadata: BTreeMap<Include, serde_json::Value>,
    pub expansions: BTreeMap<Expand, serde_json::Value>,
}
/// The dispatcher of step 02: one entry per include and expansion, filled
/// by the step that owns the member's module.
pub type MemberFn = fn(&WorkspaceCapture, &Resolved, &QueryOptions) -> Member;
pub fn query(capture: &WorkspaceCapture, subject: &Subject, options: &QueryOptions)
             -> Result<QueryResult, QueryRefusal>;   // invalid input, or the limit alone

// vibra-syntax/src/slot.rs (step 15)
pub enum SlotKind { Declaration(Construct), SectionOperand(Keyword), ModuleFragment,
                    TypeItems, InterfaceItems, ImplItems, DataValue }
/// Parses `text` as exactly one node of `kind` (a fragment or items as a
/// list of nodes), consuming the whole text; a token after the node is
/// `SlotError::Trailing`, a parse fault inside is `SlotError::Syntax(diagnostics)`.
pub fn parse(kind: SlotKind, text: &str) -> Result<Vec<CstNode>, SlotError>;

// vibra-workspace/src/edit/slot.rs (step 15)
/// A slot resolved against the capture: the document, the span the node
/// occupies (empty for an absent optional section or a module to create),
/// and the kind of node it holds.
pub struct Slot { pub path: String, pub span: ByteSpan, pub kind: SlotKind, pub exists: bool }
pub fn resolve(capture: &WorkspaceCapture, subject: &Subject) -> Result<Slot, SlotRefusal>;  // invalid input, or ambiguous (Q42)
```

**Edit** (`vibra-workspace::edit`, steps 09, 15, 17, 28 to 30, 32):

```rust
pub struct EditPlan {
    pub revision: String,
    pub operations: Vec<Operation>,        // as written, in order
    pub documents: Vec<PlanDocument>,      // {path, change, revision?}, sorted by path
    pub edits: Vec<Edit>,                  // sorted by path then span, no overlap
    pub resulting_diagnostics: Vec<Diagnostic>,
    pub postconditions: Vec<Postcondition>,  // {declaration, kind, before?, after?}
    pub voids: Vec<Voided>,                // {target, identity, kind, subject}
}
pub enum Operation {
    Replace { subject: String, text: String }, Insert { subject: String, text: String },
    Remove { subject: String }, Rename { subject: String, name: String },
    Imports { path: String }, Fix { subject: String }, Format { path: String }, Recover,
}
pub enum Change { Changed, Created, Removed }
pub struct Edit { pub path: String, pub span: ByteSpan, pub replacement: String,
                  pub syntax_identity: SyntaxIdentity, pub fingerprint: String }
pub enum PostconditionKind { Nominal, Claim, Witness, Effects, Admission }
/// The one entry: stages every operation on the capture, formats and checks
/// the staged snapshot, recomputes every identity, admission, and approval
/// of the local units, and writes the report.
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Planned;
pub enum Planned { Plan(EditPlan), InvalidInput(String), Invalid(EditPlan, Diagnostic) }  // @tool.invalidPlan

// vibra-workspace/src/edit/apply.rs (step 17)
pub struct Expectations { pub revision: Option<String>, pub approval: Option<String> }
pub const WRITE_LOCK: &str = ".vibra-write-lock";
pub const JOURNAL: &str = ".vibra-journal.vibon";
pub fn reserved_name(leaf: &str) -> String;   // ".<leaf>.vibra-publish"
/// The commit point: lock, capture again, compare the whole read set,
/// verify every destination's bytes, check the pin, create directories,
/// write and flush every reserved file, write and flush the journal, move,
/// remove the journal, unlock.
pub fn apply(workspace: &Path, plan: &EditPlan, expectations: &Expectations) -> Applied;
pub enum Applied {
    Applied { resulting_revision: String },
    Stale(Diagnostic),           // @tool.stalePlan, nothing written
    Denied(Diagnostic),          // @tool.actionDenied: the pinned approval would be void
    Locked(Diagnostic),          // @project.ioError at the lock's path, never broken
    Pending(Diagnostic),         // @project.pendingPublication: a journal exists
    Failed(Diagnostic),          // @module.ioError or @project.ioError, nothing moved
}

// vibra-workspace/src/edit/journal.rs (step 17)
pub struct Journal { pub revision: String, pub resulting_revision: String, pub moves: Vec<Move> }
pub struct Move { pub path: String, pub reserved: String, pub kind: Change,
                  pub before: Option<String>, pub after: Option<String> }
/// Whether a journal is pending at `root`; read by every capture first.
pub fn pending(root: &Path) -> Result<Option<Journal>, Diagnostic>;

// vibra-workspace/src/edit/recover.rs (step 17)
/// Verifies each move against the journal's digests and the destination
/// rule, completes the pending ones in path order, removes the journal.
pub fn recover(workspace: &Path, write: bool) -> Recovered;
```

**Approval, presentation, and writing** (steps 12, 16, 18):

```rust
// vibra-workspace/src/approval.rs
pub struct Approval { /* the fields of @approval.v2 (Q7) */ }
impl Approval { pub fn identity(&self) -> String; }   // sha256 of the canonical bytes
pub struct ApprovalInForce { pub target: String, pub identity: String }
pub enum ApprovalState { None, Current(String), Stale(String, Vec<Diagnostic>) }
pub fn capture(root: &Path) -> Result<Vec<(String, Vec<u8>)>, Vec<Diagnostic>>;  // approvals/*.vibon
/// Q9 and Q40: validates every approval; with `expectations.approval`,
/// refuses first when the named approval is missing, another, or void.
pub fn admit(snapshot: &SourceSnapshot, check: &WorkspaceCheck, identities: &Identities,
             expectations: &Expectations) -> (Vec<Diagnostic>, Vec<ApprovalInForce>);
/// The same for a test run, on the path that checks a selection; with the
/// relation of the run's selection to each approval's (Q40).
pub fn admit_test_run(snapshot: &SourceSnapshot, selector: Option<&TestSelector>, check: &CheckResult,
                      expectations: &Expectations) -> (Vec<Diagnostic>, Vec<TestApproval>);
pub struct TestApproval { pub target: String, pub identity: String, pub selection: SelectionRelation }
pub enum SelectionRelation { Equal, Covers, Part, Other }
/// The approvals in force for `before` that `after` voids, each with its
/// first cause in the order of Q9: the `voids` of a plan (Q10, Q49).
pub fn voided(before: &Admitted, after: &SourceSnapshot, identities: &Identities) -> Vec<Voided>;

// vibra-workspace/src/present.rs (step 16)
pub struct Presentation { pub target: String, pub entry: Identity, pub claim: String,
                          pub bindings: Vec<PresentedBinding>, pub design_limits: [DesignLimit; 2],
                          pub approval: ApprovalState }
pub fn present(check: &WorkspaceCheck, identities: &Identities, target: &str) -> Result<Presentation, Refusal>;
pub fn approval_document(presentation: &Presentation, snapshot: &SourceSnapshot) -> Approval;

// vibra-workspace/src/approve_write.rs (step 18)
/// A renewal: checks the candidate with this target's approval diagnostics
/// set aside and every other error refusing; creates `approvals/` when
/// absent; then publishes through the journal of step 17.
pub fn write_approval(workspace: &Path, target: &str, expectations: &Expectations) -> Written;
```

**Evaluation** (step 13):

```rust
// vibra-workspace/src/eval.rs
pub struct EvalRequest<'a> { pub subject: &'a str, pub arguments: &'a [String] }  // each a @value.v2 text (Q23)
pub enum EvalOutcome {
    Value { subject: Identity, document: String },           // @value.v2 text
    Unobservable { subject: Identity, error: ObservationError },
    Diagnostics(Vec<Diagnostic>),                            // refuted or unproved requires, check errors, limit
    InvalidInput(String),
}
pub fn eval(capture: &WorkspaceCapture, request: &EvalRequest<'_>, limits: &LimitProfile) -> EvalOutcome;
```

**Reference** (steps 33 and 34):

```rust
// vibra-cli/src/reference/mod.rs
pub enum Kind { Grammar, Diagnostics, Commands, Schemas, Card, Examples }
pub struct Reference { pub kind: Kind, pub format: Format, pub text: String }  // @vibon | @json | @markdown
/// Reads the reader's tables, the registry, the inventory, the schemas, the
/// card template, and the embedded examples; takes no snapshot.
pub fn reference(kind: Kind) -> Reference;
```

**The exhausted envelope** (`vibra-cli::render`, step 02):

```rust
pub const OUTPUT_LIMIT: u64 = 16 * 1024 * 1024;
/// Writes `envelope` into a sink that counts; past the bound it discards
/// what it wrote and emits `envelope.exhausted()`, whose payload is the
/// command's exhausted form (Q28): every list empty, every program-derived
/// string empty or null, the commit fields kept.
pub fn emit(out: &mut dyn Write, envelope: &Envelope) -> io::Result<()>;
```

### What changes in existing crates

| Crate | Change | Step |
| --- | --- | --- |
| `docs/spec/` | the sentences of the [specification batch](spec-batch.md) | 01 |
| `vibra-fs-scope` | `flush`, `rename_into`, `remove_file`, `create_directory`, `ScopedParent::flush` on Windows; the whole adapter on Linux and macOS, with the same surface; `other` keeps `Unsupported` for any other platform | 03, 04 |
| `vibra-host` | `system/fs.rs`: `SUPPORTED` is true wherever the adapter acquires a root; the `cfg(windows)` gates of its driver tests lifted | 04 |
| `vibra-workspace` | the modules above; `snapshot.rs` captures approval records and refuses a pending journal; `semantic.rs` admits under approvals and expectations; `test_runner.rs` admits a test run and takes a work budget beside the memory budget; `format_plan.rs` loses its own writer | 02, 12, 17, 20 |
| `vibra-types` | `check/facts.rs` and one call from each of four files; `CheckResult::facts`, `checked_edges` | 02, 10 |
| `vibra-interp` | `run_test` takes `Limits` (a work limit beside the memory budget) | 20 |
| `vibra-syntax` | `position.rs`, `slot.rs` | 02, 08, 15 |
| `vibra-fmt` | `fragment.rs` | 02, 05 |
| `vibra-diagnostics` | fix capability `@safe` for two codes ([Q21](spec-questions.md#q21-which-codes-gain-a-safe-fix)); the test `no_code_is_registered_as_fixable` becomes the list of the two | 30 |
| `vibra-schema` | seven payload modules, the query, index, and edit-plan schemas, the `$ref` layout of the command-result schema, the `approvals` field | 02, 07, 09, 13, 16, 31, 32, 33 |
| `vibra-cli` | the command modules, `--expect-revision`, `--expect-approval`, the output bound, the inventory flips, the `reference` data and examples | 02 and each command's step |
| `vibra-conformance` | three handlers, two operations, the manifest keys, the projection, the `m3` audit data | 02, 07, 13, 15, 42 |
| `.github/workflows/ci.yml` | the lints step runs on macOS as well, since the adapter has `cfg(target_os = "macos")` code | 04 |

## 2. The identity and evidence argument

For every invariant the chapters state for M3: the layer that enforces it,
the layer that checks it again, the attack cases, and what would have to be
wrong for it to fail. An `ATK-` case is a host test; a `V2-` case is in the
corpus. The step in brackets owns the case. The theory each rests on is
named in the row; the sections after the table give the argument.

| # | Invariant | Enforced by | Re-validated by | Attack cases | It fails only if |
| --- | --- | --- | --- | --- | --- |
| I1 | A declaration's anchor identity is a function of its anchor alone: a body edit keeps it, a rename or move changes it, and so does every member's | `vibra-resolve::identity` (M1) | the claim and witness records carry the identity and the query reports it; every plan lists every changed identity in `postconditions` | `V2-TOOL-claim-body-edit-same` [06], `V2-TOOL-claim-rename-changes` [06], `V2-TOOL-edit-rename-postconditions-nominal` [28] | the anchor hashes a field that is not one of the six |
| I2 | A claim identity is a function of canonical content: comments, layout between tokens, the checkout's path, and the platform leave it; a signature, bound, default, guard, representation, implementation choice, a member or case of a type, an interface's member or associated type, or an entry's binding changes it | `identity::claim` over `fragment::canonical_text`, signature records, and recipe identities | the 05 vector is a host test; the index and the approval carry the identity and agree with a recomputation from the formatted tree | `V2-TOOL-claim-comment-same` [06], `V2-TOOL-claim-layout-same` [06], `V2-TOOL-claim-signature-changes` [06], `V2-TOOL-claim-vector` [06], `V2-TOOL-claim-interface-bound-changes` [06], `V2-TOOL-claim-type-member-added` [06], `ATK-identity-crlf-same-claim` [06], `ATK-identity-path-independent` [06] | a non-canonical byte reaches the record, or a part of the contract has no field |
| I3 | A witness covers the bodies of one recursive group and the witnesses of what they resolve to or select, however far; an unrelated change leaves it; no witness depends on itself | `identity::witness`: strongly connected components over resolved references and checked edges, hashed as one unit | the 05 vector's framing is a host test; a change in a dependency changes every dependent's witness and no other; the group graph is checked acyclic after construction | `ATK-witness-vector-framing` [11], `V2-TOOL-witness-dependency-change` [11], `V2-TOOL-witness-selected-body-changes-caller` [11], `V2-TOOL-witness-checked-edge-cycle` [11], `V2-TOOL-witness-unrelated-same` [11], `V2-TOOL-witness-group-acyclic` [11], `ATK-witness-no-self-dependency` [11] | an edge is missed, a choice is not exported, or a component is split |
| I4 | The workspace revision hashes exact input bytes, so a change of line endings is a new revision while the claims are not | `vibra-workspace::revision` (M1) | `revisions.ps1 -Check` recomputes every expected revision from the case bytes with no engine code | `V2-TOOL-revision-crlf-differs` [06] | the snapshot normalizes bytes |
| I5 | A query answers from one captured revision, names it, and rereads no disk; a captured snapshot that reached a limit still names its revision | `WorkspaceCapture` is taken once; `query` takes the capture and no path | an architecture test lists every read of the filesystem in `vibra-workspace` and allows discovery, capture, approvals, and the journal probe | `V2-TOOL-query-revision-named` [07], `V2-TOOL-query-nesting-limit` [07], `ATK-engine-reads-enumerated` [07] | a projection opens a file |
| I6 | A read-only command writes nothing and there is no store: after `check`, `query`, `eval`, `test`, `reference`, and every preview the tree is byte-for-byte equal, directory listing included, with a leftover reserved file, a stale lock, or a pending journal present; no derived file exists whose deletion changes source, approvals, identity, or execution | capture has no side effect: no replay, no cache, no lock on a read; the engine's only writers are the publisher, the recovery, and the lock | the write-site architecture test allows the publisher, the recovery, and the lock only; a host test compares a recursive listing and every byte before and after each read-only command | `ATK-read-only-tree-unchanged` [17], `ATK-edit-writers-enumerated` [17], `ATK-journal-blocks-read-only-command` [17] | a command reads back a file the engine wrote, a reader takes the lock, or a reader completes a journal |
| I7 | A plan applies only against the revision it was planned for, validated over the whole read set at the commit point: a stale one is `@tool.stalePlan` with nothing written; of two writers planned from one revision exactly one applies | `edit::apply`: the caller's `--expect-revision` against the first capture; the exclusive write lock; a second capture whose workspace revision must equal the plan's; every destination's bytes against the plan's document revision and each edit's fingerprint, read through the handle | the lock is created exclusively through the held root and never broken; the result names the validated revision | `ATK-edit-apply-expect-revision` [17], `ATK-edit-apply-stale-document` [17], `ATK-edit-apply-unedited-input-changed` [17], `ATK-edit-apply-two-writers-one-revision` [17], `ATK-edit-apply-fingerprint-mismatch` [17], `ATK-edit-apply-lock-present` [17] | an input is validated before the lock, or the lock is taken by only some writers |
| I8 | A publication is all-or-nothing with respect to every vibra command and across a crash: every destination holds its old bytes until the journal exists; no vibra command takes a snapshot while the journal exists; a crash leaves either nothing changed or a journal from which `edit recover --write` completes exactly the remaining moves; an interrupted application is never reported applied | the publish primitive of steps 03 and 04; `edit::apply` writes every reserved file, then the journal, then moves; `journal::pending` in every capture; `edit::recover` | a failure injected at every point before the journal leaves every destination unchanged; one injected after the first move leaves a journal the recovery completes; `applied` is set only after the last move | `ATK-publish-failure-before-rename` [03], `ATK-publish-reader-keeps-old-bytes` [03], `ATK-journal-written-after-content` [17], `ATK-journal-crash-before-journal-nothing-changed` [17], `ATK-journal-crash-after-first-move-rolled-forward` [17], `ATK-journal-blocks-every-command` [17], `ATK-recover-completes-moves` [17], `ATK-edit-apply-several-documents` [17] | bytes are written under a destination's name, a move precedes the journal, or a capture skips the journal probe |
| I9 | The engine writes only through the publisher, under the workspace root, through the held root directory, one real name at a time, following no link, accepting no alias, refusing a destination with more than one hard link, creating a directory only for a module or an `approvals/` the plan creates | `publish_source`, `publish_approval`, and the recovery open the root once with `vibra-fs-scope` and reach every destination's directory one name at a time; the reserved file is created, written, renamed, and removed relative to that held directory | the write-site architecture test; the attack rows read the tree after a refusal | `ATK-publish-symlink-refused` [03], `ATK-publish-alias-refused` [03], `ATK-publish-hard-link-refused` [03], `ATK-posix-no-follow` [04], `ATK-posix-real-name` [04], `ATK-edit-apply-dotdot-refused` [17], `ATK-edit-writers-enumerated` [17], `ATK-edit-apply-no-create-no-remove` [17] | a path is joined and reopened by name |
| I10 | A source publication reaches the modules of the local units, a module created under one of their roots, and the project file of a local package, decided from the unit list of the snapshot captured at the commit point, never from the plan's path; `dep/`, the lock, `approvals/`, and `@std` are never destinations; an approval is written by its own entry point to the one destination its target's name derives | `edit::slot`: the subject's unit is local; `publish_source`: the destination is a module or a project file of the recaptured snapshot's local units; `publish_approval`: the path is computed from the target; `edit::recover`: the same rule over the journal's moves | a plan whose document is none of these is refused at the commit point; a journal that names one is refused by the recovery | `V2-TOOL-edit-std-subject-invalid` [15], `V2-TOOL-edit-vendored-subject-invalid` [15], `V2-TOOL-edit-path-dependency-subject` [15], `ATK-edit-apply-vendored-refused` [17], `ATK-edit-apply-destination-not-a-module` [17], `ATK-edit-apply-project-file` [17], `ATK-recover-foreign-destination-refused` [17] | a destination path escapes the unit check |
| I11 | The report is the tool's: every plan's `postconditions`, `voids`, and `documents` are computed from the snapshot before and the staged snapshot after, never from the operations' text, and the applied result repeats them | `edit::plan` recomputes every identity, row, admission ceiling, and approval of the local units on the staged snapshot and lists each difference by kind; `edit::apply` returns the plan it validated | the index of the resulting snapshot agrees with `postconditions[].after`; a fresh `check` after an applied plan reports exactly the approvals `voids` named | `V2-TOOL-edit-rename-postconditions-nominal` [28], `V2-TOOL-edit-rename-claim-of-callers` [28], `V2-TOOL-edit-replace-body-postconditions-witness-only` [15], `V2-TOOL-edit-replace-performs-postcondition-effects` [15], `V2-TOOL-edit-project-effects-insert` [15], `ATK-edit-report-recomputed` [15] | identities are compared by spelling, or a report field is copied from the operation |
| I12 | An approval names what it approved and is void when a pinned file, the entry's claim, a binding, the selection, or the toolchain changes | `approval::admit` at every `check`, and `admit_test_run` on the path every test run takes | the digests are recomputed from the snapshot's bytes, never read from a cache; `test`, `run`, and every edit report through the check's diagnostics | `V2-GRANT-approval-current` [12], `V2-GRANT-approval-stale-test` [12], `V2-GRANT-approval-stale-helper` [12], `V2-GRANT-approval-stale-project-file` [12], `V2-GRANT-approval-stale-dependency` [12], `V2-GRANT-approval-stale-claim` [12], `V2-GRANT-approval-stale-selection` [12], `V2-GRANT-approval-stale-toolchain` [12], `V2-GRANT-approval-unapproved-binding` [12], `V2-RUNTIME-run-stale-approval-refused` [12] | a command checks the snapshot or a selection without admitting under approvals |
| I13 | An approval refuses nothing by itself; a pin does: without `--expect-approval` an edit that voids an approval is applied and its plan and result name the approval and the cause; with it, an edit whose result would void the pinned approval is refused with nothing written | `approval::voided` on the staged snapshot fills `voids`; `edit::apply` refuses as `@tool.actionDenied` when `voids` names the pinned identity | a `check` after an unpinned applied edit reports `@project.staleApproval` for exactly the approvals `voids` named; the pinned refusal leaves every byte unchanged | `V2-TOOL-edit-replace-test-voids-approval` [15], `V2-TOOL-edit-replace-under-approval-no-void` [15], `V2-TOOL-edit-rename-into-tests-voids` [28], `ATK-edit-apply-unpinned-approval-voided` [17], `ATK-edit-apply-pinned-approval-denied` [17], `ATK-fmt-write-pinned-denied` [17], `ATK-fmt-write-unpinned-voids` [17] | `voids` is computed from the plan's paths instead of admission over the staged snapshot, or the pin is checked after a move |
| I14 | A tool grants no authority and an observation restores none: `approve` acquires nothing, a query's authority projection is data, an approval document is data | `present` reads the `BindingPlan` and never calls `admit` or `start`; `query::effects` builds projections from recipes; the approval decoder yields a record | no `Context` is constructed outside `run` and the test runner, which the M2 architecture tests already pin | `ATK-approve-no-acquisition` [16], `ATK-query-authority-is-data` [19], `ATK-approval-no-signature-is-data` [12] | a presentation constructs a broker |
| I15 | Evaluation runs no procedure or plan, makes no grant, and uses no ambient authority: the subject is a `fn`, the interpreter has no host context, each call runs against a fresh snapshot | `eval`: the subject's kind is `@fn`; `vibra_interp::evaluate` with no `HostContext`, as compile-time evaluation runs | the ambient-reads architecture test already allows host APIs under `vibra-host/src/system/` only | `V2-TOOL-eval-proc-subject-invalid` [13], `V2-TOOL-eval-plan-built-not-run` [13], `ATK-eval-no-host-context` [13], `V2-TOOL-eval-fresh-snapshot` [13] | a subject with a `proc` kind passes the kind check |
| I16 | Every evaluation and every test item ends within a stated work and memory limit with an incomplete outcome, never a program value; an operation of the test world is charged deterministically | `eval` under 10,000,000 reductions and the default memory budget; the test runner's per-item reduction budget ([Q27](spec-questions.md#q27-a-work-limit-for-a-test-item)), passed to the interpreter's test entry | `limits.reached` names each limit; the other items of a suite keep their results; the suite's verdict follows the chapter's precedence | `V2-TOOL-eval-reductions-limit` [13], `V2-TOOL-eval-memory-exhausted` [13], `V2-PROJECT-test-reductions-limit` [20], `V2-PROJECT-test-reductions-other-items-run` [20], `V2-PROJECT-test-world-operations-charged` [20] | a limit is checked after the work, or the test entry is built with no bound |
| I17 | Every command's output is bounded: when the bound is reached the command emits the frozen exhausted envelope, a valid document that fits by construction and states what was committed, never truncated JSON | `render::emit` writes into a counting sink and, at the bound, emits `Envelope::exhausted()` ([Q28](spec-questions.md#q28-the-output-limit-of-every-command)) | every exhausted payload is a fixed-size document; a host test validates each command's | `ATK-output-bound-oversized-scalar` [02], `ATK-output-bound-oversized-item` [02], `ATK-output-bound-applied-edit` [17], `V2-TOOL-query-index-bounded` [31] | an exhausted payload carries a field that grows with the input |
| I18 | A structural fact never implies the source checked; each semantic field is `exact`, `recovered`, or `unavailable` on its own, established by the layer that decides it; a complete fact stays `exact` beside an unrelated broken module; a rejected body shows no exact rows | `check::facts` records a status per field; `finish_body` finalizes effects after the verdict; `query::semantic` projects them | a position inside recovery, a node with mixed statuses, and a position in a sound module of a broken workspace are rows | `V2-TOOL-query-position-in-recovery` [08], `V2-TOOL-query-semantic-beside-broken-module` [14], `V2-TOOL-query-mixed-status-node` [14], `V2-TOOL-query-rejected-body-no-rows` [19] | a node carries one status for every field, or an effect fact is recorded before the body's verdict |
| I19 | A position offset is on a character boundary, at most the end of the file; the smallest containing node wins, a zero-width recovery node first, the deepest then source order | `vibra-syntax::position` | the structural record's `span` contains the offset, or equals it at the end | `V2-TOOL-query-position-boundary` [08], `V2-TOOL-query-position-end-of-file` [08], `V2-TOOL-query-position-inside-scalar` [08], `V2-TOOL-query-position-past-end` [08] | the search uses closed spans |
| I20 | A target's authority is presented from the project file alone: every rule of every policy, every limit, every startup read, and the two design limits, and nothing a run would learn | `present` over the `BindingPlan` and the normalized policies | the presentation's recipe identities equal those of the startup record of a run of the same project | `ATK-approve-presents-every-rule` [16], `ATK-approve-design-limits-shown` [16], `ATK-approve-from-project-alone` [16] | the presentation reads the environment |
| I21 | A changed binding under an approval is `@grant.invalidBinding` at the recipe, once; every other voiding is `@project.staleApproval` once; one fault is reported once | `approval::admit` in the order of [Q9](spec-questions.md#q9-the-code-of-a-void-approval) | the corpus rows of each voiding have exactly one error | `V2-GRANT-approval-unapproved-binding` [12], `V2-GRANT-approval-one-fault` [12] | both checks run on one fault |
| I22 | Every machine output validates against its schema, on the denied, stale, malformed, pending, and exhausted paths included | `Envelope::to_validated_json` before anything is written | a host test drives every command through every ending and validates each envelope | `ATK-schema-every-ending` [42] | a payload is rendered outside the envelope |
| I23 | Every new persistent document decodes its example and round-trips to its canonical bytes, and the hash vectors of 05 hold over their placeholder records | the decoders of `@approval.v2`, `@index.v2`, `@editJournal.v2`, the plan schema; the framing tests of the two vectors | the `spec_examples` test of `vibra-conformance` reads the chapter examples | `V2-GRANT-approval-round-trip` [12], `V2-TOOL-index-round-trip` [31], `V2-TOOL-edit-plan-schema` [09], `ATK-journal-round-trip` [17], `ATK-witness-vector-framing` [11] | a field is written out of schema order |
| I24 | The references equal the implementation: every document `reference` prints is computed from the reader's tables, the registry, the inventory, and the schemas at the call, nothing generated is committed, and every checked example gives its registered verdict | `vibra-cli::reference` reads the tables; the examples are embedded data with a registered verdict each | a host test runs every example through the engine; another checks that the one committed README names exactly the kinds the command accepts | `ATK-reference-example-verdicts` [34], `ATK-reference-card-lists-from-data` [34], `ATK-reference-readme-kinds` [33] | a list of the card is typed by hand, or a generated file is committed |
| I25 | The repair scenario's evidence is registered before it is gathered: the seed is sealed, the runner sees machine-mode CLI only through a wrapper that admits commands by shape, the pass rule grades the loop, and the controls are frozen first | the registration of step 37, the wrapper and controls of step 38 | the record of step 41 names the freeze commit and every command the runner issued, and compares every pinned byte with the frozen baseline | `ATK-repair-wrapper-refuses-other-commands` [38], `ATK-repair-wrapper-pins-approval` [38], `ATK-repair-seed-sealed` [39] | a choice is made after a result is seen, or the grade reads the end state alone |
| I26 | An approval is checked against a pin the writer of the tree cannot reach: every envelope names the approvals in force, and with `--expect-approval` a missing, replaced, or void approval refuses the command before anything else | `approval::admit` and `admit_test_run` under the command line's `Expectations` ([Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)) | the repair wrapper supplies the pinned identity on every command; the grader compares the approval's bytes with the baseline | `ATK-approval-expected-current` [12], `ATK-approval-expected-missing` [12], `ATK-approval-expected-replaced` [12], `ATK-approval-expected-absent-without-option` [12], `ATK-approval-envelope-names-identity` [12], `ATK-repair-wrapper-pins-approval` [38] | a command path checks the snapshot without the expectations |
| I27 | A test result says which approval it ran under and whether its selection equals, covers, or is a part of the approved selection, so a narrower rerun is never mistaken for the acceptance run; a selected and a whole-suite run are both admitted under approvals | `admit_test_run` on the `check_selection` path | the `test` payload's `approvals`; the repair grader reads the relation of the final rerun | `ATK-test-selection-equal` [12], `ATK-test-selection-covers` [12], `ATK-test-selection-part` [12], `ATK-test-selection-other` [12], `ATK-test-selected-run-admitted` [12], `ATK-test-whole-suite-admitted` [12] | a test run reaches the runner without the hook |
| I28 | Every edit is well-formed by construction: new text is parsed as exactly the kind of node its slot holds and must be consumed whole, the node is placed where the grammar requires it, and no plan produces a document the reader rejects; an ill-formed operation is invalid input with nothing staged | `vibra-syntax::slot::parse` with the slot's kind; `edit::slot::resolve`; `edit::plan` places the node | the staged snapshot is parsed again and every module is reader-accepted before the plan is returned; a text with a trailing token, a section where a statement belongs, or two declarations is refused | `V2-TOOL-edit-replace-text-closes-early-invalid` [15], `V2-TOOL-edit-replace-text-is-section-invalid` [15], `V2-TOOL-edit-replace-text-two-declarations-invalid` [15], `V2-TOOL-edit-remove-returns-invalid` [15], `ATK-edit-slot-parse-consumes-all` [15], `ATK-edit-slot-places-section` [15] | text is spliced into the document without a parse of its own kind |
| I29 | The scoped adapter gives the same guarantees on Linux and macOS as on Windows wherever the platform can (no link followed, the real name checked, exclusive creation, replacement by one rename, the hard-link limit, no mount crossing, no remote volume) and refuses as `Unsupported` where it cannot; every known difference is the one the platform table records | `vibra-fs-scope::posix`, the same surface as `windows` | the publish rows and M2's `ATK-fs-*` and `ATK-run-*` rows run on the three platforms in the pull request's checks, each asserting its platform's recorded outcome | `ATK-posix-no-follow` [04], `ATK-posix-real-name` [04], `ATK-posix-exclusive-create` [04], `ATK-posix-rename-replaces` [04], `ATK-posix-hard-link-refused` [04], `ATK-posix-mount-crossing-refused` [04], `ATK-posix-remote-volume-refused` [04], `ATK-posix-directory-leaf-admitted` [04] | a POSIX call is given a path instead of a descriptor and a name |
| I30 | Recovery completes exactly the journal's moves: each is verified against the journal's digests and the destination rule before anything moves, a move already done is left alone, and a journal that does not match is refused with nothing changed | `edit::recover` under the write lock | the recovered tree's revision equals the journal's `resultingRevision`; a journal altered by hand is refused | `ATK-recover-completes-moves` [17], `ATK-recover-done-move-skipped` [17], `ATK-recover-mismatched-digest-refused` [17], `ATK-recover-foreign-destination-refused` [17], `ATK-recover-lock-taken` [17] | a move is performed before every move is verified |

### The theories

- **Content addressing and Merkle structure (I1 to I4).** An identity is the
  hash of canonical content and of the identities of what it depends on.
  The anchor hashes six fields; the claim hashes a record whose every
  reference is an identity; the witness hashes a record whose
  `dependencies` are witnesses. Because the groups are the strongly
  connected components of the reference graph (source references and
  checked edges together), the dependency graph of witnesses is a directed
  acyclic graph by construction, and a witness is computed by one pass in
  reverse topological order with an explicit stack. A hash of a normal form
  identifies programs up to the congruence the normal form decides: it is
  sound (equal identity, equal meaning) and not complete, so the contract
  promises exactly the equivalences of the normal form
  ([Q6](spec-questions.md#q6-what-each-hash-survives)) and no other. The
  workspace revision is the one deliberate exception: it hashes input bytes
  because it is the identity of the snapshot, not of a meaning.
- **Tree edit scripts and structure editing (I28, I11).** Insertion,
  deletion, and replacement of subtrees are complete for ordered labelled
  trees, so the three written operations over slots reach any program from
  any other; parsing new text as the slot's kind, consuming it whole, and
  placing it where the grammar requires keeps every edit state
  reader-accepted. What the type of an operation does not promise, the
  report states: an edit calculus gives meaning to every edit state,
  well typed or not, and the honesty of the tool is that the record of a
  change is computed, never described.
- **Optimistic concurrency with validation at commit (I7).** A writer
  states the version it read (`--expect-revision`, the plan's document
  revisions, each edit's fingerprint); at the commit point it takes the
  exclusive write lock, captures the workspace again, and compares the
  whole read set, which the single workspace revision decides in one
  comparison; a mismatch aborts without writing. The lock serializes the
  commit points of every vibra writer, so of two writers planned from one
  revision exactly one commits and the other is stale. An editor or another
  tool is outside the lock; against those the window is the interval
  between the second capture and the last move, and the result names the
  revision it validated.
- **Write-ahead journal and roll forward (I8, I30).** Every new content is
  durable under a reserved name before the journal exists, and the journal
  is durable before the first move, so the journal is a complete redo
  record: a crash before it leaves every destination's old bytes, a crash
  after it leaves moves that can be redone, each idempotent because a move
  is a rename of a whole file or a removal, verified by the digests the
  journal recorded. "All or none" is a property of names, not of bytes: the
  destination's name refers to the old document until one rename makes it
  refer to the new one. Isolation from other vibra commands is given by the
  journal probe at every capture; isolation from other programs is not
  given, and the record says so.
- **Confinement to the opened object (I9, I10, I29).** The same rule the
  drivers of M2 follow: authority is a held directory handle or descriptor,
  a request is resolved one real name at a time from it, and nothing is
  reopened by path. The destination is decided from the recaptured
  snapshot's own unit list, so a plan's path never names what the publisher
  writes. On POSIX the same rule is `openat` with `O_NOFOLLOW` from a held
  descriptor, the real name read back from the parent's entries, and
  `renameat` and `unlinkat` relative to the held parent.
- **Capability presentation and the reference monitor (I12 to I14, I20,
  I21, I26, I27).** An approval is a statement about exactly the authority
  the project file describes, so it names the identities of the recipes
  and the claim of the entry, and the presentation that precedes it is
  computed from the same data admission reads. Neither presents or stores a
  grant, so neither can leak one. An approval inside the tree shows only
  that the tree agrees with itself; integrity needs a reference the subject
  cannot write (the reference-monitor argument; separation of duty in the
  Clark–Wilson model), which is the pin outside the tree that
  `--expect-approval` checks against and every envelope reports. The pin
  is the one boundary an approval sets: without it, an approval records
  what was approved and a change voids it visibly; with it, a change that
  would void it is refused.
- **Pure evaluation (I15, I16).** The interpreter without a host context is
  the compile-time evaluator the checker already uses; `eval` adds an
  argument decoder and a limit profile and nothing else; the test entry
  gains the work limit the chapter already demands of every executing
  command.
- **Facts per field (I18).** A fact's status is decided by the layer that
  establishes the fact: the grammar slot gives an exact role while the
  checker's failure leaves the type recovered and the dispatch unavailable.
  One status per node could not say this, and effects can only be final
  after the body's verdict.

### What the argument does not cover

- **Semantic equivalence of policies.** Two policies with one meaning may
  hash differently; an approval of one is not an approval of the other.
  The chapter says so of the policy hash, and the approval inherits it.
- **The approver's identity.** An approval document carries no signature;
  whoever may write the tree may approve. Version control is the record,
  and the pin of [Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)
  is what a run that must not trust the tree checks against.
- **Durability and atomicity of the rename on Windows.** Microsoft's
  documentation of `FILE_RENAME_INFO`, `MoveFileExW`, `ReplaceFileW`,
  `FlushFileBuffers`, and `SetFileInformationByHandle` calls no replacement
  by rename atomic and says nothing of a directory's metadata reaching the
  disk. Section 3 records what the release assumes. On POSIX `rename(2)`
  specifies the atomic replacement and `fsync(2)` of the directory the
  durability of the entry; `F_FULLFSYNC` is needed on macOS for the bytes
  to reach the medium.
- **Another program between two moves.** An editor or version control that
  reads the tree between the first and the last move sees some documents
  new and some old. The journal gives recovery, not isolation from other
  programs.
- **Writers outside the lock.** An editor or another tool that changes a
  file between the second capture and the last move is not detected.
- **Wall-clock time.** No service has a time limit
  ([Q29](spec-questions.md#q29-a-time-limit)).

## 3. The edit path on real files

**The preview.** A plan is computed against the capture's revision. Every
subject is resolved to a slot ([Q1](spec-questions.md#q1-how-an-agent-changes-code),
[Q48](spec-questions.md#q48-the-slot-subject-grammar)): the document, the
span the node occupies (empty for an absent optional section, for the end
of a container, or for a module whose file does not exist), and the kind
of node the slot holds. Every text is parsed as that kind by
`vibra_syntax::slot::parse`, consuming the whole text, or the operation is
invalid input. The plan builder stages every replacement in memory with
`SourceSnapshot::with_module_bytes`, creating or removing staged modules as
the operations say, places each node where the grammar requires it, formats
the affected modules, checks the staged snapshot again, recomputes every
identity, every row, every admission ceiling, and every approval of the
local units, and writes the plan: `operations` as written; `documents` with
each file's change and exact-byte revision; `edits` sorted by path and
span, each with its `syntaxIdentity` and `fingerprint`;
`resultingDiagnostics`; `postconditions`; `voids`. Two operations whose
slots nest or overlap are `@tool.invalidPlan` and never reach the
publisher; a plan with resulting errors does, with `--write`, and its
result says so ([Q45](spec-questions.md#q45-writing-a-plan-the-checker-rejects)).

**The commit point.** A write validates the whole read set, not only the
written documents. The publisher: refuses when a journal is pending
(`@project.pendingPublication`, before any file is read); takes the
exclusive write lock `.vibra-write-lock` at the root (created exclusively
through the held root, holding the process id and the command, removed when
the command ends), and a lock that is present is never broken (the command
is `@command.operationalFailure` with `@project.ioError` at the lock's
path, and the human format names the file for a person to remove after
making sure no vibra command runs); captures the workspace again; refuses
as `@tool.stalePlan` unless the second capture's workspace revision equals
the plan's, which compares every admitted input, the edited documents and
every unedited one; opens every destination and checks its bytes against
the plan's document revision and each edit's fingerprint, and its link
count against one; recomputes `voids` on the second capture and refuses as
`@tool.actionDenied` when the caller's `--expect-approval` names one of
them; and only then publishes. The lock governs every vibra writer: `fmt
--write`, every `edit … --write`, `lint --write`, `approve --write`, and
`edit recover --write`. It cannot govern an editor, a version-control
checkout, or another tool; against those the window is narrowed to the
interval between the second capture and the last move, and the result
names the revision it validated: the plan's `workspaceRevision`, which
`resultingRevision` follows. A read-only command takes no lock.

**The publication.** In this order, every step through the held root one
real name at a time:

1. Every directory a created module or a created `approvals/` needs is
   created, exclusively, outermost first. A directory is not a document:
   its creation changes no snapshot, and a crash that leaves one empty
   changes what no command reads ([Q52](spec-questions.md#q52-directories-a-plan-creates)).
2. For every destination with new content, the reserved file
   `.<leaf>.vibra-publish` is created exclusively in the destination's
   directory, written, and flushed. A leftover reserved file from an
   earlier crash answers `alreadyExists`; the publisher removes it through
   the held directory (its bytes are partial by construction and no name
   of a module refers to them) and creates it once more.
3. The journal `.vibra-journal.vibon` is created exclusively at the root,
   written as one `@editJournal.v2` record, and flushed, with its
   directory. It holds the plan's `workspaceRevision`, the expected
   `resultingRevision`, and one move per destination, `{path, reserved,
   kind, before, after}`, `kind` one of `@replace`, `@create`, `@remove`,
   `before` the digest of the destination's current bytes (absent for a
   create), `after` the digest of the reserved file's bytes (absent for a
   remove).
4. The moves run in path order: the reserved file is renamed over the
   destination relative to the held directory with replace and POSIX
   semantics, or the destination is removed; each directory is flushed
   after its moves.
5. The journal is removed, then the lock. `applied` is reported `true`
   only after the journal is removed; `resultingRevision` is the revision
   of the tree the moves produce, which the plan computed in advance and
   the journal recorded.

**Recovery.** No vibra command reads through a pending journal: every
capture probes for it first and, finding one, takes no snapshot. `edit
recover` ([Q47](spec-questions.md#q47-the-recovery-command)) is the one
command that acts on it: without `--write` it returns the journal as a
plan; with `--write` it takes the lock, verifies every move (a destination
holding the `before` bytes beside a reserved file holding the `after`
bytes is pending; a destination holding the `after` bytes with no reserved
file is done; a destination that the destination rule of section
**Confinement** would not admit, or any other state, makes the journal one a
person must look at, refused as `@data.invalidValue` at that move with
nothing changed), completes the pending moves in path order, removes the
journal, releases the lock, and answers the `edit` payload with `applied:
true` and the journal's `resultingRevision`. A reserved file of a move
that is done, or of no move, is removed by the next publisher of its
destination, as before.

**The contract, in three parts, kept apart.**

1. **By construction.** A destination's name never refers to a partial
   document: partial bytes exist only under reserved names, and a rename is
   the only step that changes what a destination's name refers to. No
   destination changes before the journal exists; after it exists, every
   remaining change is recorded and redoable. `applied` is reported `true`
   only after the last move.
2. **What the platforms document.** Windows: `FILE_RENAME_INFO.RootDirectory`
   resolves a relative name against a directory handle;
   `FILE_RENAME_POSIX_SEMANTICS` with replace-if-exists allows "replacing a
   file even if there are existing handles to it. Existing handles to the
   replaced file continue to be valid… Any subsequent opens of the target
   name will open the renamed file, not the replaced file"; without it "A
   file cannot be renamed if a file with the same name exists and has open
   handles", and a read-only or executing target fails even with replace;
   `ReplaceFileW` is not used (`REPLACEFILE_WRITE_THROUGH` "is not
   supported", and two of its errors leave the replaced file under another
   name or gone); no page calls any replacement by rename atomic, and
   `FlushFileBuffers` says nothing about a directory handle or metadata.
   POSIX: `rename(2)` replaces an existing `newpath` atomically, "so that
   there is no point at which another process attempting to access
   `newpath` will find it missing"; `open(2)` with `O_CREAT | O_EXCL`
   fails when the file exists, atomically against other such opens on a
   local filesystem; `fsync(2)` on Linux "does not necessarily ensure that
   the entry in the directory containing the file has also reached disk.
   For that an explicit fsync() on a file descriptor for the directory is
   also needed"; on macOS `fsync(2)` does not force the drive to flush its
   cache, and `fcntl(2)` `F_FULLFSYNC` does.
3. **The platform assumptions the release rests on.** NTFS logs a rename
   as one metadata transaction, so after a crash a destination's name
   refers to the old document or to the new one and never to neither; the
   journal's redo therefore finds every destination in one of the two
   states its digests name. On Linux and macOS the same follows from
   `rename(2)` as specified, and durability of the entry from the
   directory's `fsync` (and `F_FULLFSYNC`). The release records the NTFS
   assumption as an assumption, here and in the exit record; it is not a
   guarantee the documentation gives.

**Confinement.** A source publication admits as a destination a module of a
local unit (a target of the root project, `@tests`, or the library target of
a `@path` dependency beneath the root), a module that does not exist yet
under such a unit's root, and the project file of a local package
([Q17](spec-questions.md#q17-what-edit-may-write-and-what-confines-it),
[Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)),
decided from the unit list of the snapshot captured at the commit point,
never from the plan's path. A vendored tree under `dep/`, the lock, the
journal, anything under `approvals/`, and `@std` are never destinations of a
source publication. Writing an approval is a separate typed entry point,
`publish_approval`, whose destination `approvals/<target>.vibon` is derived
from the target's name alone; it creates `approvals/` when absent and goes
through the same journal. An architecture test enumerates every call in
`vibra-workspace` that creates, writes, renames, or removes a file or a
directory and allows the publisher's entry points, the recovery, and the
lock only. The engine never removes a file except a reserved file, a
destination a plan removes, the journal, and the lock; never renames one
except a reserved file over its destination; and never creates a directory
except for a module or an `approvals/` a plan creates.

### Platform differences

The adapter has one surface on three platforms. Where the platforms differ,
the difference is recorded here, in the crate's documentation, and in the
exit record, and every row asserts the outcome of the platform it runs on
([Q54](spec-questions.md#q54-what-the-adapter-promises-on-each-platform)):

| Guarantee | Windows | Linux | macOS |
| --- | --- | --- | --- |
| no link followed on the way to an entry | `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE` per component: symbolic links, junctions, mount points | `openat` with `O_NOFOLLOW` per component, `O_PATH` where the entry is only inspected; `statx` `STATX_MNT_ID` against the root's for a mount or bind-mount crossing | `openat` with `O_NOFOLLOW` per component; `st_dev` against the root's for a mount crossing; a firmlink is a mount crossing |
| the real name of an opened entry | `FileNormalizedNameInformation` on the handle; NTFS is case-insensitive by default and keeps 8.3 aliases, so the alias rows run | the entry of the parent directory (`fdopendir`, `readdir`) whose device and inode are the opened entry's; ext4 is case-sensitive, so a case alias names another file and the alias rows print `NOT RUN` unless the directory is casefolded | the same scan; APFS is case-insensitive by default, so the case alias rows run; there are no short names, so those rows print `NOT RUN` |
| exclusive creation | `FILE_CREATE` relative to the held directory | `openat` with `O_CREAT \| O_EXCL \| O_NOFOLLOW` | the same |
| replacement by rename with open handles | `FILE_RENAME_POSIX_SEMANTICS`, needed and used | `renameat(2)`: always POSIX semantics | the same |
| a read-only destination | the rename is refused and the destination unchanged | the rename succeeds when the directory is writable: the file's mode does not protect its name; the row expects the replacement | the same as Linux |
| the hard-link limit | the link count of `FileStandardInformation` | `st_nlink` of `fstat` | the same |
| removal of a regular file | by handle, `FileDispositionInfoEx` with POSIX semantics | `fstatat(AT_SYMLINK_NOFOLLOW)` then `unlinkat(2)` by name: an entry swapped between the two calls is a link (its target untouched), a directory (`unlinkat` fails), or another file's name (its content untouched), so the window changes nothing outside the scope | the same |
| durability of a file's bytes | `FlushFileBuffers` on the handle | `fsync(2)` on the descriptor | `fsync(2)` then `fcntl(F_FULLFSYNC)` |
| durability of a directory's entries | nothing documented; the NTFS journal is the assumption | `fsync(2)` on the directory descriptor | `fsync` and `F_FULLFSYNC` on the directory descriptor |
| a remote volume | `FILE_REMOTE_DEVICE` of the volume: refused | `fstatfs(2)` `f_type` of NFS, SMB, CIFS, FUSE: refused | `fstatfs(2)` `f_fstypename` of `nfs`, `smbfs`, `afpfs`, `webdav`: refused |
| `unsafe` code | `src/windows.rs` | `src/posix.rs` | `src/posix.rs` |

**Answers to the objections against a journal.** The review of the first
plan (finding P1) objected to a redo log on seven counts; each is answered
by the design above, and where an objection still holds the design says
what it promises instead:

1. *The first of several replacements can complete before the last,
   leaving a mixed tree between commits.* True for another program; stated
   as the limit of item **Another program between two moves**. For every
   vibra command the tree is never mixed: a command that finds the journal
   takes no snapshot.
2. *`replace_contents` truncates and writes in place, so a crash inside a
   replacement leaves an empty file or a prefix.* Not used for a document:
   every destination changes only by the rename of a fully written, flushed
   reserved file, so partial bytes exist only under reserved names.
3. *A crash inside a replacement leaves neither digest, which replay
   refuses.* By construction a destination holds its `before` bytes or its
   `after` bytes, and nothing else, given the rename semantics of item 2 of
   the contract and the NTFS assumption of item 3. A journal that does not
   match is not replayed: it is refused, with the state a person must look
   at named, which is honest about the one case the assumption does not
   cover.
4. *Flushing the journal before the first write fixes neither property.*
   The journal is written after the last reserved file and before the
   first move; it fixes recovery, and isolation is given by the journal
   probe, not by the flush.
5. *The three-file apply and the crash-between-files rows contradict the
   contract's sentences.* The sentences are restated in the
   [specification batch](spec-batch.md) as what is promised: all-or-nothing
   with respect to every vibra command and across a crash, with the stated
   limit; the rows state exactly that.
6. *The atomicity and durability claims are unverified against the
   documentation.* The contract's three parts keep apart what holds by
   construction, what each platform documents (quoted), and what the
   release assumes (NTFS); on POSIX the specified `rename(2)` semantics and
   the directory `fsync` replace the assumption.
7. *No adapter primitive gives a confined rename or a durable flush.* Steps
   03 and 04 do: `flush`, `rename_into`, `remove_file`, `create_directory`,
   and `ScopedParent::flush`, each relative to a held directory.

The second finding (P2) objected that a read could complete a write or
remove a malformed journal, and that a journal could name an unauthorized
destination: a read-only command writes nothing and recovers nothing
(invariant I6), recovery is its own writing command (`edit recover
--write`), and recovery applies the destination rule of **Confinement** to
every move before it moves anything (invariant I30).

## 4. The conformance corpus of M3

| Profile | Operation | What a case states |
| --- | --- | --- |
| `toolingV2` | `query` | a tree, a `subject`, `include` and `expand` lists; the expected payload as its VIBON projection (`expect.query`, [Q30](spec-questions.md#q30-the-query-case-inputs-expectation-comparison)), or an `@index.v2` document (`expect.index`), or the verdict and diagnostics of a refusal |
| `toolingV2` | `edit` (new, [Q31](spec-questions.md#q31-case-operations-for-eval-and-edit)) | a tree and `operations`, a VIBON file holding the operation list; the expected `edit` payload as its VIBON projection (`expect.edit`), with `postconditions` and `voids`, or the diagnostics of an invalid plan |
| `interpreterV2` | `eval` (new, Q31) | a tree, a `subject`, `arguments` (files each holding a `@value.v2` document); the expected `@value.v2` document (`expect.eval`), or an observation error, or the diagnostics of a refused or limited evaluation |
| `staticV2` | `workspaceCheck` | a tree with `approvals/`: the verdict and each diagnostic of a stale approval or an unapproved binding |
| `interpreterV2` | `workspaceRun`, `workspaceTest` | a run refused under a stale approval; a test item that reaches its work limit |

- **Prefixes.** `TOOL` for every query, evaluation, edit, index, and
  identity case; `GRANT` for approvals and bindings; `PROJECT` for the
  test runner's limits; `RUNTIME` for a run under an approval. Layout:
  `conformance/cases/<PREFIX>/<id>/case.toml`.
- **Rules.** One file, `conformance/rules.tsv`; a step adds its rules as
  rows there, and no step owns the file. The integrator resolves a merge
  of two steps' rows, which append.
- **Revisions.** A query or plan expectation that holds a
  `workspaceRevision` or a document `revision` is rewritten by
  `revisions.ps1 -Write`, which already rewrites every `revision` field of
  a VIBON expectation, and checked by `-Check`. An approval document in a
  case tree holds digests of the tree's own bytes, computed by hand or by
  the script's `-Tree` form, never by the engine.
- **Identities.** A claim or witness expectation is written as its record
  and hashed by a script over the chapter's framing, as the trace kit of M2
  did; the two vectors of 05 are framing tests over their placeholder
  records, since the vectors' lists are not those of a real program.
- **Attack cases.** An attack the corpus can express (a stale approval, an
  invalid subject, a limit reached, a plan that voids an approval) is a
  case. One that needs a real filesystem (a link, an alias, a hard link, a
  failure before a move, a crash between moves), a second process, a
  command-line option (`--expect-approval`, `--expect-revision`,
  `--write`), or a forged value is a host test (`ATK-`) in the crate that
  owns the layer, listed in section 2.
- **Denied, stale, pending, malformed, exhausted.** Each path has a case or
  host test whose expectation includes the envelope's schema validation:
  the CLI tests of each command validate every envelope, and
  `ATK-schema-every-ending` drives every command through every result of
  the result table.
- **One fault.** A negative case has exactly one error. A row a guide
  cannot write with one fault from forms that exist at that step is a
  finding against the guide.

## 5. What M2 deferred to M3

| Item | Placed |
| --- | --- |
| `eval` | step 13 |
| `query` | steps 07, 08, 14, 19, 27, 31 |
| `lint` | step 32 ([Q22](spec-questions.md#q22-what-lint-is)) |
| the command that presents a target's authority before a run (F8) | steps 16 and 18, as `approve` ([Q8](spec-questions.md#q8-the-command-that-presents-authority)) |
| the names of reached tool limits | 05 names `compileTimeReductions` and `proofDerivations`; steps 13, 20, and 02 add `evalReductions`, `testReductions`, and `outputBytes` under the same convention ([Q26](spec-questions.md#q26-the-limits-of-eval-and-their-names) to [Q28](spec-questions.md#q28-the-output-limit-of-every-command)) |
| `@host.fs.directory` off Windows | step 04: the adapter on Linux and macOS, so a target with a directory leaf is admitted there and M2's `NOT RUN` rows run |
| `project init`, `inspect`, `add`, `remove`, `sync` | out of scope: no milestone of the release names them, and M3's scope does not. `inspect` is largely `query @workspace`; `add` and `remove` are `edit insert` and `edit remove` on the project file's data slots ([Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)) when a milestone owns them. They stay `@tool.unavailable`; the owner table's finding stands |
| the contract call on an interface's type parameter whose bound leaves an associated type open | out of scope: a checker rule of the pure language with no M3 mechanism behind it; it stays `@tool.unavailable` and `V2-PROJECT-test-unavailable-closure` stands. A fix package of the checker owns it |
| the slow checks of the M2 exit | out of scope: the checker's work is bounded by its input alone in this release ([Q29](spec-questions.md#q29-a-time-limit)); M3 bounds what it adds. The exit record repeats the gap |
| the `effectWitnesses` expansion (owner table finding) | step 19 |
| `@tool.stalePlan` | step 17 |
| `@tool.actionDenied` | steps 15, 17, 28, 29, 30, 32 under [Q10](spec-questions.md#q10-what-an-approval-refuses) |

## 6. Risks

1. **The edit surface is not in the chapter.** Without
   [Q1](spec-questions.md#q1-how-an-agent-changes-code) the release gate
   cannot be run through the CLI. Mitigation: Q1 is ruled, the
   [specification batch](spec-batch.md) restates the chapter's edit
   section, and step 01 applies it before any code; steps 15 and 17 are
   written against it.
2. **The slot grammar is wide.** Every construct's sections, every
   container, and the project file's records are slots, so the parser
   entry per kind and the placement rules are many. Mitigation: the slot
   kinds are the reader's own constructs and sections
   (`ADMISSIBLE_SECTIONS`, `CONSTRUCTS`), so the table is read, not
   written; a kind the reader does not know is invalid input; the rows of
   step 15 cover one of each.
3. **The approval has no specification.** Q7 to Q11 and Q40 define it.
   Mitigation: the schema is small and mirrors the lock file; step 12 lands
   before any command depends on it; review gate 21 reads the approval
   code against the chapter sentences that exist.
4. **The publisher rests on an assumption about NTFS.** The documentation
   does not call the rename atomic. Mitigation: the three parts of the
   contract are kept apart in section 3 and in the exit record; the rows
   of steps 03 and 17 show what holds by construction with failure
   injection at every point; on POSIX the specified semantics replace the
   assumption.
5. **The POSIX adapter is validated by the pull request's checks only.**
   Builders work on Windows and cannot compile `cfg(unix)` code offline.
   Mitigation: step 04 is one step with one owner, cut early so its loop
   through `ubuntu-latest` and `macos-latest` runs beside the lanes; the
   guide says what the builder can verify locally (the shared surface, the
   Windows rows, the documentation) and what only the checks verify.
6. **A leftover lock or journal stops every writer, or every command.**
   Mitigation: the lock names its holder and the command; the journal is
   completed by one command, `edit recover --write`, which the human format
   of every refusal names; neither is ever broken silently.
7. **Facts per node change the checker's hot path.** Recording a fact for
   every node, with a status per field, costs memory and may slow `check`.
   Mitigation: facts are recorded into a `BTreeMap` behind one hook,
   measured by a host test on the largest corpus trees (less than one fifth
   more time and memory), and step 10 may record lazily per module if the
   measurement fails.
8. **Checked edges change the witness graph.** A missed export leaves a
   selected body out of a caller's witness. Mitigation: the export is in
   the step that owns the checker's facts; step 11 has a row per edge kind
   and the cycle row; gate 21 probes a selected body edit.
9. **Collisions in the CLI and schema crates.** Thirteen new command
   arms and seven payloads land in parallel. Mitigation: the seams of step
   02, one module and one payload schema file per command, one module and
   one schema file per query member, `supported` read from the module.
10. **Canonical text drifts from the formatter.** Two definitions of
    canonical spacing would make the 05 vectors fail. Mitigation: step 05
    derives the text from the formatter's token stream, not from a second
    printer, and the vectors' framing tests are its tests.
11. **The exhausted envelope hides a result.** Mitigation: it is emitted
    only when the bound is reached, says so with `complete: false`, and
    states what was committed; a caller narrows the query.
12. **The repair run depends on a model.** Mitigation: the protocol is
    frozen first (step 37), the controls pass first (step 38), the budget
    is fixed, the grade reads the runner's log and the frozen baseline, and
    the record says what the run does not show.
13. **Memory on the build machine.** Mitigation: no guide runs the
    whole-workspace test suite; each names the packages it touches and
    their dependents; the index tests use the smallest trees that reach
    their rows.
