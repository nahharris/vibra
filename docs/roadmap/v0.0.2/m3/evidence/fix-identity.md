# The fixes of the review of identity

This document is the evidence of [step 24](../steps/24-fix-identity.md). It
maps each finding of the [review of identity](review-identity.md), which read
the code of `149cdb21`, to the integrator's ruling, the rows that show the
fix, how each row was seen failing, and the commit that holds the fix. Each
sentence a ruling adds to chapter 05 has a row of the
[specification batch](../spec-batch.md) citing "step 23 review".

Two packages build the step, each starting from `0007c88c`. Package 24a
builds RI-01 and RI-10 to RI-13, what an identity record holds and where it
is stated; a row of its sections seen failing on "the start head" was run
with the sources of `crates/vibra-types/src` and `crates/vibra-workspace/src`
of that commit and the tests and cases of the package, and its host tests
are in `crates/vibra-workspace/tests/it/claim.rs` (the module
`fix_identity`) and `crates/vibra-workspace/tests/it/query_expansions.rs`
unless the row says otherwise. Package 24b builds RI-02 to RI-09 and RI-14,
the capture, the pin, and the envelope; a row of its sections seen failing
on "the start head" was run on that commit with the tests of the package,
and its host tests are in `crates/vibra-cli/tests/it/approval.rs` unless the
row says otherwise.

Three rules decide most of these findings. **A claim tells apart what a
client can tell apart**: two declarations that a well-typed client can
distinguish without reading a body have different claims. **A name is
stated exactly where the thing named exists**, and is `null` elsewhere: a
claim and a witness each name a record whose every field is decided, and
each exists or not on its own. **A refusal states every reason decided
where it refuses**: preconditions commute, so none is first by a rule of
its own.

### RI-01

**Ruling.** The `implementations` field of a claim holds every
implementation written in the declaration, for every receiver the checker
accepts, keyed by what the checker decided the receiver is.

**Fix.** The checker's facts now state where each implementation record is
written: `Facts::implementations` gives a `WrittenImplementation` with the
record, its source, and the span of its `impl` head
(`vibra-types/src/check/facts.rs`, filled in `lower.rs`). The claim keeps
the records whose head lies in the declaration, so an interface's claim
holds an implementation for a builtin or an applied receiver as for a
declared one. The selection by the receiver's declaration is removed. The
form written in a type has no gap: its receiver is always the type itself,
and an `impl` written in an interface for a type of the same module is
`@type.redundantImplementation`, so no record of one declaration can be
taken for another's.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ri01_every_implementation_written_in_an_interface_is_in_its_claim` | for each of the review's nine receivers (`I32`, `U8`, `Char`, `F64`, `List(I32)`, `Bool`, `Str`, `Bytes`, `Option(I32)`), the interface's claim with no block, with the block choosing `U8`, and with it choosing `U16` are three claims | start head: `I32`, the two choices gave the equal claim `sha256:434ce2e5…`, the review's value |
| `ATK-fix-identity-impl-choice-plan`, `ri01_a_plan_that_changes_a_choice_states_the_claim` | for each receiver, a plan that changes the choice states one `@claim` postcondition for the interface, both sides decided and different | start head: the plan held the interface's `@witness` and no `@claim` |
| `V2-TOOL-fix-identity-impl-in-type`, `ri01_a_types_claim_holds_the_implementations_written_in_it` | a type's claim holds the implementation written in it and changes with its choice; the interface's claim is equal | holds on the start head: the form has no gap, and the row keeps it so |
| `V2-TOOL-fix-identity-impl-receivers`, `ri01_the_corpus_pairs_of_the_implementations_written_in_a_declaration` | the corpus pair: an `impl I32` in an interface choosing `U8`, then `U16`, gives two claims | start head: equal claims `sha256:434ce2e5…` |

**Commits.** `ca1097c4`; the corpus pairs `fba1c582`.

### RI-02

