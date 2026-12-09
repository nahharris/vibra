# The fixes of the review of breadth

This document is the evidence of [step 38](../steps/38-fix-breadth.md). It
maps each finding of the [review of breadth](review-breadth.md) to the
integrator's ruling, the rows that show the fix, and how each row was seen
failing. Step 38 starts from `1938e5fa`; "the start head" below is that
commit. A row seen failing on the start head was run with the start head's
source of the file the fix changes and the cases and tests of the step. A
wording ruling changes sentences and rows, not behaviour: its row passes on
the start head and pins the sentence.

## The answers: RB-07 to RB-11, RB-14 to RB-17, RB-19, RB-21 to RB-24

### RB-07

**Ruling.** An expansion is the index's records filtered by the subject:
`references`, `members`, `calls`, and `applications` are computed from the
records the index states, by the builder the index uses, and their status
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
approval is refused with `@tool.actionDenied`.

| Row | Holds | Seen failing |
| --- | --- | --- |
| `V2-TOOL-fix-index-unparsed-module` (`beside_a_module_that_does_not_parse_no_list_is_stated`, vibra-cli) | the subject's identity and the revision stated; the index and every expansion `unavailable`; at `helper()` the role, the identity, the observed type, and the application `exact` | holds on the start head; fails on `43067dbe` with the reader check of `parsed_package` removed (the expansions stated) |
| `V2-TOOL-fix-index-plan-unparsed-module` (`a_plan_beside_a_module_that_does_not_parse_is_incomplete`, vibra-cli) | `edit replace` beside the module: `complete: false`, `postconditions` and `voids` empty, the two syntax diagnostics the `resultingDiagnostics` | a wording row; holds on the start head |
| `V2-TOOL-fix-index-pin-unparsed-module` (the same test) | under `--expect-approval`, a preview and `--write` are `@tool.actionDenied`, nothing written | a wording row; holds on the start head |

Chapter 05 states the limit in "Index records" and in the cases of
`complete`; Q67 holds the ruling. Commit `8fd73613`.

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

Chapter 05, "Workspace queries", states the rule; Q34 and Q66 hold it.
Commit `43067dbe`.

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
