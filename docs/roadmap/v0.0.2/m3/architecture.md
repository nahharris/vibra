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
(`@tool.stalePlan`), a package another vibra command holds at this moment
(`@project.busy`, retryable), an output the bound cannot carry
(`@tool.limitExceeded` naming `outputBytes`, with nothing written), and an
ill-formed operation (`@command.invalidInput`, a syntax rejection of its
text, `@tool.invalidPlan`). The tool never refuses a change for what it
changes.

**Threat model.** Whoever can write a file of the workspace can write
every file of it: a module, a test, the project file, an approval. No
document inside the tree is therefore an authority boundary, the approval
included. The boundaries are the two things a caller fixes from outside,
the pinned approval identity and the expected revision, and the one thing
the tool fixes for itself: it never writes where its own destination rule
would not let a publication write, and it never reports a fact it did not
compute from the tree. Honesty does not rest on the write path: anything
can change the tree behind the tool (an editor, a checkout), so every
command derives what it says from what it reads, the revision, the
identities, and the approvals' state included.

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
projections, the slots, the edit plans, the publisher, the evaluator entry,
and the presentation of authority. `vibra-cli` and
`vibra-conformance` are adapters: they parse a command line or a case, call
the engine, and render. Neither computes a fact of its own, which is the
rule "no second checker or second symbol index". `vibra-schema` renders and
validates the JSON contracts and depends on `vibra-diagnostics` only, as
before. The `reference` command reads the reader's tables, the registry,
the inventory, and the schemas, which `vibra-cli` already depends on.

The language crates (`vibra-syntax`, `vibra-resolve`, `vibra-ir`,
`vibra-interp`, `vibra-types`) change in these places only, each a module
that records or exposes a fact the reader, the checker, or the interpreter
already has, or carries the atom's canonical value through:

| Crate | Module | What it gives the engine |
| --- | --- | --- |
| `vibra-syntax` | `lexer`, `data`, `source`, `canonical` | the atom's string and parenthesised-value parts, with one canonical text per atom ([Q48](spec-questions.md#q48-the-slot-subject-grammar), [Q62](spec-questions.md#q62-the-parts-of-an-atom)); the canonical text of a run of tokens by the one layout rule of [Q2](spec-questions.md#q2-canonical-source-text), which the anchor of an `impl` block, the subject key, and the fragment text share ([Q46](spec-questions.md#q46-the-anchor-of-an-impl-block-and-the-subject-key)) |
| `vibra-syntax` | `position` | the smallest node that contains an offset, the node's grammar category, and the forms and labels the grammar permits there |
| `vibra-syntax` | `slot` | the parse of new text as exactly one node of a named kind, or as the items of a container, consuming the whole text; the placement of a parsed node into a document's tree in place of, or beside, the node of a slot ([Q1](spec-questions.md#q1-how-an-agent-changes-code)) |
| `vibra-fmt` | `fragment` | the canonical source text of one node ([Q2](spec-questions.md#q2-canonical-source-text)); the printing of a composed tree is `format_document`, which exists |
| `vibra-resolve` | `identity`, `imports` | the anchor name of an `impl` block derived from the target's canonical text (Q46); a `use` locator with a string or value part names no entity |
| `vibra-ir` | `types` | the singleton of an atom validated by the atom's canonical text, parts of every kind included (Q62) |
| `vibra-types` | `check/literal`, `check/interfaces` | an atom literal checked by its canonical value (Q62); the `impl` key passed to the anchor derivation of Q46 |
| `vibra-types` | `check/facts` | one fact per checked node, each semantic field with its own status; the checked edges of every choice the checker makes, each with its site and instantiation; the final verdict of each body |
| `vibra-interp` | `evaluate` | the test entry takes a work limit beside its memory budget, the one change step 22 makes there |

`vibra-fs-scope` gains the publish primitive of step 05 on Windows
(exclusive creation under a reserved name, flush, rename over the
destination relative to the held directory, rename into a name that must
not exist, removal of a regular file, creation of one directory, the flush
of a directory, and the shared and exclusive lock on an opened file that
the operating system releases when the handle closes or the process dies)
and the whole adapter on Linux and macOS in step 06
([Q16](spec-questions.md#q16---write-on-linux-and-macos)).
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
`crates/vibra-ir/` other than the one validation of `types.rs` that reads
an atom's parts, the modules of `crates/vibra-interp/`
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
| The atom's string and parenthesised-value parts: lexer and parser, one canonical value carried through literal checking, pattern checking, and singleton validation, formatter, VIBON reader and writer, constant patterns, entity references, the word-only validators of unit and target names | `vibra-syntax::lexer`, `vibra-syntax::data`, `vibra-syntax::source`, `vibra-fmt`, `vibra-resolve::imports`, `vibra-ir::types`, `vibra-types::check::literal`, `vibra-workspace::project` | the atom of chapters 01 and 04 | 03 |
| The test selector as an atom, in the command line, the payloads, the observations, and the approval's `selection` | `vibra-workspace::test_runner::TestSelector`, `vibra-schema::test_payload`, the `test-run.vibon` observations | `@testRun.v2`, the `test` payload | 04 |
| The publish primitive on Windows: create under a reserved name, flush, rename over, rename into a name that must not exist, remove a regular file, create one directory, flush a directory, lock a file shared or exclusive, preflight a destination | `vibra-fs-scope::windows` | none | 05 |
| The scoped adapter on Linux and macOS, the same surface; the capability function; the system-call seam | `vibra-fs-scope::posix`, `vibra-fs-scope::sys`; `vibra-host::system::fs` (one constant) | none | 06 |
| Canonical source text of a node; the one derivation of an `impl` block's anchor name and subject key | `vibra-fmt::fragment`, `vibra-syntax::canonical`, `vibra-resolve::identity`, `vibra-types::check::interfaces` | none; the text is hashed | 07 |
| Claim identity, `@claim.v2` with `members` | `vibra-workspace::identity::claim` | `@claim.v2` (VIBON, hashed) | 08 |
| Query subjects, the one slot grammar with its parser and resolver for `query` and `edit`, the `query` command, the code subject | `vibra-workspace::slot`, `vibra-workspace::query::subject`, `vibra-cli::query`, `vibra-schema::query_payload` | `urn:vibra:schema:v2:query` | 09 |
| Structural position record | `vibra-syntax::position`, `vibra-workspace::query::structural` | `sourcePositionQuery` v2, a `$def` of the query schema | 10 |
| Edit plan data and schema: operations, documents with their `written` indicator, edits, postconditions, voids | `vibra-workspace::edit::plan`, `vibra-schema::edit_plan` | `urn:vibra:schema:v2:editPlan` | 11 |
| Facts per node, checked edges with their site and instantiation, body verdicts | `vibra-types::check::facts` | none | 12 |
| Witness identity, recursive groups, the per-use resolutions and checked choices of each member, `@witness.v2` | `vibra-workspace::identity::witness` | `@witness.v2` (VIBON, hashed) | 13 |
| Approvals, `@approval.v2`, the pinned set by source kind, the state and causes of every approval in every envelope, pin admission (one function, before anything and again on a writer's result), test-run admission, the voiding report | `vibra-workspace::approval`, `vibra-workspace::approval::pin` | `@approval.v2` (VIBON); the `approvals` field of the envelope and of the `test` payload | 14 |
| Bounded evaluation, `eval` | `vibra-workspace::eval`, `vibra-cli::eval`, `vibra-schema::eval_payload` | the `eval` payload | 15 |
| Semantic envelope, entity subjects | `vibra-workspace::query::semantic` | `workspacePositionQuery` v2, a `$def` of the query schema | 16 |
| The fragment parser, tree composition, the shape check in canonical form, the staged file tree and the staged capture, the written operations `replace`, `insert`, `remove`, the plan of several, the report | `vibra-syntax::slot`, `vibra-workspace::edit::{staged,operations}`, `vibra-cli::edit::{replace,insert,remove,plan}` | `EditPlan` | 17 |
| Presentation of authority, `approve` preview | `vibra-workspace::present`, `vibra-cli::approve`, `vibra-schema::approve_payload` | the `approve` payload | 18 |
| The publisher: the coordination file and its locks over the whole package set, the write path under one exclusive hold, the observation replay, the staging and the moves in path order, the true result of a write, confinement, the report rendered before the first move; `--write` of `fmt` and `edit` | `vibra-workspace::edit::{coordination,apply}`, `vibra-cli::edit::write` | the `edit` payload's `applied`, `documents[].written`, and `resultingRevision` | 19 |
| Approval writing, `approve --write` | `vibra-workspace::approve_write`, `vibra-cli::approve::write` | `@approval.v2` on disk | 20 |
| Effects projection, `effectWitnesses` | `vibra-workspace::query::effects` | the `effects` member of the query payload | 21 |
| Test work limit, limit names, the test entry's limit | `vibra-workspace::test_runner`, `vibra-interp::evaluate`, `vibra-cli::test` | the `test` payload | 22 |
| Expansions | `vibra-workspace::query::expansions` | the `expansions` member | 29 |
| `edit rename` | `vibra-workspace::edit::rename` | `EditPlan` | 30 |
| `edit imports` | `vibra-workspace::edit::imports` | `EditPlan` | 31 |
| `edit fix`, fix capabilities | `vibra-workspace::edit::fix`, `vibra-diagnostics::registry` | `EditPlan`, `fixes[]` of a diagnostic | 32 |
| The index, `@index.v2` | `vibra-workspace::query::index`, `vibra-schema::index` | `@index.v2`, `urn:vibra:schema:v2:index` | 33 |
| `lint` | `vibra-workspace::edit::lint`, `vibra-cli::lint` | the `lint` payload | 34 |
| `reference grammar`, `diagnostics`, `commands`, `schemas` | `vibra-cli::reference::data`, `vibra-schema::reference_payload` | the `reference` payload | 35 |
| `reference card`, `reference examples` | `vibra-cli::reference::{card,examples}` | the `reference` payload | 36 |
| The `query`, `eval`, `edit` case handlers and the VIBON projection | `vibra-conformance::{query,eval,edit,projection}` | case expectations | 02, 09, 15, 17 |
| Output bound of every command, the exhausted envelope | `vibra-cli::render` | every envelope | 02 |

### The seams of step 02

M2's lesson is that parallel steps collide in shared files. Step 02 puts a
seam everywhere two M3 steps would otherwise edit one file, before any
feature lands, and changes no observable behaviour:

| Shared file | Seam |
| --- | --- |
| `crates/vibra-workspace/src/lib.rs` | `mod` lines and re-exports for `identity`, `approval`, `approve_write`, `present`, `eval`, `query`, `edit`; each new module is an empty file a later step owns |
| `crates/vibra-workspace/src/discovery.rs`, `dependencies.rs`, `snapshot.rs` | every read of a file goes through one `FileTree` value (`tree.read(path)`, `tree.list(path)`, `tree.kind(path)`), whose real implementation reads the filesystem and whose staged implementation step 17 fills; the capture records every observation it made (`observations()`: the digest of bytes read, a directory listing, a kind, an absence), which the commit replays ([Q51](spec-questions.md#q51-the-observations-a-capture-records-and-the-commit-replays)); the layout is a function of the captured files, so a directory that holds no captured file is no part of it ([Q52](spec-questions.md#q52-directories-a-plan-creates)); the reserved unit name `workspace` beside `tests` and `std` (`is_reserved_unit`); `capture` takes a `Mode` (`Shared` or `Exclusive`) and runs the acquisition loop of [Q56](spec-questions.md#q56-the-coordination-file) around discovery (`coordination::acquire(root, &packages, mode)` before any read of the packages known so far, discovery, and a restart with the larger set when discovery finds one, `coordination::release` after the capture's last read), each call a no-op until step 19; one call, `approval::capture(root)`, that returns no record until step 14 |
| `crates/vibra-workspace/src/semantic.rs` | one call, `approval::pin::admit(&expectations, &found)`, before anything else and one, `approval::state(&snapshot, &check)`, after the check, each answering "no pin, no approval" until step 14; `check_snapshot` takes the `Expectations` of the command line |
| `crates/vibra-workspace/src/test_runner.rs` | one call, `approval::admit_test_run(&snapshot, selector, &check, &expectations)`, on the path that checks a selection (`check_selection`), returning no diagnostic and an empty list until step 14; `TestRun` carries the list |
| `crates/vibra-types/src/check/expr.rs`, `pattern.rs`, `declare.rs`, `mod.rs` | one call each into `check::facts`: an expression's fact with its dispatch inputs, a pattern's, a header's, and `finish_body(declaration, verdict)` where a body's checking ends; each records nothing until step 12; `CheckResult::facts()` and `CheckResult::checked_edges()` return empty tables |
| `crates/vibra-types/src/check/expr/dispatch.rs` | two calls into `check::facts::record_choice`, at the sites where a choice becomes final and before the checker drops what it chose with: in `contract_target`, once the target function and its binders are resolved (the selected implementation member, the default, or a generated member, with the receiver, the interface arguments, the member arguments, and the chosen function), and in the goal loop of `evidence`, for each `Found::One` whose view is `Selected` (the conformance, with the implementation, its full assignment, and the application span); the inputs carry the full instantiation and the chosen identity; each records nothing until step 12 |
| `crates/vibra-syntax/src/lib.rs`, `crates/vibra-fmt/src/lib.rs` | `mod position;`, `mod slot;`, `mod canonical;`, `mod fragment;`, each an empty module |
| `crates/vibra-cli/src/lib.rs` | one dispatch arm per new command (`query`, `eval`, `approve`, `lint`, `reference`, `edit replace`, `edit insert`, `edit remove`, `edit plan`, `edit rename`, `edit imports`, `edit fix`) into a module that answers `@command.unavailable` until its step lands; `edit/` is a directory with one module per subcommand and `write.rs` for the common `--write` path |
| `crates/vibra-cli/src/inventory.rs` | `supported` is read from each command module's `SUPPORTED` constant, so a step flips its own module only; `OPERATION_PROFILES` gains `eval`, `edit`, and `reference` (its own name, as `help`) |
| `crates/vibra-cli/src/args.rs` | the operands and options of every new command, `--expect-revision` and `--expect-approval` included, parsed into `Invocation` now, with `Invocation::expectations()`; an unavailable command's operands are not validated, as the chapter says |
| `crates/vibra-cli/src/check.rs`, `run.rs`, `test.rs`, `fmt.rs` | each passes `invocation.expectations()` to the engine's hook; no behaviour changes until step 14 |
| `crates/vibra-cli/src/render.rs` | the output bound of [Q28](spec-questions.md#q28-the-output-limit-of-every-command): the counting sink, `OUTPUT_LIMIT`, the limit name `outputBytes`, the exhausted envelope, and each payload's `exhausted()` form |
| `crates/vibra-schema/src/envelope.rs` | one `Payload` variant per new payload, each a `Box` of a struct in a module the command's step owns; the envelope field `approvals` (`{target, identity, state, causes}` each), empty until step 14 |
| `crates/vibra-schema/schemas/v2/command-result.json` | the payload alternatives move to one file each under `schemas/v2/payloads/`, referenced by `$ref`, so a step edits its own payload schema; the `approvals` field |
| `crates/vibra-schema/schemas/v2/payloads/query.json` | the payload with one optional member per include and expansion, each a `$ref` to its own file under `schemas/v2/query/`, so the step that produces a member owns its schema and no two parallel steps edit one file |
| `crates/vibra-workspace/src/query/mod.rs` | the dispatcher: a table from each include and expansion name to a `fn(&WorkspaceCapture, &Resolved) -> Member` in the member's own module, each answering the unavailable status until its step; a step fills its module and flips its table entry |
| `crates/vibra-workspace/src/edit/mod.rs` | the operation table: one entry per operation kind (`replace`, `insert`, `remove`, `rename`, `imports`, `fix`, `format`) to a planner in the kind's own module, each answering unavailable until its step; the plan of several operations walks the table, so the conformance handler and the CLI dispatch through it and no later step edits them; a host test of this step drives every kind through the handler and the CLI and sees the unavailable answer, so the dispatch is proven before any planner exists |
| `crates/vibra-workspace/src/slot.rs` | the slot grammar: `Subject`, its parser, and `resolve(capture, subject) -> Slot`, filled by step 09 and used by `query` (09) and by every edit (17, 30, 31, 32), so one resolver serves both |
| `crates/vibra-conformance/src/profile.rs`, `standard.rs`, `manifest.rs` | the operations `eval` and `edit` ([Q31](spec-questions.md#q31-case-operations-for-eval-and-edit)), the manifest keys of [Q30](spec-questions.md#q30-the-query-case-inputs-expectation-comparison) and Q31, three handlers (`query`, `eval`, `edit`) that answer unavailable until their steps, and the VIBON projection of a JSON document (`projection.rs`) |
| every `tests/it/main.rs` of the tooling crates | the `mod` line of every test file a later step owns |

After step 02 no M3 step owns `lib.rs`, `discovery.rs`, `dependencies.rs`,
`snapshot.rs`, `semantic.rs`, `expr.rs`, `expr/dispatch.rs`, `pattern.rs`,
`check/mod.rs`, `args.rs`, `render.rs`, `check.rs`, `run.rs`,
`envelope.rs`, `command-result.json`, `payloads/query.json`,
`query/mod.rs`, `edit/mod.rs`, `profile.rs`, `standard.rs`,
`manifest.rs`, or a `main.rs`; `declare.rs` is owned by step 03 after 02,
for the one line where a written singleton type reads the atom's value
(Q62), and by no other step; `test_runner.rs`, `vibra-cli/src/test.rs`,
and the test payload are owned by step 22 after 02, and step 14 touches
none of them; `slot.rs` of the workspace is owned by step 09 after 02. Two
observable changes land with the seams because the files are the seam
step's: the reserved unit name `workspace`, which the resolver of step 09
needs before it reads `@workspace`, and the layout rule that a directory
holding no captured file is no part of the layout, which the write path of
step 19 needs for the directories it creates.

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
    /// Renames this file to `leaf` in `parent`'s held directory. `Replace`
    /// replaces an existing regular file: handles others hold on it stay
    /// valid and read the old bytes, a later open of the name reads this
    /// file. `NoReplace` fails as `AlreadyExists` when `leaf` exists, so a
    /// created document never overwrites an arrival (section 3).
    /// SetFileInformationByHandle(FileRenameInfoEx, POSIX semantics, with or
    /// without ReplaceIfExists) relative to the held parent; renameat(2) or
    /// renameat2(2) with RENAME_NOREPLACE on Linux, renamex_np(2) with
    /// RENAME_EXCL on macOS, each acting on the name `leaf`, not on the
    /// object that was checked (section 3). The handle stays open, so the
    /// caller asks `is_still(parent, leaf)` afterwards whether the
    /// destination now names the object it staged (Q47, Q54).
    pub fn rename_into(&mut self, parent: &ScopedParent<'_>, leaf: &str, mode: RenameMode) -> Result<(), ScopeError>;
    /// A lock the operating system holds for this handle and releases when
    /// the handle closes or the process dies: LockFileEx on one byte of the
    /// file, shared or exclusive, LOCKFILE_FAIL_IMMEDIATELY; flock(2) with
    /// LOCK_SH or LOCK_EX and LOCK_NB. `Busy` when another holder is in the
    /// way; the caller retries within its bound. The handle is not inherited
    /// by a child process (no inheritance on Windows; O_CLOEXEC on POSIX, where a
    /// child being started holds a copy until it executes).
    pub fn lock(&self, mode: LockMode) -> Result<(), ScopeError>;   // Busy | Io
    /// Whether this handle still is the object the name `leaf` of `parent`
    /// refers to (the volume serial and file index, or the device and inode,
    /// of both agree), a regular file with one link: the identity check a
    /// lock holder makes after acquiring (Q56).
    pub fn is_still(&self, parent: &ScopedParent<'_>, leaf: &str) -> Result<bool, ScopeError>;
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
    /// What is known to make a move to `leaf` fail, decided before the first
    /// move of a write: the entry is a directory or a link, has a second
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
// vibra-syntax/src/canonical.rs (step 07): the one layout rule of Q2 over a
// run of tokens, which the fragment text, the anchor of an `impl` block, and
// the subject key share (Q46).
/// The canonical text of `tokens`: comment and whitespace leaves dropped,
/// every token's spelling kept, one space between adjacent tokens except
/// none after an opener, before a closer, before `:` or around `.`, and none
/// inside an atom, which is printed as its canonical text (step 03) and
/// counts as one token. `Iter( U8 )`, `Iter(U8)`, and `Iter(// c\n U8)` give
/// one text; `Feed(@"\u{41}")` and `Feed(@"A")` give one; `Feed(@"a  b")`
/// and `Feed(@"a b")` give two.
pub fn canonical_tokens(tokens: &[Token]) -> String;
/// For each source token of `node`, its ordinal in the canonical text, or
/// none when the formatter drops it (a comment, the tokens of an empty
/// section): how a use's or a choice's origin maps to the ordinals a
/// witness records (Q57).
pub fn canonical_ordinals(document: &Document, node: &CstNode) -> Option<Vec<(ByteSpan, Option<u64>)>>;

// vibra-fmt/src/fragment.rs
/// The canonical source text of one node: the formatter's tokens, comments
/// dropped, laid out by `canonical_tokens`.
pub fn canonical_text(document: &Document, node: &CstNode) -> Option<String>;

// vibra-resolve/src/identity.rs (step 07)
/// The name an `impl` block's anchor hashes: `canonical_tokens` over the
/// tokens of its target type expression, the same derivation the checker's
/// `impl` key and the slot resolver's `impl."…"` part use (Q46).
pub fn implementation_name(target: &[Token]) -> String;

// vibra-workspace/src/identity/mod.rs
pub struct Identities {
    /// Every declaration of the local units and of their dependencies, by
    /// declaration identity.
    pub declarations: BTreeMap<String, DeclarationIdentities>,
}
/// Each identity, or why it is undecided: an identity exists exactly when
/// every field of its record is decided, so a sound declaration keeps both
/// beside an error elsewhere (05, "Claim and witness").
pub struct DeclarationIdentities {
    pub claim: Result<String, String>,
    pub witness: Result<String, String>,
    pub group: Option<usize>,
}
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
/// One choice the checker made that the source does not spell, exported from
/// the hook that made it: `site` is the node the choice was made at and
/// `instantiation` the canonical text of the receiver and type arguments, so
/// two sites that select one declaration at different instantiations are two
/// edges and the witness of Q57 rebuilds each (Q5).
pub struct CheckedEdge { pub from: String, pub to: String, pub kind: EdgeKind, pub site: NodeKey, pub instantiation: String }
pub enum EdgeKind { ImplementationMember, DefaultMember, Conformance, GeneratedMember }
/// The hook of step 02 at the two sites of `check/expr/dispatch.rs` where a
/// choice becomes final, before the checker drops what it chose with:
/// `contract_target` (the selected implementation member, the default, or a
/// generated member, with the receiver, every interface and member type
/// argument, and the chosen function) and the goal loop of `evidence` (each
/// conformance a bound or an implementation's bound rests on, with the
/// implementation and its full assignment, at the application). A no-op
/// until step 12 fills it; every `CheckedEdge` is built from these inputs
/// and from nothing downstream.
pub fn record_choice(site: NodeKey, inputs: &ChoiceInputs);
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
/// Walks the atom part by part, each part a key at the node reached, read
/// by the kind of collection at the node and its key schema (the table of
/// Q48); a part that selects nothing is `InvalidInput`; one that selects
/// several candidates, built from syntax in source order, is
/// `Ambiguous(candidates)`, which the next part may settle by ordinal.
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
/// The shape check of Q1, canonical shape equality: `printed` parsed again
/// must equal the composed tree in the formatter's canonical form: at
/// `slot` a node whose canonical text (Q2) equals that of `nodes`, and
/// every subtree the composition did not touch (every node off the path
/// from the root to `slot`) equal by canonical text to `before`'s, the
/// nodes on that path differing by the edited slot alone; comments are
/// compared by attachment, each before the form it preceded. The
/// formatter's own rewrites (an empty `performs {}` dropped, an atom's part
/// respelled) are no change of shape.
pub fn same_shape(before: &Document, printed: &Document, slot: &Slot, nodes: &[CstNode]) -> Result<(), ShapeError>;
```

**Edit** (`vibra-workspace::edit`, steps 11, 17, 19, 30 to 32, 34):

```rust
pub struct EditPlan {
    pub revision: String,
    pub operations: Vec<Operation>,        // as written, in order
    pub documents: Vec<PlanDocument>,      // {path, change, revision?, written}, sorted by path
    pub edits: Vec<Edit>,                  // sorted by path then span, no overlap
    pub resulting_diagnostics: Vec<Diagnostic>,
    pub postconditions: Vec<Postcondition>,  // {declaration, kind, before?, after?}
    pub voids: Vec<Voided>,                // {target, identity, causes}
    pub complete: bool,                    // false when the staged capture failed (Q45)
}
pub enum Operation {
    Replace { subject: Atom, text: String }, Insert { subject: Atom, text: String },
    Remove { subject: Atom }, Rename { subject: Atom, name: String },
    Imports { path: String }, Fix { subject: Atom }, Format { path: String },
}
pub enum Change { Changed, Created, Removed }
/// `written` is the one commit indicator of every mutating command (Q47):
/// false in a preview, true once the document's move returned (the rename or
/// the unlink). `durable` is the separate durability statement: true once the
/// document's directory was flushed after its move. `fmt` and `approve` carry
/// both for their one document beside `path`; an edit's `applied` is true
/// exactly when every document is written and the command was not refused.
pub struct PlanDocument { pub path: String, pub change: Change, pub revision: Option<String>, pub written: bool, pub durable: bool }
pub struct Edit { pub path: String, pub span: ByteSpan, pub replacement: String,
                  pub syntax_identity: SyntaxIdentity, pub fingerprint: String }
/// `Witness` carries, beside the two identities, the per-use facts that
/// differ (Q49): a use or a choice that gains, loses, or changes its target,
/// or whose fact became unavailable. `Ceiling` is a procedure's written
/// `performs` row, `Effects` its checked performed row, `Admission` a
/// target's ceiling: three facts (Q49). `Recipe` is a changed binding
/// recipe, stated apart from the claim it changes (Q44).
pub enum PostconditionKind { Nominal, Claim, Witness, Ceiling, Effects, Admission, Recipe }

// vibra-workspace/src/edit/staged.rs (step 17)
/// The base tree with the plan's additions, replacements, and removals laid
/// over it: a copy-on-write overlay that implements `FileTree`, so
/// `SourceSnapshot::capture` discovers, lays out, and checks the proposed
/// workspace exactly as it would a real one, a changed project file, a new
/// unit root, a new dependency, a file beside a directory of its name, and
/// a removal included. Every observation the base answered (a digest, a
/// listing, a kind, an absence) is recorded for the commit's replay (Q51);
/// an observation the overlay answered needs none.
pub struct StagedTree<'a> { base: &'a dyn FileTree, overlay: BTreeMap<String, Option<Vec<u8>>> }
impl FileTree for StagedTree<'_> { /* read, list, kind, observations */ }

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
pub const ROUNDS: usize = 3;                       // discovery rounds before @project.busy
pub enum Mode { Shared, Exclusive }
/// The hold of one command over its whole package set (Q56): the files of
/// `packages` opened by their exact confined names, each locked in `mode`,
/// in the byte order of the packages' real root paths, each checked after
/// acquisition to be the object the name still refers to (else retried); a
/// writer creates an absent file exclusively, reopening the winner's file
/// when another writer created it first; a reader takes no lock on an absent
/// file and looks again at its end. `Busy` after WAIT on any one of them,
/// with every lock taken so far released: @project.busy.
pub fn acquire(root: &ScopedDir, packages: &[PackageRoot], mode: Mode) -> Result<Hold, Busy>;
/// Releases every lock of the hold; for a reader, the second look of the
/// first-write race, per package: a file that has appeared discards the
/// capture, which begins again under the lock.
pub fn release(hold: Hold) -> Outcome;   // Done | Retry
/// The hold has one owner (Q56): `SourceSnapshot::capture(…, mode)` runs the
/// acquisition loop and returns the hold beside the snapshot, releasing it
/// itself only to reacquire a larger set inside that loop. The command that
/// called it releases it: a reader when its capture is complete (a preview
/// after its staged capture), `run` and `test` before the program or the
/// first test item starts, `apply` and `write_approval` after the last move.
pub fn capture(project: DiscoveredProject, tree: &dyn FileTree, mode: Mode, hold: Option<Hold>)
    -> Result<(SourceSnapshot, Hold), CaptureFault>;

// vibra-workspace/src/edit/apply.rs (step 19)
pub struct Expectations { pub revision: Option<String>, pub approval: Option<String> }
pub fn reserved_name(leaf: &str) -> String;   // ".<leaf>.vibra-publish", derived from the destination
pub const REASON_LIMIT: usize = 1024;           // bytes of a system reason kept in a failure record (Q58)
/// The write path, inside one exclusive hold over the whole package set
/// (Q56): capture; compute the plan on the staged tree (step 17); render the
/// largest result the write can end with, the interrupted envelope with
/// every document's bits, the revision, and one failure record of bounded
/// size, into the bounded sink (Q28, Q58); check `--expect-revision`;
/// admit the pin on the pre-state and on the result; apply the destination
/// rule and preflight every destination; replay every recorded observation
/// against the live tree (Q51); stage every document under its reserved
/// name; move in path order, each move followed by its directory's flush
/// and, after a rename, by the identity check of the destination against
/// the staged handle; report the true result (Q47); release. The one
/// document of `approve --write` goes through the same gate and the same
/// moves (`DestinationKind::Approval`, Q40).
pub fn apply(workspace: &Path, operations: &[Operation], expectations: &Expectations) -> Applied;
pub enum Applied {
    Applied { plan: EditPlan, resulting_revision: String },   // every document written and durable
    Interrupted { plan: EditPlan, resulting_revision: String, diagnostic: Diagnostic },
                                 // a move failed after another succeeded, a flush failed after a
                                 // move, or a destination does not name the staged object:
                                 // `documents[].{written, durable}` say which; the revision is the
                                 // staged one when every document is written, else captured from
                                 // the tree as it is
    Stale(Diagnostic),           // @tool.stalePlan, nothing written
    Denied(Diagnostic),          // @tool.actionDenied or @project.staleApproval: the pin
    Busy(Diagnostic),            // @project.busy: another command holds a package; retry
    Exhausted,                   // the report does not fit outputBytes: nothing written
    Failed(Diagnostic),          // @module.ioError or @project.ioError before the first move
}
```

**Approval, presentation, and writing** (steps 14, 18, 20):

```rust
// vibra-workspace/src/approval.rs
pub struct Approval { /* the fields of @approval.v2 (Q7) */ }
impl Approval { pub fn identity(&self) -> String; }   // sha256 of the file's bytes
/// The pinned set, by source kind (Q7): the `project` record, every
/// `dependency` record, the `lock` record when the snapshot read one, and
/// the `source` records of `@tests` and of every dependency unit; never a
/// `source` record of the project's own targets, never an `approval` record,
/// never the `toolchain` record.
pub fn pinned(snapshot: &SourceSnapshot) -> Vec<(String, String)>;
/// The state of every approval the snapshot holds, a fact and never a
/// diagnostic (Q9, Q61): `causes` lists every voiding cause that is
/// independently known, in the order of Q9; a cause the captured bytes
/// decide (a pinned file's digest, a binding) is known whatever was checked,
/// so `Stale` with it stands even for a syntax-only `fmt` or a partial
/// check; `Unchecked` only when no cause is known and one needs a check that
/// was not run (Q61).
pub struct ApprovalStatus { pub target: String, pub identity: String, pub state: State, pub causes: Vec<Cause> }
pub enum State { Current, Stale, Unchecked }
pub fn state(snapshot: &SourceSnapshot, check: Option<&WorkspaceCheck>, identities: Option<&Identities>) -> Vec<ApprovalStatus>;

// vibra-workspace/src/approval/pin.rs (step 14): the one decision (Q40)
/// On the snapshot a command read first, before it plans, runs, or writes,
/// and together with the expected revision: with `expectations.approval`
/// set, the
/// approval `D` must be found, be current for the pre-state, and be the
/// approval of the command's target (`run TARGET`) or in force for its own
/// target (a command over the workspace); else @project.staleApproval (a
/// changed binding as @grant.invalidBinding). An empty voiding list is never
/// admission. A writer repeats the decision on its staged result before its
/// first move, and refuses as @tool.actionDenied when `D` is not current
/// there. `approve --write` under the pin of its own target is
/// refused: a renewal replaces `D`.
pub fn admit(expectations: &Expectations, found: &[ApprovalStatus], target: Option<&str>) -> Result<Option<Pinned>, Diagnostic>;
pub fn admit_result(pinned: &Pinned, after: &[ApprovalStatus]) -> Result<(), Diagnostic>;
/// The same for a test run, on the path that checks a selection; with the
/// relation of the run's selection to each approval's (Q40).
pub fn admit_test_run(snapshot: &SourceSnapshot, selector: Option<&TestSelector>, check: &CheckResult,
                      expectations: &Expectations) -> (Result<Option<Pinned>, Diagnostic>, Vec<TestApproval>);
pub struct TestApproval { pub target: String, pub identity: String, pub state: State, pub selection: SelectionRelation }
pub enum SelectionRelation { Equal, Covers, Part, Other }
/// The approvals current for `before` that `after` voids, each with every
/// cause known, in the order of Q9: the `voids` of a plan (Q10, Q49). It is
/// `state` on the staged snapshot and nothing else; when the staged capture
/// is incomplete it is `state` with no check, so the causes the bytes decide
/// are kept (Q45).
pub fn voided(before: &[ApprovalStatus], after: &SourceSnapshot, check: Option<&WorkspaceCheck>, identities: Option<&Identities>) -> Vec<Voided>;

// vibra-workspace/src/present.rs (step 18)
pub struct Presentation { pub target: String, pub entry: Identity, pub claim: String,
                          pub bindings: Vec<PresentedBinding>, pub design_limits: [DesignLimit; 2],
                          pub approval: ApprovalState }
pub fn present(check: &WorkspaceCheck, identities: &Identities, target: &str) -> Result<Presentation, Refusal>;
pub fn approval_document(presentation: &Presentation, snapshot: &SourceSnapshot) -> Approval;

// vibra-workspace/src/approve_write.rs (step 20)
/// A renewal, inside one exclusive hold of the package set: checks the
/// candidate with every error refusing (a stale approval is a fact, not an
/// error); then the one commit gate of `apply` for its one-document plan
/// (`--expect-revision` against the capture's revision, the pin on the
/// pre-state, refused for this target, and on the result, the replay of
/// every observation the capture recorded, the approval documents it read
/// included, the bounded render of the largest result, Q40, Q51, Q58);
/// creates `approvals/` when absent; then the staging and the one move to
/// the destination the target's name derives.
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
/// counting sink that keeps nothing. Every writer, `approve --write`
/// included, calls it on its result before its first move (Q58): a write
/// whose report cannot be returned is never begun.
pub fn fits(envelope: &Envelope) -> bool;
```

### What changes in existing crates

| Crate | Change | Step |
| --- | --- | --- |
| `docs/spec/` | the sentences of the [specification batch](spec-batch.md); the two fences that need the atom reader land with it | 01, 03, 13 |
| `vibra-fs-scope` | `supported()`, `flush`, `rename_into` (replace, or no replace), `remove_file`, `create_directory`, `lock`, `is_still`, `preflight`, `ScopedParent::flush` on Windows; the whole adapter on Linux and macOS, with the same surface, selected by `cfg(target_os = "linux")` and `cfg(target_os = "macos")` explicitly, behind the `sys::Calls` seam; `other` keeps `Unsupported` for any other platform; `Cargo.lock` gains the `libc` edge of the crate | 05, 06 |
| `vibra-host` | `system/fs.rs`: `SUPPORTED` reads `vibra_fs_scope::supported()`; the `cfg(windows)` gates of its driver tests become reads of the same function | 06 |
| `vibra-syntax`, `vibra-fmt`, `vibra-resolve`, `vibra-ir`, `vibra-types` | the atom gains string and parenthesised-value parts (Q48) with one canonical value carried through the lexer and parser, the formatter, the VIBON reader and writer, constant patterns, literal checking, singleton validation, and the resolver's entity references (Q62); the test selector becomes an atom (Q59); the one derivation of an `impl` anchor (Q46) | 03, 04, 07 |
| `vibra-workspace` | the modules above; `discovery.rs`, `dependencies.rs`, and `snapshot.rs` read through one `FileTree`, record every observation, lay out directories from the captured files, reserve `workspace`, and run the acquisition loop of the coordination holds; `snapshot.rs` captures approval records; `semantic.rs` admits the pin first and states every approval after the check; `test_runner.rs` admits a test run and takes a work budget beside the memory budget; `project.rs` validates a target name as one word; `format_plan.rs` loses its own writer | 02, 03, 14, 19, 22 |
| `vibra-types` | `check/facts.rs` and one call from each of four files, two more from the dispatch and bound sites of `check/expr/dispatch.rs`; `CheckResult::facts`, `checked_edges` with site and instantiation; `check/literal.rs` and the written singleton of `check/declare.rs` read an atom's canonical value through the one accessor; `check/interfaces.rs` passes the target's tokens to the anchor derivation | 02, 03, 07, 12 |
| `vibra-interp` | `run_test` takes `Limits` (a work limit beside the memory budget) | 22 |
| `vibra-syntax` | `position.rs`, `slot.rs`, `canonical.rs` | 02, 07, 10, 17 |
| `vibra-fmt` | `fragment.rs` | 02, 07 |
| `vibra-diagnostics` | fix capability `@safe` for two codes ([Q21](spec-questions.md#q21-which-codes-gain-a-safe-fix)); the test `no_code_is_registered_as_fixable` becomes the list of the two | 32 |
| `vibra-schema` | seven payload modules, the query, index, and edit-plan schemas, the `$ref` layout of the command-result schema, the `approvals` field | 02, 09, 11, 15, 18, 33, 34, 35 |
| `vibra-cli` | the command modules, `--expect-revision`, `--expect-approval`, the output bound, the inventory flips, the `reference` data and examples | 02 and each command's step |
| `vibra-conformance` | three handlers, two operations, the manifest keys, the projection over the tool's JSON domain (Q60), the `m3` audit data; the 118 `test-run.vibon` observations that spell a selector are rewritten to the atom form | 02, 09, 15, 17, 44, 04 |
| `.github/workflows/ci.yml` | the lints step runs on macOS as well, since the adapter has `cfg(target_os = "macos")` code | 06 |

## 2. The identity and evidence argument

For every invariant the chapters state for M3: the layer that enforces it,
the layer that checks it again, the attack cases, and what would have to be
wrong for it to fail. An `ATK-` case is a host test; a `V2-` case is in the
corpus. The step in brackets owns the case. The theory each rests on is
named in the row; the sections after the table give the argument.

| # | Invariant | Enforced by | Re-validated by | Attack cases | It fails only if |
| --- | --- | --- | --- | --- | --- |
| I1 | A declaration's anchor identity is a function of its anchor alone: a body edit keeps it, a rename or move changes it, and so does every member's | `vibra-resolve::identity` (M1) | the claim and witness records carry the identity and the query reports it; every plan lists every changed identity in `postconditions` | `V2-TOOL-claim-body-edit-same` [08], `V2-TOOL-claim-rename-changes` [08], `V2-TOOL-edit-rename-postconditions-nominal` [30] | the anchor hashes a field that is not one of the six |
| I2 | A claim identity is a function of canonical content: comments, layout between tokens, the checkout's path, and the platform leave it; a signature, bound, default, guard, representation, implementation written in it for any receiver and its choice, the declaration order of a type's fields and cases, a member or case of a type or any change of its claim, an interface's member or associated type, or an entry's binding changes it: two declarations a client can tell apart without reading a body have different claims | `identity::claim` over `fragment::canonical_text`, signature records, and recipe identities | the 05 vector is a host test; the index and the approval carry the identity and agree with a recomputation from the formatted tree | `V2-TOOL-claim-comment-same` [08], `V2-TOOL-claim-layout-same` [08], `V2-TOOL-claim-signature-changes` [08], `V2-TOOL-claim-vector` [08], `V2-TOOL-claim-interface-bound-changes` [08], `V2-TOOL-claim-type-member-added` [08], `ATK-identity-crlf-same-claim` [08], `ATK-identity-path-independent` [08], `V2-TOOL-fix-identity-impl-receivers` [24], `V2-TOOL-fix-identity-field-order` [24], `V2-TOOL-fix-identity-member-claims` [24] | a non-canonical byte reaches the record, or a part of the contract has no field |
| I3 | A witness covers the bodies of one recursive group, the identity each name token of those bodies binds to (a name token binds exactly when what it names has an identity, a label that names an associated type included) and each choice the checker made for them, and the witnesses of what they resolve to or select, however far; equal witness implies equal meaning; an unrelated change leaves it; no witness depends on itself | `identity::witness`: strongly connected components over resolved references and checked edges, hashed as one unit with each member's `uses` and `choices` | the 05 vector's framing is a host test; a change in a dependency changes every dependent's witness and no other; swapping two imports' local names changes the witness of every caller whose text is unchanged; the group graph is checked acyclic after construction | `ATK-witness-vector-framing` [13], `V2-TOOL-witness-dependency-change` [13], `V2-TOOL-witness-selected-body-changes-caller` [13], `V2-TOOL-witness-checked-edge-cycle` [13], `V2-TOOL-witness-unrelated-same` [13], `V2-TOOL-witness-group-acyclic` [13], `ATK-witness-no-self-dependency` [13], `V2-TOOL-witness-alias-swap-differs` [13], `V2-TOOL-witness-selection-changes-caller` [13], `ATK-witness-uses-per-token` [13], `V2-TOOL-query-expand-references-label` [29] | an edge is missed, a choice is not exported, a component is split, or the record erases which token binds to which identity |
| I4 | The workspace revision hashes exact input bytes, so a change of line endings is a new revision while the claims are not | `vibra-workspace::revision` (M1) | `revisions.ps1 -Check` recomputes every expected revision from the case bytes with no engine code | `V2-TOOL-revision-crlf-differs` [08] | the snapshot normalizes bytes |
| I5 | A query answers from one captured revision, names it, and rereads no disk; a captured snapshot that reached a limit still names its revision | `WorkspaceCapture` is taken once; `query` takes the capture and no path | an architecture test lists every read of the filesystem in `vibra-workspace` and allows discovery, capture, and approvals, all through the one `FileTree` | `V2-TOOL-query-revision-named` [09], `V2-TOOL-query-nesting-limit` [09], `ATK-engine-reads-enumerated` [09] | a projection opens a file |
| I6 | A read-only command writes nothing and there is no store: after `check`, `query`, `eval`, `test`, `reference`, and every preview the tree is byte-for-byte equal, directory listing included, with a leftover reserved file present; a reader takes a lock on an existing coordination file and creates none; no derived file exists whose deletion changes source, approvals, identity, or execution | capture has no side effect: no cache, no file created on a read; the engine's only writer is the publisher | the write-site architecture test allows the publisher only; a host test compares a recursive listing and every byte before and after each read-only command, in a package with and without a coordination file | `ATK-read-only-tree-unchanged` [19], `ATK-edit-writers-enumerated` [19], `ATK-coordination-reader-writes-nothing` [19] | a command reads back a file the engine wrote, or a reader creates the coordination file |
| I7 | A plan applies only against the revision it was computed from, validated just before the first move by replaying every observation of the pre-state capture and of the staged capture against the live tree, the absences included: a difference is `@tool.stalePlan` with nothing written; of two writers planned from one revision exactly one applies | `edit::apply`: the caller's `--expect-revision` against the capture's revision; the exclusive hold on every package of the set from before the first read; the replay of every recorded observation (the digest of bytes read, a directory listing, a kind, an absence; those the overlay answered need none); every destination's bytes against the plan's document revision and each edit's fingerprint, read through the handle | the hold is the operating system's lock on the coordination file and dies with its holder; the result names the validated revision; nothing compares the pre-state's set of paths with the staged set | `ATK-edit-apply-expect-revision` [19], `ATK-edit-apply-stale-document` [19], `ATK-edit-apply-unedited-input-changed` [19], `ATK-edit-apply-absent-input-appeared` [19], `ATK-edit-apply-two-writers-one-revision` [19], `ATK-edit-apply-fingerprint-mismatch` [19], `ATK-edit-apply-observations-replayed` [19], `ATK-edit-apply-dependency-added-applies` [19], `ATK-edit-apply-overlay-input-changed` [19] | an observation is validated before the hold, an absence is not replayed, or a set of paths is compared in place of the observations |
| I8 | A destination's name never refers to a partial document, and a write's result is true: every new content is staged under a reserved name derived from its destination and flushed before one rename makes the name refer to it; the moves run in path order, each move followed by its directory's flush before the next move; a document is `written` once its move returned, the observable event, and `durable` once that flush returned, a separate statement; after a rename the writer checks through its staged handle that the destination names the object it staged, and reports a moved document whose object is not the staged one as a typed operational failure with its facts unavailable; a move that fails after another succeeded stops the write, and the result says which documents were written and which were not, with the revision captured from the tree as it is and the report marked as describing the plan; a flush that fails stops it with the moved document written and not durable; a write whose process dies between two moves reports nothing, so nothing false is said | the publish primitive of steps 05 and 06; `edit::apply` stages every document before the first move, moves in path order with a flush and an identity check after each, and reports `written` and `durable` per document | a failure injected at every point before the first move leaves every destination unchanged; a failure injected at each move leaves exactly the documents before it written and the result says so; a failure injected at each flush leaves the moved document written and not durable; an exchange of the staged object injected at the adapter seam is reported, not claimed; a kill between two moves leaves a tree the next command reads as it is and names by its own revision | `ATK-publish-failure-before-rename` [05], `ATK-publish-reader-keeps-old-bytes` [05], `ATK-publish-failure-injected` [19], `ATK-edit-apply-order-of-operations` [19], `ATK-edit-apply-written-per-document` [19], `ATK-edit-apply-move-failed-after-another` [19], `ATK-edit-apply-second-move-same-directory-failed` [19], `ATK-edit-apply-killed-between-moves` [19], `ATK-edit-apply-directory-flush-failed` [19], `ATK-edit-apply-installed-object-checked` [19], `ATK-edit-apply-several-documents` [19], `ATK-edit-apply-create-no-replace` [19], `ATK-posix-reserved-source-exchanged-identity` [06] | bytes are written under a destination's name, a document is reported written before its move returned, a flush failure is folded into the move's bit, a created document overwrites an arrival, a destination's object is not checked after the rename, or a failed move is reported applied |
| I9 | The engine writes only through the publisher, under the workspace root, through the held root directory, one real name at a time, following no link, accepting no alias, refusing a destination with more than one hard link, creating a directory only for a module or an `approvals/` the plan creates, and creating a coordination file only as a writer | `publish_source` and `publish_approval` open the root once with `vibra-fs-scope` and reach every destination's directory one name at a time; the reserved file is created, written, renamed, and removed relative to that held directory | the write-site architecture test; the attack rows read the tree after a refusal | `ATK-publish-symlink-refused` [05], `ATK-publish-alias-refused` [05], `ATK-publish-hard-link-refused` [05], `ATK-posix-no-follow` [06], `ATK-posix-real-name` [06], `ATK-edit-apply-dotdot-refused` [19], `ATK-edit-writers-enumerated` [19], `ATK-edit-apply-no-create-no-remove` [19], `ATK-coordination-file-permanent` [19] | a path is joined and reopened by name |
| I10 | A source publication reaches the modules of the local units, a module created under one of their roots, the project file of a local package, and a confined file that is no module and no project file for syntax-only formatting, decided from the unit list of the snapshot captured under the hold, never from the plan's path; a vendored tree, the lock, `approvals/`, a reserved name, and `@std` are never destinations; an approval is written by `publish_approval` to the one destination its target's name derives | `slot::resolve`: the subject's unit is local; `publish_source`: the destination is a module, a module to create, a project file, or a syntax-only file of the captured snapshot's tree; `publish_approval`: the path is computed from the target | a plan whose document is none of these is refused before the first move | `V2-TOOL-edit-std-subject-invalid` [17], `V2-TOOL-edit-vendored-subject-invalid` [17], `V2-TOOL-edit-path-dependency-subject` [17], `ATK-edit-apply-vendored-refused` [19], `ATK-edit-apply-destination-not-a-module` [19], `ATK-edit-apply-project-file` [19], `ATK-fmt-write-standalone-vibon` [19] | a destination path escapes the unit check |
| I11 | The report is the tool's: every plan's `postconditions`, `voids`, and `documents` are computed from the snapshot before and the staged snapshot after, the staged snapshot captured through the staged tree by the same discovery, layout rules, and whole-workspace check as a real one, never from the operations' text; the applied result repeats them | `edit::plan` captures the staged tree, checks it whole, recomputes every identity, row, admission ceiling, approval, and per-use fact of the local units, and lists each difference by kind; `edit::apply` returns the plan it validated | the index of the resulting snapshot agrees with `postconditions[].after`; a fresh `check` after an applied plan states exactly the approvals `voids` named as stale, and reports exactly the plan's `resultingDiagnostics`, an untouched module's included | `V2-TOOL-edit-rename-postconditions-nominal` [30], `V2-TOOL-edit-rename-claim-of-callers` [30], `V2-TOOL-edit-replace-body-postconditions-witness-only` [17], `V2-TOOL-edit-replace-performs-postcondition-ceiling` [17], `V2-TOOL-edit-replace-body-postcondition-effects` [17], `V2-TOOL-edit-project-effects-insert` [17], `V2-TOOL-edit-project-dependency-insert-captured` [17], `V2-TOOL-edit-project-root-added-captured` [17], `V2-TOOL-edit-insert-file-directory-collision` [17], `V2-TOOL-edit-insert-case-untouched-match-incomplete` [17], `ATK-edit-report-recomputed` [17] | identities are compared by spelling, a report field is copied from the operation, or the staged check is scoped to the touched modules |
| I12 | An approval names what it approved and is stale when a pinned file, the entry's claim, a binding, or the toolchain changes, or when a selector of it names no declared test; the pinned set is decided by source kind from the records the snapshot read, never from a list and never including an approval or the toolchain record; a cause the captured bytes decide makes it stale whatever was checked | `approval::pinned` and `approval::state` at every command that takes a snapshot, and `admit_test_run` on the path every test run takes | the digests are recomputed from the snapshot's bytes, never read from a cache; every envelope states each approval's state and every known cause as a fact | `V2-GRANT-approval-current` [14], `V2-GRANT-approval-stale-test` [14], `V2-GRANT-approval-stale-helper` [14], `V2-GRANT-approval-stale-project-file` [14], `V2-GRANT-approval-stale-dependency` [14], `V2-GRANT-approval-stale-claim` [14], `V2-GRANT-approval-stale-toolchain` [14], `V2-GRANT-approval-unapproved-binding` [14], `V2-GRANT-approval-pinned-set-by-kind` [14], `ATK-approval-lock-pinned-when-read` [14], `ATK-approval-pinned-set-first-renewal-two-targets` [14], `V2-RUNTIME-run-stale-approval-refused` [14], `ATK-approval-byte-cause-decides-unchecked` [14], `ATK-approval-fmt-syntax-only-states` [14] | a command takes a snapshot without stating its approvals, the pinned set is built from a list of paths, or a known byte cause is reported unchecked |
| I13 | An approval refuses nothing by itself; a pin does: without `--expect-approval` a stale approval is a stated fact and never a diagnostic, an edit that voids an approval is applied and its plan and result name the approval and the cause; with it, a missing, replaced, or stale approval refuses the command before its plan, beside every other precondition that does not hold, and an edit whose result would void the pinned approval is refused with nothing written | `approval::voided` on the staged snapshot fills `voids`; `approval::pin::admit`, through `preconditions`, before the plan, `admit_result` before the first move | a `check` after an unpinned applied edit states as stale exactly the approvals `voids` named and raises no diagnostic; the pinned refusal leaves every byte unchanged | `V2-TOOL-edit-replace-test-voids-approval` [17], `V2-TOOL-edit-replace-under-approval-no-void` [17], `V2-TOOL-edit-rename-into-tests-voids` [30], `ATK-edit-apply-unpinned-approval-voided` [19], `ATK-edit-apply-pinned-approval-denied` [19], `ATK-edit-apply-stale-approval-stated` [19], `ATK-fmt-write-pinned-denied` [19], `ATK-fmt-write-unpinned-voids` [19], `ATK-approval-state-stated` [14] | `voids` is computed from the plan's paths instead of admission over the staged snapshot, the pin is checked after a move, or a stale approval becomes a diagnostic without a pin |
| I14 | A tool grants no authority and an observation restores none: `approve` acquires nothing, a query's authority projection is data, an approval document is data | `present` reads the `BindingPlan` and never calls `admit` or `start`; `query::effects` builds projections from recipes; the approval decoder yields a record | no `Context` is constructed outside `run` and the test runner, which the M2 architecture tests already pin | `ATK-approve-no-acquisition` [18], `ATK-query-authority-is-data` [21], `ATK-approval-no-signature-is-data` [14] | a presentation constructs a broker |
| I15 | Evaluation runs no procedure or plan, makes no grant, and uses no ambient authority: the subject is a `fn`, the interpreter has no host context, each call runs against a fresh snapshot | `eval`: the subject's kind is `@fn`; `vibra_interp::evaluate` with no `HostContext`, as compile-time evaluation runs | the ambient-reads architecture test already allows host APIs under `vibra-host/src/system/` only | `V2-TOOL-eval-proc-subject-invalid` [15], `V2-TOOL-eval-plan-built-not-run` [15], `ATK-eval-no-host-context` [15], `V2-TOOL-eval-fresh-snapshot` [15] | a subject with a `proc` kind passes the kind check |
| I16 | Every evaluation and every test item ends within a stated work and memory limit with an incomplete outcome, never a program value; an operation of the test world is charged deterministically | `eval` under 10,000,000 reductions and the default memory budget; the test runner's per-item reduction budget ([Q27](spec-questions.md#q27-a-work-limit-for-a-test-item)), passed to the interpreter's test entry | `limits.reached` names each limit; the other items of a suite keep their results; the suite's verdict follows the chapter's precedence | `V2-TOOL-eval-reductions-limit` [15], `V2-TOOL-eval-memory-exhausted` [15], `V2-PROJECT-test-reductions-limit` [22], `V2-PROJECT-test-reductions-other-items-run` [22], `V2-PROJECT-test-world-operations-charged` [22] | a limit is checked after the work, or the test entry is built with no bound |
| I17 | Every command's output is bounded: when the bound is reached the command emits the frozen exhausted envelope, a valid document that fits by construction and states what was committed, never truncated JSON | `render::emit` writes into a counting sink and, at the bound, emits `Envelope::exhausted()` ([Q28](spec-questions.md#q28-the-output-limit-of-every-command)) | every exhausted payload is a fixed-size document; a host test validates each command's | `ATK-output-bound-oversized-scalar` [02], `ATK-output-bound-oversized-item` [02], `ATK-output-bound-applied-edit` [19], `V2-TOOL-query-index-bounded` [33] | an exhausted payload carries a field that grows with the input |
| I18 | A structural fact never implies the source checked; each semantic field is `exact`, `recovered`, or `unavailable` on its own, established by the layer that decides it; a complete fact stays `exact` beside an unrelated broken module; a rejected body shows no exact rows | `check::facts` records a status per field; `finish_body` finalizes effects after the verdict; `query::semantic` projects them | a position inside recovery, a node with mixed statuses, and a position in a sound module of a broken workspace are rows | `V2-TOOL-query-position-in-recovery` [10], `V2-TOOL-query-semantic-beside-broken-module` [16], `V2-TOOL-query-mixed-status-node` [16], `V2-TOOL-query-rejected-body-no-rows` [21] | a node carries one status for every field, or an effect fact is recorded before the body's verdict |
| I19 | A position offset is on a character boundary, at most the end of the file; the smallest containing node wins, a zero-width recovery node first, the deepest then source order | `vibra-syntax::position` | the structural record's `span` contains the offset, or equals it at the end | `V2-TOOL-query-position-boundary` [10], `V2-TOOL-query-position-end-of-file` [10], `V2-TOOL-query-position-inside-scalar` [10], `V2-TOOL-query-position-past-end` [10] | the search uses closed spans |
| I20 | A target's authority is presented from the project file alone: every rule of every policy, every limit, every startup read, and the two design limits, and nothing a run would learn | `present` over the `BindingPlan` and the normalized policies | the presentation's recipe identities equal those of the startup record of a run of the same project | `ATK-approve-presents-every-rule` [18], `ATK-approve-design-limits-shown` [18], `ATK-approve-from-project-alone` [18] | the presentation reads the environment |
| I21 | A changed binding under an approval is `@grant.invalidBinding` at the recipe, once; every other voiding is `@project.staleApproval` once; one fault is reported once | `approval::admit` in the order of [Q9](spec-questions.md#q9-the-code-of-a-void-approval) | the corpus rows of each voiding have exactly one error | `V2-GRANT-approval-unapproved-binding` [14], `V2-GRANT-approval-one-fault` [14] | both checks run on one fault |
| I22 | Every machine output validates against its schema, on the denied, stale, malformed, pending, and exhausted paths included | `Envelope::to_validated_json` before anything is written | a host test drives every command through every ending and validates each envelope | `ATK-schema-every-ending` [44] | a payload is rendered outside the envelope |
| I23 | Every new persistent document decodes its example and round-trips to its canonical bytes, and the hash vectors of 05 hold over their placeholder records | the decoders of `@approval.v2`, `@index.v2`, the plan schema; the framing tests of the two vectors | the `spec_examples` test of `vibra-conformance` reads the chapter examples | `V2-GRANT-approval-round-trip` [14], `V2-TOOL-index-round-trip` [33], `V2-TOOL-edit-plan-schema` [11], `ATK-witness-vector-framing` [13] | a canonical document (the `@index.v2` VIBON document, which defines the index, among them) writes a field out of its schema order, or a JSON form, as the `index` member of a query payload, holds the records of a list in another order than its document; the members of a JSON object carry no order, and the envelope writes them as every envelope does |
| I24 | The references equal the implementation: every document `reference` prints is computed from the reader's tables, the registry, the inventory, and the schemas at the call, nothing generated is committed, and every checked example gives its registered verdict | `vibra-cli::reference` reads the tables; the examples are embedded data with a registered verdict each | a host test runs every example through the engine; another checks that the one committed README names exactly the kinds the command accepts | `ATK-reference-example-verdicts` [36], `ATK-reference-card-lists-from-data` [36], `ATK-reference-readme-kinds` [35] | a list of the card is typed by hand, or a generated file is committed |
| I25 | The repair scenario's evidence is registered before it is gathered: the seed is sealed, the runner sees machine-mode CLI only through a wrapper that admits every ruled edit operation by shape, the pass rule grades the loop and what the run changed (the declarations with an own change of text, claim, or own use and choice facts, a witness changed through a dependency listed as propagated and not counted; the union of every document written by every application, interrupted ones included, read from the envelopes beside the grader's own comparison of the whole tree and the index) into one of three registered outcomes, and the controls are frozen first, each negative the same edit as its positive twin with one condition changed | the registration of step 39, the wrapper and controls of step 40 | the record of step 43 names the freeze commit and every command the runner issued, and compares the whole tree with the frozen baseline; a one-body repair with a real caller grades `repaired`, and a collateral write later restored grades `repairedWithOtherEdits` | `ATK-repair-wrapper-refuses-other-commands` [40], `ATK-repair-wrapper-admits-every-operation` [40], `ATK-repair-wrapper-pins-approval` [40], `ATK-repair-seed-sealed` [41], `ATK-repair-control-unrelated-edit` [40], `ATK-repair-grade-propagated-witness` [40], `ATK-repair-control-collateral-reverted` [40] | a choice is made after a result is seen, the grade reads the end state alone, a propagated witness counts as an own change, or a collateral edit is not graded |
| I26 | An approval is checked against a pin the writer of the tree cannot reach: every envelope states the approvals it found, and with `--expect-approval D` one function decides, on the snapshot the command read first before it plans, runs, or writes, and again on a writer's result before its first move, that `D` exists, is current for the pre-state, is the approval of the command's target or in force for its own, and stays current in a writer's result; an empty voiding list is never admission; a renewal never runs under the pin it would replace | `approval::pin::{admit, admit_result}` and `admit_test_run` under the command line's `Expectations` ([Q40](spec-questions.md#q40-the-approval-pin-and---expect-approval)) | the repair wrapper supplies the pinned identity on every command; the grader compares the approval's bytes with the baseline | `ATK-approval-expected-current` [14], `ATK-approval-expected-missing` [14], `ATK-approval-expected-replaced` [14], `ATK-approval-expected-absent-without-option` [14], `ATK-approval-envelope-names-identity` [14], `ATK-pin-run-target-mismatch` [14], `ATK-pin-empty-voids-not-admission` [14], `ATK-edit-apply-pin-missing-refused` [19], `ATK-edit-apply-pin-stale-refused` [19], `ATK-approve-write-pinned-renewal-refused` [20], `ATK-repair-wrapper-pins-approval` [40] | a command path checks the snapshot without the expectations, or a writer checks identity equality and not currency |
| I27 | A test result says which approval it ran under and whether its selection equals, covers, or is a part of the approved selection, so a narrower rerun is never mistaken for the acceptance run; a selected and a whole-suite run are both admitted under approvals | `admit_test_run` on the `check_selection` path | the `test` payload's `approvals`; the repair grader reads the relation of the final rerun | `ATK-test-selection-equal` [14], `ATK-test-selection-covers` [14], `ATK-test-selection-part` [14], `ATK-test-selection-other` [14], `ATK-test-selected-run-admitted` [14], `ATK-test-whole-suite-admitted` [14] | a test run reaches the runner without the hook |
| I28 | Every edit is well-formed by construction: new text is parsed as exactly the kind of node its slot holds and must be consumed whole; the node is placed in the document's tree, the tree is printed by the formatter, and the printed document parsed again equals the composed tree in canonical form: the node at the slot, and every subtree the composition did not touch, of the same canonical shape (equal canonical text, comments by attachment), so the formatter's own rewrites are no change of shape; no text is spliced into text, and no plan produces a document the reader rejects; a fragment error is a syntax rejection of the operation, distinct from a checker rejection of the result; an ill-formed operand is invalid input with nothing staged | `vibra-syntax::slot::{parse, compose, same_shape}`; `slot::resolve`; `edit::plan` | a plan is writable only after the shape check; a body ending in a line comment and a `use` inserted under a leading comment keep their shape; a `performs {}` the formatter drops and an atom part it respells pass the check; a text with a trailing token, an unterminated literal, a section where a statement belongs, or two declarations is a syntax rejection with `plan: null` | `V2-TOOL-edit-replace-text-closes-early-syntax` [17], `V2-TOOL-edit-replace-text-is-section-syntax` [17], `V2-TOOL-edit-replace-text-two-declarations-syntax` [17], `V2-TOOL-edit-replace-text-unterminated-string-syntax` [17], `V2-TOOL-edit-replace-body-line-comment-shape` [17], `V2-TOOL-edit-insert-use-under-comment-shape` [17], `V2-TOOL-edit-replace-empty-performs-shape` [17], `V2-TOOL-edit-replace-atom-respelled-shape` [17], `V2-TOOL-edit-remove-returns-invalid` [17], `ATK-edit-slot-parse-consumes-all` [17], `ATK-edit-slot-places-section` [17], `ATK-edit-compose-no-splice` [17] | text is spliced into the document, the printed document is not parsed again, or the check compares tokens where the formatter may rewrite them |
| I29 | The scoped adapter gives the same guarantees on Linux and macOS as on Windows wherever the platform can (no link followed, the real name checked, exclusive creation, replacement by one rename, creation of a destination by a rename that replaces nothing, the hard-link limit, no mount crossing, no remote volume, a lock that dies with its holder) and refuses as `Unsupported` where it cannot; a cross-device move, a destination that is a directory, and an occupied name on exclusive create or no-replace rename are refused with no fallback; a real name or a mount identity that cannot be established fails closed; every known difference is the one the platform table records, and the exchanges the by-name calls `renameat` and `unlinkat` cannot detect are exactly the three the table names | `vibra-fs-scope::posix`, the same surface as `windows`, every call through the `sys::Calls` seam | the publish rows and M2's `ATK-fs-*` and `ATK-run-*` rows run on the three platforms in the pull request's checks, each asserting its platform's recorded outcome; the scripted seam drives every refusal branch on every platform | `ATK-posix-no-follow` [06], `ATK-posix-real-name` [06], `ATK-posix-exclusive-create` [06], `ATK-posix-create-no-replace` [06], `ATK-posix-rename-replaces` [06], `ATK-posix-hard-link-refused` [06], `ATK-posix-mount-crossing-refused` [06], `ATK-posix-remote-volume-refused` [06], `ATK-posix-directory-leaf-admitted` [06], `ATK-posix-cross-device-refused` [06], `ATK-posix-rename-target-not-a-file` [06], `ATK-posix-exchange-undetected-recorded` [06], `ATK-posix-remove-swapped-entry` [06], `ATK-posix-uncertain-name-fails-closed` [06], `ATK-posix-independent-scan` [06], `ATK-posix-lock-dies-with-process` [06], `ATK-posix-seam-every-branch` [06] | a POSIX call is given a path instead of a descriptor and a name, a branch is reachable only on a prepared volume, or the documentation claims to detect an exchange it cannot |
| I30 | Every workspace-reading command, syntax-only `fmt` included, reads either the tree before a write or the tree after it, for writes made by vibra, in every local package of its set: a file belongs to the package of the nearest `project.vibon` above it and no target root lies in another package's directory, so one lock per package is one lock per file; a reader holds a shared lock on every package of the set from before its first read until its capture is complete, a writer holds an exclusive lock on every package of the set from before its first read until its last move, the hold being one value the capture returns to the command, which releases it (a reader when its capture is complete, `run` and `test` before the program or the first item starts, a writer after its last move); locks are acquired in the byte order of the packages' real root paths once discovery has settled the set, the lock is the operating system's and dies with its holder, and a reader that started with no coordination file discards its capture when the file has appeared | `edit::coordination::{acquire, release}` around `snapshot.rs::capture`, whose `Hold` the command owns, and inside `edit::apply`; the layout rule of discovery | a reader suspended across an entire write over two packages, a dependency-root writer during the parent's hold, a set that grows during discovery, two writers whose discovery orders differ, a command invoked on a dependency's own directory while the parent writes into it, a lock file replaced after it was opened, a child process, a holder that is killed, and a program started after its capture are host tests; two packages over one directory are refused at capture; no command asks a person to remove a lock | `ATK-coordination-reader-holds-across-capture` [19], `ATK-coordination-writer-blocked-by-reader` [19], `ATK-coordination-reader-blocked-by-writer-busy` [19], `ATK-coordination-first-write-race` [19], `ATK-coordination-dependency-root` [19], `ATK-coordination-dependency-writer-after-validation` [19], `ATK-coordination-discovery-grows-set` [19], `ATK-coordination-one-order` [19], `ATK-coordination-dies-with-process` [19], `ATK-coordination-fmt-syntax-only-holds` [19], `ATK-coordination-run-releases-before-program` [19], `ATK-coordination-lock-identity` [19], `ATK-coordination-lock-not-inherited` [19], `ATK-coordination-concurrent-first-creation` [19], `ATK-coordination-lock-not-regular-refused` [19], `V2-PROJECT-target-root-under-nested-project` [02], `V2-PROJECT-nested-marker-under-target-root` [02], `ATK-posix-lock-dies-with-process` [06], `ATK-publish-lock-shared-exclusive` [05], `ATK-publish-lock-identity` [05] | a package is read before its lock is taken, a lock is released before the capture ends, a file lies in two packages, a writer moves a file in a package it does not hold, two commands take their locks in two orders, or a lock outlives its process |
| I31 | No write is begun whose report cannot be returned: every writing command, `approve --write` included, renders the largest result its write can end with (the full report with every document's bits, the revision, and one failure record of bounded size) into the bounded sink before its first move, and when it does not fit nothing is written and the outcome is the output limit's refusal naming the bound; the applied result carries the full report; the exhausted envelope, which strips the plan, is never emitted after a move; a preview before a write is not required | `render::fits` on the interrupted envelope before the first move of `edit::apply` and of `write_approval`; `REASON_LIMIT` | a hook that inflates the report leaves every byte unchanged; a direct write carries the same report a preview would; a second-move failure in a plan at the size boundary returns the whole interrupted envelope | `ATK-output-bound-applied-edit` [19], `ATK-output-bound-interrupted-at-boundary` [19], `ATK-edit-apply-direct-write-carries-report` [19], `ATK-edit-apply-same-revision-different-operations` [19], `ATK-approve-write-oversized-refused` [20] | the report is rendered after a move, or the bound is checked on the applied result alone |
| I32 | The conformance projection is total on the tool's JSON domain and refuses outside it: an object's keys are ordered canonically, the empty object is the empty dict, a number is an integer written with no fraction and no exponent within the safe range, and any other number is refused | `vibra-conformance::projection` ([Q60](spec-questions.md#q60-the-domain-of-the-vibon-projection)) | two serializations with reordered keys project equal; the boundary numbers project as stated; an envelope member holding `{}` projects to `[:]`; a fraction, an exponent, or a number beyond the range is refused | `ATK-projection-reordered-keys` [02], `ATK-projection-boundary-numbers` [02], `ATK-projection-empty-object` [02], `ATK-projection-out-of-domain-refused` [02] | a key order or a spelling reaches the projected value, or `{}` projects to a record |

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
- **Validation of the read set by replay (I7).** A writer states the
  version it read (`--expect-revision`, the plan's document revisions, each
  edit's fingerprint), and just before its first move it repeats every
  observation its captures recorded (the digest of bytes read, a directory
  listing, a kind, an absence) against the live tree; one difference aborts
  without writing. Replaying observations is what a transaction's read set
  means: a set of paths cannot say what was read of a path, so two captures
  that consulted different paths for one revision are no conflict, while a
  byte that changed in a file only the staged capture read is. The hold
  excludes every vibra writer, so of two writers planned from one revision
  exactly one commits and the other is stale; an editor or another tool is
  outside the hold, and against those the window is the interval between
  the last replayed observation and the move.
- **Conservative strict two-phase locking (I30).** Every command locks its
  whole package set before its first read and keeps every lock until its
  capture ends, or until its last move for a writer: no lock is acquired
  after one is released (two phases), the set is complete before the first
  read (conservative), and a writer's locks outlive its last write (strict).
  That schedule is serializable, so every capture reads the tree before a
  write or after it. The resource hierarchy excludes deadlock: every
  command acquires its locks in one total order, the byte order of the
  packages' real root paths, and a set that grows during discovery is
  released whole and reacquired in that order. Progress under contention is
  not guaranteed; a bounded non-blocking acquisition turns waiting into a
  retryable typed outcome (`@project.busy`) instead of a wait. The
  operating system's file lock is a reader-writer lock the kernel releases
  when its holder dies, so it cannot go stale and needs no owner, no
  takeover protocol, and no person. The first-write race is closed by
  monotonicity: the coordination file, once created, is never removed, so
  "absent at the end of my read" implies "no writer reached a move during
  my read".
- **Why there is no transaction manager (I8).** Atomicity over several
  files across a crash needs write-ahead logging, which is a transaction
  manager: a durable redo record, a recovery procedure, a replay every
  reader must honour, and an authority question about who may write the
  record. The honesty the principle asks for does not rest on it: anything
  can change the tree behind the tool, so every command derives what it
  says from what it reads. What the write path owes is isolation between
  vibra commands, which the locks give, and a true result, which the
  per-document `written` indicator gives: a destination's name never refers
  to a partial document, because every new content is flushed under a
  reserved name and one rename makes the name refer to it; a write says
  which documents it moved; a write whose process died between two moves
  issued no report, so nothing false was said, and the next command reads
  the tree as it is. What that gives up is stated once, as the limit of
  item **A tree between two moves** below.
- **Confinement to the opened object (I9, I10, I29).** The same rule the
  drivers of M2 follow: authority is a held directory handle or descriptor,
  a request is resolved one real name at a time from it, and nothing is
  reopened by path. The destination is decided from the captured
  snapshot's own unit list, so a plan's path never names what the publisher
  writes. On POSIX the same rule is `openat` with `O_NOFOLLOW` from a held
  descriptor, the real name read back from the parent's entries, and
  `renameat` and `unlinkat` relative to the held parent; what POSIX does
  not give is an operation on the object that was checked, which the
  platform table records with the three exchanges that cannot be detected.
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
- **A tree between two moves.** A plan over several documents is written
  document by document, and no transaction manager stands behind it
  ([Q15](spec-questions.md#q15-an-edit-over-several-documents)). An editor
  or version control that reads the tree between the first and the last
  move sees some documents new and some old; a vibra process that dies
  between two moves leaves that tree behind. No command issued a report for
  it, so nothing false was said; the next command reads it as it is and
  names it by its own revision; a caller's `--expect-revision` does not
  match it; version control shows it. Under a pin the limit has one more
  sentence: the pin admits the result of a completed write, and an
  interrupted write can leave the pinned approval stale, which every later
  command states and a pinned command refuses.
- **Writers outside the hold.** An editor or another tool that changes a
  file between the last replayed observation and the move of that file is
  not detected.
- **A written document that is not durable.** A directory flush that fails
  after a move leaves the document written and `durable: false`; nothing
  flushes it again, and whether its entry survives a power loss is the
  platform's to say ([Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves)).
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
- **The POSIX by-name window.** `renameat` and `unlinkat` act on a name,
  and three exchanges inside the held directory cannot be detected by the
  adapter: a destination exchanged and then overwritten by the staged
  bytes, a removed name whose object was exchanged, and a name moved inside
  the held directory after its scan (**Platform differences**). Nothing
  outside the held directory is reached by any of them.
- **The coordination file's object.** The lock holds among vibra commands
  that lock the same object. A program that removes or replaces
  `.vibra-lock` is outside the guarantee, as any write behind the tool is
  ([Q56](spec-questions.md#q56-the-coordination-file)). That includes a
  program that rewrites a destination between its byte check and its
  move: the move replaces those bytes, and the tree read again after the
  last move is the plan's result, so the write answers as applied.
  Closing that interval needs a compare-and-exchange of a name's content,
  which no platform gives; any other change after the replay leaves a tree
  that is not the plan's result, and the write says so.
- **Wall-clock time.** No service has a time limit
  ([Q29](spec-questions.md#q29-a-time-limit)).

## 3. The edit path on real files

**The preview.** A plan is computed against the capture's revision. Every
subject is resolved to a slot by the one resolver of
[Q48](spec-questions.md#q48-the-slot-subject-grammar): the document, the
span the node occupies (empty for an absent optional section, for the end
of a container, or for a module whose file does not exist), and the kind
of node the slot holds. The place of an absent section is computed by one
function, `vibra_syntax::slot::section_spans`, which the resolver and
`slot::compose` share: after the last written part of its construct that
precedes it in canonical order (a `case` where `of` stands), else after the
head; an empty place lies only in a node that holds it strictly inside, so
it is its construct's and never a neighbour's. Every text is parsed as that kind by
`vibra_syntax::slot::parse`, consuming the whole text; a parse fault, an
unterminated string or doc string, or a token after the node is a syntax
rejection of the operation, `@command.diagnostics` with the syntax
diagnostics located in the text and `plan: null`, and nothing is staged
([Q1](spec-questions.md#q1-how-an-agent-changes-code)). The parsed node is
placed in the document's tree by `slot::compose`, never spliced into its
text; the formatter prints the composed tree; the printed document is
parsed again and `slot::same_shape` requires that it equal the composed
tree in canonical form: the edited slot holds the node, and every subtree
the composition did not touch is the one the composed tree holds there,
**canonical shape equality**: two nodes have one shape when their
canonical texts ([Q2](spec-questions.md#q2-canonical-source-text)) are
equal, and comments are compared by attachment, each before the form it
preceded; the nodes on the path from the root to the slot differ by the
edited slot alone, since editing a body changes the canonical text of its
declaration and module. The check
compares no tokens, because the formatter may rewrite them: an empty
`performs {}` it drops and an atom part it respells are no change of
shape. A plan is writable only after that check. The property behind it is
the formatter's: printing a tree and parsing the print gives the tree back
up to its own normal form (the formatter is idempotent and preserves
meaning, chapter 01), so a fragment that would change shape under splicing
(a body ending in a line comment, a `use` inserted under a leading comment)
keeps its shape under composition.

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
staged capture records every observation the base tree answered, which the
write path replays before its first move
([Q51](spec-questions.md#q51-the-observations-a-capture-records-and-the-commit-replays)).
When a project edit prevents a complete staged capture (the new project file
does not decode, or its roots overlap), the plan carries the capture's
diagnostics as `resultingDiagnostics`, `postconditions` is empty, `voids`
keeps every void the bytes alone decide (an approval whose pinned file the
plan changes, cause `@file`) and the remaining facts are unavailable,
`complete` is `false`, and under a pin the write is refused as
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
the handle closes or the process dies. The schedule is conservative strict
two-phase locking over the whole package set:

- **The set.** A command's package set is every local package its capture
  reads: the invoked root, every `@path` dependency reached from it, and
  any package a staged project edit adds. A file belongs to one package,
  the one whose `project.vibon` is the nearest above it, and the layout
  agrees: a target root, and any directory walked beneath one, lies at or
  beneath no directory inside the project root that holds another
  `project.vibon` (`@project.invalidTargetRoot` at the `root` value,
  related to the marker; the chapter 04 row of the batch), so no file is
  read or written under two packages' locks. A syntax-only file is held
  through its own package, the nearest marker above it, which is in the
  set or the file is no destination.
- **A reading command** holds a shared lock on every package of the set
  from before its first read until its capture is complete, the staged
  capture of a preview included. Not package by package: all of them,
  until the last input of the whole capture.
- **A writing command** (anything given `--write`) holds an exclusive lock
  on every package of the set from before its first read until its last
  move. There is no upgrade from reader to writer and no capture outside
  the locks: the plan is computed and written inside one hold.
- **One owner.** The hold is one value, `coordination::Hold`, which
  `capture` returns beside the snapshot and releases itself only to
  reacquire a larger set inside its loop. The command owns it: a reader
  releases it when its capture is complete, `run` and `test` before the
  program or the first test item starts, so nothing is held while a user's
  program runs; `edit::apply` and `write_approval` own it from the capture
  through the last move and release it after the last flush or at their
  refusal. Step 02's seam returns the hold; it does not release it.
- **One order.** Locks are acquired in the byte order of the packages'
  real root paths. The set is known only after project files are read, so
  a command acquires what is known (the invoked root), discovers, and when
  the set is larger than what is held releases everything and starts again
  with the larger set, at most three rounds, then `@project.busy`.
- Neither waits long: an acquisition is tried without blocking
  (`LOCKFILE_FAIL_IMMEDIATELY`, `LOCK_NB`) up to twenty times at intervals
  of 100 ms, two seconds in all, and then the command answers
  `@project.busy` (`@command.operationalFailure`, status `unknown`,
  `workspaceRevision: null` for a reader, `applied: false` for a writer,
  nothing changed), a typed outcome the caller retries; it never says the
  workspace is broken, because it is not. Progress under contention is not
  guaranteed.
- A reader that finds no coordination file for a package takes no lock for
  it and creates nothing. After its last read it looks once more, per
  package of the set: if the file has appeared, a writer has started in the
  interval, and the reader discards its capture and begins again (now
  taking the shared lock). This closes the first-write race: a writer
  creates the file before it takes its exclusive lock and before it moves
  anything, and the file is never removed, so a reader that finds no file
  at its end overlapped no writer that reached a move, and a reader that
  finds one may have, and retries. Three retries exhaust into
  `@project.busy`.
- **What the lock assumes.** The coordination file is on a local
  filesystem, which the root's own check establishes; it is opened by its
  exact confined name without following a link and must be a regular file
  with one link, else `@project.ioError` at the file; after acquiring, the
  holder checks that the name still names the object it locked (the volume
  serial and file index, or the device and inode, agree) and retries
  otherwise; the handle is not inherited by a child process (no inheritance
  on Windows; `O_CLOEXEC` on POSIX, where a child being started holds a
  copy until it executes); concurrent first creation is an
  exclusive create whose loser reopens the winner's file. A program that
  removes or replaces the file is outside the guarantee, as any write
  behind the tool is.
- A command invoked on a `@path` dependency's own directory coordinates
  through that package's file, which is in the parent's set whenever the
  parent reads the dependency. So the invariant holds for both: **every
  workspace-reading command, syntax-only `fmt` included, reads either the
  tree before a write or the tree after it**, for writes made by vibra, in
  every local package of its set (invariant I30).
- Because the lock dies with its holder, no lock is ever stale and nothing
  asks a person to remove one.
- Reading commands still write nothing: taking a lock on an existing file
  is not a write, and they create no file (invariant I6). The coordination
  file is the one artifact the tool leaves in a package, one line of a
  `.gitignore`.

**The write path.** A command given `--write` does everything inside one
exclusive hold over its package set, in this order, stopping at the first
refusal with nothing written:

1. The exclusive locks, with the discovery rounds above; `@project.busy`
   when one is not granted within the bound; and the capture.
2. `--expect-revision`, when given, against the capture's revision (none
   when the capture failed, which no expected revision equals), else
   `@tool.stalePlan`.
3. The pin admitted on the pre-state (`approval::pin::admit`), refusing as
   `@project.staleApproval` or `@grant.invalidBinding`; where the capture
   failed no approval is current, so the pin does not hold. The expected
   revision and the pin are preconditions on the capture alone, decided
   together before anything else the command does
   (`approval::pin::preconditions`): every one that does not hold is stated
   in the one refusal, in the envelope's order.
4. The plan computed on the capture (**The preview**): the staged tree, the
   whole check, the report; a syntax rejection, an invalid plan, or an
   invalid subject is answered here.
5. The largest result the write can end with rendered into the bounded
   sink of [Q28](spec-questions.md#q28-the-output-limit-of-every-command):
   the interrupted envelope, the full report with every document's
   `written` and `durable` bits, the revision, and one failure record of
   bounded size (the code, the plan's longest document path, a reason cut
   to `REASON_LIMIT`), which the applied envelope never exceeds; when it
   does not fit `outputBytes`, nothing is written and the outcome is the
   exhausted envelope with `applied: false`
   ([Q58](spec-questions.md#q58-no-write-without-its-report)). After a
   move the exhausted envelope is never emitted: the fallback that strips
   a plan is a refusal before the first move and nothing else.
6. The pin admitted on the staged result (`admit_result`), refusing as
   `@tool.actionDenied`; a plan with `complete: false` under a pin is
   refused related to the capture fault.
7. Every destination decided by the destination rule (**Confinement**) and
   reached from the root one real name at a time, then preflighted
   (`ScopedParent::preflight`: a directory or a link in its place, a
   second hard link, another device or mount, the read-only attribute on
   Windows), a refusal being `@module.ioError` at offset 0 of the module or
   `@project.ioError` for a project file, with the cause.
8. Every recorded observation of the pre-state capture and of the staged
   capture replayed against the live tree
   ([Q51](spec-questions.md#q51-the-observations-a-capture-records-and-the-commit-replays)):
   the digest of every file read, the approval documents included, every
   directory listing as the base tree answered it (a listing the overlay
   extends is recorded as the base listing before the overlay is applied),
   every kind, every absence; a difference is `@tool.stalePlan`. An
   observation the overlay answered whole needs none. Each destination's
   bytes, read through its handle, must equal the plan's document revision
   and each edit's fingerprint, else `@tool.stalePlan`.
9. Staging: every directory a created module or a created `approvals/`
   needs is created, exclusively, outermost first, and its parent flushed;
   a directory that already exists under the exact confined name is reused
   (opened through the held root, its real name checked) and only the
   missing components are created, so a retry after a write that died
   with its directory created completes; for every destination with new
   content the reserved file
   `.<leaf>.vibra-publish`, derived from the destination's leaf, is created
   exclusively in the destination's directory, written, and flushed. A
   leftover reserved file from a dead writer is disposable: the writer
   removes it through the held directory and creates it once more. A
   failure here removes the reserved files and is `@module.ioError` or
   `@project.ioError`, nothing written.
10. The moves, in path order: the reserved file is renamed over the
    destination (a `@changed` document) or into a name that must not exist
    (a `@created` document, a no-replace rename, so an arrival after the
    preflight is never overwritten), or the destination is removed (a
    `@removed` document, one unlink). A document is `written` once its move
    returned. After a rename the writer, which kept its handle on the
    staged file, checks that the destination names the object it staged
    (`is_still`). Then the directory is flushed, before the next move, and
    the document is `durable` once that flush returned.
11. The result. After the last move and its flush, still under the hold,
    the tree is captured again and `resultingRevision` is its revision,
    the one rule of every written result. Every document written and
    durable and that revision the staged snapshot's: `applied: true`.
    Every document written and durable and another revision: the tree was
    changed behind the tool after the replay and is not the plan's result;
    the result is `@command.operationalFailure` with `@tool.stalePlan`
    naming both revisions, every document with the bits its move and flush
    gave it, `applied` as `written` derives it, and the plan's facts
    emptied and `complete: false` as for an installed object that is not
    the staged one. A move that fails (a cause the
    preflight could not see: a volume gone read-only, a process holding the
    destination with sharing denied, a name that appeared where a document
    is created): the write stops; `documents[].written` says exactly which
    documents were written and which were not; `resultingRevision` is
    computed by capturing the tree as it is, under the hold; the result is
    `@command.operationalFailure` with `@module.ioError` or
    `@project.ioError` related to the failed document and the system's
    reason, `applied: false`; the plan's `postconditions`, `voids`, and
    `resultingDiagnostics` describe the plan's result and not the tree,
    which `applied: false` beside a `written: true` marks and the human
    format says. A directory flush that fails after a move stops the write
    the same way, related to the directory: the moved document keeps
    `written: true` and carries `durable: false`, the documents before it
    are durable, those after it are not written, `applied` follows
    `written` (so the last flush failing after the last move leaves
    `applied: true` with `resultingRevision` the tree's), and
    the human format says the entry's durability is not established. A
    destination that does not name the staged object after its rename:
    the document is `written: true`, since a move happened; the directory
    is flushed and the write stops; the result is a typed operational
    failure related to the document; `resultingRevision` is computed from
    the tree as it is; `postconditions` and `voids` are empty,
    `resultingDiagnostics` holds that capture's diagnostics, and
    `complete` is `false`, since the facts described a result that was not
    installed
    ([Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves)).
12. The locks released.

A mutating command without `--write` is the same command without its
moves: items 1 to 8 under a shared hold, as a reader, so it creates
nothing (I6), and it answers what the write answers before its first move,
a refusal with the same code, result, and exit.

The same path serves every vibra writer: `fmt --write` and `lint --write`
through a one-document or several-document plan, every `edit … --write`,
and `approve --write`, whose one document is the approval and whose plan is
the renewal's check, and which passes every item of the gate above
(`--expect-revision`, the pin before and after, the replay of its
observations, the bounded render) before its one move. `lint --write`
carries the shared commit fields beside its `accepted`, which is the
verdict of the written result ([Q50](spec-questions.md#q50-the-result-of-a-written-plan-with-errors)).
This is the one write path the engine has, and the indicators are one for
every mutating command: `written` per document, false in a preview, true
after the document's move; `durable` per document, true after its
directory's flush; `fmt` and `approve` carry both beside `path` for their
one document, and an edit's `applied` is true exactly when every document
is written and the command was not refused
([Q47](spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves)).

**Durability.** Before a result says a document is `durable`, the document's
bytes were flushed under the reserved name and its directory was flushed
after the move; `written` says only that the move returned. What each call
makes durable is the platform's to say
(**Platform differences**): on Windows `FlushFileBuffers` on the file's
handle is documented, and no call is documented to flush a directory's
entries, which the release records as the NTFS assumption; on Linux
`fsync(2)` of the file and of the directory descriptor are documented; on
macOS `fsync(2)` then `fcntl(F_FULLFSYNC)` on the file are documented, and
the same two calls on the directory descriptor are the assumption. There is
no ordering protocol beyond that: a destination's name refers to the old
document or to the new one, never to partial bytes, and that is what the
flush before the rename gives.

**The stated limit.** A plan over several documents is written document by
document. A process that dies between two moves leaves some documents new
and some old, and no command issued a report for that tree; so nothing
false was said, the next command reads the tree as it is and names it by
its own revision, a caller's `--expect-revision` does not match it, and
version control shows it. Under a pin: the pin admits the result of a
completed write, and an interrupted write can leave the pinned approval
stale, which every later command states and a pinned command refuses. The
alternative, atomicity across a crash through a write-ahead journal with a
recovery command, is a transaction manager; Hannah declined it
([Q15](spec-questions.md#q15-an-edit-over-several-documents)). The exit
record repeats the limit.

**Directories.** The layout of a workspace is a function of the captured
files: a directory holds modules when a module file lies beneath it, and a
directory that holds no captured file is no part of the layout
([Q52](spec-questions.md#q52-directories-a-plan-creates)). So a directory a
write created and never filled changes no verdict: an empty `text/` beside a
new `text.vib` is no `@module.fileDirectoryCollision`, the revision is the
same with or without it, and a reader lists it as nothing. Directories are
created before any reserved file and are not undone.

**Confinement.** A source publication admits as a destination a module of a
local unit (a target of the root project, `@tests`, or the library target of
a `@path` dependency beneath the root), a module that does not exist yet
under such a unit's root, the project file of a local package
([Q17](spec-questions.md#q17-what-edit-may-write-and-what-confines-it),
[Q44](spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)),
and, for syntax-only formatting, a confined regular `.vib` or `.vibon` file
that is no module of a unit, no project file, no approval, and no lock,
whose package (the nearest `project.vibon` above it) is in the set
([Q63](spec-questions.md#q63-syntax-only-formatting-of-a-confined-file)),
and under the workspace's `dep/` is a package a project file declares by
`@path` ([Q64](spec-questions.md#q64-a-path-dependency-under-dep)),
decided from the unit list of the snapshot captured under the hold, never
from the plan's path. A vendored tree under `dep/`, the lock, anything under
`approvals/`, a reserved name, and `@std` are never destinations of a
source publication. Writing an approval is `publish_approval`, whose one
destination `approvals/<target>.vibon` is derived from the target's name
alone; it creates `approvals/` when absent and goes through the same
staging and move. An architecture test enumerates every call in
`vibra-workspace` that creates, writes, renames, locks, or removes a file or
a directory and allows the publisher's entry points only. The engine never
removes a file except a reserved file and a destination a plan removes;
never renames one except a reserved file over or into its destination;
never creates a directory except for a module or an `approvals/` a plan
creates; and never creates a file except a reserved file and a package's
coordination file.

### Platform differences

The adapter has one surface on three platforms. Where the platforms differ,
the difference is recorded here, in the crate's documentation, and in the
exit record, and every row asserts the outcome of the platform it runs on
([Q54](spec-questions.md#q54-what-the-adapter-promises-on-each-platform)).
The runtime contract of chapter 03 is one thing; what the publisher can
promise on each platform is another, and the by-name rows record the
difference that cannot be closed:

| Guarantee | Windows | Linux | macOS |
| --- | --- | --- | --- |
| no link followed on the way to an entry | `FILE_OPEN_REPARSE_POINT` and `OBJ_DONT_REPARSE` per component: symbolic links, junctions, mount points | `openat` with `O_NOFOLLOW` per component, `O_PATH` where the entry is only inspected; `statx` `STATX_MNT_ID` against the root's for a mount or bind-mount crossing | `openat` with `O_NOFOLLOW` per component; `st_dev` against the root's for a mount crossing; a firmlink is a mount crossing (unverified against the documentation) |
| the real name of an opened entry | `FileNormalizedNameInformation` on the handle; NTFS is case-insensitive by default and keeps 8.3 aliases, so the alias rows run | the entry of the parent directory, read through an independent `fdopendir` stream per scan, whose device and inode are the opened entry's; two such entries, or none, fail closed; ext4 is case-sensitive, so a case alias names another file and the alias rows print `NOT RUN` unless the directory is casefolded | the same scan; APFS is case-insensitive by default, so the case alias rows run; there are no short names, so those rows print `NOT RUN` |
| a mount identity that cannot be established | `FILE_REMOTE_DEVICE` and the volume serial of the root | `statx` without `STATX_MNT_ID` (a kernel before 5.8): refused as `Unsupported`, never assumed local | `st_dev` alone; a device that cannot be read: refused |
| exclusive creation | `FILE_CREATE` relative to the held directory | `openat` with `O_CREAT \| O_EXCL \| O_NOFOLLOW` | the same; the atomicity of `O_EXCL` is not stated by Apple's page |
| replacement by rename with open handles | `FILE_RENAME_POSIX_SEMANTICS`, needed and used | `renameat(2)`: always POSIX semantics | the same |
| creation of a destination by rename, replacing nothing | `FILE_RENAME_INFO` with `ReplaceIfExists` false and `FILE_RENAME_POSIX_SEMANTICS`: the rename fails when the name exists (the flag's meaning is documented; that the failure is atomic with the check is unverified against the documentation) | `renameat2(2)` with `RENAME_NOREPLACE`, Linux 3.15 and later: an existing `newpath` is `EEXIST` (unverified against the documentation; the builder of step 06 quotes the page); a kernel without it is `Unsupported`, never a check followed by a rename | `renamex_np(2)` with `RENAME_EXCL`: an existing destination is `EEXIST` on a volume that supports it (unverified against the documentation); a volume without it is `Unsupported` |
| a destination that is a directory, a cross-device move | refused by the preflight; the rename is never attempted | refused by the preflight (`EISDIR`, `EXDEV` as the page names them), no copy fallback | the same |
| an occupied name on exclusive create | `alreadyExists`; nothing replaced | `EEXIST`; nothing replaced | the same |
| a read-only destination | the preflight refuses before any file is staged; a read-only attribute set after the preflight makes the move fail and the result says which documents were written | the rename succeeds when the directory is writable: the file's mode does not protect its name; the row expects the replacement | the same as Linux |
| the hard-link limit | the link count of `FileStandardInformation` | `st_nlink` of `fstat` | the same |
| removal of a regular file | by handle, `FileDispositionInfoEx` with POSIX semantics: the object that was checked is the object removed | `fstatat(AT_SYMLINK_NOFOLLOW)` then `unlinkat(2)` **by name**: an entry exchanged between the two calls is what `unlinkat` removes | the same |
| rename of the reserved file | by handle: the object that was flushed is the object renamed; the writer's `is_still` check after the rename always answers true | `renameat(2)` **by name**: a reserved name exchanged for another file between the flush and the call renames the other file; the adapter does not see it, and the writer detects it after the rename by `is_still` of its staged descriptor against the destination name and reports a moved document whose result is not the staged one (Q47) | the same |
| what the by-name window cannot detect | no window | exactly three exchanges inside the held directory, none detectable by the adapter: a destination exchanged and then overwritten by the staged bytes; a removed name whose object was exchanged; a name moved inside the held directory after its scan. The exchange of the reserved source is not among them: it is detected after the fact by the writer, not by the adapter. Confinement is unaffected, since every operation is relative to a held descriptor and the exchanged object lies under the same scope; the three are recorded here, in the crate's documentation, and in the exit record, and no row claims the adapter detects them | the same |
| the coordination lock | `LockFileEx` on one byte, shared or exclusive, `LOCKFILE_FAIL_IMMEDIATELY`; mandatory for other handles' reads and writes of that byte; released at handle close or process end (documented); the handle is not inheritable; the identity check compares the volume serial and file index of the handle with those of the name | `flock(2)` `LOCK_SH`, `LOCK_EX`, `LOCK_NB`; advisory, which every vibra command honours; released when every descriptor closes (documented), hence at process death (derived); `O_CLOEXEC`, so a child being started holds a copy until it executes; the identity check compares `st_dev` and `st_ino` of the descriptor with those of the name | the same (`LOCK_SH`, `LOCK_EX`, `LOCK_NB` documented; the release at close is not stated on Apple's page: derived) |
| durability of a file's bytes | `FlushFileBuffers` on the handle | `fsync(2)` on the descriptor | `fsync(2)` then `fcntl(F_FULLFSYNC)` |
| durability of a directory's entries | nothing documented; the NTFS journal is the assumption | `fsync(2)` on the directory descriptor | `fsync` and `F_FULLFSYNC` on the directory descriptor (the effect of `F_FULLFSYNC` on a directory is unverified against the documentation) |
| a remote volume | `FILE_REMOTE_DEVICE` of the volume: refused | `fstatfs(2)` `f_type` of NFS, SMB, CIFS, FUSE: refused | `fstatfs(2)` `f_fstypename` of `nfs`, `smbfs`, `afpfs`, `webdav`: refused |
| `unsafe` code | `src/windows.rs` | `src/posix.rs` | `src/posix.rs` |

The by-name rows are the one place where the publisher promises less than
chapter 03's runtime contract words it: the contract says an operation acts
on the object that was checked, and `renameat` and `unlinkat` act on a
name. The adapter does not claim to detect the three exchanges; it says so,
and keeps the chapter 03 guarantee for the runtime operations, which act on
the opened object, apart from the publisher's. What is closed is the one
exchange a no-replace create can close: a `@created` destination that
appeared after the preflight is never overwritten, because the rename that
creates it replaces nothing. The alternative, renaming by descriptor, has
no POSIX call. The exit record repeats the rows.

**What the platforms document**, each sentence quoted from its page.
Windows: `FILE_RENAME_INFO.RootDirectory` is "a handle for the root
directory under which the file will reside after it is renamed";
`FILE_RENAME_POSIX_SEMANTICS` with `FILE_RENAME_REPLACE_IF_EXISTS` allows
"replacing a file even if there are existing handles to it. Existing
handles to the replaced file continue to be valid for operations such as
read and write. Any subsequent opens of the target name will open the
renamed file, not the replaced file"; `LockFileEx` with
`LOCKFILE_EXCLUSIVE_LOCK` "requests an exclusive lock. Otherwise, it
requests a shared lock", with `LOCKFILE_FAIL_IMMEDIATELY` "returns
immediately if it is unable to acquire the requested lock", "Locking a
portion of a file for exclusive access denies all other processes both
read and write access to the specified region of the file", and "If a
process terminates with a portion of a file locked or closes a file that
has outstanding locks, the locks are unlocked by the operating system"; no
page calls any replacement by rename atomic, and `FlushFileBuffers` says
nothing about a directory handle or metadata. Linux: `rename(2)`: "If
newpath already exists, it will be atomically replaced, so that there is no
point at which another process attempting to access newpath will find it
missing", `EXDEV` when "oldpath and newpath are not on the same mounted
filesystem", `EISDIR` when "newpath is an existing directory, but oldpath
is not a directory"; `renameat(2)`: a relative `oldpath` "is interpreted
relative to the directory referred to by the file descriptor olddirfd";
`unlinkat(2)`: a relative path "is interpreted relative to the directory
referred to by the file descriptor dirfd"; `open(2)`: `O_NOFOLLOW` "If the
trailing component (i.e., basename) of path is a symbolic link, then the
open fails, with the error ELOOP", `O_EXCL` "Ensure that this call creates
the file: if this flag is specified in conjunction with O_CREAT, and path
already exists, then open() fails with the error EEXIST", `O_DIRECTORY`
"If path is not a directory, cause open() to fail", `O_PATH` "Obtain a file
descriptor that can be used for two purposes: to indicate a location in the
filesystem tree and to perform operations that act purely at the file
descriptor level"; `fstatat(2)` with `AT_SYMLINK_NOFOLLOW`: "If path is a
symbolic link, do not dereference it: instead return information about the
link itself"; `fsync(2)`: "Calling fsync() does not necessarily ensure that
the entry in the directory containing the file has also reached disk. For
that an explicit fsync() on a file descriptor for the directory is also
needed"; `flock(2)`: `LOCK_SH` "More than one process may hold a shared
lock for a given file at a given time", `LOCK_EX` "Only one process may
hold an exclusive lock for a given file at a given time", `EWOULDBLOCK`
"The file is locked and the LOCK_NB flag was selected", "the lock is
released either by an explicit LOCK_UN operation on any of these duplicate
file descriptors, or when all such file descriptors have been closed", and
"flock() places advisory locks only"; `statx(2)`: `STATX_MNT_ID` "the mount
ID of the mount containing the file" (since Linux 5.8); `mkdir(2)`
`EEXIST`: "path already exists (not necessarily as a directory). This
includes the case where path is a symbolic link, dangling or not";
`fdopendir(3)`: "After a successful call to fdopendir(), fd is used
internally by the implementation, and should not otherwise be used by the
application". macOS: `rename(2)`: "If new exists, it is first removed" and
"The rename() system call guarantees that an instance of new will always
exist, even if the system should crash in the middle of the operation",
`EXDEV` when "The link named by new and the file named by old are on
different logical devices"; `open(2)`: "If O_NOFOLLOW is used in the mask
and the target file passed to open() is a symbolic link then the open()
will fail", "If O_EXCL is set with O_CREAT and the file already exists,
open() returns an error"; `flock(2)`: "At any time multiple shared locks
may be applied to a file, but at no time are multiple exclusive, or both
shared and exclusive, locks allowed simultaneously on a file",
`EWOULDBLOCK` "The file is locked and the LOCK_NB option was specified";
`fsync(2)`: "the drive itself may not physically write the data to the
platters for quite some time and it may be written in an out-of-order
sequence" and "The F_FULLFSYNC fcntl asks the drive to flush all buffered
data to permanent storage"; `fcntl(2)`: `F_FULLFSYNC` "Does the same thing
as fsync(2) then asks the drive to flush all buffered data to the permanent
storage device". The release of a `flock` lock at process death follows
from the quoted sentence and the closing of every descriptor at exit, and
is marked as derived. **Unverified against the documentation**, which step
06's guide requires the builder to verify and quote before relying on it:
on Linux, `renameat2(2)` with `RENAME_NOREPLACE`; on macOS, the
relative-path sentences of `renameat`, `unlinkat`, `openat`, and `fstatat`,
the atomicity of `rename` against another process's access, `renamex_np(2)`
with `RENAME_EXCL`, the effect of `F_FULLFSYNC` on a directory descriptor,
and a description of `f_fstypename` beyond its struct field.

**The platform assumptions the release rests on.** NTFS logs a rename and a
directory entry as metadata transactions, so after a crash a destination's
name refers to the old document or to the new one and never to neither,
and a created reserved file is either in its directory or absent. On Linux
and macOS the same follows from `rename(2)` as quoted, and durability of
the entry from the directory's `fsync` (and `F_FULLFSYNC`). The release
records the NTFS assumption as an assumption, here and in the exit record;
it is not a guarantee the documentation gives. Green checks on the three
platforms are evidence of the call order and of the refusals, never of
crash durability, and no guide says otherwise.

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
  `revisions.ps1 -Write` and checked by `-Check`: a `workspaceRevision`
  (and the `resultingRevision` of a preview) is the case's workspace
  revision, and a document's `revision` the digest of the bytes of the
  file its `path` names in the case's tree. An approval document in a
  case tree holds digests of the tree's own bytes, computed by hand or by
  the script's `-Tree` form, never by the engine.
- **Identities.** A claim or witness expectation is written as its record
  and hashed by a script over the chapter's framing, as the trace kit of M2
  did; the two vectors of 05 are framing tests over their placeholder
  records, since the vectors' lists are not those of a real program.
- **Subjects and selectors.** A subject in a case is an atom
  ([Q48](spec-questions.md#q48-the-slot-subject-grammar)); a test selector
  is the atom `@tests.main."counts"` everywhere, on the command line, in
  the `test-run.vibon` observations, and in every envelope
  ([Q59](spec-questions.md#q59-one-selector-everywhere)). A `workspaceTest`
  case has no selector input, so what a command line accepts as a selector
  is covered by host tests of `vibra-cli`, each named after its row.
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
   does not call the rename atomic. Mitigation: what holds by construction,
   what each platform documents, and what the release assumes are kept
   apart in section 3 and in the exit record; the rows of steps 05 and 19
   show what holds by construction with failure injection at every point;
   on POSIX the specified semantics replace the assumption.
5. **The POSIX adapter is validated by the pull request's checks only.**
   Builders work on Windows and cannot compile `cfg(unix)` code offline.
   Mitigation: step 06 is one step with one owner, cut early so its loop
   through `ubuntu-latest` and `macos-latest` runs beside the lanes; the
   guide says what the builder can verify locally (the shared surface, the
   Windows rows, the documentation) and what only the checks verify.
6. **A process that dies between two moves leaves a mixed tree.** No
   transaction manager stands behind a plan over several documents.
   Mitigation: the limit is stated in Q15, in section 3, and in the exit
   record; nothing false is said, since no report was issued; the next
   command names the tree by its own revision, a pinned command refuses a
   stale approval, and version control shows the tree. No lock can be left
   over: the coordination lock is the operating system's and dies with its
   holder; a busy package is a retryable outcome, `@project.busy`.
7. **The atom gains two kinds of part.** The lexer, the parser, the
   formatter, the VIBON reader, constant patterns, literal checking,
   singleton validation, and every document that prints a selector change
   before any M3 feature lands. Mitigation: one early step (03) with its
   own conformance rows and one for the selector (04) that rewrites the
   118 observations by script and counts them; one canonical value is
   carried from the reader through the checker to the run-time crates,
   which hold an atom as its canonical text, so `vibra-interp` and the
   native backend are not touched and `vibra-ir` changes in one
   validation.
8. **The coordination file is an artifact in the tree.** Mitigation:
   Hannah accepted it ([Q56](spec-questions.md#q56-the-coordination-file));
   it is empty, permanent, and ignored by every capture (it is no module
   and no document).
9. **Facts per node change the checker's hot path.** Recording a fact for
   every node, with a status per field, costs memory and may slow `check`.
   Mitigation: facts are recorded into a `BTreeMap` behind one hook,
   measured by a host test on the largest corpus trees (less than one fifth
   more time and memory), and step 12 may record lazily per module if the
   measurement fails.
10. **Checked edges change the witness graph.** A missed export leaves a
    selected body out of a caller's witness. Mitigation: the export is in
    the step that owns the checker's facts, with each choice's site and
    instantiation; step 13 has a row per edge kind and the cycle row; gate
    23 probes a selected body edit.
11. **Collisions in the CLI and schema crates.** Twelve new command arms
    and seven payloads land in parallel. Mitigation: the seams of step 02,
    one module and one payload schema file per command, one module and one
    schema file per query member, `supported` read from the module.
12. **Canonical text drifts from the formatter.** Two definitions of
    canonical spacing would make the 05 vectors fail, and a second
    derivation of an `impl` anchor would miskey a block. Mitigation: step
    07 derives the text from the formatter's token stream, not from a
    second printer, puts the one layout rule in `vibra-syntax::canonical`
    for the anchor, the subject key, and the fragment text alike, and the
    vectors' framing tests are its tests.
13. **The exhausted envelope hides a result.** Mitigation: it is emitted
    only when the bound is reached, says so with `complete: false`, and
    states what was committed; a caller narrows the query.
14. **The repair run depends on a model.** Mitigation: the protocol is
    frozen first (step 39), the controls pass first (step 40), the budget
    is fixed, the grade reads the runner's log and the frozen baseline, and
    the record says what the run does not show.
15. **Memory on the build machine.** Mitigation: no guide runs the
    whole-workspace test suite; each names the packages it touches and
    their dependents; the index tests use the smallest trees that reach
    their rows.