**Ruling.** A capture that failed has no snapshot, so it states no
revision: `workspaceRevision` is `null` and `approvals` is `[]`, and an
expected revision given against such a tree matches nothing.

**Fix.** `WorkspaceCapture` in `crates/vibra-workspace/src/format_plan.rs`
no longer computes a revision of the project and toolchain records alone
when the walk fails. The chapter's `workspaceRevision` bullet names a
capture that failed among the cases with no snapshot.

**Rows.**

- `atk_fix_identity_failed_capture_no_revision`
  (`V2-TOOL-fix-identity-failed-capture-no-revision`): the review's four
  trees (a file beside a directory of its name, an approval renamed
  `approvals/Gate.vibon`, an approval with no target file, and the first
  tree with comments appended to three pinned files), each under `check`,
  `test`, `run`, `approve @gate`, `fmt src/gate/main.vib`, and
  `query @gate.main.main`: each `null` and `[]`. Seen failing on the start
  head: the collision tree under `check` stated
  `sha256:f153cd88430e33e2b2835afe2392a8bcaa3856ca45fe40f9476d7f95de0fc105`
  where `null` was expected.
- `atk_fix_identity_failed_capture_expected_revision`
  (`V2-TOOL-fix-identity-failed-capture-expected-revision`): on the
  collision tree with `tests/main.vib` unformatted,
  `fmt tests/main.vib --write --expect-revision` with the partial value the
  start head stated is `@tool.stalePlan`, nothing written; `fmt --write`
  alone writes, its revision `null`. Seen failing on the start head: the
  first line answered exit 0, `written: true`.

**Commit.** `9c41fa1c`.

### RI-03

**Ruling.** Totality: no refusal answers `@command.trap`. A related
location in a document the response holds no text of is rendered from the
text the command read; in a file that does not exist, a location at offset
0 is line 1, column 1 of an empty text.

**Fix.** The envelope renderer in `crates/vibra-cli/src/render.rs` indexes
every source a diagnostic names: the response's text, the embedded
library's, or the empty text.

**Rows.**

- `atk_fix_identity_pinned_file_gone`
  (`V2-TOOL-fix-identity-pinned-file-gone`): the review's probe A,
  `tests/helper.vib` approved and then deleted, and `tests/main.vib`
  renamed `tests/Main.vib`; `check`, `test`, `run`, `fmt`, and `approve`
  under the pin each answer `@project.staleApproval`, exit 1, related at
  line 1, column 1 of the file that is gone, and state the approval
  `@stale` with its `@file` cause. Seen failing on the start head: `check`
  answered exit 5.
- `atk_fix_identity_refusal_one_position`
  (`V2-TOOL-fix-identity-refusal-one-position`): the review's probe B, a
  comment appended to `tests/main.vib` and a changed binding; `fmt` without
  `--write` and `check` answer the refusal in JSON with the one position of
  the human line, the same for both. It passes on the start head: step 26
  (RE-05) gathered the line indexes of `fmt`'s response.

**Commit.** `276fa044`.

### RI-04

**Ruling.** Closed by step 26: an `edit` preview decides the pin (RE-06).

**Rows.** Every line of the finding was re-run on the start head: the
previews of `edit remove`, `edit plan`, and `edit replace` under a pin no
approval has, and `edit plan` under the stale pin, as a preview and with
`--write`, each answer `@project.staleApproval`, exit 1. Step 26 holds them
in `atk_fix_edit_preview_decides_the_pin`
(`crates/vibra-cli/tests/it/edit_apply.rs`). No row is added.

**Commit.** None: no change.

### RI-05

**Ruling.** A plan made where the state before had no snapshot is marked
`complete: false`; the `fmt` payload gains the same mark, set by the same
code, `false` exactly when a plan's would be.

**Fix.** `complete` in `payloads/fmt.json` and in `FmtPayload`, set from the
plan's own `complete` in `crates/vibra-cli/src/fmt.rs`, and where no plan
was made from whether the capture took a snapshot. The chapter's
formatting table, its bullet on the pinned set, and its payload row name
the field.

