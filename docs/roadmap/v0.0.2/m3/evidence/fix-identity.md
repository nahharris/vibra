# The fixes of the review of the identities

This document is the evidence of [step 24](../steps/24-fix-identity.md). It
maps each finding of the [review of the identities](review-identity.md),
which read the code of `149cdb21`, to the integrator's ruling, the rows that
show the fix, how each row was seen failing, and the commit that holds the
fix. Each sentence a ruling adds to chapter 05 has a row of the
[specification batch](../spec-batch.md) citing "step 23 review".

Two packages build the step. Package 24a builds RI-01 and RI-10 to RI-13,
what an identity record holds and where it is stated; it starts from
`0007c88c`, and a row of its sections seen failing on "the start head" was
run with the sources of `crates/vibra-types/src` and
`crates/vibra-workspace/src` of that commit and the tests and cases of the
package. Package 24b builds RI-02 to RI-09 and RI-14, the capture, the pin,
and the envelope. The host tests of 24a's sections are in
`crates/vibra-workspace/tests/it/claim.rs` (the module `fix_identity`) and
`crates/vibra-workspace/tests/it/query_expansions.rs` unless the row says
otherwise.

Two rules decide 24a's findings. **A claim tells apart what a client can
tell apart**: two declarations that a well-typed client can distinguish
without reading a body have different claims. **A name is stated exactly
where the thing named exists**: a claim and a witness each name a record
whose every field is decided, and each exists or not on its own.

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
hashes", and "An `impl` block is no declaration …, but it has an identity
hashed the same way and a witness record of its own". No code and no row:
the tool already did both, and the rows of steps 08 and 13 hold it.
Whether a query lists a block's record belongs to the index of step 33 and
to Q65; nothing of it changed here.

**Commit.** `2d9a67c2`.

### RI-13

**Ruling.** A query states each identity that exists and `null` for the
other, `facts` is absent only when neither exists, and the `declarations`
expansion is decided per declaration.

**Fix.** The query's declaration record states `claimIdentity` and
`witnessIdentity` each as decided, `null` otherwise, and omits `facts` only
when both are absent; a declaration with no witness lists the applications
the check established. The `declarations` expansion reads a resolution
that holds errors, so a name error in one module leaves every other
record stated. The schema `query/expansions.json` makes both identities
nullable and refuses a record with both `null`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ri13_a_query_states_each_identity_that_exists` | the review's module: `ok` both identities, `broken` a claim and `null`, `caller` a claim and `null` | start head: `broken` answered `facts: null` |
| `ri13_a_header_error_leaves_no_facts` | a declaration whose header does not check has neither identity, so no `facts` | holds on the start head; it keeps the rule's other side |
| `ri13_a_name_error_elsewhere_leaves_the_records_stated` | a name error in one module leaves the records of the other module stated | start head: the expansion was unavailable |
| `V2-TOOL-fix-identity-query-name-error` | the same as one command: `ok`'s record with both identities, `lost` with its claim and `null` | start head: `declarations: {status: "unavailable"}` |
| `V2-TOOL-query-expand-declarations` | `bad`, a body error, states its claim `sha256:bd4e9a8d…` (written with the review's script) and a `null` witness | start head: `bad` had `facts: null` |

**Commit.** `9666d323`.
