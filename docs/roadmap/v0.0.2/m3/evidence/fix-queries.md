# The fixes of the review of the queries

This document is the evidence of [step 28](../steps/28-fix-queries.md). It
maps each finding of the [review of the queries](review-queries.md) to the
integrator's ruling, the rows that show the fix, and how each row was seen
failing. Step 28 starts from `0d58aed7`, which holds the code `f9e85b3b`
reviewed; "the start head" below is that commit. A row seen failing on the
start head was run with the sources of `crates/vibra-types/src` and
`crates/vibra-workspace/src` of the start head and the cases and tests of
the step. The rows that need the fixes of RQ-01 and of RQ-07 and RQ-09
together are under "The facts beside an error, at one node".

The status rule the fixes follow is written once in chapter 05,
"Structural position and semantic envelope": statuses are ordered
`exact < recovered < unavailable`; a fact's status is the least upper bound
of its own and of every fact it was computed from; the unit of dependence
is the declaration, its own subtree and the signatures, never the bodies,
of what it refers to. Two rows of the [specification batch](../spec-batch.md)
cite "step 27 review" for it.
### RQ-01

**Ruling.** A declaration with no recovery in its own subtree, whose references
all resolve to sound signatures, has `exact` facts, beside a module that
does not resolve, redeclares a name, does not parse, or names an unknown
type, and beside a broken declaration of its own module. `check`'s verdict,
diagnostics, and their order do not change.

**Fix.** When the check records facts (a query), the checker runs past a
resolution failure, reports the resolution's diagnostics alone, and drops
its checked edges, so claims, witnesses, the index, and approvals behave as
before on a workspace with an error. `vibra check` records no facts and
returns before the checker, as it did: the 825 `staticV2` cases pass
unchanged. Each kind of error is handled thus:

| Error | Approach |
| --- | --- |
| a name, a module, or a type that does not resolve; a redeclaration; a syntax error | every fact of the innermost declaration the resolution diagnostic lies in is `unavailable`, since the checker cannot tell which rest on it |
| a fault in a declaration's header | the header is broken: every fact of the declaration and of each declaration that reads its signature, through resolution's references, to a fixed point, is `unavailable` |
| a fault in a body | the body's declaration only; no signature is broken, so a caller keeps its facts (probe P09) |
| a type error | the checker's own statuses, `recovered` or `unavailable` where it recovered |
| a contract diagnostic, `@tool.unavailable`, `@tool.limitExceeded` | no fault: every type stays known (`check::recovers`, the predicate `types_known` reads) |

