# The fixes of the review of the breadth commands

This document is the evidence of [step 38](../steps/38-fix-breadth.md). It
maps each finding of the [review of the breadth commands](review-breadth.md)
to the integrator's ruling, the rows that show the fix, how each row was
seen failing, and the commit that holds the fix. Each sentence a ruling
adds to a chapter has a row of the [specification batch](../spec-batch.md)
citing "step 37 review".

Two packages build the step. Package 38a builds the edits: RB-01 to RB-06,
RB-12, RB-13, RB-18, and RB-20. It starts from `1938e5fa`, and a row of its
sections seen failing on "the start head" was run with the sources of that
commit for the crates the fix changes and the tests and cases of the
package. Its host tests of the built tool are in
`crates/vibra-cli/tests/it/fix_breadth.rs` unless the row says otherwise.

Package 38b builds the answers: RB-07 to RB-11, RB-14 to RB-17, RB-19,
RB-21 to RB-24, the guide's own rows, and one case rename. It also starts
from `1938e5fa` and was run the same way. A wording ruling changes
sentences and rows, not behaviour: its row passes on the start head and
pins the sentence.

## Package 38a: the edits

### RB-01

**Ruling.** A plan's `resultingDiagnostics` and a refusal's diagnostics
render through the one source lookup `check` uses, the sources of the
standard library included, so no diagnostic the engine can produce makes a
plan trap.

**Fix.** `render::diagnostic_documents` of `vibra-cli` renders a list of
diagnostics against the documents of the snapshot and, for a source the
snapshot does not hold, the embedded library's text. The envelope and the
plan's document both call it; the plan's second table is gone.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ATK-fix-breadth-render-std-related` | `edit replace` of a body with `return I32.first(5i32)`, previewed and written: `@command.diagnostics` with the plan, its resulting diagnostic the one `check` renders for the written tree, its related span in `@std.builtin`; the write states `applied: true` | start head: the write trapped and wrote nothing, so `check` answered exit 0 where the row expects 1 |
| `ATK-fix-breadth-render-std-related-tree` | in a tree that holds that body, `edit rename`, `edit imports`, a `@format` plan, and `edit replace --write` of a sound body each answer `@command.diagnostics` with the diagnostic `check` renders | start head: `edit rename @app.m.two second` answered exit 5, `@command.trap` |
| `ATK-fix-breadth-render-std-related-lint` | `lint` and `lint --write` beside a read of the private representation of a type of `@std.iter` plan the repeated root's fix and render the diagnostic `check` renders | start head: exit 5, `@command.trap`, `payload: {}` |

The other renderers of a staged tree's diagnostics: `fmt --write` and
`approve --write` render through the envelope, which already read the
library's text, so they had no gap. The command line has no `project add`.

Commit `fc1e3bd0`.

### RB-05

**Ruling.** A type parameter is a binder and gets the shadowing check of
every binder: against the module's declarations, its imports, the prelude,
and the binders of an enclosing header, `@name.redeclaration` at the later
name, related to the earlier.

**Fix.** `Walker::type_parameters` in `vibra-resolve/src/scope.rs` checks
each type parameter of a header with the walker's one shadowing lookup
(`Walker::shadowed`), the lookup every other binder takes, and reserves its
name. A repeated parameter and one that repeats a binder of the enclosing
header stay `@name.genericRedeclaration`, as chapter 02 states. The second
kind of binder with the same gap was the type parameter of an anonymous
callable type, `fn(T)`: it was checked against nothing, and the same
function now checks it. `declare::header` keeps the check of the `given`
keys only. No program of the corpus, the examples, or the standard library
is rejected by the rule.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TYPE-NAMES-type-parameter-shadows-type` | `fn keep(T)` beside a type `T`: `@name.redeclaration` at the parameter, related to the type's name | start head: "verdict mismatch: expected refuted, got accepted" |
| `V2-TYPE-NAMES-type-parameter-shadows-import` | `fn keep(FsError)` beside an import of `@std.fs.FsError`: related to the import's name | the same |
| `V2-TYPE-NAMES-anonymous-type-parameter-shadows-type` | an anonymous `fn(T)` beside a type `T` | the same |
| `V2-TYPE-NAMES-anonymous-type-parameter-repeated` | `fn(V V)`: `@name.genericRedeclaration` at the later parameter | the same |
| `V2-TYPE-NAMES-anonymous-type-parameter-inherited` | `fn(U)` inside `fn keep(U)`: `@name.genericRedeclaration` | the same |
| `V2-TYPE-NAMES-anonymous-type-parameter-prelude` | `fn(Str)`: `@name.reservedDeclaration` | the same |