**Rows.**

- `atk_fix_identity_fmt_incomplete`
  (`V2-TOOL-fix-identity-fmt-incomplete`): on the review's two trees
  (the collision tree and the tree with an approval that names no target
  file), `fmt tests/main.vib --write` of the pinned module is written,
  `voids: []`, `complete: false`; on the base tree, its approval renewed
  over the unformatted bytes so that it is current before the write, the
  same write names the approval in `voids` with the cause
  `@file tests/main.vib`, `complete: true`. Seen failing on the start head:
  the payload had no `complete`.

**Commit.** `b70205b6`.

### RI-06

**Ruling.** A capture that failed has no snapshot: a pin does not hold on
it, and the refusal states the stale approval and the capture's faults
where the command reports them (`check`, `test`, `run`, `approve`,
`lint`); a syntax-only `fmt` states the stale approval alone.

**Fix.** With RI-08, below. `check`, `test`, and `run` report the
preconditions beside the capture's faults through `capture_faults` in
`crates/vibra-cli/src/check.rs`; `approve` through the refusal of the gate
and `WorkspaceCapture::faults_with`.

**Rows.**

- `atk_fix_identity_pin_beside_capture_fault`
  (`V2-TOOL-fix-identity-pin-beside-capture-fault`): the four trees of
  RI-02, under a pin no approval has and under the pin of the tree's
  approval: `check`, `test`, `run`, and `approve @gate` (as a preview and
  with `--write`, tree equal) answer `@project.staleApproval` and then the
  capture's faults, in the envelope's order; `fmt src/gate/main.vib`
  answers `@project.staleApproval` alone. Seen failing on the start head:
  `check` answered `@module.fileDirectoryCollision` alone.
- `atk_fix_identity_lint_failed_capture`
  (`V2-TOOL-fix-identity-lint-failed-capture`): `lint`, which reports the
  capture's faults as `check` does, on the same four trees: no revision and
  no approval; under a pin the stale approval and then the capture's faults,
  as a preview and with `--write`, tree equal. Seen failing on the merge of
  `34be291f`: `lint` stated the stale approval alone.

**Commit.** `79bef250`; `lint` in the last commit of the package, `M3
step 24: fix-identity (b)`.

### RI-07

**Ruling.** Closed by step 26: an edit that staged its plan states each
claim as its check decided it, and a write under the pin states the state
`admit_result` decided (RE-15).

**Rows.** Every line of the finding was re-run on the start head: the
envelope of `edit plan OPS --write` states the approval of the tree it
read, `@current`, beside the plan's voids of causes `@file`, `@binding`,
and `@claim`, and `check` after it states the approval `@stale` with the
same three; each preview states what `check` states, the claim-stale tree
included. Step 26 holds them in `atk_fix_edit_envelope_one_snapshot`
(`crates/vibra-cli/tests/it/edit_apply.rs`). No row is added.

**Commit.** None: no change.

### RI-08

**Ruling.** The pin and the expected revision are preconditions on the
snapshot the command read first, decided together before it plans, runs,
or writes; every one that does not hold is stated in the one refusal, in
the envelope's order.

**Fix.** `approval::pin::preconditions` decides both; the gate of
`crates/vibra-workspace/src/edit/apply.rs` answers `Applied::Unmet` with
every unmet precondition, and `Stale` and `Denied` are the refusals after
the plan only. Chapter 05 (the command surface, the paragraph on the pin,
and items 2 and 3 of the steps of `--write`), Q40, and the architecture's
write path say the same.

**Rows.**