The query reads resolution and the effects member where the facts are
known (`Facts::known`).

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-beside-unknown-name` | a sound module beside an unknown name: context, type, signature, effects exact | start head |
| `V2-TOOL-fix-query-beside-missing-import` | the same beside an import that does not resolve | start head |
| `V2-TOOL-fix-query-beside-redeclaration` | the same beside a redeclaration | start head |
| `V2-TOOL-fix-query-beside-syntax-error` | the same beside a syntax error | start head |
| `V2-TOOL-fix-query-beside-unknown-type` | the same beside an unknown type | start head |
| `V2-TOOL-fix-query-after-broken-declaration` | a sound procedure after a broken one in one module | start head |
| `V2-TOOL-fix-query-caller-of-broken-signature` | a caller of a function whose result type is unknown has no exact fact | passes on the start head, which blanks every fact; fails with the fixed point over references disabled |
| `a_sound_module_keeps_its_facts_beside_one_that_does_not_resolve` (vibra-types) | the five kinds, and `check`'s diagnostics with and without facts equal | uses this step's API; the cases above hold the same rows |
| `a_sound_declaration_keeps_its_facts_beside_a_broken_one`, `a_caller_of_a_broken_signature_has_no_exact_fact`, `a_caller_of_a_broken_body_keeps_its_facts` (vibra-types) | the in-module row, the caller, probe P09 | as above |
| `a_module_that_fails_to_resolve_leaves_a_sound_one_exact` (vibra-workspace) | every semantic field of a sound module exact | start head |
| `an_unresolved_import_leaves_the_effects_of_a_sound_body` (vibra-workspace) | the effects member beside an import that does not resolve | start head |
| `a_declaration_that_fails_to_resolve_has_no_fact` (vibra-workspace) | inside the broken declaration every field is unavailable | a guard; passes on the start head |

Two tests stated the behaviour the ruling removes and are rewritten to the
chapter's: `a_module_that_fails_to_resolve_leaves_every_field_unavailable`
became `a_module_that_fails_to_resolve_leaves_a_sound_one_exact`, and
`a_snapshot_that_does_not_resolve_has_no_effects` became
`an_unresolved_import_leaves_the_effects_of_a_sound_body`.

### RQ-02

**Ruling.** The binder a recovered expression initializes, each use of it, an
application with a recovered operand, and what those in turn initialize are
at most `recovered`.

**Fix.** `record_pattern` joins each binder's type and each level's pattern
fact with the status of the pattern's source: an untyped `let`'s
initializer or a `match` subject; a written type decides the bound type, so
a typed `let` stays exact. `record_expr` joins a local use with its
binder's status, and an application's observed type and application fact
with its operands' (arguments, callee value, fields, record, collection and
key, elements). Role, identity, and the expected type do not change.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `a_fact_computed_from_a_recovered_fact_is_recovered` (vibra-types) | the five positions of the finding, and `p` exact | with the join disabled |
| `a_chain_of_lets_keeps_the_recovered_status` (vibra-types) | a chain of three `let`s, and a typed `let` exact | with the join disabled |
| `V2-TOOL-fix-query-recovered-operand` | the use of `y` in `I32.add(y p)`: observed `recovered`, expected exact | start head |

### RQ-03

**Commit.** `937954ce`

**Ruling.** The exhausted envelope loses no limit and no result:
`limits.reached` lists every limit the command reached, in its order, then
`outputBytes`, each with its diagnostic, and the result is the greater, in
the order of the result table of 05, of the command's own result and
`@command.diagnostics`; the exit code follows the result. Chapter 05,
"Versioned envelope and results", and Q28 state it; one row of the
[specification batch](../spec-batch.md).

**Fix.** `Envelope::exhausted` (`crates/vibra-schema/src/envelope.rs`)
keeps the limits and the limit diagnostics the envelope had and the greater
result. The command-result schema relates a `test` or a `run` result to its
payload's items or code; it now exempts the exhausted envelope, which names
`outputBytes` and holds no item and no code, from those relations
(`#/$defs/exhausted`).

**Rows.**

| Row | Test | Seen failing |
| --- | --- | --- |
| The probe of the finding through the CLI: exit 3, `@command.operationalFailure`, both limits, one `@tool.limitExceeded` each, the counts kept; the human format answers the same exit code | `crates/vibra-cli/tests/it/limits.rs`, `an_exhausted_envelope_keeps_every_limit_and_the_suite_result` | exit 1, `["outputBytes"]` alone |
| A `run` whose program failed keeps `@command.programFailed`, exit 6; one that succeeded is Q28's form, exit 1 | `crates/vibra-cli/tests/it/limits.rs`, `an_exhausted_run_keeps_a_greater_result` | exit 1 for the failed program |
| A command that reaches no other limit keeps Q28's form | `crates/vibra-cli/tests/it/output_bound.rs`, `an_oversized_scalar_is_the_exhausted_envelope`, `an_oversized_item_is_the_exhausted_envelope`, `every_exhausted_form_fits_and_validates` (unchanged, passing) | |

The ruling's row writes the list as `["outputBytes","testReductions"]`.
Chapter 05 lists the limits reached "in order", and the output bound is
reached last, after the run, and is last in the chapter's own list of
names, so the envelope names `["testReductions","outputBytes"]`.

