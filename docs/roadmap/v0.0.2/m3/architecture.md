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
refusals are a pin the result would void or that does not hold
(`@tool.actionDenied`, `@project.staleApproval`), a revision that moved
(`@tool.stalePlan`), a tree with a pending publication or one another
vibra command holds at this moment (`@project.pendingPublication`,
`@project.busy`, the second retryable), an output the bound cannot carry
(`@tool.limitExceeded` naming `outputBytes`, with nothing written), and an
ill-formed operation (`@command.invalidInput`, a syntax rejection of its
text, `@tool.invalidPlan`). The tool never refuses a change for what it
changes.

**Threat model.** Whoever can write a file of the workspace can write
every file of it: a module, a test, the project file, an approval, a
pending journal. No document inside the tree is therefore an authority
boundary, the approval and the journal included. The boundaries are the
two things a caller fixes from outside, the pinned approval identity and
the expected revision, and the one thing the tool fixes for itself: it
never writes where its own destination rule would not let a publication
write, and it never reports a fact it did not compute from the tree.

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
| `vibra-syntax` | `slot` | the parse of new text as exactly one node of a named kind, or as the items of a container, consuming the whole text; the placement of a parsed node into a document's tree in place of, or beside, the node of a slot ([Q1](spec-questions.md#q1-how-an-agent-changes-code)) |
| `vibra-fmt` | `fragment` | the canonical source text of one node ([Q2](spec-questions.md#q2-canonical-source-text)); the printing of a composed tree is `format_document`, which exists |
| `vibra-types` | `check/facts` | one fact per checked node, each semantic field with its own status; the checked edges of every choice the checker makes; the final verdict of each body |
| `vibra-interp` | `evaluate` | the test entry takes a work limit beside its memory budget, the one change step 22 makes there |

`vibra-fs-scope` gains the publish primitive of step 05 on Windows
(exclusive creation under a reserved name, flush, rename over the
destination relative to the held directory, removal of a regular file,
creation of one directory, the flush of a directory, and the shared and
exclusive lock on an opened file that the operating system releases when
the handle closes or the process dies) and the whole adapter on Linux and
macOS in step 06 ([Q16](spec-questions.md#q16---write-on-linux-and-macos)).
`vibra-host` changes in one line, in step 06: the directory driver's
`SUPPORTED` stops being `cfg!(windows)` and reads the adapter's one
capability function, `vibra_fs_scope::supported()`, which every test that
decides by platform reads too. `vibra-ir` and the rest of `vibra-interp` and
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
| The atom's string and parenthesised-value parts: lexer and parser, formatter, VIBON reader and writer, constant patterns, entity references | `vibra-syntax::lexer`, `vibra-syntax::data`, `vibra-syntax::source`, `vibra-fmt`, `vibra-resolve::imports` | the atom of chapters 01 and 04 | 03 |
| The test selector as an atom, in the command line, the payloads, the observations, and the approval's `selection` | `vibra-workspace::test_runner::TestSelector`, `vibra-schema::test_payload`, the `test-run.vibon` observations | `@testRun.v2`, the `test` payload | 04 |
| The publish primitive on Windows: create under a reserved name, flush, rename over, remove a regular file, create one directory, flush a directory, lock a file shared or exclusive, preflight a destination | `vibra-fs-scope::windows` | none | 03 |
| The scoped adapter on Linux and macOS, the same surface; the capability function; the system-call seam | `vibra-fs-scope::posix`, `vibra-fs-scope::sys`; `vibra-host::system::fs` (one constant) | none | 04 |
| Canonical source text of a node | `vibra-fmt::fragment` | none; the text is hashed | 05 |
| Claim identity, `@claim.v2` with `members` | `vibra-workspace::identity::claim` | `@claim.v2` (VIBON, hashed) | 06 |
| Query subjects, the one slot grammar with its parser and resolver for `query` and `edit`, the `query` command, the code subject | `vibra-workspace::slot`, `vibra-workspace::query::subject`, `vibra-cli::query`, `vibra-schema::query_payload` | `urn:vibra:schema:v2:query` | 07 |
| Structural position record | `vibra-syntax::position`, `vibra-workspace::query::structural` | `sourcePositionQuery` v2, a `$def` of the query schema | 08 |
| Edit plan data and schema: operations, documents, edits, postconditions, voids | `vibra-workspace::edit::plan`, `vibra-schema::edit_plan` | `urn:vibra:schema:v2:edit-plan` | 09 |
| Facts per node, checked edges, body verdicts | `vibra-types::check::facts` | none | 10 |
| Witness identity, recursive groups, the per-use resolutions and checked choices of each member, `@witness.v2` | `vibra-workspace::identity::witness` | `@witness.v2` (VIBON, hashed) | 11 |
| Approvals, `@approval.v2`, the pinned set by source kind, the state of every approval in every envelope, pin admission (one function, before anything and again at the commit point), test-run admission, the voiding report | `vibra-workspace::approval`, `vibra-workspace::approval::pin` | `@approval.v2` (VIBON); the `approvals` field of the envelope and of the `test` payload | 12 |
| Bounded evaluation, `eval` | `vibra-workspace::eval`, `vibra-cli::eval`, `vibra-schema::eval_payload` | the `eval` payload | 13 |
| Semantic envelope, entity subjects | `vibra-workspace::query::semantic` | `workspacePositionQuery` v2, a `$def` of the query schema | 14 |
| The fragment parser, tree composition, the reparse check, the staged file tree and the staged capture, the written operations `replace`, `insert`, `remove`, the plan of several, the report | `vibra-syntax::slot`, `vibra-workspace::edit::{staged,operations}`, `vibra-cli::edit::{replace,insert,remove,plan}` | `EditPlan` | 15 |
| Presentation of authority, `approve` preview | `vibra-workspace::present`, `vibra-cli::approve`, `vibra-schema::approve_payload` | the `approve` payload | 16 |
| The publisher: the coordination file and its locks, the commit point, the durable order, the journal, recovery, confinement, the report rendered before the commit; `--write` of `fmt` and `edit`; `edit recover` | `vibra-workspace::edit::{coordination,apply,journal,recover}`, `vibra-cli::edit::{write,recover}` | `@editJournal.v2` on disk; the `edit` payload's `applied` and `resultingRevision` | 17 |
| Approval writing, `approve --write`, the `@approval` transaction kind | `vibra-workspace::approve_write`, `vibra-cli::approve::write` | `@approval.v2` on disk | 18 |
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
| `crates/vibra-workspace/src/discovery.rs`, `dependencies.rs`, `snapshot.rs` | every read of a file goes through one `FileTree` value (`tree.read(path)`, `tree.list(path)`, `tree.kind(path)`), whose real implementation reads the filesystem and whose staged implementation step 17 fills; the capture records every path it consulted, the ones it found absent included (`consulted()`); one call, `coordination::hold_shared(package)`, before a package's `project.vibon` is read and one, `coordination::release(..)`, after its last input, each a no-op until step 19; one call, `approval::capture(root)`, that returns no record until step 14; one call, `journal::pending(root)`, that answers "none" until step 19, before any file is read |
| `crates/vibra-workspace/src/semantic.rs` | one call, `approval::pin::admit(&expectations, &found)`, before anything else and one, `approval::state(&snapshot, &check)`, after the check, each answering "no pin, no approval" until step 14; `check_snapshot` takes the `Expectations` of the command line |
| `crates/vibra-workspace/src/test_runner.rs` | one call, `approval::admit_test_run(&snapshot, selector, &check, &expectations)`, on the path that checks a selection (`check_selection`), returning no diagnostic and an empty list until step 14; `TestRun` carries the list |
| `crates/vibra-types/src/check/expr.rs`, `pattern.rs`, `declare.rs`, `mod.rs` | one call each into `check::facts`: an expression's fact with its dispatch inputs, a pattern's, a header's, and `finish_body(declaration, verdict)` where a body's checking ends; each records nothing until step 12; `CheckResult::facts()` and `CheckResult::checked_edges()` return empty tables |
| `crates/vibra-syntax/src/lib.rs`, `crates/vibra-fmt/src/lib.rs` | `mod position;`, `mod slot;`, `mod fragment;`, each an empty module |
| `crates/vibra-cli/src/lib.rs` | one dispatch arm per new command (`query`, `eval`, `approve`, `lint`, `reference`, `edit replace`, `edit insert`, `edit remove`, `edit plan`, `edit recover`, `edit rename`, `edit imports`, `edit fix`) into a module that answers `@command.unavailable` until its step lands; `edit/` is a directory with one module per subcommand and `write.rs` for the common `--write` path |
| `crates/vibra-cli/src/inventory.rs` | `supported` is read from each command module's `SUPPORTED` constant, so a step flips its own module only; `OPERATION_PROFILES` gains `eval`, `edit`, and `reference` (its own name, as `help`) |
| `crates/vibra-cli/src/args.rs` | the operands and options of every new command, `--expect-revision` and `--expect-approval` included, parsed into `Invocation` now, with `Invocation::expectations()`; an unavailable command's operands are not validated, as the chapter says |
| `crates/vibra-cli/src/check.rs`, `run.rs`, `test.rs`, `fmt.rs` | each passes `invocation.expectations()` to the engine's hook; no behaviour changes until step 14 |
| `crates/vibra-cli/src/render.rs` | the output bound of [Q28](spec-questions.md#q28-the-output-limit-of-every-command): the counting sink, `OUTPUT_LIMIT`, the limit name `outputBytes`, the exhausted envelope, and each payload's `exhausted()` form |
| `crates/vibra-schema/src/envelope.rs` | one `Payload` variant per new payload, each a `Box` of a struct in a module the command's step owns; the envelope field `approvals` (`{target, identity, state, cause}` each), empty until step 14 |
| `crates/vibra-schema/schemas/v2/command-result.json` | the payload alternatives move to one file each under `schemas/v2/payloads/`, referenced by `$ref`, so a step edits its own payload schema; the `approvals` field |
| `crates/vibra-schema/schemas/v2/payloads/query.json` | the payload with one optional member per include and expansion, each a `$ref` to its own file under `schemas/v2/query/`, so the step that produces a member owns its schema and no two parallel steps edit one file |
| `crates/vibra-workspace/src/query/mod.rs` | the dispatcher: a table from each include and expansion name to a `fn(&WorkspaceCapture, &Resolved) -> Member` in the member's own module, each answering the unavailable status until its step; a step fills its module and flips its table entry |
| `crates/vibra-workspace/src/edit/mod.rs` | the operation table: one entry per operation kind (`replace`, `insert`, `remove`, `rename`, `imports`, `fix`, `format`, `recover`) to a planner in the kind's own module, each answering unavailable until its step; the plan of several operations walks the table, so the conformance handler and the CLI dispatch through it and no later step edits them; a host test of this step drives every kind through the handler and the CLI and sees the unavailable answer, so the dispatch is proven before any planner exists |
| `crates/vibra-workspace/src/slot.rs` | the slot grammar: `Subject`, its parser, and `resolve(capture, subject) -> Slot`, filled by step 09 and used by `query` (09) and by every edit (17, 30, 31, 32), so one resolver serves both |
| `crates/vibra-conformance/src/profile.rs`, `standard.rs`, `manifest.rs` | the operations `eval` and `edit` ([Q31](spec-questions.md#q31-case-operations-for-eval-and-edit)), the manifest keys of [Q30](spec-questions.md#q30-the-query-case-inputs-expectation-comparison) and Q31, three handlers (`query`, `eval`, `edit`) that answer unavailable until their steps, and the VIBON projection of a JSON document (`projection.rs`) |
| every `tests/it/main.rs` of the tooling crates | the `mod` line of every test file a later step owns |

After step 02 no M3 step owns `lib.rs`, `discovery.rs`, `dependencies.rs`,
`snapshot.rs`, `semantic.rs`, `expr.rs`, `pattern.rs`, `declare.rs`,
`check/mod.rs`, `args.rs`, `render.rs`, `check.rs`, `run.rs`,
`envelope.rs`, `command-result.json`, `payloads/query.json`,
`query/mod.rs`, `edit/mod.rs`, `profile.rs`, `standard.rs`,
`manifest.rs`, or a `main.rs`; `test_runner.rs`, `vibra-cli/src/test.rs`,
and the test payload are owned by step 22 after 02, and step 14 touches
none of them; `slot.rs` of the workspace is owned by step 09 after 02.

### Boundary types

These are proposals, not claims that the APIs exist. Two agents build the
two sides of each boundary against these shapes; a change to one is a change
to both.

**The scoped adapter** (`vibra-fs-scope`, steps 05 and 06, one surface on
three platforms):

```rust
/// Whether this build has a scoped directory adapter: Windows, Linux, and
/// macOS. The one capability decision; `vibra-host` and every test that
/// decides by platform read it, and no test writes `cfg!(windows)` for it.
pub const fn supported() -> bool;

impl ScopedFile {
    /// The data and the file's own metadata are on the disk when it returns:
    /// FlushFileBuffers; fsync (Linux); fsync then F_FULLFSYNC (macOS).
    pub fn flush(&mut self) -> Result<(), ScopeError>;
    /// Renames this file to `leaf` in `parent`'s held directory, replacing an
    /// existing regular file. Handles others hold on the replaced file stay
    /// valid and read the old bytes; a later open of the name reads this file.
    /// SetFileInformationByHandle(FileRenameInfoEx, POSIX semantics) with
    /// RootDirectory = the held parent; renameat(2) on POSIX, which acts on
    /// the name `leaf`, not on the object that was checked (section 3).
    pub fn rename_into(self, parent: &ScopedParent<'_>, leaf: &str) -> Result<(), ScopeError>;
    /// A lock the operating system holds for this handle and releases when
    /// the handle closes or the process dies: LockFileEx on one byte of the
    /// file, shared or exclusive, LOCKFILE_FAIL_IMMEDIATELY; flock(2) with
    /// LOCK_SH or LOCK_EX and LOCK_NB. `Busy` when another holder is in the
    /// way; the caller retries within its bound.
    pub fn lock(&self, mode: LockMode) -> Result<(), ScopeError>;   // Busy | Io
}
impl ScopedParent<'_> {
    /// Removes the regular file `leaf` of the held directory, following no
    /// link: FileDispositionInfoEx on the opened handle; fstatat(AT_SYMLINK_NOFOLLOW)
    /// then unlinkat(2) on POSIX, which acts on the name.
    pub fn remove_file(&self, leaf: &str) -> Result<(), ScopeError>;
    /// Creates the directory `leaf` in the held directory, exclusively.
    pub fn create_directory(&self, leaf: &str) -> Result<(), ScopeError>;
    /// The directory's entries are on the disk when it returns: a no-op on
    /// Windows, where no call is documented to promise it; fsync of the
    /// directory descriptor on POSIX.
    pub fn flush(&self) -> Result<(), ScopeError>;
    /// What is known to make a move to `leaf` fail permanently, decided before
    /// a journal exists: the entry is a directory or a link, has a second
    /// hard link, is on another device or mount than the root, or carries the
    /// read-only attribute (Windows); each a typed `Preflight` refusal.
    pub fn preflight(&self, leaf: &str) -> Result<(), Preflight>;
}
```

Every `posix` call goes through one trait, `sys::Calls`, whose real
implementation is `libc` and whose scripted implementation returns the
errors a test chooses (`EXDEV`, `EISDIR`, `EEXIST`, `ELOOP`, `ENOTDIR`,
`EWOULDBLOCK`, a swapped entry between two calls), so every refusal branch
is exercised on every platform of the workflow without a prepared volume;
a real-host probe (a bind mount, a remote volume, a case-insensitive
directory) is named as such and may print `NOT RUN`.

**Identity** (`vibra-workspace::identity`, steps 07, 08, 13):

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
/// The fields of @witness.v2 in order (Q5, Q57): each member carries, beside
/// its canonical `body`, `uses` (for every name token of the body that
/// resolution binds, in token order: the token's ordinal and the identity it
/// binds to) and `choices` (for every site where the checker chose what the
/// source does not spell: the site's token ordinal, the edge kind, the
/// chosen identity, and the canonical text of its instantiation);
/// `dependencies` is derived from them: one entry per declaration outside
/// the group that a use or a choice names.
pub struct WitnessRecord { /* members[].{path, declaration, body, uses, choices}; dependencies */ }
pub struct Use { pub token: u64, pub declaration: String }
pub struct Choice { pub site: u64, pub kind: EdgeKind, pub declaration: String, pub instantiation: String }
```

**Facts** (`vibra-types::check::facts`, step 12):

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

**Query and slots** (`vibra-workspace::slot`, `vibra-workspace::query`,
steps 09 to 21, 29, 33):

```rust
// vibra-workspace/src/slot.rs (step 09): the one subject grammar and the one
// resolver, used by `query` and by every edit.
/// A subject is an atom (Q48), a position, or the two reserved words.
pub enum Subject {
    Atom(Vec<AtomPart>),            // @gate.tally.count.do, @tests.main."counts",
                                    // @"project.vibon".targets.(@gate).effects
    Position { source_id: String, offset: u64 },   // src/app/main.vib:12
    DiagnosticCode(DiagnosticCode), // an atom that is a registered code
    Workspace,                      // @workspace
}
pub enum AtomPart { Word(String), Text(String), Value(DataValue) }
/// A slot resolved against the capture: the document, the span the node
/// occupies (empty for an absent optional section, for the end of a
/// container, or for a module to create), and the kind of node it holds.
pub struct Slot { pub path: String, pub span: ByteSpan, pub kind: SlotKind, pub exists: bool }
/// Walks the atom part by part, each part a key at the node reached (the
/// table of Q48); a part that selects nothing is `InvalidInput`; one that
/// selects several candidates is `Ambiguous(candidates)`, which the next
/// part may settle by ordinal.
pub fn resolve(capture: &WorkspaceCapture, subject: &Subject) -> Result<Slot, SlotRefusal>;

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

// vibra-syntax/src/slot.rs (step 17)
pub enum SlotKind { Declaration(Construct), SectionOperand(Keyword), ModuleFragment,
                    TypeItems, InterfaceItems, ImplItems, DataValue }
/// Parses `text` as exactly one node of `kind` (a fragment or items as a
/// list of nodes), consuming the whole text; a token after the node, an
/// unterminated string or doc string, or any other parse fault is
/// `SlotError::Syntax(diagnostics)` with spans into the text: a syntax
/// rejection of the operation, never a checker diagnostic.
pub fn parse(kind: SlotKind, text: &str) -> Result<Vec<CstNode>, SlotError>;
/// Places `nodes` in `document`'s tree at `slot` (in place of its node, or
/// beside the container's last item of that group, or as the whole module)
/// and returns the composed tree. No text is spliced: the result is a tree.
pub fn compose(document: &Document, slot: &Slot, nodes: &[CstNode]) -> Document;
/// The shape check of Q1: `printed` parsed again must hold, at `slot`, a
/// node token-equal to `nodes`, and at every other slot a node token-equal
/// to the one `before` held there.
pub fn same_shape(before: &Document, printed: &Document, slot: &Slot, nodes: &[CstNode]) -> Result<(), ShapeError>;
```

**Edit** (`vibra-workspace::edit`, steps 11, 17, 19, 30 to 32, 34):

```rust
pub struct EditPlan {
    pub revision: String,
    pub operations: Vec<Operation>,        // as written, in order
    pub documents: Vec<PlanDocument>,      // {path, change, revision?}, sorted by path
    pub edits: Vec<Edit>,                  // sorted by path then span, no overlap
    pub resulting_diagnostics: Vec<Diagnostic>,
    pub postconditions: Vec<Postcondition>,  // {declaration, kind, before?, after?}
    pub voids: Vec<Voided>,                // {target, identity, kind, subject}
    pub complete: bool,                    // false when the staged capture failed (Q45)
}
pub enum Operation {
    Replace { subject: Atom, text: String }, Insert { subject: Atom, text: String },
    Remove { subject: Atom }, Rename { subject: Atom, name: String },
    Imports { path: String }, Fix { subject: Atom }, Format { path: String },
    Recover { transaction: Transaction, predicted_revision: String },
}
pub enum Change { Changed, Created, Removed }
pub struct Edit { pub path: String, pub span: ByteSpan, pub replacement: String,
                  pub syntax_identity: SyntaxIdentity, pub fingerprint: String }
/// `Witness` carries, beside the two identities, the per-use facts that
/// differ (Q49): a use or a choice that gains, loses, or changes its target,
/// or whose fact became unavailable. `Recipe` is a changed binding recipe,
/// stated apart from the claim it changes (Q44).
pub enum PostconditionKind { Nominal, Claim, Witness, Effects, Admission, Recipe }

// vibra-workspace/src/edit/staged.rs (step 17)
/// The base tree with the plan's additions, replacements, and removals laid
/// over it: a copy-on-write overlay that implements `FileTree`, so
/// `SourceSnapshot::capture` discovers, lays out, and checks the proposed
/// workspace exactly as it would a real one, a changed project file, a new
/// unit root, a new dependency, a file beside a directory of its name, and
/// a removal included. It records every path consulted and whether it was
/// found, which the commit point validates again (absences too).
pub struct StagedTree<'a> { base: &'a dyn FileTree, overlay: BTreeMap<String, Option<Vec<u8>>> }
impl FileTree for StagedTree<'_> { /* read, list, kind, consulted */ }

/// The one entry: resolves every slot, parses every text, composes the
/// trees, prints them, checks the shape by reparse, captures the staged tree,
/// checks it whole, recomputes every identity, admission, approval, and
/// per-use fact of the local units, and writes the report.
pub fn plan(capture: &WorkspaceCapture, operations: &[Operation]) -> Planned;
pub enum Planned {
    Plan(EditPlan),
    InvalidInput(String),              // an ill-formed operand or a subject that selects nothing
    Syntax(Vec<Diagnostic>),           // a fragment error, or a composed document the reader rejects
    Invalid(EditPlan, Diagnostic),     // @tool.invalidPlan: nesting slots, an ambiguous subject
}

// vibra-workspace/src/edit/coordination.rs (step 19)
pub const COORDINATION: &str = ".vibra-lock";     // beside a package's project.vibon (Q56)
pub const WAIT: Duration = Duration::from_secs(2); // 20 tries of 100 ms
/// A reader's shared hold on one package: taken on the existing file before
/// its project.vibon is read, released after its last input; no file means
/// no hold and a second look at the end (Q56). A writer's exclusive hold:
/// the file created when absent, then locked, in path order over the
/// packages the plan moves a file in. `Busy` after WAIT: @project.busy.
pub fn hold_shared(root: &ScopedDir, package: &str) -> Result<Hold, Busy>;
pub fn hold_exclusive(root: &ScopedDir, packages: &[String]) -> Result<Vec<Hold>, Busy>;

// vibra-workspace/src/edit/apply.rs (step 19)
pub struct Expectations { pub revision: Option<String>, pub approval: Option<String> }
pub const JOURNAL: &str = ".vibra-journal.vibon";
pub fn reserved_name(leaf: &str) -> String;   // ".<leaf>.vibra-publish", derived, never stored
/// The commit point: render the applied result into the bounded sink first
/// (Q28, Q58); hold every package exclusively; capture again; compare the
/// whole read set, absences included; preflight every destination; check
/// the pin on the pre-state and on the result; create directories; write,
/// flush, and make durable every reserved file; publish the journal; move;
/// remove the journal; release.
pub fn apply(workspace: &Path, plan: &EditPlan, expectations: &Expectations) -> Applied;
pub enum Applied {
    Applied { resulting_revision: String },
    Stale(Diagnostic),           // @tool.stalePlan, nothing written
    Denied(Diagnostic),          // @tool.actionDenied or @project.staleApproval: the pin
    Busy(Diagnostic),            // @project.busy: another command holds a package; retry
    Pending(Diagnostic),         // @project.pendingPublication: a journal exists, or a move
                                 // failed after the journal and the journal stays for recovery
    Exhausted,                   // the report does not fit outputBytes: nothing written
    Failed(Diagnostic),          // @module.ioError or @project.ioError before the journal
}

// vibra-workspace/src/edit/journal.rs (step 19)
pub enum Transaction { Source, Approval { target: String } }
pub struct Journal { pub transaction: Transaction, pub revision: String,
                     pub predicted_revision: String, pub moves: Vec<Move> }
/// No reserved name is stored: it is derived from `path`. Paths are unique
/// and never a reserved name.
pub struct Move { pub path: String, pub kind: Change,
                  pub before: Option<String>, pub after: Option<String> }
/// Whether a journal is pending at `root`; read by every capture first.
pub fn pending(root: &Path) -> Result<Option<Journal>, Diagnostic>;

// vibra-workspace/src/edit/recover.rs (step 19)
/// Verifies the state of each move from the tree (the exact create, replace,
/// and delete rules of section 3) and the destination rule; with the pin,
/// admits it on the completed tree first; completes the pending moves in
/// path order; captures the tree after the last move and reports the
/// revision it computes beside the one the journal predicted; removes the
/// journal. A move that fails is reported with its reason and nothing
/// further changes.
pub fn recover(workspace: &Path, write: bool, expectations: &Expectations) -> Recovered;
```

**Approval, presentation, and writing** (steps 14, 18, 20):

```rust
// vibra-workspace/src/approval.rs
pub struct Approval { /* the fields of @approval.v2 (Q7) */ }
impl Approval { pub fn identity(&self) -> String; }   // sha256 of the canonical bytes
/// The pinned set, by source kind (Q7): the `project` record, every
/// `dependency` record, the `lock` record when the snapshot read one, and
/// the `source` records of `@tests` and of every dependency unit; never a
/// `source` record of the project's own targets, never an `approval` record,
/// never the `toolchain` record.
pub fn pinned(snapshot: &SourceSnapshot) -> Vec<(String, String)>;
/// The state of every approval the snapshot holds, a fact and never a
/// diagnostic (Q9, Q61): `cause` is the first voiding cause in the order of
/// Q9, or none.
pub struct ApprovalStatus { pub target: String, pub identity: String, pub state: State, pub cause: Option<Cause> }
pub enum State { Current, Stale, Unchecked }
pub fn state(snapshot: &SourceSnapshot, check: &WorkspaceCheck, identities: &Identities) -> Vec<ApprovalStatus>;

// vibra-workspace/src/approval/pin.rs (step 14): the one decision (Q40)
/// Before a command does anything: with `expectations.approval` set, the
/// approval `D` must be found, be current for the pre-state, and be the
/// approval of the command's target (`run TARGET`) or in force for its own
/// target (a command over the workspace); else @project.staleApproval (a
/// changed binding as @grant.invalidBinding). An empty voiding list is never
/// admission. A writer repeats the decision at the commit point on the
/// second capture, and refuses as @tool.actionDenied when `D` is not current
/// in the result. `approve --write` under the pin of its own target is
/// refused: a renewal replaces `D`.
pub fn admit(expectations: &Expectations, found: &[ApprovalStatus], target: Option<&str>) -> Result<Option<Pinned>, Diagnostic>;
pub fn admit_result(pinned: &Pinned, after: &[ApprovalStatus]) -> Result<(), Diagnostic>;
/// The same for a test run, on the path that checks a selection; with the
/// relation of the run's selection to each approval's (Q40).
pub fn admit_test_run(snapshot: &SourceSnapshot, selector: Option<&TestSelector>, check: &CheckResult,
                      expectations: &Expectations) -> (Result<Option<Pinned>, Diagnostic>, Vec<TestApproval>);
pub struct TestApproval { pub target: String, pub identity: String, pub state: State, pub selection: SelectionRelation }
pub enum SelectionRelation { Equal, Covers, Part, Other }
/// The approvals current for `before` that `after` voids, each with its
/// first cause in the order of Q9: the `voids` of a plan (Q10, Q49). It is
/// `state` on the staged snapshot and nothing else.
pub fn voided(before: &[ApprovalStatus], after: &SourceSnapshot, identities: &Identities) -> Vec<Voided>;

// vibra-workspace/src/present.rs (step 18)
pub struct Presentation { pub target: String, pub entry: Identity, pub claim: String,
                          pub bindings: Vec<PresentedBinding>, pub design_limits: [DesignLimit; 2],
                          pub approval: ApprovalState }
pub fn present(check: &WorkspaceCheck, identities: &Identities, target: &str) -> Result<Presentation, Refusal>;
pub fn approval_document(presentation: &Presentation, snapshot: &SourceSnapshot) -> Approval;

// vibra-workspace/src/approve_write.rs (step 20)
/// A renewal: checks the candidate with every error refusing (a stale
/// approval is a fact, not an error); refuses under a pin of this target;
/// creates `approvals/` when absent; then publishes an `@approval`
/// transaction through the journal of step 19, whose one destination
/// recovery derives from the target's name.
pub fn write_approval(workspace: &Path, target: &str, expectations: &Expectations) -> Written;
```

**Evaluation** (step 15):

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

**Reference** (steps 35 and 36):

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
/// Whether `envelope` fits the bound, decided by rendering it into a
/// counting sink that keeps nothing. A writer calls it on the applied result
/// before its commit point (Q58): a write whose report cannot be returned is
/// never committed.
pub fn fits(envelope: &Envelope) -> bool;
```

### What changes in existing crates

| Crate | Change | Step |
| --- | --- | --- |
| `docs/spec/` | the sentences of the [specification batch](spec-batch.md) | 01 |
| `vibra-fs-scope` | `supported()`, `flush`, `rename_into`, `remove_file`, `create_directory`, `lock`, `preflight`, `ScopedParent::flush` on Windows; the whole adapter on Linux and macOS, with the same surface, selected by `cfg(target_os = "linux")` and `cfg(target_os = "macos")` explicitly, behind the `sys::Calls` seam; `other` keeps `Unsupported` for any other platform; `Cargo.lock` gains the `libc` edge of the crate | 03, 04 |
| `vibra-host` | `system/fs.rs`: `SUPPORTED` reads `vibra_fs_scope::supported()`; the `cfg(windows)` gates of its driver tests become reads of the same function | 04 |
| `vibra-syntax`, `vibra-fmt`, `vibra-resolve` | the atom gains string and parenthesised-value parts (Q48): the lexer and parser, the formatter, the VIBON reader and writer, constant patterns, and the resolver's entity references; the test selector becomes an atom (Q59) | 03, 04 |
| `vibra-workspace` | the modules above; `discovery.rs`, `dependencies.rs`, and `snapshot.rs` read through one `FileTree`, record what they consulted, and hold a package's coordination file while they read it; `snapshot.rs` captures approval records and refuses a pending journal; `semantic.rs` admits the pin first and states every approval after the check; `test_runner.rs` admits a test run and takes a work budget beside the memory budget; `format_plan.rs` loses its own writer | 02, 12, 17, 20 |
| `vibra-types` | `check/facts.rs` and one call from each of four files; `CheckResult::facts`, `checked_edges` | 02, 10 |
| `vibra-interp` | `run_test` takes `Limits` (a work limit beside the memory budget) | 20 |
| `vibra-syntax` | `position.rs`, `slot.rs` | 02, 08, 15 |
| `vibra-fmt` | `fragment.rs` | 02, 05 |
| `vibra-diagnostics` | fix capability `@safe` for two codes ([Q21](spec-questions.md#q21-which-codes-gain-a-safe-fix)); the test `no_code_is_registered_as_fixable` becomes the list of the two | 30 |
| `vibra-schema` | seven payload modules, the query, index, and edit-plan schemas, the `$ref` layout of the command-result schema, the `approvals` field | 02, 07, 09, 13, 16, 31, 32, 33 |
| `vibra-cli` | the command modules, `--expect-revision`, `--expect-approval`, the output bound, the inventory flips, the `reference` data and examples | 02 and each command's step |
| `vibra-conformance` | three handlers, two operations, the manifest keys, the projection over the tool's JSON domain (Q60), the `m3` audit data; the 118 `test-run.vibon` observations that spell a selector are rewritten to the atom form | 02, 07, 13, 15, 42, 04 |
| `.github/workflows/ci.yml` | the lints step runs on macOS as well, since the adapter has `cfg(target_os = "macos")` code | 04 |

## 2. The identity and evidence argument

For every invariant the chapters state for M3: the layer that enforces it,
the layer that checks it again, the attack cases, and what would have to be
wrong for it to fail. An `ATK-` case is a host test; a `V2-` case is in the
corpus. The step in brackets owns the case. The theory each rests on is
named in the row; the sections after the table give the argument.

| # | Invariant | Enforced by | Re-validated by | Attack cases | It fails only if |
| --- | --- | --- | --- | --- | --- |
| I1 | A declaration's anchor identity is a function of its anchor alone: a body edit keeps it, a rename or move changes it, and so does every member's | `vibra-resolve::identity` (M1) | the claim and witness records carry the identity and the query reports it; every plan lists every changed identity in `postconditions` | `V2-TOOL-claim-body-edit-same` [08], `V2-TOOL-claim-rename-changes` [08], `V2-TOOL-edit-rename-postconditions-nominal` [30] | the anchor hashes a field that is not one of the six |
| I2 | A claim identity is a function of canonical content: comments, layout between tokens, the checkout's path, and the platform leave it; a signature, bound, default, guard, representation, implementation choice, a member or case of a type, an interface's member or associated type, or an entry's binding changes it | `identity::claim` over `fragment::canonical_text`, signature records, and recipe identities | the 05 vector is a host test; the index and the approval carry the identity and agree with a recomputation from the formatted tree | `V2-TOOL-claim-comment-same` [08], `V2-TOOL-claim-layout-same` [08], `V2-TOOL-claim-signature-changes` [08], `V2-TOOL-claim-vector` [08], `V2-TOOL-claim-interface-bound-changes` [08], `V2-TOOL-claim-type-member-added` [08], `ATK-identity-crlf-same-claim` [08], `ATK-identity-path-independent` [08] | a non-canonical byte reaches the record, or a part of the contract has no field |
| I3 | A witness covers the bodies of one recursive group, the identity each name token of those bodies binds to and each choice the checker made for them, and the witnesses of what they resolve to or select, however far; equal witness implies equal meaning; an unrelated change leaves it; no witness depends on itself | `identity::witness`: strongly connected components over resolved references and checked edges, hashed as one unit with each member's `uses` and `choices` | the 05 vector's framing is a host test; a change in a dependency changes every dependent's witness and no other; swapping two imports' local names changes the witness of every caller whose text is unchanged; the group graph is checked acyclic after construction | `ATK-witness-vector-framing` [13], `V2-TOOL-witness-dependency-change` [13], `V2-TOOL-witness-selected-body-changes-caller` [13], `V2-TOOL-witness-checked-edge-cycle` [13], `V2-TOOL-witness-unrelated-same` [13], `V2-TOOL-witness-group-acyclic` [13], `ATK-witness-no-self-dependency` [13], `V2-TOOL-witness-alias-swap-differs` [13], `V2-TOOL-witness-selection-changes-caller` [13], `ATK-witness-uses-per-token` [13] | an edge is missed, a choice is not exported, a component is split, or the record erases which token binds to which identity |
| I4 | The workspace revision hashes exact input bytes, so a change of line endings is a new revision while the claims are not | `vibra-workspace::revision` (M1) | `revisions.ps1 -Check` recomputes every expected revision from the case bytes with no engine code | `V2-TOOL-revision-crlf-differs` [08] | the snapshot normalizes bytes |
| I5 | A query answers from one captured revision, names it, and rereads no disk; a captured snapshot that reached a limit still names its revision | `WorkspaceCapture` is taken once; `query` takes the capture and no path | an architecture test lists every read of the filesystem in `vibra-workspace` and allows discovery, capture, approvals, and the journal probe, all through the one `FileTree` | `V2-TOOL-query-revision-named` [09], `V2-TOOL-query-nesting-limit` [09], `ATK-engine-reads-enumerated` [09] | a projection opens a file |
| I6 | A read-only command writes nothing and there is no store: after `check`, `query`, `eval`, `test`, `reference`, and every preview the tree is byte-for-byte equal, directory listing included, with a leftover reserved file or a pending journal present; a reader takes a lock on an existing coordination file and creates none; no derived file exists whose deletion changes source, approvals, identity, or execution | capture has no side effect: no replay, no cache, no file created on a read; the engine's only writers are the publisher and the recovery | the write-site architecture test allows the publisher and the recovery only; a host test compares a recursive listing and every byte before and after each read-only command, in a package with and without a coordination file | `ATK-read-only-tree-unchanged` [19], `ATK-edit-writers-enumerated` [19], `ATK-journal-blocks-read-only-command` [19], `ATK-coordination-reader-writes-nothing` [19] | a command reads back a file the engine wrote, a reader creates the coordination file, or a reader completes a journal |
| I7 | A plan applies only against the revision it was planned for, validated over the whole read set at the commit point, the inputs the staged capture found absent included: a stale one is `@tool.stalePlan` with nothing written; of two writers planned from one revision exactly one applies | `edit::apply`: the caller's `--expect-revision` against the first capture; the exclusive hold on every package the plan moves a file in; a second capture under the hold whose workspace revision must equal the plan's and whose consulted set must equal the staged capture's; every destination's bytes against the plan's document revision and each edit's fingerprint, read through the handle | the hold is the operating system's lock on the coordination file and dies with its holder; the result names the validated revision | `ATK-edit-apply-expect-revision` [19], `ATK-edit-apply-stale-document` [19], `ATK-edit-apply-unedited-input-changed` [19], `ATK-edit-apply-absent-input-appeared` [19], `ATK-edit-apply-two-writers-one-revision` [19], `ATK-edit-apply-fingerprint-mismatch` [19] | an input is validated before the hold, an absence is not validated, or the hold is taken by only some writers |
| I8 | A publication is all-or-nothing with respect to every vibra command and across a crash: every destination holds its old bytes until the journal exists; the journal is visible complete or not at all; no vibra command takes a snapshot while the journal exists; a crash leaves either nothing changed or a journal from which `edit recover --write` completes exactly the remaining moves; an interrupted application is never reported applied; each step of apply and of replay is durable before the next | the publish primitive of steps 05 and 06; `edit::apply` makes every reserved file durable, publishes the journal under a reserved name and renames it, moves, removes the journal, each directory flushed after its changes; `journal::pending` in every capture; `edit::recover` in the same order | a failure injected at every point before the journal leaves every destination unchanged; a kill at every point after it leaves a journal the recovery completes; the crash table of section 3 has one row per interruption; `applied` is set only after the journal is gone | `ATK-publish-failure-before-rename` [05], `ATK-publish-reader-keeps-old-bytes` [05], `ATK-journal-written-after-content` [19], `ATK-journal-visible-complete` [19], `ATK-journal-crash-before-journal-nothing-changed` [19], `ATK-journal-crash-during-journal-write` [19], `ATK-journal-crash-after-journal-before-moves` [19], `ATK-journal-crash-after-first-move-rolled-forward` [19], `ATK-journal-crash-after-last-move` [19], `ATK-journal-crash-after-journal-removed` [19], `ATK-journal-one-document-crash` [19], `ATK-journal-delete-only-crash` [19], `ATK-recover-second-crash` [19], `ATK-journal-blocks-every-command` [19], `ATK-recover-completes-moves` [19], `ATK-edit-apply-several-documents` [19] | bytes are written under a destination's name, a move precedes the journal, the journal's name refers to a partial record, or a capture skips the journal probe |
| I9 | The engine writes only through the publisher, under the workspace root, through the held root directory, one real name at a time, following no link, accepting no alias, refusing a destination with more than one hard link, creating a directory only for a module or an `approvals/` the plan creates, and creating a coordination file only as a writer | `publish_source`, `publish_approval`, and the recovery open the root once with `vibra-fs-scope` and reach every destination's directory one name at a time; the reserved file is created, written, renamed, and removed relative to that held directory | the write-site architecture test; the attack rows read the tree after a refusal | `ATK-publish-symlink-refused` [05], `ATK-publish-alias-refused` [05], `ATK-publish-hard-link-refused` [05], `ATK-posix-no-follow` [06], `ATK-posix-real-name` [06], `ATK-edit-apply-dotdot-refused` [19], `ATK-edit-writers-enumerated` [19], `ATK-edit-apply-no-create-no-remove` [19], `ATK-coordination-file-permanent` [19] | a path is joined and reopened by name |
| I10 | A source publication reaches the modules of the local units, a module created under one of their roots, the project file of a local package, and a confined file that is no module and no project file for syntax-only formatting, decided from the unit list of the snapshot captured at the commit point, never from the plan's path; `dep/`, the lock, `approvals/`, a reserved name, and `@std` are never destinations; an approval is written by its own transaction kind to the one destination its target's name derives | `slot::resolve`: the subject's unit is local; `publish_source`: the destination is a module, a module to create, a project file, or a syntax-only file of the recaptured snapshot's tree; `publish_approval`: the path is computed from the target; `edit::recover`: the same rules over the journal's moves, by transaction kind | a plan whose document is none of these is refused at the commit point; a journal that names one is refused by the recovery | `V2-TOOL-edit-std-subject-invalid` [17], `V2-TOOL-edit-vendored-subject-invalid` [17], `V2-TOOL-edit-path-dependency-subject` [17], `ATK-edit-apply-vendored-refused` [19], `ATK-edit-apply-destination-not-a-module` [19], `ATK-edit-apply-project-file` [19], `ATK-fmt-write-standalone-vibon` [19], `ATK-recover-foreign-destination-refused` [19], `ATK-recover-reserved-name-derived` [19] | a destination path escapes the unit check, or a reserved name is read from the journal |
| I11 | The report is the tool's: every plan's `postconditions`, `voids`, and `documents` are computed from the snapshot before and the staged snapshot after, the staged snapshot captured through the staged tree by the same discovery, layout rules, and whole-workspace check as a real one, never from the operations' text; the applied result repeats them | `edit::plan` captures the staged tree, checks it whole, recomputes every identity, row, admission ceiling, approval, and per-use fact of the local units, and lists each difference by kind; `edit::apply` returns the plan it validated | the index of the resulting snapshot agrees with `postconditions[].after`; a fresh `check` after an applied plan states exactly the approvals `voids` named as stale, and reports exactly the plan's `resultingDiagnostics`, an untouched module's included | `V2-TOOL-edit-rename-postconditions-nominal` [30], `V2-TOOL-edit-rename-claim-of-callers` [30], `V2-TOOL-edit-replace-body-postconditions-witness-only` [17], `V2-TOOL-edit-replace-performs-postcondition-effects` [17], `V2-TOOL-edit-project-effects-insert` [17], `V2-TOOL-edit-project-dependency-insert-captured` [17], `V2-TOOL-edit-project-root-added-captured` [17], `V2-TOOL-edit-insert-file-directory-collision` [17], `V2-TOOL-edit-insert-case-untouched-match-incomplete` [17], `ATK-edit-report-recomputed` [17] | identities are compared by spelling, a report field is copied from the operation, or the staged check is scoped to the touched modules |
| I12 | An approval names what it approved and is stale when a pinned file, the entry's claim, a binding, the selection, or the toolchain changes; the pinned set is decided by source kind from the records the snapshot read, never from a list and never including an approval or the toolchain record | `approval::pinned` and `approval::state` at every command that takes a snapshot, and `admit_test_run` on the path every test run takes | the digests are recomputed from the snapshot's bytes, never read from a cache; every envelope states each approval's state and first cause as a fact | `V2-GRANT-approval-current` [14], `V2-GRANT-approval-stale-test` [14], `V2-GRANT-approval-stale-helper` [14], `V2-GRANT-approval-stale-project-file` [14], `V2-GRANT-approval-stale-dependency` [14], `V2-GRANT-approval-stale-claim` [14], `V2-GRANT-approval-stale-selection` [14], `V2-GRANT-approval-stale-toolchain` [14], `V2-GRANT-approval-unapproved-binding` [14], `V2-GRANT-approval-pinned-set-by-kind` [14], `ATK-approval-lock-pinned-when-read` [14], `ATK-approval-pinned-set-first-renewal-two-targets` [14], `V2-RUNTIME-run-stale-approval-refused` [14] | a command takes a snapshot without stating its approvals, or the pinned set is built from a list of paths |
| I13 | An approval refuses nothing by itself; a pin does: without `--expect-approval` a stale approval is a stated fact and never a diagnostic, an edit that voids an approval is applied and its plan and result name the approval and the cause; with it, a missing, replaced, or stale approval refuses the command before anything else, and an edit whose result would void the pinned approval is refused with nothing written | `approval::voided` on the staged snapshot fills `voids`; `approval::pin::admit` before anything, `admit_result` at the commit point | a `check` after an unpinned applied edit states as stale exactly the approvals `voids` named and raises no diagnostic; the pinned refusal leaves every byte unchanged | `V2-TOOL-edit-replace-test-voids-approval` [17], `V2-TOOL-edit-replace-under-approval-no-void` [17], `V2-TOOL-edit-rename-into-tests-voids` [30], `ATK-edit-apply-unpinned-approval-voided` [19], `ATK-edit-apply-pinned-approval-denied` [19], `ATK-edit-apply-stale-approval-stated` [19], `ATK-fmt-write-pinned-denied` [19], `ATK-fmt-write-unpinned-voids` [19], `ATK-approval-state-stated` [14] | `voids` is computed from the plan's paths instead of admission over the staged snapshot, the pin is checked after a move, or a stale approval becomes a diagnostic without a pin |
| I14 | A tool grants no authority and an observation restores none: `approve` acquires nothing, a query's authority projection is data, an approval document is data | `present` reads the `BindingPlan` and never calls `admit` or `start`; `query::effects` builds projections from recipes; the approval decoder yields a record | no `Context` is constructed outside `run` and the test runner, which the M2 architecture tests already pin | `ATK-approve-no-acquisition` [18], `ATK-query-authority-is-data` [21], `ATK-approval-no-signature-is-data` [14] | a presentation constructs a broker |
| I15 | Evaluation runs no procedure or plan, makes no grant, and uses no ambient authority: the subject is a `fn`, the interpreter has no host context, each call runs against a fresh snapshot | `eval`: the subject's kind is `@fn`; `vibra_interp::evaluate` with no `HostContext`, as compile-time evaluation runs | the ambient-reads architecture test already allows host APIs under `vibra-host/src/system/` only | `V2-TOOL-eval-proc-subject-invalid` [15], `V2-TOOL-eval-plan-built-not-run` [15], `ATK-eval-no-host-context` [15], `V2-TOOL-eval-fresh-snapshot` [15] | a subject with a `proc` kind passes the kind check |
| I16 | Every evaluation and every test item ends within a stated work and memory limit with an incomplete outcome, never a program value; an operation of the test world is charged deterministically | `eval` under 10,000,000 reductions and the default memory budget; the test runner's per-item reduction budget ([Q27](spec-questions.md#q27-a-work-limit-for-a-test-item)), passed to the interpreter's test entry | `limits.reached` names each limit; the other items of a suite keep their results; the suite's verdict follows the chapter's precedence | `V2-TOOL-eval-reductions-limit` [15], `V2-TOOL-eval-memory-exhausted` [15], `V2-PROJECT-test-reductions-limit` [22], `V2-PROJECT-test-reductions-other-items-run` [22], `V2-PROJECT-test-world-operations-charged` [22] | a limit is checked after the work, or the test entry is built with no bound |
| I17 | Every command's output is bounded: when the bound is reached the command emits the frozen exhausted envelope, a valid document that fits by construction and states what was committed, never truncated JSON | `render::emit` writes into a counting sink and, at the bound, emits `Envelope::exhausted()` ([Q28](spec-questions.md#q28-the-output-limit-of-every-command)) | every exhausted payload is a fixed-size document; a host test validates each command's | `ATK-output-bound-oversized-scalar` [02], `ATK-output-bound-oversized-item` [02], `ATK-output-bound-applied-edit` [19], `V2-TOOL-query-index-bounded` [33] | an exhausted payload carries a field that grows with the input |
| I18 | A structural fact never implies the source checked; each semantic field is `exact`, `recovered`, or `unavailable` on its own, established by the layer that decides it; a complete fact stays `exact` beside an unrelated broken module; a rejected body shows no exact rows | `check::facts` records a status per field; `finish_body` finalizes effects after the verdict; `query::semantic` projects them | a position inside recovery, a node with mixed statuses, and a position in a sound module of a broken workspace are rows | `V2-TOOL-query-position-in-recovery` [10], `V2-TOOL-query-semantic-beside-broken-module` [16], `V2-TOOL-query-mixed-status-node` [16], `V2-TOOL-query-rejected-body-no-rows` [21] | a node carries one status for every field, or an effect fact is recorded before the body's verdict |
| I19 | A position offset is on a character boundary, at most the end of the file; the smallest containing node wins, a zero-width recovery node first, the deepest then source order | `vibra-syntax::position` | the structural record's `span` contains the offset, or equals it at the end | `V2-TOOL-query-position-boundary` [10], `V2-TOOL-query-position-end-of-file` [10], `V2-TOOL-query-position-inside-scalar` [10], `V2-TOOL-query-position-past-end` [10] | the search uses closed spans |
| I20 | A target's authority is presented from the project file alone: every rule of every policy, every limit, every startup read, and the two design limits, and nothing a run would learn | `present` over the `BindingPlan` and the normalized policies | the presentation's recipe identities equal those of the startup record of a run of the same project | `ATK-approve-presents-every-rule` [18], `ATK-approve-design-limits-shown` [18], `ATK-approve-from-project-alone` [18] | the presentation reads the environment |
| I21 | A changed binding under an approval is `@grant.invalidBinding` at the recipe, once; every other voiding is `@project.staleApproval` once; one fault is reported once | `approval::admit` in the order of [Q9](spec-questions.md#q9-the-code-of-a-void-approval) | the corpus rows of each voiding have exactly one error | `V2-GRANT-approval-unapproved-binding` [14], `V2-GRANT-approval-one-fault` [14] | both checks run on one fault |
| I22 | Every machine output validates against its schema, on the denied, stale, malformed, pending, and exhausted paths included | `Envelope::to_validated_json` before anything is written | a host test drives every command through every ending and validates each envelope | `ATK-schema-every-ending` [44] | a payload is rendered outside the envelope |
| I23 | Every new persistent document decodes its example and round-trips to its canonical bytes, and the hash vectors of 05 hold over their placeholder records | the decoders of `@approval.v2`, `@index.v2`, `@editJournal.v2`, the plan schema; the framing tests of the two vectors | the `spec_examples` test of `vibra-conformance` reads the chapter examples | `V2-GRANT-approval-round-trip` [14], `V2-TOOL-index-round-trip` [33], `V2-TOOL-edit-plan-schema` [11], `ATK-journal-round-trip` [19], `ATK-witness-vector-framing` [13] | a field is written out of schema order |
| I24 | The references equal the implementation: every document `reference` prints is computed from the reader's tables, the registry, the inventory, and the schemas at the call, nothing generated is committed, and every checked example gives its registered verdict | `vibra-cli::reference` reads the tables; the examples are embedded data with a registered verdict each | a host test runs every example through the engine; another checks that the one committed README names exactly the kinds the command accepts | `ATK-reference-example-verdicts` [36], `ATK-reference-card-lists-from-data` [36], `ATK-reference-readme-kinds` [35] | a list of the card is typed by hand, or a generated file is committed |
| I25 | The repair scenario's evidence is registered before it is gathered: the seed is sealed, the runner sees machine-mode CLI only through a wrapper that admits every ruled edit operation by shape, the pass rule grades the loop and what the run changed (from the tool's reports and from the grader's own comparison of the whole tree) into one of three registered outcomes, and the controls are frozen first, each negative the same edit as its positive twin with one condition changed | the registration of step 39, the wrapper and controls of step 40 | the record of step 43 names the freeze commit and every command the runner issued, and compares the whole tree with the frozen baseline | `ATK-repair-wrapper-refuses-other-commands` [40], `ATK-repair-wrapper-admits-every-operation` [40], `ATK-repair-wrapper-pins-approval` [40], `ATK-repair-seed-sealed` [41], `ATK-repair-control-unrelated-edit` [40] | a choice is made after a result is seen, the grade reads the end state alone, or a collateral edit is not graded |
| I26 | An approval is checked against a pin the writer of the tree cannot reach: every envelope states the approvals it found, and with `--expect-approval D` one function decides, before the command does anything and again at a writer's commit point, that `D` exists, is current for the pre-state, is the approval of the command's target or in force for its own, and stays current in a writer's result; an empty voiding list is never admission; a renewal never runs under the pin it would replace | `approval::pin::{admit, admit_result}` and `admit_test_run` under the command line's `Expectations` ([Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)) | the repair wrapper supplies the pinned identity on every command; the grader compares the approval's bytes with the baseline | `ATK-approval-expected-current` [14], `ATK-approval-expected-missing` [14], `ATK-approval-expected-replaced` [14], `ATK-approval-expected-absent-without-option` [14], `ATK-approval-envelope-names-identity` [14], `ATK-pin-run-target-mismatch` [14], `ATK-pin-empty-voids-not-admission` [14], `ATK-edit-apply-pin-missing-refused` [19], `ATK-edit-apply-pin-stale-refused` [19], `ATK-approve-write-pinned-renewal-refused` [20], `ATK-repair-wrapper-pins-approval` [40] | a command path checks the snapshot without the expectations, or a writer checks identity equality and not currency |
| I27 | A test result says which approval it ran under and whether its selection equals, covers, or is a part of the approved selection, so a narrower rerun is never mistaken for the acceptance run; a selected and a whole-suite run are both admitted under approvals | `admit_test_run` on the `check_selection` path | the `test` payload's `approvals`; the repair grader reads the relation of the final rerun | `ATK-test-selection-equal` [14], `ATK-test-selection-covers` [14], `ATK-test-selection-part` [14], `ATK-test-selection-other` [14], `ATK-test-selected-run-admitted` [14], `ATK-test-whole-suite-admitted` [14] | a test run reaches the runner without the hook |
| I28 | Every edit is well-formed by construction: new text is parsed as exactly the kind of node its slot holds and must be consumed whole; the node is placed in the document's tree, the tree is printed by the formatter, and the printed document parsed again holds the node at the slot and every other slot as it was; no text is spliced into text, and no plan produces a document the reader rejects; a fragment error is a syntax rejection of the operation, distinct from a checker rejection of the result; an ill-formed operand is invalid input with nothing staged | `vibra-syntax::slot::{parse, compose, same_shape}`; `slot::resolve`; `edit::plan` | a plan is writable only after the reparse check; a body ending in a line comment and a `use` inserted under a leading comment keep their shape; a text with a trailing token, an unterminated literal, a section where a statement belongs, or two declarations is a syntax rejection with `plan: null` | `V2-TOOL-edit-replace-text-closes-early-syntax` [17], `V2-TOOL-edit-replace-text-is-section-syntax` [17], `V2-TOOL-edit-replace-text-two-declarations-syntax` [17], `V2-TOOL-edit-replace-text-unterminated-string-syntax` [17], `V2-TOOL-edit-replace-body-line-comment-shape` [17], `V2-TOOL-edit-insert-use-under-comment-shape` [17], `V2-TOOL-edit-remove-returns-invalid` [17], `ATK-edit-slot-parse-consumes-all` [17], `ATK-edit-slot-places-section` [17], `ATK-edit-compose-no-splice` [17] | text is spliced into the document, or the printed document is not parsed again |
| I29 | The scoped adapter gives the same guarantees on Linux and macOS as on Windows wherever the platform can (no link followed, the real name checked, exclusive creation, replacement by one rename, the hard-link limit, no mount crossing, no remote volume, a lock that dies with its holder) and refuses as `Unsupported` where it cannot; a cross-device move, a destination that is a directory, and an occupied name on exclusive create are refused with no fallback; a real name or a mount identity that cannot be established fails closed; every known difference is the one the platform table records, the check-then-act window of `renameat` and `unlinkat` included | `vibra-fs-scope::posix`, the same surface as `windows`, every call through the `sys::Calls` seam | the publish rows and M2's `ATK-fs-*` and `ATK-run-*` rows run on the three platforms in the pull request's checks, each asserting its platform's recorded outcome; the scripted seam drives every refusal branch on every platform | `ATK-posix-no-follow` [06], `ATK-posix-real-name` [06], `ATK-posix-exclusive-create` [06], `ATK-posix-rename-replaces` [06], `ATK-posix-hard-link-refused` [06], `ATK-posix-mount-crossing-refused` [06], `ATK-posix-remote-volume-refused` [06], `ATK-posix-directory-leaf-admitted` [06], `ATK-posix-cross-device-refused` [06], `ATK-posix-rename-target-not-a-file` [06], `ATK-posix-swapped-source-detected` [06], `ATK-posix-swapped-destination-detected` [06], `ATK-posix-uncertain-name-fails-closed` [06], `ATK-posix-independent-scan` [06], `ATK-posix-lock-dies-with-process` [06], `ATK-posix-seam-every-branch` [06] | a POSIX call is given a path instead of a descriptor and a name, or a branch is reachable only on a prepared volume |
| I30 | Recovery trusts nothing it can derive: a reserved name is derived from its destination and never read from the journal, paths are unique and never a reserved name, the state of each move is decided from the tree by the exact create, replace, and delete rules before anything moves, a move already done is left alone, a journal that fits no state is refused with nothing changed, the destination rule of the transaction's kind is applied, the pin is admitted on the completed tree first, and the revision reported is computed from the tree after the last move, beside the one the journal predicted | `edit::recover` under the exclusive hold | the recovered tree's revision is captured, not copied; a journal altered by hand is refused; a journal forged consistently is completed and reported exactly | `ATK-recover-completes-moves` [19], `ATK-recover-done-move-skipped` [19], `ATK-recover-mismatched-digest-refused` [19], `ATK-recover-foreign-destination-refused` [19], `ATK-recover-reserved-name-derived` [19], `ATK-recover-duplicate-path-refused` [19], `ATK-recover-computed-revision` [19], `ATK-recover-forged-consistent-journal` [19], `ATK-recover-pinned-refused` [19], `ATK-recover-failed-move-reported` [19], `ATK-recover-busy` [19], `ATK-approve-write-interrupted-recovered` [20] | a move is performed before every move is verified, or a field of the journal is returned as a fact |
| I31 | Every workspace-reading command, syntax-only `fmt` included, reads either the tree before a publication or the tree after it, for publications made by vibra, in the package it was invoked on and in every local package it reads: a reader holds a shared lock on each package's coordination file from before its `project.vibon` is read until its last input is read, a writer holds an exclusive lock on every package it moves a file in from before its commit validation until its journal is gone, the lock is the operating system's and dies with its holder, and a reader that started with no coordination file discards its capture when the file has appeared | `edit::coordination::{hold_shared, hold_exclusive}` in `snapshot.rs` and `edit::apply` | a reader suspended across an entire commit, a writer that starts during a capture, a command invoked on a dependency's own directory while the parent publishes into it, and a holder that is killed are host tests; no command asks a person to remove a lock | `ATK-coordination-reader-holds-across-capture` [19], `ATK-coordination-writer-blocked-by-reader` [19], `ATK-coordination-reader-blocked-by-writer-busy` [19], `ATK-coordination-first-write-race` [19], `ATK-coordination-dependency-root` [19], `ATK-coordination-dies-with-process` [19], `ATK-coordination-fmt-syntax-only-holds` [19], `ATK-posix-lock-dies-with-process` [06], `ATK-publish-lock-shared-exclusive` [05] | a package is read before its hold is taken, a writer moves a file in a package it does not hold, or a lock outlives its process |
| I32 | No write is committed whose report cannot be returned: the applied result is rendered into the bounded sink before the commit point, and when it does not fit nothing is written and the outcome is the output limit's refusal naming the bound; the applied result carries the full report; a preview before a write is not required | `render::fits` before `edit::apply`'s hold; `edit::apply` returns the plan it validated | a hook that inflates the report leaves every byte unchanged; a direct write carries the same report a preview would | `ATK-output-bound-applied-edit` [19], `ATK-edit-apply-direct-write-carries-report` [19], `ATK-edit-apply-same-revision-different-operations` [19] | the report is rendered after the commit |
| I33 | The conformance projection is total on the tool's JSON domain and refuses outside it: an object's keys are ordered canonically, a number is an integer within the safe range and is mapped by its value, and any other number is refused | `vibra-conformance::projection` ([Q60](spec-questions.md#q60-the-domain-of-the-vibon-projection)) | two serializations with reordered keys project equal; the boundary numbers project as stated; a fraction, an exponent, or a number beyond the range is refused | `ATK-projection-reordered-keys` [02], `ATK-projection-boundary-numbers` [02], `ATK-projection-out-of-domain-refused` [02] | a key order or a spelling reaches the projected value |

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
  because it is the identity of the snapshot, not of a meaning. Soundness
  needs the witness to determine meaning, and meaning is not determined by
  a body's text and the *set* of what it depends on: swap the local names
  of two imports of functions with one signature and a caller's text and
  dependency set are unchanged while its meaning is not. So the witness
  records, per use, which name token binds to which identity and which
  choice the checker made at which site ([Q57](spec-questions.md#q57-the-witness-records-each-use));
  with that, equal witness implies equal resolved program, which is the
  soundness the identity promises.
- **Tree edit scripts and structure editing (I28, I11).** Insertion,
  deletion, and replacement of subtrees are complete for ordered labelled
  trees, so the three written operations over slots reach any program from
  any other; parsing new text as the slot's kind, consuming it whole,
  placing the node in the tree, printing, and parsing the print again keeps
  every edit state reader-accepted, because the formatter's print of a tree
  parses back to that tree (idempotence and meaning preservation, chapter
  01), and a shape check by reparse turns that property into a test of every
  plan. A subject is a path in a tree whose children are keyed, unambiguous
  exactly when key to child is a partial function at every node, which is
  what makes one separator enough ([Q48](spec-questions.md#q48-the-slot-subject-grammar)).
  What the type of an operation does not promise, the report states: an
  edit calculus gives meaning to every edit state, well typed or not, and
  the honesty of the tool is that the record of a change is computed, never
  described.
- **Optimistic concurrency with validation at commit (I7).** A writer
  states the version it read (`--expect-revision`, the plan's document
  revisions, each edit's fingerprint); at the commit point it takes its
  exclusive holds, captures the workspace again, and compares the whole
  read set, the paths it found absent included, which the single workspace
  revision and the consulted set decide in two comparisons; a mismatch
  aborts without writing. The exclusive hold serializes the commit points
  of every vibra writer in a package, so of two writers planned from one
  revision exactly one commits and the other is stale. An editor or another
  tool is outside the hold; against those the window is the interval
  between the second capture and the last move, and the result names the
  revision it validated.
- **The readers-writers problem (I31).** Readers may overlap readers; a
  writer overlaps nothing. The operating system's file lock is a
  reader-writer lock that the kernel releases when its holder dies, so it
  cannot go stale and needs no owner, no takeover protocol, and no person.
  Non-blocking acquisition with a bound turns waiting into a typed outcome
  (`@project.busy`) instead of a deadlock, and taking the exclusive locks in
  path order gives writers a total order. The first-write race is closed by
  monotonicity: the coordination file, once created, is never removed, so
  "absent at the end of my read" implies "no writer reached a move during
  my read".
- **Write-ahead journal and roll forward (I8, I30).** Every new content is
  durable under a reserved name before the journal exists, the journal is
  durable, complete or absent, before the first move, and every move and
  its directory are durable before the next, so the journal is a complete
  redo record: a crash before it leaves every destination's old bytes, a
  crash after it leaves moves that can be redone, each idempotent because a
  move is a rename of a whole file or a removal, verified by the digests
  the journal recorded. "All or none" is a property of names, not of bytes:
  the destination's name refers to the old document until one rename makes
  it refer to the new one. Isolation from other vibra commands is given by
  the coordination locks; isolation from other programs is not given, and
  the record says so. Recovery trusts nothing it can derive: it derives
  names, decides states from the tree, and computes the revision it
  reports, because the journal lies inside the tree whoever writes it also
  controls.
- **Confinement to the opened object (I9, I10, I29).** The same rule the
  drivers of M2 follow: authority is a held directory handle or descriptor,
  a request is resolved one real name at a time from it, and nothing is
  reopened by path. The destination is decided from the recaptured
  snapshot's own unit list, so a plan's path never names what the publisher
  writes. On POSIX the same rule is `openat` with `O_NOFOLLOW` from a held
  descriptor, the real name read back from the parent's entries, and
  `renameat` and `unlinkat` relative to the held parent; what POSIX does
  not give is an operation on the object that was checked, which the
  platform table records and the read-back digest detects.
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
- **Writers outside the hold.** An editor or another tool that changes a
  file between the second capture and the last move is not detected, except
  where the read-back digest of a move sees it.
- **A process killed after the commit and before its output is read.** The
  tree is then the applied one and the caller has no report; `check` and
  version control show what was applied. No protocol closes this, and the
  record says so ([Q58](spec-questions.md#q58-no-write-without-its-report)).
- **A helper in one of the project's own targets.** Code under repair is
  exactly the modules of the project's own targets, so a helper that lives
  there is not protected by an approval even when a test imports it;
  evidence belongs in `@tests` or in a dependency
  ([Q7](spec-questions.md#q7-the-approval-document-and-who-writes-it)).
  The `approve` presentation and the exit record say so.
- **What a running program writes.** The pin on `run` admits the snapshot
  the run starts from; a program whose grants reach the workspace can
  change pinned bytes through its ordinary effects, which is the program's
  authority, presented at approval
  ([Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)).
- **The POSIX by-name window.** `renameat` and `unlinkat` act on a name; a
  substitution between the check and the call is detected by the read-back
  digest and reported, not prevented (**Platform differences**).
- **Wall-clock time.** No service has a time limit
  ([Q29](spec-questions.md#q29-a-time-limit)).

## 3. The edit path on real files

**The preview.** A plan is computed against the capture's revision. Every
subject is resolved to a slot by the one resolver of
[Q48](spec-questions.md#q48-the-slot-subject-grammar): the document, the
span the node occupies (empty for an absent optional section, for the end
of a container, or for a module whose file does not exist), and the kind
of node the slot holds. Every text is parsed as that kind by
`vibra_syntax::slot::parse`, consuming the whole text; a parse fault, an
unterminated string or doc string, or a token after the node is a syntax
rejection of the operation, `@command.diagnostics` with the syntax
diagnostics located in the text and `plan: null`, and nothing is staged
([Q1](spec-questions.md#q1-how-an-agent-changes-code)). The parsed node is
placed in the document's tree by `slot::compose`, never spliced into its
text; the formatter prints the composed tree; the printed document is
parsed again and `slot::same_shape` requires that the edited slot holds
the node and every other slot the node it held before. A plan is writable
only after that check. The property behind it is the formatter's: printing
a tree and parsing the print gives the tree back (the formatter is
idempotent and preserves meaning, chapter 01), so a fragment that would
change shape under splicing (a body ending in a line comment, a `use`
inserted under a leading comment) keeps its shape under composition.

The composed documents are laid over the capture's file tree as a
**staged tree**: the base tree with the plan's additions, replacements, and
removals, a copy-on-write overlay that implements the one `FileTree` the
capture reads through
([Q45](spec-questions.md#q45-writing-a-plan-the-checker-rejects)). The
proposed snapshot is captured through it by the same discovery, layout
rules, and checks as a real workspace: a project edit that adds a target
root or a dependency brings the new unit's modules into the capture; a
module written beside a directory of its name is
`@module.fileDirectoryCollision`; a removed module is absent; a new module
is found. The whole staged workspace is checked, so a diagnostic the change
causes in an untouched module (a `match` made incomplete by a case the plan
inserts, a caller of a removed declaration) is in `resultingDiagnostics`.
The plan builder then recomputes every identity, every row, every
admission ceiling, every approval's state, and every per-use fact of the
local units on the staged snapshot, and writes the plan: `operations` as
written; `documents` with each file's change and exact-byte revision;
`edits` sorted by path and span, each with its `syntaxIdentity` and
`fingerprint`; `resultingDiagnostics`; `postconditions`; `voids`. The
staged capture records every path it consulted and whether it found it,
which the commit point validates again. When a project edit prevents a
complete staged capture (the new project file does not decode, or its roots
overlap), the plan carries the capture's diagnostics as
`resultingDiagnostics`, `postconditions` and `voids` are empty with
`complete: false`, and under a pin the write is refused as
`@tool.actionDenied` related to the capture fault, since the tool cannot
show that the pin would hold. Two operations whose slots nest or overlap,
and a subject that selects several candidates with no ordinal to settle it,
are `@tool.invalidPlan` and never reach the publisher; a plan with
resulting errors does, with `--write`, and its result says so.

**Coordination.** Every local package (the root project and each `@path`
dependency beneath the root) has one coordination file, `.vibra-lock`,
beside its `project.vibon`
([Q56](spec-questions.md#q56-the-coordination-file)). A writer creates it
when absent and never removes it: once it exists it is permanent, as a
dependency lock is. Its presence means nothing; the operating system's lock
on it means everything: `LockFileEx` on one byte of the open handle on
Windows, `flock(2)` on Linux and macOS, shared or exclusive, released when
the handle closes or the process dies. This is the readers-writers
problem, and the lock is the operating system's reader-writer lock:

- A capture holds a **shared** lock on the coordination file of every
  package it reads, taken before that package's `project.vibon` is read
  and released after its last input is read; the root package first, then
  each `@path` dependency as the root's project file names it. A command
  that only reads holds nothing after its capture.
- A publication holds an **exclusive** lock on the coordination file of
  every package it moves a file in, taken in path order, from before its
  commit validation (the second capture runs under the exclusive hold and
  takes no shared lock of its own) until its journal is gone.
- Neither waits long: an acquisition is tried without blocking
  (`LOCKFILE_FAIL_IMMEDIATELY`, `LOCK_NB`) up to twenty times at intervals
  of 100 ms, two seconds in all, and then the command answers
  `@project.busy` (`@command.operationalFailure`, status `unknown`,
  `workspaceRevision: null` for a reader, `applied: false` for a writer,
  nothing changed), a typed outcome the caller retries; it never says the
  workspace is broken, because it is not.
- A reader that finds no coordination file for a package takes no lock for
  it and creates nothing. After its last read it looks once more: if the
  file has appeared, a writer has started in the interval, and the reader
  discards its capture and begins again (now taking the shared lock). This
  closes the first-write race: a writer creates the file before it takes
  its exclusive lock and before it moves anything, and the file is never
  removed, so a reader that finds no file at its end overlapped no writer
  that reached a move, and a reader that finds one may have, and retries.
  Three retries exhaust into `@project.busy`.
- A command invoked on a `@path` dependency's own directory coordinates
  through that package's file; a publication in the parent that moves a
  file in the dependency holds the dependency's file exclusively. So the
  invariant holds for both: **every workspace-reading command, syntax-only
  `fmt` included, reads either the tree before a publication or the tree
  after it**, for publications made by vibra, in the package it was
  invoked on and in every local package it reads (invariant I31).
- Because the lock dies with its holder, no lock is ever stale and nothing
  asks a person to remove one. A journal left by a dead writer is the only
  durable sign of an interrupted publication.
- Reading commands still write nothing: taking a lock on an existing file
  is not a write, and they create no file (invariant I6). The coordination
  file is an artifact the tool leaves in a package, one line of a
  `.gitignore`; Q56 puts it to Hannah with the alternative.

**The commit point.** A write validates the whole read set, not only the
written documents. Before any hold is taken the applied result is rendered
into the bounded sink of [Q28](spec-questions.md#q28-the-output-limit-of-every-command):
when the full report does not fit `outputBytes`, nothing is written and the
outcome is the exhausted envelope with `applied: false`
([Q58](spec-questions.md#q58-no-write-without-its-report)). The publisher
then: refuses when a journal is pending (`@project.pendingPublication`,
before any file is read); creates the coordination file of every package
the plan moves a file in when absent and takes the exclusive locks in path
order, `@project.busy` when one is not granted within the bound; captures
the workspace again under the hold; refuses as `@tool.stalePlan` unless the
second capture's workspace revision equals the plan's and the set of paths
it consulted, the absent ones included, equals the staged capture's;
preflights every destination (`ScopedParent::preflight`: a directory or a
link in its place, a second hard link, another device or mount, the
read-only attribute on Windows) and refuses as `@module.ioError` or
`@project.ioError` at the destination with the cause; opens every
destination and checks its bytes against the plan's document revision and
each edit's fingerprint; admits the pin again on the second capture
(`approval::pin::admit`) and on the staged result (`admit_result`),
refusing as `@project.staleApproval` or `@tool.actionDenied`; and only then
publishes. The hold governs every vibra writer: `fmt --write`, every
`edit … --write`, `lint --write`, `approve --write`, and `edit recover
--write`. It cannot govern an editor, a version-control checkout, or
another tool; against those the window is the interval between the second
capture and the last move, and the result names the revision it validated:
the plan's `workspaceRevision`, which `resultingRevision` follows.

**The publication**, in this order, every step through the held root one
real name at a time, and every step durable before the next:

1. Every directory a created module or a created `approvals/` needs is
   created, exclusively, outermost first, and its parent directory is
   flushed. A directory is not a document: its creation changes no
   snapshot, and a crash that leaves one empty changes what no command
   reads ([Q52](spec-questions.md#q52-directories-a-plan-creates)).
2. For every destination with new content, the reserved file
   `.<leaf>.vibra-publish`, derived from the destination's leaf, is created
   exclusively in the destination's directory, written, and flushed, and
   the directory is flushed. A leftover reserved file from an earlier crash
   answers `alreadyExists`; the writer removes it through the held directory
   (staging before a journal is disposable: its bytes are partial by
   construction and no name of a document refers to them) and creates it
   once more.
3. The journal is written and flushed under its own reserved name at the
   root, `..vibra-journal.vibon.vibra-publish`, renamed to
   `.vibra-journal.vibon`, and the root directory is flushed. The journal is
   therefore visible complete or not at all. It holds the transaction's kind
   (`@source`, or `@approval` with its target), the plan's
   `workspaceRevision`, the `predictedRevision` the plan computed, and one
   move per destination, `{path, kind, before, after}`, `kind` one of
   `@replace`, `@create`, `@remove`, `before` the digest of the
   destination's current bytes (absent for a create), `after` the digest of
   the reserved file's bytes (absent for a remove). Paths are unique and
   sorted; no reserved name is stored, since it is derived.
4. The moves run in path order: the reserved file is renamed over the
   destination relative to the held directory with replace and POSIX
   semantics, or the destination is removed; after each move the
   destination's bytes are read back through the handle and their digest
   compared with `after` (section **Platform differences** says what this
   detects); each directory is flushed after its moves.
5. The journal is removed and the root directory flushed; then the holds are
   released. `applied` is reported `true` only after the journal is gone;
   `resultingRevision` is the revision of the tree the moves produced,
   which the plan computed in advance and the journal recorded.

A move that fails after the journal exists (a cause the preflight could not
see: a volume that went read-only, a process holding the destination with
sharing denied) leaves the journal pending; the command is
`@command.operationalFailure` with `@project.pendingPublication` related to
the move's path and the system's reason, `applied: false`; `edit recover`
reports the move and its reason and changes nothing further; a person fixes
the cause and runs recovery again.

**Recovery.** No vibra command reads through a pending journal: every
capture probes for it first and, finding one, takes no snapshot. `edit
recover` ([Q47](spec-questions.md#q47-the-recovery-command)) is the one
command that acts on it. Whoever can write the journal can write the tree,
so the journal is not an authority boundary (the threat model of **The
principle**); recovery therefore trusts nothing it can derive and verifies
everything it reports:

- The reserved name of each move is derived from its destination, never
  read; a journal whose paths are not unique, or that names a reserved
  name, `dep/`, the lock, `..`, or a path outside the transaction's
  destination rule, is refused as `@data.invalidValue` at that move with
  nothing changed.
- The state of each move is decided from the tree by exact rules. For
  `@create`: destination absent and the reserved file present with the
  `after` digest is pending; destination present with `after` and no
  reserved file is done. For `@replace`: destination with `before` and the
  reserved file with `after` is pending; destination with `after` and no
  reserved file is done. For `@remove`: destination with `before` is
  pending; destination absent is done. Any other state is refused at that
  move with nothing changed, which is honest about the one case the
  platform assumption does not cover.
- The destination rule is the transaction's: a `@source` journal's moves
  must each be a module under a root of a local unit as the project files
  on disk declare them (a project file being replaced counts by its
  reserved bytes when their digest is `after`), a local package's project
  file, or a syntax-only file of the workspace; an `@approval` journal has
  exactly one move, `approvals/<target>.vibon` for a target of the root
  project file. Recovery never writes where the publisher could not.
- With `--expect-approval D`, the pin is admitted on the completed tree
  before any move: the tree with every pending move's reserved bytes laid
  over it is captured through the staged tree, and `D` must be current
  there, else `@project.staleApproval` (missing or replaced) or
  `@tool.actionDenied` (completion would void it), with nothing moved.
  `--expect-revision` on recovery must equal the journal's `revision`, the
  pre-state it continues, else `@tool.stalePlan`.
- Without `--write` the command returns the journal as a plan: `operations:
  [{kind: @recover transaction: … predictedRevision: …}]`, `documents` one
  per move with `change`, the digests, and the move's state, `applied:
  false`. With `--write` it takes the exclusive holds of every package the
  moves touch, verifies as above, completes the pending moves in path order
  with the same per-move read-back and directory flush, captures the tree
  after the last move and computes its revision, removes the journal,
  flushes the root, releases, and answers `applied: true` with
  `resultingRevision` the computed revision. When that differs from the
  journal's `predictedRevision` (an untouched file changed while the
  journal was pending), the two fields differ visibly and the human format
  says so; recovery never returns the journal's own claim as the fact.
- A move that fails during recovery leaves the journal pending, is reported
  with its reason, and nothing further changes; a second crash during
  recovery leaves a journal the next recovery completes, since replay
  follows the same durable order.

**The crash table.** One row per interruption, what each later command
sees, and the row that tests it:

| Interrupted | A later `check` sees | A later `edit recover --write` does | Row |
| --- | --- | --- | --- |
| after the hold, before or between reserved files | the old tree; the hold died with the process; leftover reserved files are removed by the next writer | nothing pending: `plan: null` | `ATK-journal-crash-before-journal-nothing-changed` [19] |
| after every reserved file, before the journal's reserved file | the same | the same | `ATK-journal-crash-before-journal-nothing-changed` [19] |
| during the journal's write or flush, under its reserved name | the old tree; the reserved journal is removed by the next writer | nothing pending | `ATK-journal-crash-during-journal-write` [19] |
| after the journal's rename, before the first move | `@project.pendingPublication`, no snapshot | completes every move | `ATK-journal-crash-after-journal-before-moves` [19] |
| between two moves | pending | completes the rest, skips the done | `ATK-journal-crash-after-first-move-rolled-forward` [19], `ATK-recover-done-move-skipped` [19] |
| after the last move, before the journal's removal | pending | verifies every move done, removes the journal | `ATK-journal-crash-after-last-move` [19] |
| after the journal's removal, before the root flush or the release | the new tree; the hold died with the process | nothing pending | `ATK-journal-crash-after-journal-removed` [19] |
| a one-document replacement, after its move | pending | removes the journal | `ATK-journal-one-document-crash` [19] |
| a delete-only plan, after the first removal | pending | removes the rest | `ATK-journal-delete-only-crash` [19] |
| a created directory, before the reserved file | the old tree and an empty directory | nothing pending | `ATK-journal-created-directory-stays` [19] |
| an `approve --write`, after the journal, before its move | pending | completes the approval's move, derived from the target | `ATK-approve-write-interrupted-recovered` [20] |
| a second crash during recovery | pending | completes the rest | `ATK-recover-second-crash` [19] |
| a move that fails permanently after the journal (a read-only destination made so after the preflight) | pending | reports the move and its reason, changes nothing further; completes after the cause is fixed | `ATK-publish-permanent-failure-after-journal` [19], `ATK-recover-failed-move-reported` [19] |

**The contract, in three parts, kept apart.**

1. **By construction.** A destination's name never refers to a partial
   document: partial bytes exist only under reserved names, and a rename is
   the only step that changes what a destination's name refers to. The
   journal's name never refers to a partial record. No destination changes
   before the journal exists; after it exists, every remaining change is
   recorded and redoable. `applied` is reported `true` only after the
   journal is gone. The lock is the operating system's and ends with the
   handle or the process.
2. **What the platforms document**, each sentence quoted from its page.
   Windows: `FILE_RENAME_INFO.RootDirectory` is "a handle for the root
   directory under which the file will reside after it is renamed";
   `FILE_RENAME_POSIX_SEMANTICS` with `FILE_RENAME_REPLACE_IF_EXISTS`
   allows "replacing a file even if there are existing handles to it.
   Existing handles to the replaced file continue to be valid for operations
   such as read and write. Any subsequent opens of the target name will open
   the renamed file, not the replaced file"; `LockFileEx` with
   `LOCKFILE_EXCLUSIVE_LOCK` "requests an exclusive lock. Otherwise, it
   requests a shared lock", with `LOCKFILE_FAIL_IMMEDIATELY` "returns
   immediately if it is unable to acquire the requested lock", "Locking a
   portion of a file for exclusive access denies all other processes both
   read and write access to the specified region of the file", and "If a
   process terminates with a portion of a file locked or closes a file that
   has outstanding locks, the locks are unlocked by the operating system";
   no page calls any replacement by rename atomic, and `FlushFileBuffers`
   says nothing about a directory handle or metadata. Linux: `rename(2)`:
   "If newpath already exists, it will be atomically replaced, so that there
   is no point at which another process attempting to access newpath will
   find it missing", `EXDEV` when "oldpath and newpath are not on the same
   mounted filesystem", `EISDIR` when "newpath is an existing directory, but
   oldpath is not a directory"; `renameat(2)`: a relative `oldpath` "is
   interpreted relative to the directory referred to by the file descriptor
   olddirfd"; `unlinkat(2)`: a relative path "is interpreted relative to the
   directory referred to by the file descriptor dirfd"; `open(2)`:
   `O_NOFOLLOW` "If the trailing component (i.e., basename) of path is a
   symbolic link, then the open fails, with the error ELOOP", `O_EXCL`
   "Ensure that this call creates the file: if this flag is specified in
   conjunction with O_CREAT, and path already exists, then open() fails with
   the error EEXIST", `O_DIRECTORY` "If path is not a directory, cause
   open() to fail", `O_PATH` "Obtain a file descriptor that can be used for
   two purposes: to indicate a location in the filesystem tree and to
   perform operations that act purely at the file descriptor level";
   `fstatat(2)` with `AT_SYMLINK_NOFOLLOW`: "If path is a symbolic link, do
   not dereference it: instead return information about the link itself";
   `fsync(2)`: "Calling fsync() does not necessarily ensure that the entry
   in the directory containing the file has also reached disk. For that an
   explicit fsync() on a file descriptor for the directory is also needed";
   `flock(2)`: `LOCK_SH` "More than one process may hold a shared lock for
   a given file at a given time", `LOCK_EX` "Only one process may hold an
   exclusive lock for a given file at a given time", `EWOULDBLOCK` "The file
   is locked and the LOCK_NB flag was selected", "the lock is released
   either by an explicit LOCK_UN operation on any of these duplicate file
   descriptors, or when all such file descriptors have been closed", and
   "flock() places advisory locks only"; `statx(2)`: `STATX_MNT_ID` "the
   mount ID of the mount containing the file" (since Linux 5.8); `mkdir(2)`
   `EEXIST`: "path already exists (not necessarily as a directory). This
   includes the case where path is a symbolic link, dangling or not";
   `fdopendir(3)`: "After a successful call to fdopendir(), fd is used
   internally by the implementation, and should not otherwise be used by
   the application". macOS: `rename(2)`: "If new exists, it is first
   removed" and "The rename() system call guarantees that an instance of
   new will always exist, even if the system should crash in the middle of
   the operation", `EXDEV` when "The link named by new and the file named by
   old are on different logical devices"; `open(2)`: "If O_NOFOLLOW is used
   in the mask and the target file passed to open() is a symbolic link then
   the open() will fail", "If O_EXCL is set with O_CREAT and the file
   already exists, open() returns an error"; `flock(2)`: "At any time
   multiple shared locks may be applied to a file, but at no time are
   multiple exclusive, or both shared and exclusive, locks allowed
   simultaneously on a file", `EWOULDBLOCK` "The file is locked and the
   LOCK_NB option was specified"; `fsync(2)`: "the drive itself may not
   physically write the data to the platters for quite some time and it may
   be written in an out-of-order sequence" and "The F_FULLFSYNC fcntl asks
   the drive to flush all buffered data to permanent storage";
   `fcntl(2)`: `F_FULLFSYNC` "Does the same thing as fsync(2) then asks the
   drive to flush all buffered data to the permanent storage device". The
   release of a `flock` lock at process death follows from the quoted
   sentence and the closing of every descriptor at exit, and is marked as
   derived. Not found on Apple's pages and therefore **unverified against
   the documentation** on macOS, which step 06's guide requires the builder
   to verify: the relative-path sentences of `renameat`, `unlinkat`,
   `openat`, and `fstatat`, the atomicity of `rename` against another
   process's access, and a description of `f_fstypename` beyond its struct
   field.
3. **The platform assumptions the release rests on.** NTFS logs a rename
   and a directory entry as metadata transactions, so after a crash a
   destination's name refers to the old document or to the new one and
   never to neither, and a created reserved file or journal is either in
   its directory or absent; the journal's redo therefore finds every
   destination in one of the two states its digests name. On Linux and
   macOS the same follows from `rename(2)` as quoted, and durability of the
   entry from the directory's `fsync` (and `F_FULLFSYNC`). The release
   records the NTFS assumption as an assumption, here and in the exit
   record; it is not a guarantee the documentation gives. Green checks on
   the three platforms are evidence of the call order and of the refusals,
   never of crash durability, and no guide says otherwise.

**Confinement.** A source publication admits as a destination a module of a
local unit (a target of the root project, `@tests`, or the library target of
a `@path` dependency beneath the root), a module that does not exist yet
under such a unit's root, the project file of a local package
([Q17](spec-questions.md#q17-what-edit-may-write-and-what-confines-it),
[Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)),
and, for syntax-only formatting, a confined regular `.vib` or `.vibon` file
that is no module of a unit, no project file, no approval, and no lock
([Q63](spec-questions.md#q63-syntax-only-formatting-of-a-confined-file)),
decided from the unit list of the snapshot captured at the commit point,
never from the plan's path. A vendored tree under `dep/`, the lock, the
journal, anything under `approvals/`, a reserved name, and `@std` are never
destinations of a source publication. Writing an approval is a separate
transaction kind, `@approval`, whose one destination
`approvals/<target>.vibon` is derived from the target's name alone; it
creates `approvals/` when absent and goes through the same journal. An
architecture test enumerates every call in `vibra-workspace` that creates,
writes, renames, locks, or removes a file or a directory and allows the
publisher's entry points and the recovery only. The engine never removes a
file except a reserved file, a destination a plan removes, and the journal;
never renames one except a reserved file over its destination or the
journal's reserved file to its name; never creates a directory except for a
module or an `approvals/` a plan creates; and never creates a file except a
reserved file, the journal, and a package's coordination file.

### Platform differences

The adapter has one surface on three platforms. Where the platforms differ,
the difference is recorded here, in the crate's documentation, and in the
exit record, and every row asserts the outcome of the platform it runs on
([Q54](spec-questions.md#q54-what-the-adapter-promises-on-each-platform)).
The runtime contract of chapter 03 is one thing; what the publisher can
promise on each platform is another, and the last two rows record the
difference that cannot be closed:

| Guarantee | Windows | Linux | macOS |
| --- | --- | --- | --- |
| no link followed on the way to an entry | `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE` per component: symbolic links, junctions, mount points | `openat` with `O_NOFOLLOW` per component, `O_PATH` where the entry is only inspected; `statx` `STATX_MNT_ID` against the root's for a mount or bind-mount crossing | `openat` with `O_NOFOLLOW` per component; `st_dev` against the root's for a mount crossing; a firmlink is a mount crossing (unverified against the documentation) |
| the real name of an opened entry | `FileNormalizedNameInformation` on the handle; NTFS is case-insensitive by default and keeps 8.3 aliases, so the alias rows run | the entry of the parent directory, read through an independent `fdopendir` stream per scan, whose device and inode are the opened entry's; two such entries, or none, fail closed; ext4 is case-sensitive, so a case alias names another file and the alias rows print `NOT RUN` unless the directory is casefolded | the same scan; APFS is case-insensitive by default, so the case alias rows run; there are no short names, so those rows print `NOT RUN` |
| a mount identity that cannot be established | `FILE_REMOTE_DEVICE` and the volume serial of the root | `statx` without `STATX_MNT_ID` (a kernel before 5.8): refused as `Unsupported`, never assumed local | `st_dev` alone; a device that cannot be read: refused |
| exclusive creation | `FILE_CREATE` relative to the held directory | `openat` with `O_CREAT \| O_EXCL \| O_NOFOLLOW` | the same; the atomicity of `O_EXCL` is not stated by Apple's page |
| replacement by rename with open handles | `FILE_RENAME_POSIX_SEMANTICS`, needed and used | `renameat(2)`: always POSIX semantics | the same |
| a destination that is a directory, a cross-device move | refused by the preflight; the rename is never attempted | refused by the preflight (`EISDIR`, `EXDEV` as the page names them), no copy fallback | the same |
| an occupied name on exclusive create | `alreadyExists`; nothing replaced | `EEXIST`; nothing replaced | the same |
| a read-only destination | the preflight refuses before the journal; a read-only attribute set after the preflight leaves the journal pending and the move reported | the rename succeeds when the directory is writable: the file's mode does not protect its name; the row expects the replacement | the same as Linux |
| the hard-link limit | the link count of `FileStandardInformation` | `st_nlink` of `fstat` | the same |
| removal of a regular file | by handle, `FileDispositionInfoEx` with POSIX semantics: the object that was checked is the object removed | `fstatat(AT_SYMLINK_NOFOLLOW)` then `unlinkat(2)` **by name**: an entry exchanged between the two calls is what `unlinkat` removes (a link's target is untouched; a directory fails; another file's name under the scope is removed) | the same |
| rename of the reserved file | by handle: the object that was flushed is the object renamed | `renameat(2)` **by name**: a reserved name exchanged for another file between the flush and the call renames the other file | the same |
| what the by-name window is narrowed to | not needed | after each move the destination's bytes are read back through the handle and their digest compared with the journal's `after`; a substitution is **detected and reported** (`@project.pendingPublication` related to the move, the journal left for a person), never prevented; confinement is unaffected, since every operation is relative to a held descriptor and the exchanged object lies under the same scope | the same |
| the coordination lock | `LockFileEx` on one byte, shared or exclusive, `LOCKFILE_FAIL_IMMEDIATELY`; mandatory for other handles' reads and writes of that byte; released at handle close or process end (documented) | `flock(2)` `LOCK_SH`, `LOCK_EX`, `LOCK_NB`; advisory, which every vibra command honours; released when every descriptor closes (documented), hence at process death (derived) | the same (`LOCK_SH`, `LOCK_EX`, `LOCK_NB` documented; the release at close is not stated on Apple's page: derived) |
| durability of a file's bytes | `FlushFileBuffers` on the handle | `fsync(2)` on the descriptor | `fsync(2)` then `fcntl(F_FULLFSYNC)` |
| durability of a directory's entries | nothing documented; the NTFS journal is the assumption | `fsync(2)` on the directory descriptor | `fsync` and `F_FULLFSYNC` on the directory descriptor |
| a remote volume | `FILE_REMOTE_DEVICE` of the volume: refused | `fstatfs(2)` `f_type` of NFS, SMB, CIFS, FUSE: refused | `fstatfs(2)` `f_fstypename` of `nfs`, `smbfs`, `afpfs`, `webdav`: refused |
| `unsafe` code | `src/windows.rs` | `src/posix.rs` | `src/posix.rs` |

The by-name rows are the one place where the publisher promises less than
chapter 03's runtime contract words it: the contract says an operation acts
on the object that was checked, and `renameat` and `unlinkat` act on a
name. The narrowing considered and chosen is the read-back digest after
each move, which turns an undetected substitution into a reported one at
the cost of one read per move; the alternative, holding the reserved file
open and renaming by descriptor, has no POSIX call. The exit record repeats
the row.

**Answers to the objections against a journal.** The review of the first
plan (finding P1) objected to a redo log on seven counts; each is answered
by the design above, and where an objection still holds the design says
what it promises instead:

1. *The first of several replacements can complete before the last,
   leaving a mixed tree between commits.* True for another program; stated
   as the limit of item **Another program between two moves**. For every
   vibra command the tree is never mixed: a reader holds the package's
   shared lock across its whole capture, so no publication moves a file in
   a package while it is read, and a command that finds the journal of a
   dead writer takes no snapshot.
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
   The journal is made durable after the last reserved file and before the
   first move, under a reserved name and then renamed, so it is complete or
   absent; it fixes recovery, and isolation is given by the coordination
   locks, not by the flush.
5. *The three-file apply and the crash-between-files rows contradict the
   contract's sentences.* The sentences are restated in the
   [specification batch](spec-batch.md) as what is promised: all-or-nothing
   with respect to every vibra command and across a crash, with the stated
   limit; the rows state exactly that.
6. *The atomicity and durability claims are unverified against the
   documentation.* The contract's three parts keep apart what holds by
   construction, what each platform documents (quoted sentence by sentence
   above, with what was not found marked), and what the release assumes
   (NTFS); on POSIX the specified `rename(2)` semantics and the directory
   `fsync` replace the assumption.
7. *No adapter primitive gives a confined rename or a durable flush.* Steps
   03 and 04 do: `flush`, `rename_into`, `remove_file`, `create_directory`,
   `lock`, `preflight`, and `ScopedParent::flush`, each relative to a held
   directory.

The second finding (P2) objected that a read could complete a write or
remove a malformed journal, and that a journal could name an unauthorized
destination: a read-only command writes nothing and recovers nothing
(invariant I6), recovery is its own writing command (`edit recover
--write`), and recovery applies the destination rule of its transaction's
kind to every move before it moves anything, deriving every name it writes
(invariant I30).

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
- **Subjects and selectors.** A subject in a case is an atom
  ([Q48](spec-questions.md#q48-the-slot-subject-grammar)); a test selector
  is the atom `@tests.main."counts"` everywhere, in `case.toml`, in the
  `test-run.vibon` observations, and in every envelope
  ([Q59](spec-questions.md#q59-one-selector-everywhere)).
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
| `eval` | step 15 |
| `query` | steps 09, 10, 16, 21, 29, 33 |
| `lint` | step 34 ([Q22](spec-questions.md#q22-what-lint-is)) |
| the command that presents a target's authority before a run (F8) | steps 18 and 20, as `approve` ([Q8](spec-questions.md#q8-the-command-that-presents-authority)) |
| the names of reached tool limits | 05 names `compileTimeReductions` and `proofDerivations`; steps 15, 22, and 02 add `evalReductions`, `testReductions`, and `outputBytes` under the same convention ([Q26](spec-questions.md#q26-the-limits-of-eval-and-their-names) to [Q28](spec-questions.md#q28-the-output-limit-of-every-command)) |
| `@host.fs.directory` off Windows | step 06: the adapter on Linux and macOS, so a target with a directory leaf is admitted there and M2's `NOT RUN` rows run |
| `project init`, `inspect`, `add`, `remove`, `sync` | out of scope: no milestone of the release names them, and M3's scope does not. `inspect` is largely `query @workspace`; `add` and `remove` are `edit insert` and `edit remove` on the project file's data slots ([Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)) when a milestone owns them. They stay `@tool.unavailable`; the owner table's finding stands |
| the contract call on an interface's type parameter whose bound leaves an associated type open | out of scope: a checker rule of the pure language with no M3 mechanism behind it; it stays `@tool.unavailable` and `V2-PROJECT-test-unavailable-closure` stands. A fix package of the checker owns it |
| the slow checks of the M2 exit | out of scope: the checker's work is bounded by its input alone in this release ([Q29](spec-questions.md#q29-a-time-limit)); M3 bounds what it adds. The exit record repeats the gap |
| the `effectWitnesses` expansion (owner table finding) | step 21 |
| `@tool.stalePlan` | step 19 |
| `@tool.actionDenied` | steps 17, 19, 30, 31, 32, 34 under [Q10](spec-questions.md#q10-what-an-approval-refuses) |

## 6. Risks

1. **The edit surface is not in the chapter.** Without
   [Q1](spec-questions.md#q1-how-an-agent-changes-code) the release gate
   cannot be run through the CLI. Mitigation: Q1 is ruled, the
   [specification batch](spec-batch.md) restates the chapter's edit
   section, and step 01 applies it before any code; steps 17 and 19 are
   written against it.
2. **The slot grammar is wide.** Every construct's sections, every
   container, and the project file's records are slots, so the parser
   entry per kind and the placement rules are many. Mitigation: the subject
   is an ordinary atom and one resolver walks it part by part with one
   table of keys per node kind ([Q48](spec-questions.md#q48-the-slot-subject-grammar));
   the slot kinds are the reader's own constructs and sections
   (`ADMISSIBLE_SECTIONS`, `CONSTRUCTS`), so the table is read, not
   written; a kind the reader does not know is invalid input; the rows of
   step 17 cover one of each.
3. **The approval has no specification.** Q7 to Q11 and Q40 define it.
   Mitigation: the schema is small and mirrors the lock file; step 14 lands
   before any command depends on it; review gate 23 reads the approval
   code against the chapter sentences that exist.
4. **The publisher rests on an assumption about NTFS.** The documentation
   does not call the rename atomic. Mitigation: the three parts of the
   contract are kept apart in section 3 and in the exit record; the rows
   of steps 05 and 19 show what holds by construction with failure
   injection at every point; on POSIX the specified semantics replace the
   assumption.
5. **The POSIX adapter is validated by the pull request's checks only.**
   Builders work on Windows and cannot compile `cfg(unix)` code offline.
   Mitigation: step 06 is one step with one owner, cut early so its loop
   through `ubuntu-latest` and `macos-latest` runs beside the lanes; the
   guide says what the builder can verify locally (the shared surface, the
   Windows rows, the documentation) and what only the checks verify.
6. **A leftover journal stops every command.** Mitigation: the journal is
   completed by one command, `edit recover --write`, which the human format
   of every refusal names, and it is never removed silently. No lock can be
   left over: the coordination lock is the operating system's and dies with
   its holder; a busy package is a retryable outcome, `@project.busy`.
14. **The atom gains two kinds of part.** The lexer, the parser, the
    formatter, the VIBON reader, constant patterns, and every document that
    prints a selector change before any M3 feature lands. Mitigation: one
    early step (03) with its own conformance rows and one for the selector
    (04) that rewrites the 118 observations by script and counts them; the
    runtime representation is the canonical text, which the reader
    guarantees unique, so `vibra-ir`, `vibra-interp`, and the native backend
    are not touched.
15. **The coordination file is an artifact in the tree.** Mitigation: it is
    put to Hannah as [Q56](spec-questions.md#q56-the-coordination-file) with
    the alternative; it is empty, permanent, and ignored by every capture
    (it is no module and no document).
7. **Facts per node change the checker's hot path.** Recording a fact for
   every node, with a status per field, costs memory and may slow `check`.
   Mitigation: facts are recorded into a `BTreeMap` behind one hook,
   measured by a host test on the largest corpus trees (less than one fifth
   more time and memory), and step 12 may record lazily per module if the
   measurement fails.
8. **Checked edges change the witness graph.** A missed export leaves a
   selected body out of a caller's witness. Mitigation: the export is in
   the step that owns the checker's facts; step 13 has a row per edge kind
   and the cycle row; gate 23 probes a selected body edit.
9. **Collisions in the CLI and schema crates.** Thirteen new command
   arms and seven payloads land in parallel. Mitigation: the seams of step
   02, one module and one payload schema file per command, one module and
   one schema file per query member, `supported` read from the module.
10. **Canonical text drifts from the formatter.** Two definitions of
    canonical spacing would make the 05 vectors fail. Mitigation: step 07
    derives the text from the formatter's token stream, not from a second
    printer, and the vectors' framing tests are its tests.
11. **The exhausted envelope hides a result.** Mitigation: it is emitted
    only when the bound is reached, says so with `complete: false`, and
    states what was committed; a caller narrows the query.
12. **The repair run depends on a model.** Mitigation: the protocol is
    frozen first (step 39), the controls pass first (step 40), the budget
    is fixed, the grade reads the runner's log and the frozen baseline, and
    the record says what the run does not show.
13. **Memory on the build machine.** Mitigation: no guide runs the
    whole-workspace test suite; each names the packages it touches and
    their dependents; the index tests use the smallest trees that reach
    their rows.