- `atk_fix_identity_preconditions_together`
  (`V2-TOOL-fix-identity-preconditions-together`): the review's three
  lines, each as a preview and with `--write`, tree equal: both
  expectations wrong answer `@tool.stalePlan` and `@project.staleApproval`;
  a text that does not parse and a wrong pin answer the pin alone, since a
  syntax rejection is the plan's; a wrong pin alone answers it alone. The
  same two wrong expectations on `fmt` and on `approve` answer both codes.
  Seen failing on the start head: the first line answered
  `@tool.stalePlan` alone.
- `atk_fix_identity_pin_beside_capture_fault`, above.
- `atk_fix_identity_lint_preconditions_together`
  (`V2-TOOL-fix-identity-lint-preconditions-together`): `lint` under a wrong
  pin and a wrong expected revision states both, as a preview and with
  `--write`, tree equal. It passes on the merge of `34be291f`: `lint`
  goes through the gate's refusal.

**Commit.** `79bef250`.

### RI-09

**Ruling.** An approval's identity is `sha256:` and the SHA-256 of its
file's bytes; `approve --write` writes the canonical bytes of the record,
so the two agree for a document the tool wrote, and a document whose bytes
are not canonical is an approval under its file's hash, and no fault.

**Fix.** The chapter's sentence after the `@approval.v2` table, Q7, Q40,
the architecture, and the doc comment of `Approval::identity` say so. The
tool already took the digest of the bytes as captured.

**Rows.**

- `atk_fix_identity_approval_file_hash`
  (`V2-TOOL-fix-identity-approval-file-hash`): the review's probe, one LF
  appended to the base tree's approval: `check` states it `@current` under
  the hash of the file, computed by the plan's digest; the pin by that hash
  is admitted, and the identity of the canonical bytes is
  `@project.staleApproval`. It passes on the start head: the finding is of
  the chapter's text.

**Commit.** `d7715854`.

### RI-10

**Ruling.** A declared type's declaration order fixes discriminants,
rendering, and comparison, so a client tells two orders apart and the
claim states the order of a type's fields and cases.

**Fix.** The least change to the record's shape: `@claim.v2` gains the
optional field `order` after `signature`, a list of names. For a type it
holds the fields of the record written after `of`, or its cases, in
declaration order, and is empty for any other body; for a case it holds
the case's fields in declaration order. The signature record keeps the
fields in canonical name order. The case gets the field too: the order of
a case's fields is the order of its payload's encoding, so a client tells
it apart as it tells a type's.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-identity-field-order`, `ri10_the_order_of_a_types_fields_is_in_its_claim` | `type User of {name: Str id: I32}` and `of {id: I32 name: Str}` have two claims, whose records hold `order: ["name" "id"]` and `order: ["id" "name"]` | start head: the equal claim `sha256:4cb830ef…`, the review's value |
| `V2-TOOL-fix-identity-case-order`, `ri10_the_order_of_cases_and_of_a_cases_fields_is_in_the_claim` | two cases exchanged give the type two claims and each case keeps its own; a case's fields reordered give the case, and so its owner, another claim | start head: the equal claim `sha256:5cfa44f9…`, the review's value |
| `ri10_ri11_the_corpus_pairs_of_order_and_member_claims` | the three corpus pairs of RI-10 and RI-11 | start head: the field-order pair's equal claim `sha256:4cb830ef…` |

**The vectors and the corpus.** The claim vector of chapter 05 is a `proc`
and has no `order` and no `members`: the review's script prints it
unchanged, 436 bytes. Every claim of a type, a case, and an interface with
members changed, since the record's shape changed once with RI-11: across
the 1268 trees of the corpus and the examples, 823 types, 263 cases, and
454 interfaces. No other claim changed (3042 `fn`, 1002 `proc`, 511
`test`, 71 `value`, and 7 associated types with a claim, each equal), and
no witness changed. One identity of the corpus is pinned among them:
`Pair`'s claim in `V2-TOOL-query-expand-declarations`, now
`sha256:7576fbbf…`. The review's script, with each record written by hand
from chapter 05, gives the tool's value for a type with fields (`Pair` and
its member `first`), a type with cases (`Shape` of
`V2-TOOL-claim-type-case-added-changed`, with `circle` and `empty`), and
an owner whose member has a default (`Sized` of
`V2-CONTRACT-member-requires-open-label-refuted`, with `size`); only the
tool recomputed the rest.