### RQ-04

**Commit.** `2ba04579`

**Ruling.** `authority` is computed from the bindings visible at the
subject, so its status is the join with `visibleLocals`: where the visible
locals are `unavailable` it is `unavailable`, never an exact empty list,
and an exact `[]` remains only where the locals are an exact empty list.
Neither chapter 05 nor Q35 stated the exact `[]`; the report of step 21
did. Q35 now states the present rule, and chapter 05's row ("the grant
projections known at this position and, explicitly, what is unknown")
needs no change.

**Fix.** `authority_json` (`crates/vibra-workspace/src/query/effects.rs`)
answers `unavailable` where no region of visible locals holds the subject,
as its documentation comment said.

**Rows.**

| Row | Test or case | Seen failing |
| --- | --- | --- |
| The finding's five subjects: the entity `emit`, the slot `emit.takes`, the parameter `out`, and `endproc` answer `authority` unavailable, as their `visibleLocals`; the `out` in the body lists its grant | `crates/vibra-workspace/tests/it/query_effects.rs`, `authority_is_never_more_certain_than_the_visible_locals` | an exact `[]` at the entity |
| The entry `@app.main.main` of the tree of `V2-TOOL-query-effects-target`: `authority` unavailable, `target` still lists the bindings | the same test | |
| A body with no local in scope: `visibleLocals` and `authority` exact empty lists | the same test | |
| A position in a `performs` row and an entity, corrected by hand to `authority` unavailable | `V2-TOOL-query-effects-enclosing-operation`, `V2-TOOL-query-effects-enclosing-test`, `V2-TOOL-query-effects-target-null` | |

### RQ-05

**Ruling.** `obligations_in` answers by the declaration's own status, not by
`types_known`.

