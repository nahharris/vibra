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