**Commits.** `2d9a67c2`; the pinned claim `23766e66`; the corpus pairs
`fba1c582`.

### RI-11

**Ruling.** An owner's claim tells apart every two members whose own claims
differ, so a `members` entry is the member's name and its claim identity.

**Fix.** A `members` entry is `{name: Str claim: Str}`, sorted by name, in
place of the kind, access, and signature the member's claim determines. A
member with no claim leaves its owner with none, the omission naming the
member. No member's claim reads its owner's claim: a member's claim reads
its owner's definition and binders, never the owner's record, so there is
no cycle.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ri11_an_owners_claim_changes_with_every_members_claim` | the review's pair (`be 2i32` against `be 3i32`): the member's claim and the owner's differ; a guard changed: both differ; a body changed: both equal and the owner's witness differs; the entry is `{name: "scale" claim: …}` | start head: the owner's equal claim `sha256:5d175124…` across the two defaults, the review's value |
| `V2-TOOL-fix-identity-member-claims`, `ri10_ri11_the_corpus_pairs_of_order_and_member_claims` | the corpus pair of the two defaults: the member's claim and the owner's differ | start head: the test stopped at the field-order pair before it; the host row above holds the same pair |

**Commits.** `2d9a67c2`; the corpus pairs `fba1c582`.

### RI-12

**Ruling.** The chapters say what the tool does: a module has neither a
claim nor a witness, and an `impl` block is no declaration but has an
identity hashed the same way and a witness record of its own.

**Fix.** Chapter 05 only: "Each declaration but a module has two further
hashes", and "An `impl` block is no declaration …, but it has an identity hashed
the same way and a witness record of its own". No code and no row: the tool
already did both, and the rows of steps 08 and 13 hold it. Whether a query lists
a block's record belongs to the index of step 33. A choice of an `impl` block is
a declaration since Q65 (below).

**Commit.** `2d9a67c2`.

### RI-13

**Ruling.** A query states each identity that exists and `null` for the other,
`facts` is absent only when neither exists, and the `declarations` expansion is
decided per declaration. A member of `facts` is stated exactly where the thing
it names exists: the header side (`signature`, `ceiling`, `errors`, `contracts`)
where the claim rests on it, the body side (`effects`, `applications`) exactly
where the declaration's own body was checked to its end, `null` otherwise; an
empty `applications` keeps meaning a body checked whole that applies nothing.

**Fix.** The query's declaration record states `claimIdentity` and
`witnessIdentity` each as decided, `null` otherwise, and omits `facts` only when
both are absent. Its body side is keyed on `Facts::sound` of the declaration,
the condition the witness puts on each member of its group, not on the witness:
`caller`, a sound body that calls `broken`, states its applications beside a
`null` witness. The members, from where `query/expansions.rs` computes them:
`signature` and `contracts` are fields of the claim record; `errors` is read
from the signature's result; `ceiling` is the checker's ceiling, else the
written `performs` of the signature, never the body; `applications` are the
check's application facts enclosed by the declaration; `effects` is the exact
performed row the checker finalizes after the body's verdict. The status filter
on the applications of a body not checked to its end is gone: such a body states
`applications: null`. The schema makes `applications` nullable (`effects`
already was). The `declarations` expansion reads a resolution that holds errors,
so a name error in one module leaves every other record stated. The schema
`query/expansions.json` makes both identities nullable and refuses a record with
both `null`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ri13_a_query_states_each_identity_that_exists` | the review's module: `ok` both identities, `broken` a claim and `null`, `caller` a claim and `null` | start head: `broken` answered `facts: null` |
| `ri13_a_header_error_leaves_no_facts` | a declaration whose header does not check has neither identity, so no `facts` | holds on the start head; it keeps the rule's other side |
| `ri13_a_name_error_elsewhere_leaves_the_records_stated` | a name error in one module leaves the records of the other module stated | start head: the expansion was unavailable |
| `V2-TOOL-fix-identity-query-name-error` | the same as one command: `ok`'s record with both identities, `lost` with its claim and `null` | start head: `declarations: {status: "unavailable"}` |
| `V2-TOOL-query-expand-declarations` | `bad`, a body error, states its claim `sha256:bd4e9a8d…` (written with the review's script), a `null` witness, and `applications: null` | start head: `bad` had `facts: null` |
| `ri13_a_name_error_leaves_the_body_side_null` | the name-error tree: `lost` states its claim, a `null` witness, and `applications: null` | `2a89d031`: `applications: []` |
| `ri13_a_body_error_after_sound_calls_states_no_applications` | `twice`, two sound calls of `one` and then a type error: `applications: null` | `2a89d031`: the two calls listed |
| `ri13_a_sound_body_with_no_call_states_an_empty_list` | `one`, a sound body that applies nothing: `applications: []` | holds on `2a89d031`; it keeps the rule's other side |
| `ri13_a_proc_with_a_body_error_states_its_ceiling_alone` | `appendBroken`, an operation whose body has a type error: ceiling `{Clock Log}`, `effects` and `applications` `null` | `2a89d031`: the await of `Log.append` listed |
| `ri13_a_sound_body_that_reaches_no_witness_states_its_applications` | `caller`: its applications, the call of `broken`, and a `null` witness | holds on `2a89d031`, whose filter kept established facts; it fixes the reading the integrator agreed |

**Commit.** `9666d323`; the body side, `ac17a51b`.

### RI-14

**Ruling.** An operand of `--expect-approval` or `--expect-revision` that is
not `sha256:` and 64 lower-case hexadecimal digits can equal no identity:
it is `@command.invalidInput`, exit 2, with no diagnostic, decided from the
argument alone before anything is read, as a `TARGET` that is not an atom
is.

**Fix.** The command-line parser, `crates/vibra-cli/src/args.rs`, rejects
such a value on a supported line. A line the tool does not support stays
unavailable whatever its values hold, since chapter 05 does not validate
its typed operands.

**Rows.**

- `atk_fix_identity_digest_operand`
  (`V2-TOOL-fix-identity-digest-operand`): the review's three lines
  (`check --expect-approval 586a4b19`, `check --expect-approval ""`, and
  `fmt src/gate/main.vib --write --expect-revision 7a2f`), a digest in
  upper case, one without the prefix, and `approve @gate --write
  --expect-revision` without the prefix: each exit 2, `@command.invalidInput`,
  no diagnostic, no revision, tree equal. Seen failing on the start head:
  the first line answered exit 1.
- `atk_fix_identity_lint_digest_operand`
  (`V2-TOOL-fix-identity-lint-digest-operand`): `lint --expect-approval
  586a4b19` and `lint --write --expect-revision 7a2f`: each exit 2,
  `@command.invalidInput`, no diagnostic, tree equal. It passes on the merge
  of `34be291f`: the parser decides it.

**Commit.** `7d30a7d4`.

### Q65

**Ruling (integrator).** A choice of an `impl` block is a declaration,
recorded like the members of the block, with an identity made as theirs is.
The pairing of a choice with its associated type is decided once, in
resolution, and the checker reads it; `Facts::implemented` and
`Facts::implementers` carry the pair both ways, so `edit rename` of an
associated type renames its choices and every token bound to them, and a
choice renamed alone does not conform and says so. Ruling (a): a name token
is a reference exactly when what it names has an identity, so the label in
`Source(Item: I32)` is a reference to the associated type; a label naming a
labelled parameter stays no reference. The witnesses that move are the rule's
consequence.

**Fix.** `crates/vibra-resolve/src/lib.rs`: `implementation_members` records
each choice as a declaration of kind `@associatedType`, a member of its block
(the block's identity, `.`, and its name), with the access of the type or
interface that holds the block. `crates/vibra-resolve/src/paths.rs`: the walk
of an `impl` block pairs each choice with the associated type of its name
where the block's names are scoped, the one place the pairing is decided
(`Resolution::chooses`); the walk of a type path records each label that names
an associated type of the interface applied as a reference to it.
`crates/vibra-types/src/check/interfaces.rs`: `Program::impl_body` reads the
pairing instead of matching names again, records it in `implemented`, and
reports a choice resolution did not pair as `@name.unknownSymbol`.
`crates/vibra-workspace/src/edit/rename.rs`: a choice is a subject, and the
rename of an associated type reaches its choices through `implementers`.

The choice's identities follow from the general rules. Its claim states its
kind and access: no client names a choice, and what it chooses is in its
block's implementation record, which the owner's claim holds (RI-01); it is
no member of its owner, as no member of an `impl` is (RI-11). Its witness
covers its own text and what that text binds. Nothing references a choice,
so no other witness depends on one and no cycle forms.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `an_associated_type_is_renamed_with_its_choices` (`edit_rename.rs`) | `@app.source.Source.Item Element` over two `impl` blocks in two modules, a use inside each, and a use through a bound: every token renamed, no resulting diagnostic | `4520b702`: five resulting diagnostics |
| `an_associated_type_rename_keeps_every_binding` (`edit_rename.rs`) | after the write, three declarations named `Element` and none named `Item` | `4520b702`: a count of 1 for 3 |
| `a_choice_renamed_alone_no_longer_conforms` (`edit_rename.rs`) | one choice renamed alone: its own name only, with `@type.missingAbstractMember` and `@name.unknownSymbol` | `4520b702`: the choice refused as a subject |
| `q65_a_choice_is_a_declaration_paired_with_its_associated_type` (`claim.rs`) | each choice has an identity ending `.Item`, a claim, and a witness; `chooses` and `implemented` give the associated type; `implementers` gives the choices | `4520b702`: does not compile, `chooses` did not exist |
| `V2-TOOL-edit-rename-associated-type` | the rename over the tree above as one command, the bound row included | `4520b702`: refuted, the choices left `Item` |
| `V2-TOOL-edit-rename-associated-choice` | the choice renamed alone, refuted with its resulting diagnostics | `4520b702`: `@command.invalidInput`, a choice no subject |
| `V2-TOOL-query-expand-references-label` | the `references` of `@app.source.Source.Item`: four records, the label in `Source(Item: I32)` among them, `from` a member's identity for each use inside an `impl` | `4520b702`: `@command.trap`, a reference from inside an `impl` member refused by the schema |
| `V2-TOOL-query-slot-impl-choice` | the choice's identity, the block's identity followed by `.Item`, of kind `@associatedType` | `4520b702`: the block's identity |

**The pinned witnesses that move.** A label that names an associated type is
now a use in the witness of the declaration that holds it, so the witness of
every declaration whose closure reaches such a label moves; the standard
library holds such labels, so most closures do. These are every pinned
witness of the corpus that moved, each found by the corpus runner, repinned by
hand to the tool's value, and shown to come back to its old value with a build
that has the choices and not the label references:

| Case | Declaration | Before | After |
| --- | --- | --- | --- |
| `V2-TOOL-fix-identity-query-name-error` | `ok` | `sha256:fe15a5ea…` | `sha256:f2a25f4a…` |
| `V2-TOOL-query-expand-declarations` | `Pair` | `sha256:f7e02e45…` | `sha256:db608754…` |
| `V2-TOOL-query-expand-declarations` | `Pair.first` | `sha256:be4e0e3f…` | `sha256:354c1608…` |
| `V2-TOOL-edit-fix-duplicate-root` | `read`, before the fix | `sha256:c056c1fb…` | `sha256:df80fbaf…` |
| `V2-TOOL-edit-fix-duplicate-root` | `read`, after the fix | `sha256:7ea16f4b…` | `sha256:23e7858f…` |
| `V2-TOOL-edit-fix-no-claim-change` | `once`, before the fix | `sha256:22f0c011…` | `sha256:22f043b4…` |
| `V2-TOOL-edit-fix-no-claim-change` | `once`, after the fix | `sha256:9a55d199…` | `sha256:f895a080…` |
| `V2-TOOL-edit-fix-no-claim-change` | `twice`, before the fix | `sha256:5ac2b7ac…` | `sha256:945469be…` |
| `V2-TOOL-edit-fix-no-claim-change` | `twice`, after the fix | `sha256:f26324c4…` | `sha256:1badb5ab…` |

The pinned identity of `V2-TOOL-query-slot-impl-choice` changes too, from the
block's identity to the choice's, `sha256:5b3e6072…` followed by `.Item`; no
pinned claim changes. One witness is verified outside the engine: `ok`'s record,
written by hand (its body, the use of `I32` at token 5, and the dependency on
`I32`'s group), hashes with the script of the review's section 4 to
`sha256:f2a25f4aadea997c7b9ced7c72516a97a6bd72c662f885a05c5998c93ef3c462`, the
new pin; the witness of `I32`'s group in that record, `sha256:acaa9e9c…`, is the
engine's, since it covers the standard library's closure. The tool alone
recomputed the other repinned witnesses. The chapter's witness vector, `proc
main returns code: ExitCode do return ExitCode(0u8) endproc` with no uses and no
dependencies, holds no label and is unchanged.

**No claim moves.** The `declarations` expansion of every tree of the corpus
and of `examples`, before Q65 (at `4520b702`) and after, keyed by tree and
identity: the 8,260 records common to both have equal claims, and 5,661
witnesses differ (2,755 `fn`, 998 `proc`, 792 `type`, 436 `interface`, 393
test, 223 `case`, 64 `value`). For each of the nine pinned witnesses that
moved (above), a build with the choices and without the label references
gives back the old value. The expansion lists no member of an `impl` block,
so the choices add no record to it; the thirteen trees only in the second
dump are the cases added since.

**Why so many reach a label.** The label references written in the standard
library, from the resolver's library references whose `to` is an associated
type and whose token a `:` follows, are nine, each the label `Item` of
`Iter`, all in `@std.iter`, one per declaration: the `fn` members `map`,
`filter`, `skip`, and `take` of `Iter`, the `fn` `compareLexicographic`, and
the types `MappedIter`, `FilteredIter`, `SkippedIter`, and `TakenIter`.
Through the witness dependencies, three moved witnesses reach one of them:

| Case | Chain |
| --- | --- |
| `V2-TOOL-fix-identity-query-name-error` | `@app.model.ok` → `@std.builtin.I32` → `@std.iter.FilteredIter` |
| `V2-TOOL-query-expand-declarations` | `@app.math.Pair.first` → `@std.builtin.I32` → `@std.iter.FilteredIter` |
| `V2-TOOL-edit-fix-no-claim-change` | `@app.main.twice` → `@app.main.Log` → `@std.str.Str` → `@std.iter.FilteredIter` |

Each arrow is a dependency of a witness record; `FilteredIter` holds
`source: Iter(Item: T)`. So a declaration that names `I32` or `Str` reaches a
label.
**Files outside the package.**
`crates/vibra-schema/schemas/v2/query/expansions.json`: its `identity` admits a
member's identity, `sha256:`, the block's hash, `.`, and a name, as chapter 02
states "A member of an `impl` block is identified by the block's identity
followed by `.` and the member's name"; before it, a query whose `references`
held a use from inside an `impl` member trapped.

**Commits.** `2a89d031`; the moved pins `f625f208`; the evidence `c6695eb7`,
`e18c70b4`.