Commit `e071cad8`.

### RB-02

**Ruling.** The binding guard runs on every rename, and its answer is a
function of the bindings of the modules the rename touches and of the
diagnostics the rename causes: a changed binding is admitted exactly when a
resulting `@name.redeclaration` or `@name.reservedDeclaration` is reported
at or related to the declaring names of the declarations involved; every
other change is `@tool.invalidPlan`.

**Fix.** `guard` in `vibra-workspace/src/edit/rename.rs` no longer skips
when the workspace has a name error. A binding lost or gained is admitted
when a resulting redeclaration names the declaring name (a declaration's
name token, or an import's alias or last locator word) of the declaration
it was or is now bound to; anything else refuses. The test seam now forces
a change no diagnostic states. Q42 states the guard's refusal as one use of
`@tool.invalidPlan`, and task 3 of step 30 says so.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-rename-guard-beside-errors` (`crates/vibra-workspace/tests/it/edit_rename.rs`) | `Thing` renamed to `T` beside `fn keep(T)`, with another module that holds nothing, a name error, a syntax error, or a type error: the same edits each time, and `@name.redeclaration` at the parameter related to the renamed type's name | start head: "None: no plan" for the clean tree, refused as `@tool.invalidPlan` |
| `V2-TOOL-fix-rename-guard-shapes` | `edit rename` onto a type parameter beside a name error, onto a parameter the body calls, and onto a function of a `@tests` module: `@command.diagnostics` with the plan and the redeclaration | start head: the type-parameter rename answered a plan with no `@name.redeclaration` |
| `ATK-fix-breadth-rename-guard-seam` (`edit_rename.rs`) | the rebind forced through the seam is `@tool.invalidPlan` and nothing is written, whatever the other module holds | held on the start head; it states the invariant the change keeps |

Commit `adc1e676`.

### RB-03

**Ruling.** The alias skip follows the import a name resolved through, not
the module that holds it.

**Fix.** `tokens` in `rename.rs` keeps a reference's first name exactly
when that name resolved through an aliased import, as
`Resolution::import_uses` records it.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-rename-alias-and-bare` | a module that imports `User` bare and as `U`: `User` becomes `Person`, `U` stays, both locators change, accepted; the host row `v2_tool_fix_rename_aliases` checks the written text | start head: "verdict mismatch: expected accepted, got refuted"; the host row's write answered exit 1 |
| `V2-TOOL-fix-rename-alias-alone` | the alias alone | held on the start head |
| `V2-TOOL-fix-rename-two-aliases` | two aliases of one declaration | held on the start head |
| `V2-TOOL-fix-rename-alias-and-path` | an alias and a path reference `model.User` | held on the start head |

Commit `10cd244d`.

### RB-13, RB-04, and RB-12

**Ruling.** `@module.missingRequiredImport` is a fact of one module,
reported wherever that module parses and its imports resolve, whatever else
is wrong in it or elsewhere. Its fix is offered exactly when its text is
determined and binds no name the module already binds.

**Where it is produced, and why.** It is still decided by
`testing::missing_imports` in `vibra-types/src/check/testing.rs`, on the
program the checker builds whether or not the workspace resolved; it reads
only the module's tests and the modules its imports resolve to. When
resolution has errors, the check reports only what resolution found; there,
`testing::settled` now adds the diagnostic of each module that has no
syntax error and no error inside a `use`. It is not produced in
`vibra-resolve`: an error there would stop the type check's own findings in
every tree with a test module missing its import, and would change the
`@resolved.v2` observation.

**RB-12.** Where the module already binds `assert`, by a declaration or an
import, `missing_imports` withholds the fix
(`Diagnostic::without_fix`, `vibra-diagnostics/src/diagnostic.rs`), and the
engine attaches none. Chapter 07 states the rule; Q21 and task 1 of step 32
say so.

**RB-04.** Q20 names the required import as the one rule an import satisfies
without naming through it, so no other import exists whose removal only the
type check reports, and no row was stopped.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-PROJECT-test-missing-assert-import-beside-unknown-assert` | a test that uses `assert.equal` with no import: `@name.unknownSymbol` at `assert` and the missing import with its fix | start head: "diagnostic count mismatch: expected 2, got 1" |
| `V2-PROJECT-test-missing-assert-import-beside-name-error` | a test module with no import beside a name error of another module | the same |
| `ATK-fix-breadth-missing-import-beside-errors` | the missing import with one fix in a clean tree and beside a name, type, or syntax error of another module | start head: none in the name-error tree |
| `ATK-fix-breadth-missing-import-lint` | one `lint --write` inserts the import, and `check` accepts | start head: exit 1, `plan: null`, only the unknown name |
| `V2-TOOL-fix-imports-beside-errors` | the plan of `edit imports tests/t.vib` is the same in the four trees and keeps `use @std.assert enduse`; each write leaves it | start head: beside the name error the replacement dropped the import |
| `ATK-fix-breadth-missing-import-assert-bound` | beside `fn assert`: the diagnostic with `fixes` empty, `lint` answers `plan: null`, the tree unchanged | start head: the diagnostic offered one fix |

The row `no_grant_from_a_row` of `crates/vibra-cli/tests/it/gate.rs`
expects the one error of a test module that names a reader its row cannot
grant. That module had no import of `@std.assert`, which chapter 04
requires and the check now reports beside its name error ("reported
wherever that module parses and its imports resolve, whatever else is
wrong in it or elsewhere"); the program gains the import, and its one
error is the one the row is about.

Commits `28fd8eae` and `05981a2b`.

### RB-06

**Ruling.** A declaration of the library target of a `@path` dependency
beneath the root is renameable; a `@std` entity, a vendored entity, and a
dependency outside the root stay invalid input.

**Fix.** `local_modules` in `rename.rs` holds the modules of every unit of
the snapshot, a dependency's included, but a module of the vendored tree
(`dep/` at the root). A `@path` dependency outside the root never enters a
snapshot (`@module.pathEscape`), and `@std` is no unit of it. Task 1 of
step 30 is corrected.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-rename-path-dependency` | `edit rename @util.n.one uno --write` changes `util/src/util/n.vib` and `src/app/m.vib`, and `check` accepts | start head: exit 2, `@command.invalidInput` |
| `V2-TOOL-fix-rename-path-dependency-chain` | a second `@path` dependency that imports the first changes with it | the same |
| `V2-TOOL-fix-rename-path-dependency-voids` | with an approval of a binary target, `voids` names it with the cause `@file` `util/src/util/n.vib` | the same |

Commit `bc3c1d36`.

### RB-18

**Ruling.** A target's `entry` atom is bound to the declaration it
resolves to, as a `use` locator is, so a rename rewrites it, and so for
every other slot of a project file whose typed data names a declaration.

**Fix.** `project_atoms` in `rename.rs` resolves each `entry` and each
`effects` atom of the root's project file with the resolver of every edit's
subject (`slot::resolve`) and rewrites the renamed word of each that
resolves to the renamed declaration. The slots found are those two: an
`effects` entry can name a local operation interface; a recipe's `provider`
names a registered issuer, its `policy` is a document, and a resource's
`source` names a leaf. The index's references stay those resolution binds
in modules. Chapter 05 ("Transactional edit plans", "Index records") and Q19
state the rule.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-rename-entry` | with a canonical project file, the plan holds `project.vibon` and `src/app/main.vib` with no resulting diagnostic; the write rewrites the atom; `check` accepts | start head: `@name.unknownSymbol` "`@app.main.main` names nothing" in `resultingDiagnostics` |
| `V2-TOOL-fix-rename-entry-whole-document` | the review's project file on one line: one edit from offset 0, its replacement the canonical file | the same |
| `V2-TOOL-fix-rename-entry-voids` | with a current approval, `voids` names it with the causes a fresh `check` states | the same |
| `V2-TOOL-fix-rename-effects-entry` | renaming the local operation interface `Log` rewrites `effects: [@app.main.Log]`; `check` accepts | start head: `@effect.invalidReference` "`@app.main.Log` names nothing" |

Commit `55285686`.

### RB-20

**Ruling.** Overlap is decided by the slots the operations name, never by
whether one of them changes anything: `imports` names the import block, and
an insert overlaps it exactly when its text holds a `use`.

**Fix.** `nesting` in `vibra-workspace/src/edit/operations.rs` takes the
operations: for each `imports` operation it refuses an insert of the same
module whose text holds a `use`, and any other change of a `use` of the
module, whether or not the block changes; other changes of the block's
operation are left out of the pairwise rule. The plan machinery composed
the insert and the block with no other change. Chapter 05 states the slot
of each derived operation.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-imports-insert-composed` | the review's first two plans, in either order, are valid and their writes hold `fn four` and the organized block; the third plan is valid | start head: the plan of `m.vib` answered `@tool.invalidPlan` |
| `V2-TOOL-fix-imports-insert-use-invalid` | an insert of a `use` beside `imports`, both trees and either order: `@tool.invalidPlan`, nothing written | start head: beside the sorted block the plan was valid and written |

The row `an_insert_into_the_module_or_a_change_of_an_import_overlaps_the_block`
of `crates/vibra-workspace/tests/it/edit_imports.rs` stated the old clause.
It is now `an_insert_of_a_use_or_a_change_of_an_import_overlaps_the_block`:
the insert of `fn two` beside `imports` is composed in either order, and an
insert of a `use` is refused, as the ruling decides ("an insert of other
forms and `@imports` of the same module do not overlap, whether the block
changes or not, and the plan composes both").

Commit `a6607813`.

## Package 38b: the answers

### RB-07

**Ruling.** An expansion is built from the records the index reads, by the
builders the index uses: `references`, `members`, and `declarations` are the
index's records filtered by the subject, and `calls` and `applications` hold the
applications of every body of the local package, the bodies of `impl` members
included, which the index states in no record until Q66. Their status
follows chapter 05 (`exact` where the list is complete, `recovered` where a
body of the local package was not checked to its end; `references` rests on
resolution alone).

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-expansion-beside-name-error` (`rb07_an_expansion_beside_a_name_error_is_the_index_s`, vibra-workspace) | beside a name error in a test, `references` at `helper` is `exact` and the index's one record; `calls` and `applications` hold the index's facts, `recovered` | start head: the expansion `unavailable` ("not a list") |
| `V2-TOOL-fix-query-expansion-equals-index` (`rb07_every_expansion_is_the_index_filtered`, vibra-workspace) | with a name error, and with a type error in another body, each of the four expansions at a function, an interface, its member, and the module is the index filtered | start head: the expansion `unavailable` |

Commit `43067dbe`.

### RB-08 and RB-19

**Ruling.** A limit the chapters state (Q67): a snapshot that holds a
module the reader rejects has a revision and no checked program; the index
and every expansion are `unavailable`, never a shorter list; a plan over it,
before or staged, is `complete: false` with empty `postconditions` and
`voids`, its syntax diagnostics the `resultingDiagnostics`; a pinned
approval is refused with `@tool.actionDenied`. The entry's claim is stated
where its closure holds no module that does not parse; otherwise the entry
has no claim and its approval is `@stale` with a `@claim` cause. The closure
is what the claim reads: the entry's module, the module of each interface
the target's `effects` names, and every module those import. A grant names a
host provider and no declaration, and an `impl` stands in its type or its
interface, which the closure reaches by imports; a module of another target
or a test module is outside it (a test module is pinned as a file, so an
edit of it is `@stale` with `@file` and leaves the claim as it was).

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-index-unparsed-module` (`beside_a_module_that_does_not_parse_no_list_is_stated`, vibra-cli) | the subject's identity and the revision stated; the index and every expansion `unavailable`; at `helper()` the role, the identity, the observed type, and the application `exact` | holds on the start head; fails on `43067dbe` with the reader check of `parsed_package` removed (the expansions stated) |
| `V2-TOOL-fix-index-plan-unparsed-module` (`a_plan_beside_a_module_that_does_not_parse_is_incomplete`, vibra-cli) | `edit replace` beside the module: `complete: false`, `postconditions` and `voids` empty, the two syntax diagnostics the `resultingDiagnostics` | a wording row; holds on the start head |
| `V2-TOOL-fix-index-pin-unparsed-module` (the same test) | under `--expect-approval`, a preview and `--write` are `@tool.actionDenied`, nothing written | a wording row; holds on the start head |
| `V2-TOOL-fix-index-claim-beside-unparsed-module` (`an_entry_whose_closure_does_not_parse_has_no_claim`, vibra-cli) | `bad.vib` does not parse and nothing imports it: `approve` states the claim, the approval `@current` | holds on the start head |
| `V2-TOOL-fix-index-claim-unparsed-closure` (the same test) | the entry module imports it, directly and through `@app.mid`: `check`, `approve`, and `run` state the approval `@stale` with a `@claim` cause and no claim; `approve --write` writes no approval, over an approval or none; an edit pinned to it is refused | `5c08df3b`: `check` states the approval `@current` |
| `V2-TOOL-fix-index-claim-unparsed-effects` (`an_entry_whose_effects_do_not_parse_has_no_claim`, vibra-cli) | `effects: [@app.ops.Log]`, and `ops.vib`, which no `use` names, unparsable: no claim, `@stale` with `@claim` in `check`, `approve`, `run`; a broken module of a library target beside the binary leaves `@current` and the claim | `4b617ea7`: `check` states the approval `@current` |

Chapter 05 states the limit in "Index records" and in the cases of
`complete`; Q67 holds the ruling. The claim's half is decided at one site,
`entry_claim` in `vibra-workspace/src/semantic.rs`, which the approval
states and the presentation of `approve` both read. Commits `8fd73613`,
`171dcc19`, and `19496af9` (the target's `effects`).

### RB-09

**Ruling.** The index is whole wherever it is stated: `--include index`
states every declaration of the local package, with or without
`--expand declarations`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-index-without-expand` (case, rewritten) | the index without the expansion is the chapter's example, byte for byte | the case expected `declarations: []` |
| `the_index_is_whole_without_the_expansion` (vibra-workspace) | the index alone equals the index the expansion gives | start head: `declarations` empty alone |
| `V2-TOOL-query-index-at-entity` (case, rewritten and renamed) | the index at an entity subject is the workspace's | the case expected the old tree's index |

Commit `43067dbe`; the rename `987c2233`.

### RB-10

**Ruling.** A declaration with no body has no body side: `effects` and
`applications` are `null`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-index-no-body` (`a_declaration_with_no_body_has_no_body_side`, vibra-workspace) | an abstract member, an interface, and a type with no `where` predicate have `null` `effects` and `applications`; a module value states the application of its initializer | start head: `applications` `[]` at `interface Source` |

Chapter 05 gains "has a body and" where it states the condition, and says
which declarations have a body. Commit `43067dbe`.

### RB-11

**Ruling.** A type parameter has no members: `T.first(value)` is
`@name.unknownSymbol` at the member's name, related to the type parameter.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TYPE-NAMES-parameter-member` (case) | the one diagnostic at `first`, related to `T` | start head: accepted where refuted is due; `check` answered `@runtime.invalidCheckedProgram` at no location |
| `V2-TYPE-NAMES-parameter-unknown-member` (case) | the same with a member the interface does not have | as above |
| `V2-TYPE-NAMES-interface-member-through-path` (`a_member_through_its_interface_s_path_is_closed`, vibra-cli) | `Source.first(value)` accepted, its selection `closed` | a guard; holds on the start head |

No sentence of chapters 01 or 02 makes `T.member` a form; chapter 07's row
"a name that resolves to nothing" covers it. Commit `fbe17bd3`.

### RB-14

**Ruling.** A comment at the end of a form's last line belongs to that
line: the next top-level form follows one blank line.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-SRC-FMT-trailing-comment-top-level` (case) | the review's module through `fmt`, idempotent | start head: formatted snapshot mismatch |
| `V2-SRC-FMT-trailing-comment-then-own-line` (case) | a trailing comment, then a comment on its own line above the next form | start head: formatted snapshot mismatch |
| `ATK-fix-breadth-fix-after-trailing-comment` (`a_fix_after_a_trailing_comment_keeps_the_blank_line`, vibra-cli) | the fix of a missing import after `use @app.ok enduse // tail` keeps the blank line | start head: no blank line before the next form |

The whole suite of `vibra-fmt` and the fuzz smoke pass. Commit `3be6215f`.

### RB-15

**Ruling.** A preview is its write without the moves: it sizes the largest
result the write can end with and is refused wherever the write would be.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-preview-sizes-its-write` (`a_preview_is_refused_where_its_write_would_be`, vibra-cli) | at `n` = 16,700,000 the preview and `--write` answer the plan; at `n` = 16,774,000 both answer the exhausted envelope, nothing written | a wording row; holds on the start head |

Chapter 05's outcome row and Q58 say so; the diagnostic's message names
what was sized. Commit `9ec1f63d`.

### RB-16

**Ruling.** The check of every argument and the call of one `eval` draw on
one budget; passing it is `@tool.limitExceeded` with
`limits.reached: ["evalReductions"]`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-eval-one-budget` (`every_argument_and_the_call_draw_on_one_budget`, vibra-cli) | `once18` accepted, `once19` limited; `three17` and `four17` limited; `one17` accepted | start head: `three17` `@command.ok` |

The bare `requires` of the subject stays one compile-time evaluation of its
own, under `compileTimeReductions` (Q24). Commit `099410cb`.

### RB-17

**Ruling.** The card says what chapter 01 says: `await` is valid inside a
`proc`, named or anonymous, or a `test`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `ATK-fix-breadth-card-await` (`the_card_says_where_await_is_valid`, vibra-cli) | the card's sentence; the checked example `awaits.vib`, a named and an anonymous `proc` that await; a test module that awaits, accepted by `check` and `test` | start head: the card's sentence |

A `test` cannot stand in a checked example, which is a library module
(`@module.testOutsideTests`); the host row holds it. Commit `09421c9d`.

### RB-21

**Ruling.** An application applies a declaration when its `callee` is that
declaration or its `dispatch.member` is; at a member of an `impl` block
`calls` and `applications` are `unavailable` (Q66).

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-calls-interface-member` (`rb21_calls_at_an_interface_member_hold_its_contract_applications`, vibra-workspace) | at `@app.m.Source.first` the one `@contract` fact; at the `impl` member both `unavailable`, `references` the exact empty list | start head: `calls` `[]` |
| `V2-TOOL-fix-query-calls-from-impl-member` (`calls_hold_the_applications_of_an_impl_member_s_body`, vibra-workspace) | at `helper`, which only an `impl` member's body calls, `calls` and `applications` hold that `@function` application, `exact`; the index's records filtered by `helper` hold none | a wording row; holds on the start head |

Chapter 05, "Workspace queries", states the rule; Q34 and Q66 hold it.
Commits `43067dbe` and `62f2d89f`.

### RB-22

**Ruling.** The canonical `@index.v2` VIBON document defines the index; the
command answers with its JSON form, the records of each list in the same
order.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-index-two-forms` (`the_json_form_keeps_the_order_of_the_document`, vibra-workspace) | each list of the JSON form holds the document's records in its order | a wording row; holds on the start head |

The first paragraph of "Index records" and I23 of `architecture.md` say so.
Commit `9da21ec4`.

### RB-23

**Ruling.** `members` at a module holds the declaration records of its
top-level declarations, sorted as the index sorts them.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-query-members-module` (`rb23_members_at_a_module_are_its_top_level_declarations`, vibra-workspace) | the module's top-level records, equal to the index filtered | start head: `members` `unavailable` |

Q34 states the rule. Commit `43067dbe`.

### RB-24

**Ruling.** Every entry that repeats an earlier one is
`@effect.duplicateRoot` at that entry, related to the first, with its fix,
in a row and in a target's `effects` list alike.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-EFFECT-row-duplicate-thrice` (case) | two diagnostics, each related to the first entry | start head: one diagnostic |
| `V2-EFFECT-target-effects-duplicate-thrice` (case) | the same in a target's `effects` list | holds on the start head, which reported each there |
| `ATK-fix-breadth-lint-repeats-once` (`one_lint_repairs_every_repeat_of_a_row`, vibra-cli) | one `lint --write` leaves both accepted; the two fixes do not overlap | start head: one code where two are due |

Chapter 07's row says "each later entry, related to the first". Commit
`54f48cb1`.

### The guide's own rows

| Row | Holds |
| --- | --- |
| eval and query round trip (`the_signature_query_gives_the_argument_of_eval`, vibra-cli) | the parameter type `query @app.temp.toF --include signature` answers decodes as the argument of `eval`; the result is `70.7f64` |
| reference and registry parity (`the_safe_capabilities_and_edit_fix_are_the_registry_s`, vibra-cli) | the two codes the registry gives `@safe` are the two `reference diagnostics` gives `@safe`; `reference commands` lists `edit fix` as supported |

Both are positive and hold on the start head. Commit `0144b4e6`.