**Fix.** Where not every type of the check is known, the obligations of a
sound declaration (`Facts::sound`) are those the check kept; the check
keeps its obligations whether or not every type is known, and
`CheckResult::obligations`, which `vibra check` prints, is unchanged.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-obligations-beside-type-error` | the obligation record of `V2-TOOL-query-obligations` beside a type error | start head |
| `V2-TOOL-fix-query-entity-beside-type-error` | the obligations of the entity of the probe, `[]`, exact | start head |

### RQ-06

**Ruling.** `declaration_signature` answers by the declaration's own status.
Chapter 05's sentence reads "`unavailable` when the checker's types of that
declaration are not known", with one batch row.

The rule has no exception by kind: beside an unrelated error the signature
record of a sound declaration of every kind that has one is `exact`.

**Fix.** Where not every type of the check is known, the signature record of
a sound declaration is the one the check keeps (`Facts::signature`), built
as its claim states it: a function, an interface member, an `impl` member,
and a module value with the record their `@types.v2` entries hold; a type
with its binders and the representation type of an `of` body; a case with
its owner's binders and the record of its fields; an interface with its
binders; a test as the procedure the runner calls. Three kinds have no
signature record
([06, "Open signatures"](../../../../spec/06-runtime.md#open-signatures))
and answer exact `null`: an associated type, an `impl` block, which has an
implementation record instead, and a module.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `every_kind_keeps_its_signature_record_beside_an_error` (vibra-workspace) | each kind's record beside a type error and beside an import that does not resolve equals its record in the tree without the broken module; the three kinds with none are exact `null` | on `ff29fbe1`: an `of` type, a variant type, two cases, an interface, an interface member, and a test were `unavailable` in both trees |
| `V2-TOOL-fix-query-entity-beside-type-error` | the signature record of the entity of the probe, exact | start head |
| the five `beside-*` cases of RQ-01 | the signature record at a position, exact | start head |

### RQ-07

**Commit.** `6e3a98a4`

**Ruling.** A comment is a part of no node of the checked tree. At a
position in a comment `context.context` is the exact `trivia` and every
other semantic field of every member is `unavailable`. Q32 states it.

**Fix.** `holds_no_fact` (`crates/vibra-workspace/src/query/semantic.rs`)
says whether a position lies in trivia or inside recovery; the `signature`
member answers its
`declaration` unavailable there, and `effects`
(`crates/vibra-workspace/src/query/effects.rs`) answers its five fields
unavailable, as it does where the check recorded no fact. `context` and
`type` already held no fact there.

**Rows.**

| Row | Test | Seen failing |
| --- | --- | --- |
| A comment in a body, one between the declarations of a module, and one at its top: `context` the exact `trivia`, and the sixteen other fields of `context`, `type`, `signature`, and `effects` unavailable | `crates/vibra-workspace/tests/it/query_semantic.rs`, `a_comment_holds_no_semantic_fact` | ten unavailable fields: `signature.declaration` and the five of `effects` exact |
| Inside recovery (Q32, the integrator's follow-up): a zero-width recovery node (a missing `endfn`) and a recovered token (a stray `)` in a body), beside a module that checks: `context` the recovered `recovery`, and the sixteen other fields unavailable | `crates/vibra-workspace/tests/it/query_semantic.rs`, `a_position_inside_recovery_holds_no_semantic_fact` | held already |

Inside recovery the rule held before the guard covered it, because a
module that does not parse leaves the check with no fact at all. The guard
now covers recovery as it covers trivia, so the rule rests on the reader's
category and not on the absence of facts, which RQ-01 removes beside a
broken declaration.

### RQ-08

**Ruling.** An interface member, an `impl` member, and a variant case where
declared are `@declaration` with identity. A literal pattern is `@literal`
with the context of its sibling patterns. The head of a projection gets its
observed type. A project file's target entry and its driver references are
`@entityReference` with the identity the typed data slot resolves.

**Fix.** The names are kept while the slots are walked and take the identity
of the innermost declaration of resolution that holds them, of that name,
when the facts settle. The head of a projection, a lookup, or a call
through a value has the type the checker applied the suffix to, no more
certain than the local it reads. In `project.vibon` a target's `entry` and
each entry of its `effects` are entity references with the identity of the
declaration whose path the atom is, `unavailable` when none has it; a
grant's `provider` is an entity reference to a driver, which has no
declaration identity, so its identity is `unavailable`. A project file
holds its policies inline, so no slot of it refers to a policy and chapter
05's "policy reference" has nothing to answer in this release.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `a_member_or_case_name_where_declared_is_a_declaration` (vibra-workspace) | the interface member, the `impl` member, two cases, identities by chapter 02's formula | start head |
| `a_literal_pattern_is_a_literal_in_its_branch` (vibra-workspace) | `0i32` is `@literal`, context `branch` | start head |
| `the_head_of_a_projection_has_its_type` (vibra-workspace) | `u` of `u.name` observes `User` | start head |
| `a_project_reference_has_its_typed_slots_role` (vibra-workspace) | entry, effects entry, missing entry, provider | start head |

### RQ-09

**Commit.** `8d9322a4`

**Ruling.** The semantic fields of an answer are the facts of one node,
the fact node: the selected node when it carries a fact, else the
innermost node of which the selected node is a part of the syntax. The
payload's `nodeId` names the fact node and `context.nodeId` equals it;
`syntax` describes the selected node and states its span. Chapter 05,
"Structural position and semantic envelope", states it; one row of the
[specification batch](../spec-batch.md).

**Fix.** `query` (`crates/vibra-workspace/src/query/mod.rs`) takes a
position's `nodeId` from its envelope, the node `context` names, and a
position always checks with the facts so that its compact answer names the
same node; the reader's selected node stays in `syntax`. In trivia and
inside recovery the envelope's node is the selected node, which is a part
of no other.

**Rows.**

| Row | Test or case | Seen failing |
| --- | --- | --- |
| The finding's two command lines: the `(` of `I32.add(p 1i32)` with `syntax,type` and with `context,signature` names the application, `syntax` states the `(`'s span, and `context.nodeId` is the same; so does the compact answer | `crates/vibra-workspace/tests/it/query_semantic.rs`, `an_answer_names_the_node_whose_facts_it_holds` | `nodeId` `#193-194` |
| The `case` word of a `match` names the `match` | the same test | |
| An identifier names itself (fact node = selected node) | the same test | |
| The cases that showed the two identifiers apart, each corrected by hand to the application, the constructor pattern, or the list literal its token is a part of | `V2-TOOL-query-mixed-status-node`, `V2-TOOL-query-application-fact`, `V2-TOOL-query-application-plan`, `V2-TOOL-query-obligations`, `V2-TOOL-query-pattern-fact`, `V2-TOOL-query-recovered-fact`, `V2-TOOL-query-unfixed-type`, the eleven `V2-TOOL-query-effects-*` cases at a `(`, and `V2-TOOL-query-rejected-body-no-rows` | |

An answer has one node at every kind of subject that names one, the
integrator's follow-up ruling: the payload's `nodeId` and `context`'s are
one. At an entity the node is the declaration, and `context` holds the
role and identity of the declaration, which are the facts of the name it
introduces; the name keeps its own node where a position asks for it. At a
slot `context` names the slot's node, and its other fields hold no fact.
`entity_metadata` and `context` (`query/semantic.rs`) take the payload's
node. Chapter 05 states it in the sentence above, whose batch row is
amended.

| Row | Test | Seen failing |
| --- | --- | --- |
| An entity, a slot, and a position each answer one node; the entity's is its declaration, with role `@declaration` | `crates/vibra-workspace/tests/it/query_subject.rs`, `the_payload_and_context_name_one_node` | the entity's `context.nodeId` the name, `#321-324` |

No case of the corpus shows an entity's or a slot's `context`.

### RQ-10

**Commit.** `8a51108c`

**Ruling.** A present section's node is its operand, the node `edit
replace` takes: the payload's `nodeId` and the span of `source` are one
span. An absent section has a place and no node: `nodeId` is `null`, and
`source` holds the place, the empty span `vibra_syntax::slot::section_spans`
gives, with empty text. Chapter 05, "Workspace queries", states both; one
row of the [specification batch](../spec-batch.md).

**Fix.** `resolve_subject` (`crates/vibra-workspace/src/query/subject.rs`)
takes a slot's node from `node_of`: a section's operand through
`slot_source`, the one function `source` reads too, none for an absent
section, and every other slot's own span. `source` already answered the
place of an absent section.

**Rows.**

| Row | Test or case | Seen failing |
| --- | --- | --- |
| The finding's five subjects: `one.requires`, `one.ensures`, and `one.visibility` have no node and the place after `returns`; `one.do` and `bare.do` name their operand, the span of `source` | `crates/vibra-workspace/tests/it/query_subject.rs`, `a_section_names_its_operand_and_an_absent_one_no_node` | `nodeId` `#339-339` for the absent sections |
| A section's node is its operand; an absent one has none | `each_subject_has_its_kind_identity_and_node` in the same file, corrected by hand | |
| An absent section: `nodeId` `null`, `source` the place with empty text | `V2-TOOL-query-slot-absent-section`, corrected by hand and given `source` | |
| `do` names its statements | `V2-TOOL-query-slot-section`, `V2-TOOL-query-signature-slot`, `V2-TOOL-query-slot-source`, corrected by hand | |
| `ATK-slot-one-resolver` still holds | `crates/vibra-workspace/tests/it/slot.rs`, `every_subject_goes_through_the_one_resolver` (unchanged, passing) | |

### RQ-11

**Commit.** `d8919d47`

**Ruling.** A member that does not apply to a subject has its own shape,
every field `{status: unavailable, value: null}` and every field with no
status `null`, never one collapsed `{status, value}`; each schema of
`schemas/v2/query/` admits one shape. Chapter 05 already states it: "A
member has one shape for every kind of subject."

**Fix.** `QueryResult::payload` (`crates/vibra-workspace/src/query/subject.rs`)
renders a member that holds no fact in its include's own shape:

| Member | Where it does not apply |
| --- | --- |
| `syntax` | the record with `schemaVersion` 2, `status` `unavailable`, and every other field `null` |
| `context` | `nodeId` `null`, every other field unavailable |
| `source` | `span` and `text` `null` |
| `signature`, `type`, `effects` | every field unavailable |
| `visibility` | `access` and `representation` `null` |
| `diagnostic` | the entry with every field `null` |
| `diagnostics` | unavailable |

`diagnostics` had two shapes, a bare list and the unavailable field, and no
fields of its own; it is now `{status, value}` where it applies too, the
form 05 gives every semantic field ("Each semantic field is `{status,
value}`"). `index` has no shape until its own step and keeps the
unavailable field. The schemas of `syntax`, `context`, `source`,
`signature`, `type`, `effects`, `visibility`, `diagnostic`, and
`diagnostics` no longer admit the collapsed form.

**Rows.**

| Row | Test or case | Seen failing |
| --- | --- | --- |
| Each include at a position, an entity, a slot, and `@workspace`, validated against its schema, with the same fields at each | `crates/vibra-cli/tests/it/query_subject.rs`, `a_member_has_one_shape_at_every_kind_of_subject` | `diagnostics` a bare list at the position, the collapsed form elsewhere |
| Each member's unavailable shape validates; the collapsed form is refused for every member but `diagnostics`, whose shape it is; a bare list is refused | `crates/vibra-schema/tests/it/query_payload.rs`, `a_member_has_one_shape` | the unavailable shapes refused by the old schemas |
| The `diagnostics` of a slot is an exact empty list | `V2-TOOL-query-slot-source`, corrected by hand | |

The syntax record keeps its `schemaVersion`, 2, where it does not apply:
the version names the record's format, not a fact of the subject, so it is
not one of the fields the ruling makes `null`.

### RQ-12

**Ruling.** `tables` lists tests among the bodies; a choice in a test body is
an edge from the test and appears in the test's witness.

**Fix.** Each test is a body, identified by its declaration identity (kind
`@test`, its decoded name). No case of the corpus changes its expected
identity: the corpus runs with no failure after the change.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `a_choice_in_a_test_is_an_edge_from_the_test` (vibra-types) | the static dispatch of `Shown.render` in a test has the edges the same call has in a function | with tests left out of the bodies |
| `a_choice_in_a_test_body_is_in_the_tests_witness` (vibra-workspace) | the test's witness lists those choices | start head, and with tests left out of the bodies |

### P43

**Ruling.** The probe the review did not run: a tree with a `@path`
dependency, a position in the dependency's module, each member. It holds
or it is a finding.

**It holds.** A position in `money/src/money/cents.vib`, a module of the
`@path` dependency `money`, is a position of the snapshot like any other:
its source identifier is its path from the tree's root, the payload names
the dependency's declaration it lies in, and every member answers from the
one check, the facts exact as in a module of the root package.

**Rows.**

| Row | Test |
| --- | --- |
| The use of the parameter `n` in `@money.cents.cents`: `nodeId` and `context.nodeId` the identifier, role `@localBinding`, context `argument`, the binder's identity, observed type `@i32`, the signature record of `cents`, the enclosing function, no diagnostic | `crates/vibra-workspace/tests/it/query_semantic.rs`, `a_position_in_a_dependency_answers_every_member` |

### The fixture that does not parse

**Ruling.** The integrator's follow-up: `MATH` in
`crates/vibra-workspace/tests/it/slot.rs` and
`crates/vibra-cli/tests/it/query_subject.rs` held `x + x`, which is not
Vibra. The fixture is written as the language has it, with the offsets the
tests use recomputed by hand; a test that passed only because its tree did
not check is a finding.

**Fix.** The body of `double` is `return I32.add(x x)`. The tests that read
the body take the argument `x` in `(x x)`, an identifier as before: the
structural record's columns are now 18 to 19 on line 4, and the body
section of `@app.math.double.do` is `do` through `I32.add(x x)`. The
workspace tree checks but for its project's entry, a `fn` where the entry
is a `proc`; the CLI tree still holds unknown imports and a redeclaration
by design, for the subject tests that use them.

**Finding.** `the_options_come_from_the_closed_table`
(`crates/vibra-cli/tests/it/query_subject.rs`) asserted that the
`references` expansion of `@app.math.double` is unavailable. That held only
because its tree does not resolve: on a tree that checks, `references` is
the list of the references to `double`, here the empty list. The row now
runs on a tree that checks and states the empty list. No code changed.

**Rows.**

| Row | Test |
| --- | --- |
| The options on a tree that checks: `references` of an unreferenced function is an exact empty list | `crates/vibra-cli/tests/it/query_subject.rs`, `the_options_come_from_the_closed_table` |
| A position, a section, and the source of a section on the rewritten fixture | `crates/vibra-workspace/tests/it/slot.rs`, `query_structural.rs`, `query_subject.rs`, `query_semantic.rs` (offsets recomputed) |

### The facts beside an error, at one node

**Ruling.** The fixes of RQ-01 and of RQ-07 and RQ-09 hold together: in a
sound module beside a module that does not resolve, a position on a
parenthesis of an application answers the application's `nodeId` with
exact facts, and a comment there has the context `trivia`; inside a broken
declaration the payload's `nodeId` is the selected node and every semantic
field is `unavailable`, `authority` included. At an entity and a slot the
payload's `nodeId` and `context`'s are one.

**Fix.** `fact_node` (`crates/vibra-workspace/src/query/semantic.rs`)
takes a node as a fact node only where the facts are known
(`Facts::known`). The check still records the nodes of a broken
declaration, each field `unavailable`, so without this the `(` inside one
named its application, a node that carries no fact.

**Rows.**

| Row | Test or case | Seen failing |
| --- | --- | --- |
| The `(` of an application in a sound module beside a module that does not resolve: the application's node, role `@application`, context `letValue`, observed type, signature, application, obligations, and authority exact | `crates/vibra-workspace/tests/it/query_semantic.rs`, `the_facts_beside_an_error_are_at_one_node` | |
| A comment in that module: `trivia`, the sixteen other fields unavailable | the same test | |
| The `(` inside a declaration that names what does not resolve: the selected node, the seventeen semantic fields unavailable, `authority` included | the same test | on the merged tree before the fix of `fact_node`: `nodeId` the application, `#49-64` |
| An entity and a slot, in the sound module and in the broken one: `context`'s node is the payload's | the same test | |
| The `(` of a call in a sound module of a tree with a module that does not parse and an import that does not resolve names the call, corrected by hand to `#122-131`; it held the `(` only because no fact was known beside the error | `V2-TOOL-query-position-boundary` | |
| The `(` of the call of RQ-05's case names the call, corrected by hand to `#131-135` | `V2-TOOL-fix-query-obligations-beside-type-error` | |
## Validation

On the merged tree of the step, each command was run one at a time with
`--locked --offline`, `RUSTFLAGS=-D warnings`, and four build jobs, and each
exits 0:

- `cargo fmt --all --check`;
- `cargo clippy --workspace --all-targets`;
- `cargo test --all-features` of vibra-types, vibra-workspace,
  vibra-schema, vibra-cli, and vibra-conformance, one crate at a time;
- the corpus runner: 1620 passed, 0 failed, 0 unknown, 0 unavailable, of
  which `staticV2` 825;
- `conformance/tools/revisions.ps1 -Root conformance/cases -Check`;
- `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS=-D warnings`;
- the fuzz profile `ci-smoke`: 6500 iterations, 0 findings.