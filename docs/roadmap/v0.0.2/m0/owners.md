# v0.0.2 M0: owner table

For every supported form of the specification this table names the step
that implements it, the conformance cases planned for it, its diagnostics,
and its schema. A form without all four is not supported. A bare step number
is a step of the [M1 plan](../m1/README.md); a number after `M2` is a step
of the [M2 plan](../m2/README.md); a number after `M3` is a step of the
[M3 plan](../m3/README.md); a number after `M4` is a step of the
[M4 plan](../m4/README.md). A form this release does not hold says so and
carries no detail.

## Findings

Forms that the release names and no M1, M2, M3, or M4 step can own, forms
an M3 step owns under a question of the [M3 question list](../m3/spec-questions.md)
that is still open, and forms an M4 step owns under a ruling of the
[M4 question list](../m4/spec-questions.md).

| Form | Finding |
| --- | --- |
| Commands `project init`, `inspect`, `add`, `remove`, `sync` | No milestone of the release names them, and M3's scope does not; they stay `@tool.unavailable`. `inspect` is largely `query @workspace`, and `add` and `remove` are `edit insert` and `edit remove` on the project file's data slots ([Q44](../m3/spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool)). An owner is needed before the release gate is read as complete. |
| `@project.staleLock`, `@git` dependencies, the lock | Not in this release. M2 step 27 reports a `@git` dependency as `@tool.unavailable` (`V2-PROJECT-git-dependency-unavailable`). |
| Reserved HTTP items of required coverage 11 | No network operation exists in this release; no step owns them. |
| The project file and `@path` dependencies as edit destinations | Ruled, [Q44](../m3/spec-questions.md#q44-the-project-file-and-path-dependencies-under-the-tool): both are editable; M3 steps 17 and 19 own them. |
| A written plan whose result the checker rejects | Ruled, [Q45](../m3/spec-questions.md#q45-writing-a-plan-the-checker-rejects): it is written with its diagnostics; M3 step 19 owns it. |
| The anchor of an `impl` block and the subject key | Ruled, [Q46](../m3/spec-questions.md#q46-the-anchor-of-an-impl-block-and-the-subject-key): one derivation over the target's canonical text; M3 steps 07, 09, 13, and 17 own it. |
| The result of a write that fails between two moves | Ruled, [Q47](../m3/spec-questions.md#q47-the-result-of-a-write-that-fails-between-two-moves): `written` per document, the one commit indicator; M3 steps 11, 19, and 20 own it. |
| The slot subject grammar | Ruled, [Q48](../m3/spec-questions.md#q48-the-slot-subject-grammar): a subject is an ordinary atom; M3 steps 03, 09, and 17 own it. |
| The report's `voids` with their causes, `documents[].change` and `written`, and the postcondition kinds `@ceiling`, `@effects`, `@admission`, and `@recipe` | Ruled, [Q49](../m3/spec-questions.md#q49-the-shape-of-the-report); M3 steps 11, 17, and 19 own them. |
| `vibra mcp` and its permission flags; `build` | Not in this release; v0.0.3 ships `vibra build`. |
| Every M4 row | Met under the [M4 question list](../m4/spec-questions.md): Hannah's rulings of Q1 to Q8 and Q26, and the integrator's of Q9 to Q25, of which she confirmed Q23 to Q25. The [M4 exit](../m4/exit.md#coverage-audit) audit finds each row's tests and cases. |
| `@tool.unsupportedTarget`, `@tool.missingLinkTool`, `@tool.linkFailed`, `@tool.buildFileFailed` as command results | No command of this release builds, so no command prints them and no corpus case can expect one. M4 step 26 produces them as values of `vibra-build` under host tests ([Q18](../m4/spec-questions.md#q18-the-build-diagnostics-without-a-build-command)); the command that reports them is v0.0.3's. |
| A linked executable on Linux and macOS; every form, intrinsic, host operation, and provider outside the slice on native code | Not in M4. Each is a row of the gap inventory with its v0.0.3 owner (M4 step 33); on Linux and macOS the linking rows print their reason (M4 step 27). |
| Narrowing a grant on native code | The slice binds a grant and does not narrow one. The policy is the shared broker's and is M2's; the native instruction is a row of the gap inventory (M4 step 33). |

How to read a row:

- **Step** lists the step that reads the form first and, after a slash,
  the steps that give it meaning.
- **Cases** are identities under `conformance/cases/<PREFIX>/<id>/`, each
  defined in the step guide named in the row. A trailing `*` stands for
  every case of that guide whose identity begins with the text before it.
- **Diagnostics** are rows of the registry table of the
  [diagnostics chapter](../../../spec/07-diagnostics-and-conformance.md).
- **Schema** is the persistent observation or machine document a case
  compares. `tree` is the `@tree.v2` document of the `reader` operation.

## Lexical productions

Source chapter, "Lexical structure".

| Production | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| `identifier` | 03 / 10 | `V2-SRC-DECL-type-wrapper`, `V2-SRC-READER-name-invalid`, `V2-SRC-READER-vibon-identifier`, `V2-DIAG-style-casing` | `@syntax.invalidName`, `@style.casing` | tree |
| `letter` | 03 | `V2-SRC-DECL-type-wrapper`, `V2-SRC-READER-name-invalid` | `@syntax.invalidName` | tree |
| `digit` | 03 | `V2-SRC-READER-tree-list`, `V2-SRC-READER-numeric-suffix`, `V2-SRC-READER-name-invalid` | `@syntax.invalidNumericLiteral`, `@syntax.invalidName` | tree |
| `atom` | 03 / 17 | `V2-SRC-DECL-use-plain`, `V2-SRC-READER-vibon-literals`, `V2-TYPE-CONTROL-match-atom-singleton`, `V2-TYPE-CONTROL-match-atom-open`, `V2-TYPE-INTERFACE-widen-atom` | `@syntax.invalidName`, `@pattern.nonExhaustive` | tree, `@value.v2` |
| `word` | 03 | `V2-SRC-DECL-use-plain`, `V2-SRC-READER-name-invalid` | `@syntax.invalidName` | tree |
| `atom-part` | 03 | `V2-SRC-DECL-use-plain`, `V2-SRC-READER-name-invalid` | `@syntax.invalidName` | tree |
| `discard` | 03 / 11 | `V2-SRC-EXPR-patterns`, `V2-TYPE-NAMES-discard-repeats`, `V2-TYPE-CONTROL-discard-fallible`, `V2-TYPE-CONTROL-unhandled-fallible` | `@type.unhandledFallible` | tree, `@resolved.v2` |
| `void` | 03 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-vibon-literals`, `V2-SRC-EXPR-pattern-void`, `V2-TYPE-CONTROL-if-statement-void` | `@type.mismatch` | tree, `@value.v2` |
| `integer` | 03 / 15 | `V2-SRC-READER-tree-list`, `V2-SRC-READER-numeric-suffix`, `V2-TYPE-INFER-literal-suffix`, `V2-TYPE-INFER-literal-expected`, `V2-TYPE-INFER-literal-ambiguous`, `V2-TYPE-INFER-out-of-range` | `@syntax.invalidNumericLiteral`, `@type.numericOutOfRange`, `@type.ambiguousInference` | tree, `@value.v2` |
| `float` | 03 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-numeric-suffix`, `V2-TYPE-INFER-float-rounds-to-infinity`, `V2-SRC-EXPR-pattern-float` | `@syntax.invalidNumericLiteral`, `@type.numericOutOfRange`, `@syntax.invalidForm` | tree, `@value.v2` |
| `integer-suffix` | 03 / 15 | `V2-SRC-READER-tree-list`, `V2-SRC-READER-numeric-suffix`, `V2-TYPE-INFER-literal-suffix`, `V2-TYPE-INFER-no-promotion` | `@syntax.invalidNumericLiteral`, `@type.mismatch` | tree |
| `float-suffix` | 03 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-numeric-suffix`, `V2-TYPE-INFER-literal-suffix` | `@syntax.invalidNumericLiteral` | tree |
| `exponent` | 03 | `V2-SRC-READER-golden-exponent`, `V2-SRC-READER-numeric-suffix`, `V2-TYPE-CONVERT-float-text` | `@syntax.invalidNumericLiteral` | tree |
| `digits` | 03 | `V2-SRC-READER-tree-list`, `V2-SRC-READER-numeric-suffix` | `@syntax.invalidNumericLiteral` | tree |
| `string` | 03 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-string-escape`, `V2-SRC-READER-string-unterminated`, `V2-TYPE-CONTROL-match-str-literal` | `@syntax.invalidStringLiteral` | tree, `@value.v2` |
| `doc-string` | 03 / 06 | `V2-SRC-DECL-type-doc`, `V2-SRC-READER-vibon-doc-string`, `V2-SRC-READER-doc-string-misplaced` | `@syntax.invalidStringLiteral`, `@syntax.invalidForm` | tree |
| `character` | 03 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-character`, `V2-TYPE-INTERFACE-char` | `@syntax.invalidCharacterLiteral` | tree, `@value.v2` |
| `escape` | 03 | `V2-SRC-READER-golden-escape`, `V2-SRC-READER-string-escape`, `V2-SRC-READER-character` | `@syntax.invalidStringLiteral`, `@syntax.invalidCharacterLiteral` | tree |

Lexical rules that are not productions:

| Rule | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| encoding (UTF-8, no BOM, no NUL) | 03 | `V2-SRC-READER-encoding-bom`, `V2-SRC-READER-encoding-nul` | `@syntax.invalidEncoding` | tree |
| line endings and comments | 04 | `V2-SRC-READER-crlf`, `V2-SRC-READER-comments-kept`, `V2-SRC-READER-vibon-comment` | none | tree |
| token separation | 03 | `V2-SRC-READER-separator` | `@syntax.missingSeparator` | tree |
| reserved words | 04 / 10 | `V2-SRC-READER-name-invalid`, `V2-SRC-DECL-type-reserved-field`, `V2-SRC-EXPR-reserved-label`, `V2-SRC-DECL-fn-reserved-label`, `V2-TYPE-NAMES-reserved-declaration`, `V2-TYPE-NAMES-reserved-value`, `V2-TYPE-NAMES-reserved-binder`, `V2-TYPE-NAMES-reserved-import` | `@syntax.invalidName`, `@name.reservedLabel`, `@name.reservedDeclaration`, `@name.reservedValueSpelling` | tree, `@resolved.v2` |
| typed closers and recovery | 03 / 04 | `V2-SRC-READER-closer-crossed`, `V2-SRC-READER-closer-missing`, `V2-SRC-READER-closer-wrong`, `V2-SRC-READER-closer-eof`, `V2-SRC-READER-recovery-then-valid`, `V2-SRC-READER-type-recovery`, `V2-SRC-READER-expr-recovery`, `V2-SRC-READER-fn-recovery` | `@syntax.unmatchedDelimiter` | tree |
| excluded spellings | 04 / 28 | `V2-SRC-READER-top-paren`, `V2-SRC-EXPR-paren-group`, `V2-TOOL-format-excluded-form` | `@syntax.invalidForm` | tree |
| canonical format | 03 to 07 / 25 | `V2-SRC-FMT-idempotence-*`, `V2-SRC-FMT-wrap-arguments`, `V2-SRC-FMT-declaration-*`, `V2-SRC-EXPR-if-multiline`, `V2-SRC-DECL-fn-one-line`, `V2-SRC-DECL-fn-section-order`, `V2-SRC-DECL-type-section-order`, `V2-SRC-READER-vibon-wraps`, `V2-TOOL-format-*` | none | formatted text |

## Grammar productions

Source chapter, "Grammar".

| Production | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| `type-tail` | v0.0.3 M4 02 | `V2-SRC-DECL-type-invalid-section`, `V2-SRC-DECL-type-representation` | `@syntax.invalidForm` | tree |
| `member` | v0.0.3 M4 02 | `V2-SRC-DECL-member-and-impl`, `V2-CONTRACT-member-ensures-established` | `@syntax.invalidForm` | tree |
| `required` | v0.0.3 M4 02 | `V2-SRC-DECL-constant-selector`, `V2-SRC-DECL-module-let-no-type`, `V2-TYPE-INTERFACE-constant-key` | `@syntax.invalidForm` | tree |
| `constant` | v0.0.3 M4 02 | `V2-SRC-DECL-constant-selector`, `V2-SRC-DECL-module-let-no-type`, `V2-TYPE-INTERFACE-constant-key` | `@syntax.invalidForm` | tree |
| `fn-clause` | v0.0.3 M4 02 | `V2-SRC-DECL-fn-performs`, `V2-SRC-DECL-fn-generic` | `@syntax.invalidForm` | tree |
| `proc-clause` | v0.0.3 M4 02 | `V2-SRC-DECL-proc-native`, `V2-SRC-DECL-proc-basic` | `@syntax.invalidForm` | tree |
| `constant-ref` | v0.0.3 M4 02 | `V2-SRC-DECL-constant-selector`, `V2-SRC-EXPR-reserved-label`, `V2-TYPE-INTERFACE-constant-key` | `@syntax.invalidForm` | tree |
| `entry` | v0.0.3 M4 02 | `V2-SRC-DECL-constant-selector`, `V2-SRC-EXPR-mixed-record`, `V2-RUNTIME-dict-entries-integer` | `@syntax.invalidForm` | tree |
| `named-patterns` | v0.0.3 M4 02 | `V2-SRC-EXPR-match`, `V2-SRC-EXPR-match-no-arm`, `V2-TYPE-CONTROL-let-record-pattern` | `@syntax.invalidForm` | tree |
| `choice` | v0.0.3 M4 02 | `V2-SRC-DECL-type-assoc-label`, `V2-TYPE-INTERFACE-assoc-label` | `@syntax.invalidForm` | tree |
| `module` | 04 | `V2-SRC-DECL-type-callable-types`, `V2-SRC-READER-top-literal`, `V2-SRC-READER-recovery-then-valid`; the host test of step 05 for a source document before step 06 | `@syntax.invalidForm`, `@tool.unavailable` | tree |
| `top` | 04 | `V2-SRC-DECL-use-plain`, `V2-SRC-READER-top-literal`, `V2-SRC-READER-top-paren` | `@syntax.invalidForm` | tree |
| `use` | 04 / 10 | `V2-SRC-DECL-use-*`, `V2-PROJECT-import-*`, `V2-TYPE-NAMES-import-name-collision` | `@syntax.invalidForm`, `@module.unknownPath`, `@module.importCycle`, `@name.privateAccess`, `@name.redeclaration` | tree, `@resolved.v2` |
| `type-decl` | 05 / 16 | `V2-SRC-DECL-type-wrapper`, `V2-SRC-DECL-type-record`, `V2-SRC-DECL-type-tuple`, `V2-SRC-DECL-type-variant`, `V2-SRC-DECL-type-missing-body`, `V2-SRC-DECL-type-both-of-and-case`, `V2-TYPE-NOMINAL-*` | `@syntax.invalidForm`, `@syntax.unmatchedDelimiter`, `@name.redeclaration`, `@type.infiniteSize` | tree, `@types.v2` |
| `type-body` | 05 / 14, 16 | `V2-SRC-DECL-type-wrapper`, `V2-SRC-DECL-type-paren-type`, `V2-SRC-DECL-type-intrinsic-outside-stdlib`, `V2-TYPE-NOMINAL-wrapper` | `@syntax.invalidForm`, `@syntax.invalidSection` | tree |
| `case` | 05 / 16 | `V2-SRC-DECL-type-variant`, `V2-TYPE-NOMINAL-variant-fields`, `V2-TYPE-NOMINAL-variant-fieldless-args`, `V2-TYPE-NAMES-member-collision` | `@name.memberCollision`, `@type.argumentMismatch` | tree, `@types.v2` |
| `type-clause` | 05 | `V2-SRC-DECL-type-representation`, `V2-SRC-DECL-type-section-order`, `V2-SRC-DECL-type-invalid-section`, `V2-SRC-READER-duplicate-section` | `@syntax.invalidSection`, `@syntax.duplicateSection` | tree |
| `interface-decl` | 05 / 19 | `V2-SRC-DECL-interface-assoc`, `V2-SRC-DECL-interface-basic`, `V2-SRC-DECL-interface-default-empty`, `V2-TYPE-INTERFACE-default-member`, `V2-TYPE-INTERFACE-receiver-dispatch` | `@syntax.invalidSection`, `@type.undispatchableContractMember` | tree, `@types.v2` |
| `assoc-type` | 05 / 10, 19 | `V2-SRC-DECL-interface-assoc`, `V2-SRC-DECL-interface-assoc-with-body`, `V2-TYPE-NAMES-assoc-shadows-parameter`, `V2-TYPE-NAMES-no-projection-path`, `V2-TYPE-INTERFACE-assoc-bound-parameter`, `V2-TYPE-INTERFACE-assoc-abstract` | `@syntax.invalidForm`, `@name.memberCollision`, `@name.genericRedeclaration`, `@name.unknownSymbol`, `@type.mismatch` | tree, `@types.v2` |
| `impl` | 05 / 19 | `V2-SRC-DECL-impl-in-type`, `V2-SRC-DECL-impl-top-level`, `V2-SRC-DECL-impl-with-section`, `V2-SRC-DECL-impl-member-guard`, `V2-TYPE-INTERFACE-impl-*`, `V2-TYPE-INTERFACE-missing-member`, `V2-TYPE-INTERFACE-unknown-member`, `V2-TYPE-INTERFACE-member-twice`, `V2-TYPE-INTERFACE-default-override`, `V2-TYPE-INTERFACE-overlap` | `@syntax.invalidForm`, `@syntax.invalidSection`, `@type.redundantImplementation`, `@type.missingAbstractMember`, `@type.defaultOverride`, `@type.overlappingImplementation`, `@type.typeArgumentMismatch`, `@name.wrongEntityKind`, `@name.unknownSymbol`, `@name.memberCollision` | tree, `@types.v2` |
| `assoc-choice` | 05 / 19 | `V2-SRC-DECL-impl-in-type`, `V2-TYPE-INTERFACE-assoc-once`, `V2-TYPE-INTERFACE-assoc-missing`, `V2-TYPE-INTERFACE-assoc-twice`, `V2-TYPE-INTERFACE-assoc-self-reference` | `@name.redeclaration`, `@name.unknownSymbol`, `@type.missingAbstractMember` | tree, `@types.v2` |
| `fn-decl` | 07 / 15, 18 | `V2-SRC-DECL-fn-pattern-param`, `V2-SRC-DECL-fn-greet`, `V2-SRC-DECL-fn-one-line`, `V2-SRC-DECL-fn-section-order`, `V2-SRC-DECL-fn-no-body`, `V2-SRC-DECL-fn-local-declaration`, `V2-SRC-DECL-member-and-impl`, `V2-TYPE-CONTROL-missing-return` | `@syntax.invalidForm`, `@syntax.duplicateSection`, `@syntax.invalidSection`, `@type.missingReturn` | tree, `@types.v2` |
| `proc-decl` | 07 (syntax) / M2 05, 07 | `V2-SRC-READER-golden-proc-decl`, `V2-SRC-DECL-proc-basic`, `V2-SRC-DECL-proc-native`, `V2-EFFECT-proc-*`, `V2-RUNTIME-plan-*` | `@type.argumentMismatch`, `@type.missingReturn`, `@effect.invalidAwait` | tree, `@types.v2`, `@testRun.v2` |
| `signature` | 07 / 11, 15 | `V2-SRC-DECL-fn-pattern-param`, `V2-SRC-DECL-fn-missing-returns`, `V2-SRC-DECL-fn-empty-takes`, `V2-TYPE-NAMES-result-name-in-body`, `V2-TYPE-NAMES-result-name-in-ensures`, `V2-TYPE-CONTROL-return-type` | `@syntax.invalidForm`, `@name.unknownSymbol`, `@type.mismatch` | tree, `@types.v2` |
| `params` | 07 / 17 | `V2-SRC-DECL-fn-pattern-param`, `V2-TYPE-CONTROL-param-refutable`, `V2-TYPE-CONTROL-param-tuple`, `V2-TYPE-NAMES-shadow-parameter` | `@pattern.refutableBinding`, `@name.redeclaration` | tree, `@types.v2` |
| `labelled` | 07 / 18 | `V2-SRC-READER-golden-labelled`, `V2-SRC-DECL-fn-labelled`, `V2-SRC-DECL-fn-reserved-label`, `V2-SRC-CALLS-labelled-*`, `V2-SRC-CALLS-default-not-constant`, `V2-SRC-CALLS-default-constant-construction` | `@name.reservedLabel`, `@type.notConstant`, `@type.argumentMismatch` | tree, `@types.v2` |
| `generic` | 05 / 10, 16 | `V2-SRC-DECL-type-generic-given`, `V2-SRC-DECL-fn-generic`, `V2-TYPE-NAMES-generic-redeclaration`, `V2-TYPE-GENERIC-pair`, `V2-TYPE-GENERIC-argument-count`, `V2-TYPE-GENERIC-uninferable` | `@name.genericRedeclaration`, `@type.typeArgumentMismatch`, `@type.ambiguousInference` | tree, `@types.v2` |
| `module-let` | 06 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-DECL-module-let*`, `V2-TYPE-CONTROL-module-value`, `V2-TYPE-CONTROL-module-value-forward`, `V2-TYPE-CONTROL-initializer-cycle`, `V2-TYPE-CONTROL-initializer-return`, `V2-PROJECT-test-fresh-state` | `@syntax.invalidForm`, `@type.initializerCycle`, `@type.invalidReturn` | tree, `@types.v2` |
| `test` | 07 / 23; M2 07, 21 | `V2-SRC-DECL-test-basic`, `V2-SRC-DECL-test-world`, `V2-SRC-DECL-test-two-params`, `V2-PROJECT-test-*`; `takes` and `performs`: `V2-EFFECT-await-in-test`, `V2-EFFECT-row-on-test`, `V2-PROJECT-test-takes-*`, `V2-GRANT-test-without-world` | `@module.testOutsideTests`, `@module.missingRequiredImport`, `@name.redeclaration`, `@type.invalidReturn`, `@type.invalidTry`, `@effect.outsideCeiling`, `@type.argumentMismatch` | tree, `@testRun.v2` |
| `where` | 05 / 10, 19 | `V2-SRC-DECL-type-generic-given`, `V2-TYPE-GENERIC-given-unknown`, `V2-TYPE-NAMES-wrong-kind-bound`, `V2-TYPE-GENERIC-bound-satisfied`, `V2-TYPE-GENERIC-bound-unsatisfied` | `@name.unknownSymbol`, `@name.wrongEntityKind`, `@type.unsatisfiedBound` | tree, `@types.v2` |
| `requires` | 07 / 21, 22 | `V2-SRC-READER-golden-requires`, `V2-SRC-DECL-fn-duplicate-requires`, `V2-CONTRACT-requires-*`, `V2-CONTRACT-bare-requires-unproved`, `V2-CONTRACT-rule*` | `@syntax.duplicateSection`, `@contract.invalidPredicate`, `@contract.invalidConsequence`, `@contract.unsupportedPredicate`, `@contract.unproved`, `@contract.refuted` | tree, `@types.v2` |
| `ensures` | 07 / 21, 22 | `V2-SRC-READER-golden-ensures`, `V2-CONTRACT-ensures-*`, `V2-CONTRACT-rule7-certified-result`, `V2-CONTRACT-member-ensures-established` | `@contract.invalidPredicate`, `@contract.invalidConsequence`, `@contract.unproved`, `@contract.refuted` | tree, `@types.v2` |
| `invariant` | 05 / 21, 22 | `V2-SRC-DECL-type-where`, `V2-CONTRACT-where-*`, `V2-CONTRACT-constant-construction-*`, `V2-CONTRACT-nonconstant-construction`, `V2-TYPE-CONTROL-match-where-no-coverage` | `@type.invalidInvariant`, `@contract.invalidPredicate`, `@contract.invalidConsequence`, `@contract.unproved`, `@contract.refuted`, `@pattern.refutableBinding` | tree, `@types.v2` |
| `performs` | 07 (syntax) / M2 08, 09 | `V2-SRC-DECL-test-world`, `V2-SRC-DECL-fn-performs`, `V2-EFFECT-row-*`, `V2-EFFECT-ceiling-*`, `V2-EFFECT-outside-ceiling-*`, `V2-EFFECT-anon-fn-performs` | `@syntax.invalidSection` on a `fn`; `@effect.invalidReference`, `@effect.duplicateRoot`, `@effect.outsideCeiling`, `@contract.unusedEffect` | tree, `@types.v2` |
| `row` | 07 (syntax) / M2 08, 10 | `V2-SRC-DECL-proc-basic`, `V2-SRC-DECL-type-callable-types`, `V2-EFFECT-row-two-roots`, `V2-EFFECT-row-duplicate`, `V2-EFFECT-row-duplicate-alias`, `V2-EFFECT-proc-type-row-duplicate`, `V2-EFFECT-proc-type-row-invalid` | `@effect.invalidReference`, `@effect.duplicateRoot` | tree, `@types.v2` |
| `visibility` | 05 / 10 | `V2-SRC-DECL-type-record`, `V2-SRC-DECL-type-bad-tag`, `V2-SRC-DECL-module-let-visibility`, `V2-PROJECT-import-private` | `@syntax.invalidForm`, `@name.privateAccess` | tree, `@resolved.v2` |
| `representation` | 05 / 16 | `V2-SRC-DECL-type-representation`, `V2-SRC-DECL-type-bad-tag`, `V2-TYPE-NOMINAL-representation-private`, `V2-TYPE-NOMINAL-representation-default`, `V2-TYPE-NOMINAL-representation-public`, `V2-TYPE-INTERFACE-str-representation` | `@name.inaccessibleRepresentation` | tree, `@types.v2` |
| `role` | 05 / 14 | `V2-SRC-DECL-type-role-outside-stdlib`; host tests of step 16 (each role claimed once) | `@syntax.invalidSection` | tree, `@stdlibManifest.v2` |
| `external` | 07 / 14 | `V2-SRC-DECL-fn-external-outside-stdlib`, `V2-SRC-DECL-fn-external-with-body`, `V2-SRC-DECL-fn-external-bad-tag`; host tests of step 16 | `@syntax.invalidSection`, `@syntax.invalidForm`, `@external.unknownSymbol`, `@external.signatureMismatch`, `@external.ownerMismatch` | tree, `@stdlibManifest.v2` |
| `symbol` | 07 / 14 | `V2-SRC-DECL-fn-external-outside-stdlib`; host tests of step 16 | `@external.unknownSymbol` | tree, `@stdlibManifest.v2` |
| `native` | 07 / 14 | `V2-SRC-DECL-proc-native`; host tests of step 16 (the `native` list is empty in M1) | `@syntax.invalidSection` | tree, `@stdlibManifest.v2` |
| `doc` | 05 / 06 | `V2-SRC-DECL-type-doc`, `V2-SRC-DECL-type-section-order`, `V2-SRC-READER-doc-string-misplaced` | `@syntax.invalidForm`, `@syntax.duplicateSection` | tree |
| `body` | 06 / 15 | `V2-SRC-EXPR-do-block`, `V2-TYPE-CONTROL-do-value`, `V2-TYPE-CONTROL-do-ends-in-let` | `@type.mismatch` | tree, `@types.v2` |
| `statement` | 06 / 15, 17 | `V2-SRC-EXPR-do-block`, `V2-TYPE-CONTROL-if-statement-void`, `V2-TYPE-CONTROL-unhandled-fallible`, `V2-TYPE-CONTROL-unreachable-after-return` | `@type.unhandledFallible`, `@type.unreachableCode` | tree |
| `let` | 06 / 11, 17 | `V2-SRC-EXPR-do-block`, `V2-SRC-EXPR-let-else`, `V2-SRC-EXPR-let-misplaced`, `V2-SRC-EXPR-let-missing-be`, `V2-TYPE-NAMES-let-*`, `V2-TYPE-CONTROL-let-*` | `@syntax.misplacedBinding`, `@syntax.invalidForm`, `@pattern.refutableBinding`, `@pattern.irrefutableLetElse`, `@type.mismatch` | tree, `@resolved.v2`, `@types.v2` |
| `expr` | 06 / 15 | `V2-SRC-EXPR-return-try-await`, `V2-TYPE-CONTROL-return-type`, `V2-TYPE-CONTROL-never-operand`, `V2-PROJECT-test-return` | `@type.invalidReturn`, `@type.mismatch`, `@type.unreachableCode` | tree, `@types.v2` |
| `unary` | 06 / 17 | `V2-SRC-EXPR-return-try-await`, `V2-TYPE-CONTROL-try-*`, `V2-EFFECT-await-in-fn`; `await` in a `proc`, M2 05: `V2-EFFECT-proc-await-direct`, `V2-EFFECT-await-*` | `@type.invalidTry`, `@effect.invalidAwait`, `@type.mismatch` | tree, `@types.v2` |
| `application` | 06 / 15, 16 | `V2-SRC-EXPR-paren-group-call`, `V2-SRC-EXPR-application`, `V2-SRC-EXPR-nullary-and-value`, `V2-SRC-EXPR-field-path`, `V2-SRC-CALLS-function-value`, `V2-SRC-CALLS-callee-expression`, `V2-SRC-CALLS-arity`, `V2-SRC-CALLS-order`, `V2-SRC-CALLS-lookup-*`, `V2-TYPE-NOMINAL-not-applicable`, `V2-TYPE-NOMINAL-field-read` | `@type.notApplicable`, `@type.argumentMismatch`, `@type.unknownRecordField` | tree, `@types.v2`, `@value.v2` |
| `field` | 06 / 15, 18 | `V2-SRC-EXPR-application`, `V2-SRC-EXPR-labelled-arguments`, `V2-SRC-CALLS-label-on-positional`, `V2-SRC-CALLS-labelled-any-position`, `V2-SRC-CALLS-labelled-duplicate`, `V2-SRC-CALLS-labelled-unknown` | `@type.argumentMismatch` | tree |
| `primary` | 06 / 16 | `V2-SRC-EXPR-literals`, `V2-SRC-EXPR-products`, `V2-SRC-EXPR-collections`, `V2-SRC-EXPR-mixed-record`, `V2-SRC-EXPR-paren-group`, `V2-TYPE-NOMINAL-list`, `V2-TYPE-NOMINAL-list-mixed`, `V2-TYPE-NOMINAL-empty-tuple`, `V2-TYPE-NOMINAL-dict-order-and-duplicate`, `V2-TYPE-INFER-empty-list-ambiguous`, `V2-TYPE-INFER-empty-dict-expected` | `@syntax.invalidForm`, `@type.mismatch`, `@type.ambiguousInference`, `@type.invalidDictKey` | tree, `@value.v2` |
| `literal` | 06 / 15 | `V2-SRC-EXPR-literals`, `V2-SRC-READER-top-literal`, `V2-TYPE-INFER-literal-*`, `V2-TYPE-CONTROL-match-literal-open` | `@type.numericOutOfRange`, `@type.ambiguousInference` | tree, `@value.v2` |
| `if` | 06 / 15 | `V2-SRC-READER-golden-if`, `V2-SRC-EXPR-if-expression`, `V2-SRC-EXPR-if-multiline`, `V2-TYPE-CONTROL-if-*`, `V2-TYPE-CONTROL-never-branch-skipped` | `@type.mismatch` | tree, `@types.v2` |
| `match` | 06 / 15, 17 | `V2-SRC-EXPR-match`, `V2-SRC-EXPR-match-no-arm`, `V2-TYPE-CONTROL-match-*` | `@syntax.invalidForm`, `@pattern.nonExhaustive`, `@pattern.unsupportedCoverage` | tree, `@types.v2` |
| `arm` | 06 / 17 | `V2-SRC-EXPR-match`, `V2-TYPE-CONTROL-match-unreachable`, `V2-TYPE-CONTROL-match-unreachable-nested`, `V2-TYPE-NAMES-sibling-scopes` | `@pattern.unreachableArm` | tree |
| `do-block` | 06 / 15 | `V2-SRC-EXPR-do-block`, `V2-TYPE-CONTROL-do-value`, `V2-TYPE-NAMES-shadow-nested` | `@type.mismatch` | tree |
| `anon-fn` | 07 / 11, 18 | `V2-SRC-READER-golden-anon-fn`, `V2-SRC-DECL-anon-fn`, `V2-SRC-DECL-anon-fn-named`, `V2-TYPE-NAMES-anon-fn-scope`, `V2-SRC-EXPR-anon-fn-*`, `V2-RUNTIME-closure-captures-value`, `V2-PROJECT-test-return-in-anon-fn` | `@syntax.invalidForm`, `@name.unknownSymbol`, `@type.ambiguousInference` | tree, `@types.v2` |
| `anon-proc` | 07 (syntax) / M2 10 | `V2-SRC-READER-golden-anon-proc`, `V2-SRC-DECL-anon-proc`, `V2-EFFECT-anon-proc-*`, `V2-RUNTIME-anon-proc-captures` | `@effect.invalidReference`, `@effect.outsideCeiling`, `@effect.invalidAwait` | tree, `@types.v2` |
| `pattern` | 06 / 11, 17 | `V2-SRC-EXPR-patterns`, `V2-TYPE-NAMES-pattern-twice`, `V2-TYPE-NAMES-constant-pattern`, `V2-TYPE-NAMES-bool-constant-pattern`, `V2-TYPE-NAMES-function-as-pattern`, `V2-TYPE-NAMES-nonconstant-as-pattern`, `V2-TYPE-CONTROL-pattern-type-mismatch`, `V2-TYPE-CONTROL-pattern-shape-*`, `V2-TYPE-CONTROL-match-nested` | `@syntax.invalidForm`, `@name.redeclaration`, `@name.wrongEntityKind`, `@type.mismatch`, `@type.argumentMismatch`, `@pattern.nonExhaustive` | tree, `@resolved.v2` |
| `pattern-literal` | 06 / 17 | `V2-SRC-EXPR-patterns`, `V2-SRC-EXPR-pattern-float`, `V2-SRC-EXPR-pattern-void`, `V2-TYPE-CONTROL-match-literal-open`, `V2-TYPE-CONTROL-match-str-literal`, `V2-TYPE-CONTROL-match-atom-singleton` | `@syntax.invalidForm`, `@type.mismatch`, `@pattern.nonExhaustive` | tree, `@types.v2` |
| `type-expr` | 05 / 10, 16 | `V2-SRC-DECL-type-callable-types`, `V2-SRC-DECL-type-paren-type`, `V2-SRC-DECL-type-assoc-label`, `V2-TYPE-NAMES-unknown-type`, `V2-TYPE-GENERIC-argument-count`, `V2-TYPE-INTERFACE-assoc-label`, `V2-TYPE-INTERFACE-assoc-label-unknown`; the `Proc` and `Intent` alternatives, M2 10: `V2-EFFECT-proc-type-*`, `V2-EFFECT-intent-type-result` | `@syntax.invalidForm`, `@name.unknownSymbol`, `@name.wrongEntityKind`, `@type.typeArgumentMismatch` | tree, `@types.v2` |
| `record-type` | 05 / 16 | `V2-SRC-DECL-type-record`, `V2-SRC-DECL-type-mixed-product`, `V2-TYPE-NOMINAL-structural-record-order`, `V2-TYPE-NOMINAL-record-duplicate-field` | `@syntax.invalidForm`, `@name.memberCollision` | tree, `@types.v2` |
| `inputs` | 05 / 18 | `V2-SRC-DECL-type-callable-types`, `V2-TYPE-NOMINAL-fn-type-with-labelled`, `V2-TYPE-NOMINAL-fn-type-labelled-mismatch` | `@type.mismatch` | tree, `@types.v2` |
| `path` | 06 / 11 | `V2-SRC-DECL-type-path`, `V2-SRC-EXPR-field-path`, `V2-TYPE-NAMES-path-vs-field`, `V2-TYPE-NAMES-longest-prefix`, `V2-TYPE-NAMES-unknown-first-part`, `V2-TYPE-NAMES-self-outside` | `@name.unknownSymbol`, `@type.unknownRecordField` | tree, `@resolved.v2` |

## Type system rule families

Type chapter, by section.

| Rule family | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| Language core and standard library; the prelude | 14 / 10 | host tests of step 16 (prelude table, roles); `V2-TYPE-NAMES-reserved-declaration`, `V2-TYPE-NAMES-reserved-value` | `@name.reservedDeclaration`, `@name.reservedValueSpelling` | `@stdlibManifest.v2` |
| Scalars | 15 | `V2-TYPE-INFER-literal-*`, `V2-TYPE-INFER-out-of-range`, `V2-TYPE-INFER-no-promotion`, `V2-TYPE-INFER-float-rounds-to-infinity` | `@type.numericOutOfRange`, `@type.ambiguousInference`, `@type.mismatch` | `@types.v2`, `@value.v2` |
| Declared types | 16 | `V2-TYPE-NOMINAL-record-*`, `V2-TYPE-NOMINAL-wrapper`, `V2-TYPE-NOMINAL-wrapper-no-delegation`, `V2-TYPE-NOMINAL-declared-tuple`, `V2-TYPE-NOMINAL-variant-*`, `V2-TYPE-NOMINAL-same-shape-different-type` | `@type.argumentMismatch`, `@type.unknownRecordField`, `@type.mismatch`, `@name.memberCollision` | `@types.v2`, `@value.v2` |
| Representation visibility | 16 | `V2-TYPE-NOMINAL-representation-*` | `@name.inaccessibleRepresentation` | `@types.v2` |
| Type invariants | 21, 22 | `V2-CONTRACT-where-*`, `V2-CONTRACT-ingress-*` | `@type.invalidInvariant`, `@contract.invalidPredicate`, `@contract.unproved`, `@contract.refuted` | `@types.v2` |
| Structural types | 16 | `V2-TYPE-NOMINAL-structural-record-order`, `V2-TYPE-NOMINAL-tuple-arity`, `V2-TYPE-NOMINAL-empty-tuple`, `V2-TYPE-NOMINAL-list`, `V2-TYPE-NOMINAL-list-mixed`, `V2-TYPE-NOMINAL-depth-*` | `@type.mismatch`, `@type.depthExceeded` | `@types.v2`, `@value.v2` |
| Recursive types | 16 | `V2-TYPE-NOMINAL-recursive-list`, `V2-TYPE-NOMINAL-infinite-size`, `V2-TYPE-NOMINAL-infinite-size-mutual` | `@type.infiniteSize` | `@types.v2` |
| Callable types (`Fn`) | 18 | `V2-TYPE-NOMINAL-fn-type-with-labelled`, `V2-TYPE-NOMINAL-fn-type-labelled-mismatch`, `V2-SRC-CALLS-function-value` | `@type.mismatch` | `@types.v2` |
| Callable types (`Proc`, `Intent`) | M2 10 | `V2-EFFECT-proc-type-*`, `V2-EFFECT-intent-*`, `V2-EFFECT-callback-row-*`, `V2-EFFECT-return-row-mismatch`, `V2-EFFECT-field-row-mismatch`, `V2-EFFECT-fn-for-proc`, `V2-EFFECT-proc-for-fn`, `V2-EFFECT-named-proc-value*`, `V2-TYPE-NAMES-suspicious-row*`, `V2-RUNTIME-callback-awaited` | `@type.argumentMismatch`, `@type.mismatch`, `@type.suspiciousRow`, `@contract.obligationLost`, `@effect.invalidReference`, `@effect.duplicateRoot` | `@types.v2`, `@testRun.v2` |
| Dict keys, equality, and order | 16 / 19 | `V2-TYPE-NOMINAL-dict-*`, `V2-TYPE-INTERFACE-equatable-tuple`, `V2-PROJECT-test-assert-equal-function` | `@type.invalidDictKey` | `@types.v2`, `@value.v2` |
| Application | 15 / 16 | `V2-SRC-CALLS-arity`, `V2-SRC-CALLS-order`, `V2-SRC-CALLS-callee-expression`, `V2-SRC-CALLS-lookup-*`, `V2-SRC-CALLS-evaluation-order`, `V2-TYPE-NOMINAL-not-applicable` | `@type.argumentMismatch`, `@type.notApplicable` | `@types.v2`, `@value.v2` |
| Namespaces and resolution | 10 / 11 | `V2-TYPE-NAMES-*` | `@name.unknownSymbol`, `@name.wrongEntityKind`, `@name.privateAccess`, `@name.redeclaration`, `@name.memberCollision`, `@name.genericRedeclaration`, `@name.reservedDeclaration`, `@name.reservedValueSpelling`, `@style.casing` | `@resolved.v2` |
| Functions as values | 18 | `V2-TYPE-INFER-constructor-not-value`, `V2-TYPE-INFER-constructor-wrapped`, `V2-TYPE-INFER-member-value`, `V2-TYPE-INTERFACE-member-as-value`, `V2-TYPE-INTERFACE-member-as-value-ambiguous` | `@type.mismatch`, `@type.ambiguousInference` | `@types.v2` |
| Inference and checking | 15 / 16, 18 | `V2-TYPE-INFER-*`, `V2-TYPE-CONTROL-let-written-type`, `V2-TYPE-CONTROL-let-written-type-mismatch` | `@type.ambiguousInference`, `@type.mismatch` | `@types.v2` |
| Generics | 16 / 18, 19 | `V2-TYPE-GENERIC-*`, `V2-SRC-EXPR-anon-fn-generic-*` | `@type.typeArgumentMismatch`, `@type.ambiguousInference`, `@type.unsatisfiedBound`, `@type.expandingInstantiation`, `@name.genericRedeclaration` | `@types.v2` |
| Interfaces; the `Self` map; implementations | 19 | `V2-TYPE-INTERFACE-impl-*`, `V2-TYPE-INTERFACE-missing-member`, `V2-TYPE-INTERFACE-unknown-member`, `V2-TYPE-INTERFACE-member-twice`, `V2-TYPE-INTERFACE-default-override`, `V2-TYPE-INTERFACE-signature-mismatch`, `V2-TYPE-INTERFACE-default-member`, `V2-TYPE-INTERFACE-default-empty-body`, `V2-TYPE-INTERFACE-self-position`, `V2-TYPE-INTERFACE-self-map` | `@type.redundantImplementation`, `@type.missingAbstractMember`, `@type.defaultOverride`, `@type.mismatch`, `@type.missingReturn`, `@type.unsupportedSelfPosition`, `@type.typeArgumentMismatch`, `@name.unknownSymbol`, `@name.memberCollision` | `@types.v2` |
| Associated types | 10 / 19 | `V2-TYPE-INTERFACE-assoc-*`, `V2-TYPE-NAMES-no-projection-path`, `V2-TYPE-NAMES-assoc-shadows-parameter`, `V2-TYPE-INTERFACE-iter-remainder-type` | `@name.redeclaration`, `@name.unknownSymbol`, `@name.genericRedeclaration`, `@type.missingAbstractMember`, `@type.typeArgumentMismatch`, `@type.mismatch` | `@types.v2` |
| Bounds | 10 / 19 | `V2-TYPE-GENERIC-bound-*`, `V2-TYPE-GENERIC-given-unknown`, `V2-TYPE-GENERIC-given-repeated`, `V2-TYPE-INTERFACE-assoc-label` | `@name.wrongEntityKind`, `@name.unknownSymbol`, `@name.redeclaration`, `@type.unsatisfiedBound`, `@type.ambiguousInference`, `@type.mismatch` | `@types.v2` |
| Substitution and dispatch | 19 | `V2-TYPE-INTERFACE-receiver-dispatch`, `V2-TYPE-INTERFACE-destination-dispatch`, `V2-TYPE-INTERFACE-ambiguous-destination`, `V2-TYPE-INTERFACE-destination-shape`, `V2-TYPE-INTERFACE-no-implementation`, `V2-TYPE-INTERFACE-ambiguous-implementation`, `V2-TYPE-INTERFACE-self-parameter-mismatch`, `V2-TYPE-INTERFACE-undispatchable`, `V2-TYPE-INTERFACE-generic-twice` | `@type.ambiguousDestination`, `@type.undispatchableContractMember`, `@type.ambiguousImplementation`, `@type.unsatisfiedBound`, `@type.argumentMismatch`, `@type.mismatch` | `@types.v2`, `@value.v2` |
| Interface values | 19 | `V2-TYPE-INTERFACE-value-*`, `V2-TYPE-INTERFACE-any` | `@type.typeArgumentMismatch`, `@type.argumentMismatch`, `@type.mismatch` | `@types.v2`, `@value.v2` |
| Overlap | 19 | `V2-TYPE-INTERFACE-overlap` | `@type.overlappingImplementation` | `@types.v2` |
| Iteration | 19 / 20 | `V2-TYPE-INTERFACE-iter-*` | `@type.unsatisfiedBound` | `@value.v2` |
| Joins | 15 | `V2-TYPE-CONTROL-if-branch-types`, `V2-TYPE-CONTROL-if-value-no-else`, `V2-TYPE-CONTROL-never-branch-skipped` | `@type.mismatch` | `@types.v2` |
| Coverage | 15 / 17 | `V2-TYPE-CONTROL-match-*`, `V2-TYPE-CONTROL-unsupported-coverage` | `@pattern.nonExhaustive`, `@pattern.unreachableArm`, `@pattern.unsupportedCoverage`, `@pattern.refutableBinding`, `@pattern.irrefutableLetElse` | `@types.v2` |
| Constant expressions and constant patterns | 11 / 17, 18, 21 | `V2-TYPE-NAMES-constant-pattern`, `V2-TYPE-NAMES-nonconstant-as-pattern`, `V2-TYPE-CONTROL-match-constant-pattern`, `V2-SRC-CALLS-default-not-constant`, `V2-CONTRACT-constant-construction-*`, `V2-CONTRACT-constant-limit` | `@type.notConstant`, `@name.wrongEntityKind`, `@pattern.refutableBinding`, `@tool.limitExceeded` | `@types.v2` |
| The `try` expression | 17 | `V2-TYPE-CONTROL-try-*`, `V2-PROJECT-test-try` | `@type.invalidTry`, `@type.mismatch` | `@types.v2`, `@value.v2` |
| Fallible values | 17 | `V2-TYPE-CONTROL-unhandled-fallible`, `V2-TYPE-CONTROL-discard-fallible`, `V2-TYPE-CONTROL-option-not-fallible`, `V2-TYPE-CONTROL-fallible-never-error` | `@type.unhandledFallible` | `@types.v2` |
| `return` and `Never` | 15 | `V2-TYPE-CONTROL-missing-return`, `V2-TYPE-CONTROL-return-type`, `V2-TYPE-CONTROL-unreachable-after-return`, `V2-TYPE-CONTROL-never-operand`, `V2-TYPE-INTERFACE-impl-never` | `@type.missingReturn`, `@type.invalidReturn`, `@type.unreachableCode`, `@type.mismatch` | `@types.v2` |
| Widening | 19 | `V2-TYPE-INTERFACE-value-widen`, `V2-TYPE-INTERFACE-value-no-widen-again`, `V2-TYPE-INTERFACE-widen-container`, `V2-TYPE-INTERFACE-widen-inferred-not-written`, `V2-TYPE-INTERFACE-widen-atom` | `@type.mismatch` | `@types.v2` |
| Conversion | 19 / 20 | `V2-TYPE-CONVERT-*` | `@type.redundantConversion`, `@type.ambiguousDestination`, `@type.unsatisfiedBound` | `@types.v2`, `@value.v2` |
| Value semantics | 13 / 18 | `V2-RUNTIME-closure-captures-value`, `V2-SRC-CALLS-evaluation-order`, `V2-TYPE-INTERFACE-iter-next-pure` | none | `@value.v2` |

## Guards and discharge rules

Type chapter, "Guards"; diagnostics chapter, "Integer facts". Rule
identities are those of `conformance/rules.tsv`.

| Guard form or rule | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| Certified fragment (predicates) | 21 | `V2-CONTRACT-requires-not-bool`, `V2-CONTRACT-requires-unsupported`, `V2-CONTRACT-requires-uncertified-fn`, `V2-CONTRACT-requires-certified-fn`, `V2-CONTRACT-requires-recursive-fn`, `V2-CONTRACT-where-not-predicate`, `V2-CONTRACT-where-named-fn` | `@contract.invalidPredicate`, `@contract.unsupportedPredicate` | `@types.v2` |
| Bare `requires` | 22 | `V2-CONTRACT-bare-requires-unproved`, `V2-CONTRACT-rule1-constant-true`, `V2-CONTRACT-rule1-constant-refuted` | `@contract.unproved`, `@contract.refuted` | `@types.v2` |
| Bare `ensures` | 22 | `V2-CONTRACT-ensures-refuted`, `V2-CONTRACT-ensures-every-return`, `V2-CONTRACT-ensures-through-try` | `@contract.unproved`, `@contract.refuted` | `@types.v2` |
| Bare `where` | 22 | `V2-CONTRACT-where-bare-construction`, `V2-CONTRACT-where-bare-unproved`, `V2-CONTRACT-where-bare-branch` | `@contract.unproved`, `@contract.refuted` | `@types.v2` |
| `requires … else` | 21 | `V2-CONTRACT-requires-else-true`, `V2-CONTRACT-requires-else-false`, `V2-CONTRACT-requires-else-skips-ensures`, `V2-CONTRACT-requires-else-wrong-type`, `V2-CONTRACT-folded-guard-evaluates-operands` | `@contract.invalidConsequence` | `@types.v2`, `@value.v2` |
| `ensures … else` | 21 | `V2-CONTRACT-ensures-else`, `V2-CONTRACT-ensures-else-candidate-bound`, `V2-CONTRACT-ensures-else-once`, `V2-CONTRACT-ensures-result-name` | `@contract.invalidConsequence` | `@types.v2`, `@value.v2` |
| `where … else` and fallible construction | 21 | `V2-CONTRACT-where-else`, `V2-CONTRACT-where-else-type`, `V2-CONTRACT-where-else-plain-type`, `V2-CONTRACT-where-else-nonconstant`, `V2-CONTRACT-where-on-variant`, `V2-CONTRACT-where-pattern-infallible` | `@contract.invalidConsequence`, `@type.invalidInvariant`, `@type.mismatch` | `@types.v2`, `@value.v2` |
| Compile-time evaluation of constant constructions | 21 | `V2-CONTRACT-constant-construction-ok`, `V2-CONTRACT-constant-construction-ok-let-else`, `V2-CONTRACT-constant-construction-err`, `V2-CONTRACT-constant-construction-err-matched`, `V2-CONTRACT-nonconstant-construction`, `V2-CONTRACT-constant-limit` | `@pattern.refutableBinding`, `@pattern.irrefutableLetElse`, `@tool.limitExceeded` | `@types.v2` |
| Guards and callable types | 18 / 22 | `V2-CONTRACT-obligation-lost`, `V2-CONTRACT-obligation-kept-by-type`, `V2-CONTRACT-else-converts-freely` | `@contract.obligationLost` | `@types.v2` |
| Guards of contract members | 07 / 21, 22 | `V2-SRC-DECL-impl-member-guard`, `V2-CONTRACT-member-guard-contract`, `V2-CONTRACT-member-else-copied`, `V2-CONTRACT-member-ensures-established` | `@syntax.invalidSection`, `@contract.unproved` | `@types.v2`, `@value.v2` |
| No run-time check for a bare guard | 22 / 29 | `V2-CONTRACT-no-runtime-check` | none | lowered IR (host test) |
| Obligation records | 21 | `V2-CONTRACT-rule3-if-true-branch` | none | `@types.v2` |
| `GUARD-1` constants | 22 | `V2-CONTRACT-rule1-constant-true`, `V2-CONTRACT-rule1-constant-refuted` | `@contract.refuted` | `@types.v2` |
| `GUARD-2` type invariant | 22 | `V2-CONTRACT-rule2-invariant`, `V2-CONTRACT-rule2-wrong-invariant` | `@contract.unproved` | `@types.v2` |
| `GUARD-3` dominating branch | 22 | `V2-CONTRACT-rule3-if-true-branch`, `V2-CONTRACT-rule3-if-false-branch`, `V2-CONTRACT-rule3-negation`, `V2-CONTRACT-rule3-outside-branch`, `V2-CONTRACT-rule3-match-fact` | `@contract.unproved` | `@types.v2` |
| `GUARD-4` substitution | 22 | `V2-CONTRACT-rule4-alias`, `V2-CONTRACT-rule4-text-not-enough`, `V2-CONTRACT-rule4-substitution` | `@contract.unproved` | `@types.v2` |
| `GUARD-5` Boolean structure | 22 | `V2-CONTRACT-rule5-and-projection`, `V2-CONTRACT-rule5-and-introduction`, `V2-CONTRACT-rule5-or-insufficient` | `@contract.unproved` | `@types.v2` |
| `GUARD-6` listed integer facts | 22 | the `INT` rows below; `V2-CONTRACT-in-range-relation`, `V2-CONTRACT-min-no-fact`, `V2-CONTRACT-no-arithmetic-fact`, `V2-CONTRACT-no-float-fact`, `V2-CONTRACT-no-user-ordered-fact` | `@contract.unproved` | `@types.v2` |
| `GUARD-7` certified results | 22 | `V2-CONTRACT-rule7-certified-result`, `V2-CONTRACT-rule7-requires-not-discharged` | `@contract.unproved` | `@types.v2` |
| `INT-1` | 22 | `V2-CONTRACT-int1`, `V2-CONTRACT-int1-nearest-failing` | `@contract.unproved` | `@types.v2` |
| `INT-2` | 22 | `V2-CONTRACT-int2` | `@contract.unproved` | `@types.v2` |
| `INT-3` | 22 | `V2-CONTRACT-int3` | `@contract.unproved` | `@types.v2` |
| `INT-4` | 22 | `V2-CONTRACT-int4`, `V2-CONTRACT-int4-nearest-failing` | `@contract.unproved` | `@types.v2` |
| `INT-5` | 22 | `V2-CONTRACT-int5` | `@contract.unproved` | `@types.v2` |
| `INT-6` | 22 | `V2-CONTRACT-int6` | `@contract.unproved` | `@types.v2` |
| `INT-7` | 22 | `V2-CONTRACT-int7`, `V2-CONTRACT-int7-nearest-failing` | `@contract.unproved` | `@types.v2` |
| `INT-8` | 22 | `V2-CONTRACT-int8` | `@contract.refuted` | `@types.v2` |
| Guards on a `proc`; plans | M2 05, 07 | `V2-CONTRACT-proc-requires-*`, `V2-EFFECT-proc-plan-bound`, `V2-EFFECT-plan-*`, `V2-RUNTIME-plan-built-not-run`, `V2-RUNTIME-plan-awaited-twice`, `V2-RUNTIME-requires-else-on-await`, `V2-RUNTIME-ensures-else-on-await` | `@contract.refuted`, `@type.unhandledFallible` | `@types.v2`, `@testRun.v2` |

## Programs, packages, and data

Programs chapter.

| Form | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| VIBON data documents | 03 | `V2-SRC-READER-vibon-*`, `V2-SRC-READER-data-duplicate-field`, `V2-SRC-READER-data-duplicate-key`, `V2-SRC-READER-data-extension` | `@syntax.invalidForm`, `@data.duplicateField`, `@data.duplicateKey`, `@data.invalidExtension` | tree |
| Project file (`@project.v2`), library targets | 09 | `V2-PROJECT-decode-*` | `@data.invalidShape`, `@data.invalidValue`, `@data.duplicateField`, `@data.duplicateKey`, `@project.reservedUnitName` | `@project.v2` |
| Binary targets, entry, grant bindings | M2 25, 26 | `V2-PROJECT-decode-binary-shape`, `V2-PROJECT-entry-*`, `V2-EFFECT-entry-*`, `V2-EFFECT-target-effects-*`, `V2-GRANT-binding-*`, `V2-GRANT-policy-*`, `V2-GRANT-limits-*`, `V2-EFFECT-startup-row-outside-ceiling` | `@project.entryOutsideTarget`, `@project.invalidEntrySignature`, `@effect.outsideCeiling`, `@effect.invalidReference`, `@effect.duplicateRoot`, `@contract.unusedEffect`, `@grant.invalidBinding`, `@grant.bindingCycle`, `@grant.invalidPolicy`, `@grant.policyTooComplex` | `@project.v2`, `@types.v2` |
| Discovery and the source snapshot | 09 | `V1-PROJECT-graph-static-sorted`, `V1-PROJECT-graph-static-dot-root`, `V2-PROJECT-graph-root-missing`, `V2-PROJECT-graph-empty-tests`; host tests of step 11 for what a case cannot hold, since a `sourceGraph` case is a tree with its `project.vibon` and a committed tree holds no failing read or link: `discovery::no_marker_is_not_found_without_a_source`, `discovery::a_linked_marker_is_a_project_io_error`, `snapshot::a_dangling_link_is_a_module_io_error`, `snapshot::a_link_that_leaves_its_root_escapes` | `@project.notFound`, `@project.invalidTargetRoot`, `@project.ioError`, `@module.ioError`, `@module.pathEscape` | `@sourceGraph.v1` |
| Units and targets | 09 | `V1-PROJECT-graph-static-overlap`, `V2-PROJECT-graph-reserved-tests`, `V2-PROJECT-graph-reserved-std` | `@project.overlappingTargetRoots`, `@project.reservedUnitName` | `@sourceGraph.v1` |
| Module paths | 09 | `V1-PROJECT-graph-static-invalid-segment`, `V1-PROJECT-graph-static-collision`; host tests of step 11, since a tree whose paths differ only by case cannot be checked out on Windows and an embedded identity is not a file of a tree: `snapshot::paths_that_differ_only_by_case_collide_on_a_case_sensitive_host`, `snapshot::paths_that_differ_only_by_case_collide_at_the_later_path`, `graph::a_module_with_an_embedded_source_identity_collides` | `@module.invalidSegment`, `@module.fileDirectoryCollision`, `@module.sourceIdCollision`, `@module.caseCollision` | `@sourceGraph.v1` |
| Imports | 10 | `V2-PROJECT-import-*` | `@module.unknownPath`, `@module.importCycle`, `@name.privateAccess`, `@name.unknownSymbol` | `@resolved.v2` |
| Local dependencies | M2 27 | `V2-PROJECT-path-dependency-*`, `V2-PROJECT-dependency-*`, `V2-PROJECT-git-dependency-unavailable` | `@project.dependencyCycle`, `@project.duplicateName`, `@name.unknownSymbol`, `@name.wrongEntityKind`, `@module.pathEscape`, `@name.privateAccess`, `@tool.unavailable` | `@project.v2`, `@sourceGraph.v1` |
| Git dependencies and the lock | not in this release | | | |
| The standard library (embedding, manifest, roles) | 14 | host tests of step 16 | `@external.unknownSymbol`, `@external.signatureMismatch`, `@external.ownerMismatch`, `@runtime.invalidCheckedProgram`, `@module.sourceIdCollision` | `@stdlibManifest.v2` |
| Tests | 23 / 25 | `V2-PROJECT-test-*`; the host test `check_covers_tests` of step 27 | `@module.testOutsideTests`, `@module.missingRequiredImport`, `@name.redeclaration`, `@type.invalidReturn`, `@type.invalidTry` | `@testRun.v2` |
| Test worlds and grants | M2 21 / M2 22 | `V2-GRANT-test-*`, `V2-EFFECT-test-row-missing-*`, `V2-PROJECT-test-takes-*`, `V2-RUNTIME-trace-*`, `V2-RUNTIME-invocation-gaps`, `V2-RUNTIME-root-ordinals`; the host tests `ATK-test-world-op-on-leaf`, `ATK-test-runner-no-system-driver` | `@effect.outsideCeiling`, `@name.unknownSymbol`, `@type.argumentMismatch` | `@testRun.v2`, `@hostWorld.v2`, `@auditTrace.v2` |
| Assertions | 23 | `V2-PROJECT-test-fails`, `V2-PROJECT-test-stops-at-failure`, `V2-PROJECT-test-assert-renamed`, `V2-PROJECT-test-equal-typed-from-actual`, `V2-PROJECT-assert-outside-tests`, `V2-PROJECT-assert-value-outside-tests`, `V2-PROJECT-test-assert-equal-function`, `V2-PROJECT-test-unobservable` | `@module.assertionOutsideTests`, `@tool.unsupportedValue` | `@testRun.v2`, `@stdlibManifest.v2` |
| Build products | not in this release | | | |

## Standard library modules

Programs chapter, "The standard library"; runtime chapter, "Compiler
intrinsic registry".

| Module | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| `@std.core` (`Equatable`, `Ordered`, `Ordering`, `From`, `TryFrom`, `ConversionError`, `ArithmeticError`) | 14 / 19, 20 | `V2-TYPE-INTERFACE-ordered-defaults`, `V2-TYPE-INTERFACE-equatable-tuple`, `V2-TYPE-CONVERT-*`, `V2-RUNTIME-checked` | `@type.redundantConversion`, `@type.ambiguousDestination`, `@type.unsatisfiedBound` | `@stdlibManifest.v2`, `@value.v2` |
| `@std.bool` | 14 / 20 | `V2-TYPE-CONTROL-match-bool`, `V2-TYPE-NAMES-bool-constant-pattern`, `V2-TYPE-INTERFACE-bool-eager` | `@type.mismatch` | `@value.v2` |
| `@std.option` | 14 / 17, 20 | `V2-TYPE-CONTROL-try-option`, `V2-TYPE-CONTROL-option-not-fallible`, `V2-TYPE-INTERFACE-iter-str-option` | `@type.invalidTry` | `@value.v2` |
| `@std.result` | 14 / 17 | `V2-TYPE-CONTROL-try-result`, `V2-TYPE-CONTROL-unhandled-fallible`, `V2-TYPE-INTERFACE-iter-result-none` | `@type.unhandledFallible`, `@type.invalidTry` | `@value.v2` |
| `@std.iter` (`Iter`, the four adapters) | 14 / 19, 20 | `V2-TYPE-INTERFACE-iter-*` | `@type.unsatisfiedBound` | `@value.v2` |
| `@std.builtin` (numbers, `Char`, `List`, `Dict`) | 14 / 16, 20 | `V2-RUNTIME-saturating`, `V2-RUNTIME-checked`, `V2-RUNTIME-float-ops`, `V2-RUNTIME-float-nan-observed`, `V2-TYPE-INTERFACE-char`, `V2-TYPE-INTERFACE-char-classifiers`, `V2-TYPE-INTERFACE-float-not-ordered`, `V2-TYPE-INTERFACE-dict-entries`, `V2-SRC-CALLS-lookup-list`, `V2-SRC-CALLS-lookup-dict` | `@type.unsatisfiedBound`, `@type.invalidDictKey` | `@value.v2` |
| `@std.str` | 14 (role) / 20 | `V2-TYPE-INTERFACE-str-*`, `V2-TYPE-CONVERT-parse-integer`, `V2-TYPE-CONVERT-render-integer`, `V2-TYPE-CONVERT-float-text`, `V2-TYPE-CONVERT-float-parse` | none | `@value.v2` |
| `@std.bytes` | 14 (role) / 20 | `V2-TYPE-INTERFACE-bytes-members`, `V2-TYPE-INTERFACE-str-utf8` | none | `@value.v2` |
| `@std.assert` | 23 | `V2-PROJECT-test-passes`, `V2-PROJECT-test-fails`, `V2-PROJECT-assert-outside-tests` | `@module.assertionOutsideTests`, `@module.missingRequiredImport` | `@testRun.v2` |
| `@std.test` | M2 21 | `V2-GRANT-test-reads-note`, `V2-GRANT-test-directory-*`, `V2-GRANT-test-default-world`, `V2-GRANT-test-worlds-isolated` | `@effect.outsideCeiling`, `@name.unknownSymbol` | `@testRun.v2`, `@hostWorld.v2` |
| `@std.process` | M2 18 / M2 25 | `V2-TYPE-INTERFACE-exit-code`, `V2-TYPE-INTERFACE-exit-code-width`, `V2-PROJECT-entry-result-not-exit-code` | `@type.argumentMismatch`, `@project.invalidEntrySignature` | `@types.v2` |
| `@std.policy` | M2 18 / M2 22 | `V2-TYPE-INTERFACE-std-policy-types`, `V2-TYPE-INTERFACE-scope-error-*`, `V2-TYPE-INTERFACE-grant-limits*`, `V2-GRANT-limit-*`, `V2-GRANT-restrict-*` | `@name.unknownSymbol`, `@type.argumentMismatch` | `@types.v2`, `@testRun.v2` |
| `@std.io`, `@std.fs`, `@std.env`, `@std.time`, `@std.random` | M2 19 / M2 21, 22 | `V2-EFFECT-std-*`, `V2-TYPE-INTERFACE-std-error-*`, `V2-TYPE-INTERFACE-std-fs-policy-types`, `V2-TYPE-INTERFACE-fs-policy-missing-field`, `V2-TYPE-INTERFACE-relative-path-*`, `V2-RUNTIME-relative-path-names`, `V2-EFFECT-impl-host-member-*`, `V2-GRANT-narrowing-types`, `V2-GRANT-impl-*`, `V2-GRANT-restrict-on-stream`, `V2-GRANT-sub-result-is-fallible`, `V2-SRC-DECL-host-outside-std`; the host test `ATK-stdlib-host-signature` | `@effect.outsideCeiling`, `@type.invalidTry`, `@type.unhandledFallible`, `@pattern.nonExhaustive`, `@pattern.refutableBinding`, `@type.missingAbstractMember`, `@external.signatureMismatch`, `@external.ownerMismatch`, `@external.unknownSymbol` | `@types.v2`, `@stdlibManifest.v2` |

## Runtime and tooling forms

| Form | Step | Cases | Diagnostics | Schema |
| --- | --- | --- | --- | --- |
| Evaluation order | 13 / 15, 16 | `V2-SRC-CALLS-order-observed`, `V2-SRC-CALLS-order`, `V2-SRC-CALLS-evaluation-order` | none | `@value.v2` |
| Module-value initialization | 13 / 15, 23 | `V2-TYPE-CONTROL-module-value`, `V2-TYPE-CONTROL-initializer-cycle`, `V2-PROJECT-test-fresh-state` | `@type.initializerCycle` | `@value.v2` |
| Callable contract execution | 13 / 21 | `V2-CONTRACT-requires-else-*`, `V2-CONTRACT-ensures-else*` | none | `@value.v2` |
| Generic instantiation | 13 / 16, 19 | `V2-TYPE-GENERIC-pair`, `V2-TYPE-INTERFACE-generic-twice` | none | `@value.v2` |
| Tail calls | 13 / 15, 18 | `V2-RUNTIME-tail-loop`, `V2-RUNTIME-tail-through-value`, `V2-RUNTIME-tail-through-closure` | none | `@value.v2` |
| Activations and memory | 13 / 15 | `V2-RUNTIME-non-tail-depth`, `V2-RUNTIME-memory-exhausted`, `V2-PROJECT-test-exhaustion-isolated` | `@runtime.memoryExhausted` | `@testRun.v2` |
| Compiler intrinsic registry; integer, float, character, sequence, and dictionary operations | 12, 13 / 20 | `V2-RUNTIME-saturating`, `V2-RUNTIME-checked`, `V2-RUNTIME-float-ops`, `V2-TYPE-INTERFACE-str-members`, `V2-TYPE-INTERFACE-dict-entries`; host tests of step 15 for `@runtime.invalidCheckedProgram`, which no checked program reaches: `evaluation::reading_a_module_value_during_its_evaluation_traps`, `intrinsics::an_assertion_in_a_run_or_an_evaluation_is_an_invalid_checked_program` | `@runtime.invalidCheckedProgram` | `@value.v2` |
| Canonical value encoding | 12 / 13 | every `interpret` case; `V2-PROJECT-test-unobservable` | `@tool.unsupportedValue` | `@value.v2`, `@type.v2` |
| Diagnostic documents, ordering, and the registry | 02 | host tests of step 02 | every row of the registry | `urn:vibra:schema:v2:diagnostic` |
| Conformance manifest, rules, and profiles | 02 | host tests of step 02 | none | `case.toml`, `conformance/rules.tsv` |
| Command line: grammar, envelope, `help` | 24 | host tests of step 26 | `@tool.unavailable` | `urn:vibra:schema:v2:commandResult` |
| Command `fmt` | 25 | `V2-TOOL-format-*` | `@module.pathEscape`, `@module.ioError` | `urn:vibra:schema:v2:commandResult` |
| Command `check` | 25 | `V2-PROJECT-workspace-check-library`, `V2-PROJECT-entry-minimal` (a binary target is checked, M2 step 25); host tests of step 27 | `@project.notFound`, `@tool.unavailable` | `urn:vibra:schema:v2:commandResult`, `@types.v2` |
| Command `test` | 26 | host tests of step 28 over the `V2-PROJECT-test-*` projects | `@tool.unavailable`, `@tool.unsupportedValue`, `@runtime.memoryExhausted` | `urn:vibra:schema:v2:commandResult`, `@testRun.v2` |
| `proc`, plans, `await`, effect rows, ceilings | M2 03, 06 / M2 05, 07, 08, 09, 10 | `V2-EFFECT-*` of those guides, `V2-RUNTIME-plan-*`, `V2-RUNTIME-return-await-tail`, `V2-RUNTIME-await-unbounded`, `V2-RUNTIME-model-impl-*`; the host tests `ATK-ir-*`, `ATK-interp-await-in-pure-frame` | `@effect.invalidAwait`, `@effect.invalidReference`, `@effect.duplicateRoot`, `@effect.outsideCeiling`, `@contract.unusedEffect`, `@type.suspiciousRow`, `@runtime.invalidCheckedProgram` | `@types.v2`, `@testRun.v2` |
| Grants, policies, bindings, startup, the entry outcome | M2 14, 15, 20 / M2 22, 26, 28, 29 | `V2-GRANT-*` of those guides, `V2-RUNTIME-run-*`; the host tests `ATK-forged-token`, `ATK-foreign-grant`, `ATK-stale-grant`, `ATK-narrow-*`, `ATK-counter-*`, `ATK-startup-failure-not-none`, `ATK-admit-entry-row-outside-ceiling`, `ATK-admit-startup-read-outside-ceiling`, `ATK-admit-leaf-interface-mismatch`, `ATK-released-grant`, `ATK-released-derived-grant`, `ATK-stale-derived-grant`, `ATK-acquire-then-fail-leaks-nothing`, `ATK-startup-read-malformed-reply`, `ATK-release-on-trap` | `@grant.invalidBinding`, `@grant.bindingCycle`, `@grant.invalidPolicy`, `@grant.policyTooComplex`, `@grant.requiredUnavailable`, `@grant.acquisitionFailed`, `@runtime.memoryExhausted` | `@project.v2`, `@auditTrace.v2`, `urn:vibra:schema:v2:commandResult` |
| Host registry of major 2 | M2 02 / M2 19, 20 | host tests of M2 step 02; `V2-EFFECT-std-each-interface`; `ATK-stdlib-host-signature`, `ATK-encode-grant` | `@external.unknownSymbol`, `@external.signatureMismatch`, `@external.ownerMismatch`, `@runtime.invalidHostValue` | the registry listing `host-2.0.txt` |
| Host world | M2 16 / M2 21, 29 | host tests of M2 step 16; `V2-GRANT-test-default-world`, `V2-RUNTIME-run-fresh-world`, `V2-RUNTIME-run-stdin`; `ATK-driver-error-not-fault`, `ATK-no-redispatch-on-error` | `@data.invalidShape`, `@data.invalidValue` | `@hostWorld.v2` |
| Audit trace | M2 17 / M2 21, 29 | host tests of M2 step 17; `V2-RUNTIME-trace-*`, `V2-RUNTIME-invocation-gaps`, `V2-RUNTIME-root-ordinals`, `V2-RUNTIME-await-twice-two-events`; `ATK-trace-decode-grants-nothing`, `ATK-trace-uncommitted-no-event`, `ATK-trace-commit-once` | none | `@auditTrace.v2` |
| Real drivers and the file scope on Windows | M2 13, 30, 31 / M2 33 | the host tests `ATK-fs-*`, `ATK-run-*`, `ATK-driver-absent-at-admission`, `ATK-no-process-exit` | `@grant.acquisitionFailed`, `@tool.unavailable` | `@auditTrace.v2` |
| Command `run` | M2 32 / M2 29 | host tests of M2 step 32 over the `V2-RUNTIME-run-*` projects; `V2-GRANT-release-optional-absent` | `@grant.requiredUnavailable`, `@grant.acquisitionFailed`, `@runtime.memoryExhausted`, `@tool.unavailable` | `urn:vibra:schema:v2:commandResult` |
| The run observation of a `workspaceRun` case | M2 29 | the `V2-RUNTIME-run-*` cases of M2 step 29 | none | `@targetRun.v2` |
| The toolchain record of the workspace revision | M2 21 | the host tests "the toolchain record" and "the revision follows the library" of M2 step 21 | none | `@toolchain.v2` |
| A case names the profile of its operation | M2 01 | the host tests "manifest: the profile of the operation", "manifest: another profile", and "manifest: a profile with no operation of its own" of M2 step 01 | none | `case.toml` |
| The JSON spelling of a code | M2 32 | the host test "observation error code in JSON" of M2 step 32 | `@tool.unsupportedValue` | `urn:vibra:schema:v2:commandResult` |
| Case operations of each conformance profile; the `help` inventory derived from them | M2 32 | the host tests "inventory" and "inventory derived from the profiles" of M2 step 32 | none | `urn:vibra:schema:v2:commandResult` |
| Command `eval` | M3 15 | `V2-TOOL-eval-*`; the host test `ATK-eval-no-host-context` | `@contract.refuted`, `@contract.unproved`, `@tool.limitExceeded`, `@tool.unsupportedValue`, `@runtime.memoryExhausted` | the `eval` payload of `urn:vibra:schema:v2:commandResult` |
| The atom's string and parenthesised-value parts, the one canonical value carried through the checker, the word-only validators | M3 03 | `V2-TOOL-atom-*`, `V2-PROJECT-target-name-string-part-invalid` | `@syntax.invalidName`, `@syntax.invalidForm`, `@module.unknownPath`, `@type.notApplicable`, `@data.invalidValue` | the atom of chapters 01 and 04 |
| The test selector as an atom | M3 04 | `V2-TOOL-selector-atom-*` | none | the `test` payload's `name`; `@testRun.v2` |
| `project` commands | no owner; see the findings | | | |
| The specification batch applied to chapters 01 to 05 and 07, with the three new registry codes, the atom's parts, and the new surface lines | M3 01 | the host tests `diagnostic_registry::*`, `inventory::the_inventory_has_one_row_per_line_of_the_command_surface`, `spec_examples::*` of M3 step 01 | `@project.staleApproval`, `@project.busy`, `@tool.invalidPlan` | the chapters |
| Command `query`: subjects, the slot subjects, the code subject, the `@workspace` subject | M3 09 | `V2-TOOL-query-revision-named`, `V2-TOOL-query-entity-*`, `V2-TOOL-query-slot-*`, `V2-TOOL-query-code-*`, `V2-TOOL-query-position-compact`, `V2-TOOL-query-position-not-a-module`, `V2-TOOL-query-position-dependency`, `V2-TOOL-query-include-*`, `V2-TOOL-query-nesting-limit`, `V2-TOOL-query-capture-fault`; the host test `ATK-engine-reads-enumerated` | `@tool.limitExceeded` | `urn:vibra:schema:v2:query` |
| The structural position record | M3 10 | `V2-TOOL-query-position-*` of M3 step 10 | none | `sourcePositionQuery` v2, in `urn:vibra:schema:v2:query` |
| The semantic envelope and entity metadata, with a status per field | M3 12 / M3 16 | `V2-TOOL-query-type-*`, `V2-TOOL-query-context-*`, `V2-TOOL-query-role-by-slot`, `V2-TOOL-query-discard`, `V2-TOOL-query-local-identity`, `V2-TOOL-query-application-*`, `V2-TOOL-query-pattern-fact`, `V2-TOOL-query-obligations`, `V2-TOOL-query-entity-*`, `V2-TOOL-query-semantic-beside-broken-module`, `V2-TOOL-query-recovered-fact`, `V2-TOOL-query-mixed-status-node`, `V2-TOOL-query-unavailable-in-trivia`, `V2-TOOL-query-open-type`, `V2-TOOL-query-declared-not-expanded`; the host tests of M3 step 12 | none | `workspacePositionQuery` v2, in `urn:vibra:schema:v2:query` |
| The checked edges of the checker's choices | M3 12 | the host tests "checked edge: selected implementation", "checked edge: default member", "checked edge: conformance", "no edge for a direct call", "no edge after a failed selection" of M3 step 12 | none | none; the edges feed the witness graph |
| The effects projection and `effectWitnesses` | M3 21 | `V2-TOOL-query-effects-*`, `V2-TOOL-query-rejected-body-no-rows`; the host test `ATK-query-authority-is-data` | none | the `effects` member and `effectWitnesses` expansion of `urn:vibra:schema:v2:query` |
| The expansions `references`, `members`, `calls`, `applications`, `declarations` | M3 29 | `V2-TOOL-query-expand-*`, `V2-TOOL-query-calls-*`, `V2-TOOL-query-applications-*`; the host test `query_expansions::an_expansion_past_the_bound_is_the_exhausted_envelope` | `@tool.limitExceeded` | the `expansions` member of `urn:vibra:schema:v2:query` |
| The index | M3 33 | `V2-TOOL-index-*`; the host test `query_index::an_index_past_the_bound_is_the_exhausted_envelope` | `@tool.limitExceeded` | `@index.v2`, `urn:vibra:schema:v2:index` |
| Canonical source text, and the one derivation of an `impl` block's anchor | M3 07 | the host tests of M3 step 07, `ATK-impl-anchor-two-singleton-targets`, `ATK-impl-anchor-comment-same`, `ATK-impl-anchor-one-derivation` | none | none; the text is hashed |
| Claim identity | M3 08 | `V2-TOOL-claim-*`, `V2-TOOL-revision-crlf-differs`; the host tests `ATK-identity-crlf-same-claim`, `ATK-identity-path-independent`, `ATK-claim-record-is-schema-typed` | none | `@claim.v2` |
| Witness identity | M3 13 | `V2-TOOL-witness-*`; the host tests `ATK-witness-vector-framing`, `ATK-witness-no-self-dependency`, `ATK-witness-deep-chain` | none | `@witness.v2` |
| Approvals, the pinned set by source kind, the state every envelope carries, the pin, test-run admission, the voiding report | M3 14 | `V2-GRANT-approval-*`, `V2-RUNTIME-run-stale-approval-*`; the host tests `ATK-approval-*`, `ATK-pin-*`, `ATK-run-pin-admits-snapshot`, `ATK-test-selection-*`, `ATK-test-selected-run-admitted`, `ATK-test-whole-suite-admitted` | `@grant.invalidBinding`, `@project.staleApproval`, `@data.invalidShape`, `@data.invalidValue`, `@project.ioError`, `@module.caseCollision` | `@approval.v2`; the `approvals` field of `urn:vibra:schema:v2:commandResult` and of the `test` payload |
| Command `approve`, the presentation of authority | M3 18 | the host tests `ATK-approve-*` of M3 step 18; `V2-TOOL-approve-not-a-target` | `@tool.unavailable` | the `approve` payload of `urn:vibra:schema:v2:commandResult` |
| Command `approve --write` | M3 20 | the host tests `ATK-approve-write-*` | `@project.staleApproval`, `@grant.invalidBinding`, `@tool.actionDenied`, `@project.busy`, `@project.ioError`, `@tool.limitExceeded` | `@approval.v2` on disk |
| The publish primitive of the scoped adapter on Windows | M3 05 | the host tests `ATK-publish-*` of M3 step 05 | none; `ScopeError` | none |
| The scoped adapter on Linux and macOS | M3 06 | the host tests `ATK-posix-*` of M3 step 06; M2's `ATK-fs-*` and `ATK-run-*` on Linux and macOS | none; `ScopeError` | none |
| Edit plans | M3 11 | the host tests of M3 step 11 (`V2-TOOL-edit-plan-*`, `ATK-edit-plan-overlap-refused`) | `@tool.invalidPlan` | `urn:vibra:schema:v2:editPlan` |
| Commands `edit replace`, `edit insert`, `edit remove`, `edit plan`; the slots; the report | M3 17 | `V2-TOOL-edit-*` of M3 step 17; the host tests `ATK-edit-slot-*`, `ATK-edit-report-recomputed` | `@tool.invalidPlan`, `@name.redeclaration`, `@module.unknownPath`, `@syntax.unmatchedDelimiter`, `@type.mismatch`, `@contract.unusedEffect`, `@effect.outsideCeiling`, `@data.invalidValue` | `urn:vibra:schema:v2:editPlan` |
| Applying a plan: the publisher, `--write`, `--expect-revision`, the pin, the coordination file and its locks over the whole package set, the write path under one hold, the observation replay, the true result, confinement | M3 19 | the host tests `ATK-edit-apply-*`, `ATK-coordination-*`, `ATK-publish-failure-injected`, `ATK-publish-preflight-refused`, `ATK-fmt-write-*`, `ATK-edit-writers-enumerated`, `ATK-read-only-tree-unchanged`, `ATK-output-bound-applied-edit` | `@tool.stalePlan`, `@tool.actionDenied` (Q10), `@project.busy` (Q56), `@project.staleApproval` (under a pin), `@module.ioError`, `@project.ioError` | the `edit` payload with `documents[].written` and the `fmt` payload's `voids` |
| Command `edit rename` | M3 30 | `V2-TOOL-edit-rename-*`; the host tests `ATK-edit-rename-*` | `@name.redeclaration`, `@name.privateAccess`, `@style.casing`, `@tool.invalidPlan`, `@tool.actionDenied` (under a pin) | `urn:vibra:schema:v2:editPlan` |
| Command `edit imports` | M3 31 | `V2-TOOL-edit-imports-*`; the host tests `ATK-edit-imports-apply`, `ATK-edit-imports-pinned-denied` | `@tool.actionDenied` (under a pin) | `urn:vibra:schema:v2:editPlan` |
| Command `edit fix`, fix capabilities and the `fixes` of a diagnostic | M3 32 | `V2-TOOL-fix-capability-*`, `V2-TOOL-edit-fix-*`; the host tests `ATK-edit-fix-apply`, `ATK-edit-fix-pinned-denied`, `ATK-edit-fix-stale-fix-revision` | `@effect.duplicateRoot` and `@module.missingRequiredImport` (fix capability `@safe`), `@tool.actionDenied` (under a pin), `@tool.stalePlan` | `urn:vibra:schema:v2:editPlan`, `urn:vibra:schema:v2:diagnostic` (`fixes`) |
| Command `lint` | M3 34 | `V2-TOOL-lint-*`; the host tests `ATK-lint-write`, `ATK-lint-write-several`, `ATK-lint-write-pinned-denied` | `@tool.actionDenied` (under a pin) | the `lint` payload of `urn:vibra:schema:v2:commandResult` |
| The test work limit, the test entry's limit, and the structured test result | M3 22 | `V2-PROJECT-test-reductions-*`, `V2-PROJECT-test-exhausted-after-failed`, `V2-PROJECT-test-world-operations-charged`; the host tests of M3 step 22 | `@tool.limitExceeded`, `@runtime.memoryExhausted` | the `test` payload, `@testRun.v2` |
| The output bound of every command and the exhausted envelope, the VIBON projection over the tool's JSON domain, the reserved unit name `workspace`, and the layout read from the captured files | M3 02 | the host tests `ATK-output-bound-oversized-scalar`, `ATK-output-bound-oversized-item`, `ATK-projection-reordered-keys`, `ATK-projection-boundary-numbers`, `ATK-projection-empty-object`, `ATK-projection-out-of-domain-refused`, `query_expansions::an_expansion_past_the_bound_is_the_exhausted_envelope`, `query_index::an_index_past_the_bound_is_the_exhausted_envelope`; `V2-PROJECT-reserved-unit-workspace`, `V2-PROJECT-unit-named-workspaces-admitted`, `V2-PROJECT-empty-directory-no-collision` | `@tool.limitExceeded`, `@project.reservedUnitName`, `@module.fileDirectoryCollision` | `urn:vibra:schema:v2:commandResult` |
| Command `reference`: the grammar, diagnostics, commands, and schemas documents, the card, the checked examples | M3 35 / M3 36 | the host tests `ATK-reference-readme-kinds`, `ATK-reference-example-verdicts`, `ATK-reference-card-lists-from-data` | none | the `reference` payload of `urn:vibra:schema:v2:commandResult` |
| The `query`, `eval`, and `edit` case operations and their manifest keys | M3 02 / M3 09, 15, 17 | the host tests "manifest keys", "manifest: wrong profile", "handlers unavailable" of M3 step 02 | none | `case.toml` |
| The repair scenario | M3 39 / M3 40, 41, 42, 43 | the host tests `ATK-repair-wrapper-refuses-other-commands`, `ATK-repair-wrapper-admits-every-operation`, `ATK-repair-control-unrelated-edit`, `ATK-repair-wrapper-pins-approval`, `ATK-repair-wrapper-supplies-revision`, `ATK-repair-seed-sealed` | none | `docs/roadmap/v0.0.2/m3/repair/` |
| MCP server | not in this release | | | |
| The native slice as cases: a guard with a consequence, a discharged bare guard, a plan built once and awaited twice, a tail `await`, one scoped read through a bound grant, required and optional startup acquisition, an `ExitCode` result | M4 06 / M4 11, 19, 24, 25 | `V2-RUNTIME-slice-reads-twice`, `V2-RUNTIME-slice-tail-await`, `V2-RUNTIME-slice-guard-refuses`, `V2-RUNTIME-slice-exit-guard-replaces`, `V2-RUNTIME-slice-file-missing`, `V2-RUNTIME-slice-invalid-path`, `V2-RUNTIME-slice-required-refused`, `V2-RUNTIME-slice-optional-absent`, `V2-RUNTIME-slice-limit-exact`; the host test `ATK-slice-computed-fields` | none of its own; the codes of `run` | `@targetRun.v2` |
| The one launch sequence and the one writer of the run observation | M4 03 / M4 23 | the host tests `ATK-launch-sequence-single`, `ATK-observation-single-writer`, `ATK-native-release-every-ending`, `ATK-native-admission-before-startup` | none; the codes of M2's startup, unchanged | `@targetRun.v2`, unchanged |
| The execution IR on the vocabulary of `vibra-ir`; each kind with its verification rule, its stepper arm, its generated code, and its routine | M4 02 / M4 05, 12, 14, 15, 16, 17, 20, 21, 22 | the host tests `ATK-native-trap-codes-closed`, `ATK-native-verify-intrinsic`, `ATK-native-verify-grant`, `ATK-native-verify-plan`, `ATK-native-verify-host`, `ATK-native-routine-table`, `ATK-native-imports-closed`, `ATK-native-instruction-parts` | `@runtime.invalidCheckedProgram`, `@runtime.invalidHostValue` | none |
| The lowering of the slice, its closed refusal list, guards as blocks | M4 11 / M4 19, 24, 25 | the host tests `ATK-native-form-list-closed`, `ATK-native-refused-before-lowering`, `ATK-native-lower-iterative`, `ATK-native-guard-no-trap`, `ATK-native-bare-guard-no-code`, `ATK-native-exit-guard-once` | none; a refusal is a value until M4 step 26 names it | none |
| Plans, `await`, and invocation ordinals on the native runtime | M4 17 / M4 20, 24 | the host tests `ATK-native-plan-build-inert`, `ATK-native-plan-immutable`, `ATK-native-tail-await-parent`, `ATK-native-entry-ordinal-given` | `@runtime.invalidCheckedProgram` | none |
| The sealed grant and the Host transfer through the one broker | M4 15 / M4 07, 16, 21, 22 | the host tests `ATK-native-grant-forged`, `ATK-native-grant-stale`, `ATK-native-commit-after-advance`, `ATK-native-reply-too-large-no-event`, `ATK-native-authority-single-path` | `@runtime.invalidHostValue`, `@runtime.memoryExhausted` | none |
| The launch record, the descriptor, and admission | M4 13 / M4 18, 23 | the host tests `ATK-native-recipe-roundtrip`, `ATK-native-launch-record-tampered`, `ATK-native-admission-table` | `@tool.incompatibleArtifact` | none published; the launch record is private to one toolchain version |
| The launcher, its two profiles, and the exit statuses | M4 23 / M4 27 | the host tests `ATK-native-exit-status-table`, `ATK-native-bridge-no-ambient`, `ATK-native-profile-separate`, `ATK-native-origin-record`, `ATK-native-exit-status-linked`, `ATK-native-system-ignores-environment` | `@tool.incompatibleArtifact`, `@tool.unavailable` for a provider the profile's driver lacks, `@runtime.memoryExhausted` | `@targetRun.v2` on the harness profile |
| The portable semantic inputs | M4 08 / M4 26 | the host tests `ATK-build-identity-path-independent`, `ATK-build-identity-platform-independent`, `ATK-build-identity-moves-with-source`, `ATK-native-symbols-equal` | none | `@buildIdentity.v2`, formed and not stored |
| The build pipeline, the object, and Windows linking | M4 26 / M4 23, 27 | the host tests `ATK-native-object-deterministic`, `ATK-native-not-run-reason` | `@tool.unsupportedTarget`, `@tool.missingLinkTool`, `@tool.linkFailed`, `@tool.buildFileFailed`, `@tool.unavailable` | none |
| Differential execution over three executors and two quotas | M4 04 / M4 30, 31, 32 | the host tests `ATK-differential-first-difference`, `ATK-differential-no-regeneration`, `ATK-stepper-quota-invariance`, `ATK-native-quota-invariance`, `ATK-native-trap-origin`, `ATK-native-submit-once-quota-one`, `ATK-native-yield-every-checkpoint`, `ATK-native-exhaustion-kind` | none | none; the documents compared are `@targetRun.v2` |
| The parity inventory and the gap inventory | M4 04 / M4 31, 33 | the host tests `ATK-parity-inventory-complete`, `ATK-parity-matched-must-match`, `ATK-native-gaps-complete` | none | `conformance/native-parity.tsv`, `conformance/native-gaps.tsv` |

## Diagnostic codes

Every row of the registry, with the steps whose guides cite it. A code that
M1 cites keeps its M1 steps; a code first produced in M2 names its M2 steps.
A code with no step belongs to the milestone named.

| Code | Owner |
| --- | --- |
| `@syntax.unmatchedDelimiter` | steps 05, 06, 07, 08, 09, 27, 28; M3 step 17 |
| `@syntax.missingSeparator` | steps 05 |
| `@syntax.invalidCharacterLiteral` | steps 05 |
| `@syntax.invalidStringLiteral` | steps 05 |
| `@syntax.invalidNumericLiteral` | steps 05 |
| `@syntax.invalidName` | steps 05 |
| `@syntax.invalidForm` | steps 05, 06, 07, 08, 09, 30 |
| `@syntax.misplacedBinding` | steps 08 |
| `@syntax.duplicateSection` | steps 06, 07, 09 |
| `@syntax.invalidEncoding` | steps 05 |
| `@syntax.invalidSection` | steps 06, 07, 09 |
| `@name.unknownSymbol` | steps 12, 13, 20, 21, 27 |
| `@name.wrongEntityKind` | steps 12, 21 |
| `@name.privateAccess` | steps 12, 18; M3 step 30 |
| `@name.inaccessibleRepresentation` | steps 18, 22 |
| `@name.redeclaration` | steps 12, 13, 21, 25; M3 steps 17, 30 |
| `@name.memberCollision` | steps 12, 18, 21 |
| `@name.genericRedeclaration` | steps 12, 21 |
| `@name.reservedLabel` | steps 06, 07, 08, 09 |
| `@name.reservedDeclaration` | steps 06, 07, 08, 09, 12, 13 |
| `@name.reservedValueSpelling` | steps 12 |
| `@module.fileDirectoryCollision` | steps 11 |
| `@module.sourceIdCollision` | steps 11 |
| `@module.caseCollision` | steps 11; M3 step 14 |
| `@module.testOutsideTests` | steps 25 |
| `@module.assertionOutsideTests` | steps 25 |
| `@module.unknownPath` | steps 12; M3 step 17 |
| `@module.missingRequiredImport` | steps 25; fix capability `@safe` from M3 step 32 |
| `@module.importCycle` | steps 12 |
| `@module.invalidSegment` | steps 11 |
| `@module.pathEscape` | steps 11, 27 |
| `@module.ioError` | steps 11, 27; M3 step 19 |
| `@type.argumentMismatch` | steps 08, 17, 18, 19, 20, 21 |
| `@type.typeArgumentMismatch` | steps 18, 21 |
| `@type.redundantImplementation` | steps 21 |
| `@type.defaultOverride` | steps 21 |
| `@type.missingAbstractMember` | steps 21 |
| `@type.notApplicable` | steps 17, 18 |
| `@type.unknownRecordField` | steps 13, 18 |
| `@type.numericOutOfRange` | steps 17 |
| `@type.notConstant` | steps 20 |
| `@type.initializerCycle` | steps 17 |
| `@type.undispatchableContractMember` | steps 21 |
| `@type.unsupportedSelfPosition` | steps 21 |
| `@type.overlappingImplementation` | steps 21 |
| `@type.ambiguousImplementation` | steps 21 |
| `@type.unsatisfiedBound` | steps 18, 21, 22 |
| `@type.ambiguousDestination` | steps 21 |
| `@type.redundantConversion` | steps 21 |
| `@type.mismatch` | steps 17, 18, 19, 20, 21, 23, 27, 28 |
| `@type.ambiguousInference` | steps 17, 18, 20, 21 |
| `@type.infiniteSize` | steps 18 |
| `@type.depthExceeded` | steps 18 |
| `@type.expandingInstantiation` | steps 18, 21 |
| `@type.invalidDictKey` | steps 18, 21 |
| `@type.invalidTry` | steps 19, 25 |
| `@type.unhandledFallible` | steps 19 |
| `@type.invalidReturn` | steps 17, 25 |
| `@type.missingReturn` | steps 09, 17, 19, 21 |
| `@type.invalidInvariant` | steps 23 |
| `@type.suspiciousRow` | M2 step 10 |
| `@type.unreachableCode` | steps 17 |
| `@pattern.refutableBinding` | steps 19, 23 |
| `@pattern.irrefutableLetElse` | steps 19 |
| `@pattern.nonExhaustive` | steps 17, 19 |
| `@pattern.unreachableArm` | steps 17, 19 |
| `@pattern.unsupportedCoverage` | steps 19 |
| `@pattern.invalidConstant` | steps 19 |
| `@effect.outsideCeiling` | M2 steps 09, 10, 19, 21, 25, 26 |
| `@effect.invalidReference` | M2 steps 08, 10, 25 |
| `@effect.duplicateRoot` | M2 steps 08, 10, 25; fix capability `@safe` from M3 step 32 |
| `@effect.invalidAwait` | steps 19 |
| `@external.unknownSymbol` | steps 16 |
| `@external.ownerMismatch` | steps 16 |
| `@external.signatureMismatch` | steps 16 |
| `@data.invalidExtension` | steps 05 |
| `@data.invalidShape` | steps 11; M3 step 14 |
| `@data.invalidValue` | steps 11, 29; M3 steps 14, 17, 19 |
| `@data.duplicateField` | steps 05, 11 |
| `@data.duplicateKey` | steps 05, 11 |
| `@project.staleLock` | not in this release |
| `@project.staleApproval` | M3 steps 01, 14, 18, 20 (Q9) |
| `@project.busy` | M3 steps 01, 19, 20 (Q56) |
| `@project.dependencyCycle` | M2 step 27 |
| `@project.entryOutsideTarget` | M2 step 25 |
| `@project.invalidEntrySignature` | M2 step 25 |
| `@project.reservedUnitName` | steps 11 |
| `@project.duplicateName` | steps 10 |
| `@project.overlappingTargetRoots` | steps 11 |
| `@project.notFound` | steps 11, 27 |
| `@project.invalidTargetRoot` | steps 11 |
| `@project.ioError` | steps 11; M3 steps 14, 19, 20 |
| `@runtime.invalidHostValue` | M2 step 20; M4 steps 05, 15, 21 |
| `@runtime.invalidCheckedProgram` | steps 14, 15, 16, 29; M4 steps 05, 12, 17 |
| `@runtime.memoryExhausted` | steps 15, 17, 28, 31; M3 steps 15, 22; M4 steps 21, 23, 32 |
| `@style.casing` | steps 02, 12; M3 step 30 |
| `@contract.unusedEffect` | M2 steps 09, 10, 25, 26 |
| `@contract.unproved` | steps 23, 24, 31; M3 step 15 |
| `@contract.refuted` | steps 24, 31; M3 step 15 |
| `@contract.unsupportedPredicate` | steps 23, 24 |
| `@contract.obligationLost` | steps 20, 23, 24 |
| `@contract.invalidPredicate` | steps 23 |
| `@contract.invalidConsequence` | steps 23 |
| `@grant.invalidBinding` | M2 step 26; M3 steps 14, 20 |
| `@grant.bindingCycle` | M2 step 26 |
| `@grant.requiredUnavailable` | M2 steps 28, 29, 32 |
| `@grant.acquisitionFailed` | M2 steps 17, 28 |
| `@grant.invalidPolicy` | M2 step 26 |
| `@grant.policyTooComplex` | M2 step 26 |
| `@tool.unavailable` | steps 05, 06, 07, 08, 09, 17, 25, 26, 27, 28, 29; M3 step 18; M4 step 26 |
| `@tool.stalePlan` | M3 steps 19, 20 |
| `@tool.actionDenied` | M3 steps 19, 30, 31, 32, 34 (Q10) |
| `@tool.invalidPlan` | M3 steps 01, 11, 17, 30 (Q42) |
| `@tool.limitExceeded` | steps 23, 24; M3 steps 02, 09, 15, 22, 29, 33 |
| `@tool.unsupportedValue` | steps 15, 25, 28; M3 step 15 |
| `@tool.unsupportedTarget` | M4 step 26 |
| `@tool.missingLinkTool` | M4 steps 26, 27 |
| `@tool.linkFailed` | M4 step 26 |
| `@tool.buildFileFailed` | M4 step 26 |
| `@tool.incompatibleArtifact` | M4 steps 18, 23, 27 |
