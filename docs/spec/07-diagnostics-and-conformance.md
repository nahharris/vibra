# Vibra diagnostics and conformance

Status: normative target
Implementation status: this chapter defines the diagnostics and the evidence
a release needs. See the [v0.0.3 milestones](../roadmap/v0.0.3/README.md)
for the measured scope of each suite.

## M4 grammar observations

A prefix application covers its parentheses, with a distinct head before
its positional and labelled operands. A typed closer belongs to its opener.
A missing separator has a zero-width span at the second token. Report
the later occurrence of a duplicate clause or argument. Preserve the
innermost opener as the related location of a mismatched closer. An
anonymous constructor without context is `@type.ambiguousInference`.
For coverage, a guarded arm alone MUST NOT discharge a missing case.
Data comparisons MUST check exact canonical bytes separately from
decoded equality. Re-author affected expectations from the target
grammar. A successful parse of an obsolete spelling as a different tree
MUST NOT count as the intended observation.

## Diagnostics are a language surface

Every rejected construct has a structured diagnostic. A diagnostic code is a
stable atom `@<domain>.<condition>`, in camelCase like every other atom. A
code names a condition. It does not encode a severity or a number.

The registry below is the single authority. Every other mention of a code or
its level MUST agree with it.

| Code | Level |
| --- | --- |
| `@syntax.unmatchedDelimiter` | `@error` |
| `@syntax.missingSeparator` | `@error` |
| `@syntax.invalidCharacterLiteral` | `@error` |
| `@syntax.invalidStringLiteral` | `@error` |
| `@syntax.invalidNumericLiteral` | `@error` |
| `@syntax.invalidName` | `@error` |
| `@syntax.invalidForm` | `@error` |
| `@syntax.misplacedBinding` | `@error` |
| `@syntax.duplicateSection` | `@error` |
| `@syntax.invalidEncoding` | `@error` |
| `@syntax.invalidSection` | `@error` |
| `@name.unknownSymbol` | `@error` |
| `@name.wrongEntityKind` | `@error` |
| `@name.privateAccess` | `@error` |
| `@name.inaccessibleRepresentation` | `@error` |
| `@name.redeclaration` | `@error` |
| `@name.memberCollision` | `@error` |
| `@name.genericRedeclaration` | `@error` |
| `@name.reservedLabel` | `@error` |
| `@name.reservedDeclaration` | `@error` |
| `@name.reservedValueSpelling` | `@error` |
| `@module.fileDirectoryCollision` | `@error` |
| `@module.sourceIdCollision` | `@error` |
| `@module.caseCollision` | `@error` |
| `@module.testOutsideTests` | `@error` |
| `@module.assertionOutsideTests` | `@error` |
| `@module.unknownPath` | `@error` |
| `@module.missingRequiredImport` | `@error` |
| `@module.importCycle` | `@error` |
| `@module.invalidSegment` | `@error` |
| `@module.pathEscape` | `@error` |
| `@module.ioError` | `@error` |
| `@type.argumentMismatch` | `@error` |
| `@type.typeArgumentMismatch` | `@error` |
| `@type.redundantImplementation` | `@error` |
| `@type.defaultOverride` | `@error` |
| `@type.missingAbstractMember` | `@error` |
| `@type.notApplicable` | `@error` |
| `@type.unknownRecordField` | `@error` |
| `@type.numericOutOfRange` | `@error` |
| `@type.notConstant` | `@error` |
| `@type.initializerCycle` | `@error` |
| `@type.undispatchableContractMember` | `@error` |
| `@type.unsupportedSelfPosition` | `@error` |
| `@type.overlappingImplementation` | `@error` |
| `@type.ambiguousImplementation` | `@error` |
| `@type.unsatisfiedBound` | `@error` |
| `@type.ambiguousDestination` | `@error` |
| `@type.redundantConversion` | `@error` |
| `@type.mismatch` | `@error` |
| `@type.ambiguousInference` | `@error` |
| `@type.infiniteSize` | `@error` |
| `@type.depthExceeded` | `@error` |
| `@type.expandingInstantiation` | `@error` |
| `@type.invalidDictKey` | `@error` |
| `@type.invalidTry` | `@error` |
| `@type.unhandledFallible` | `@error` |
| `@type.invalidReturn` | `@error` |
| `@type.missingReturn` | `@error` |
| `@type.invalidInvariant` | `@error` |
| `@type.suspiciousRow` | `@warning` |
| `@type.unreachableCode` | `@error` |
| `@pattern.refutableBinding` | `@error` |
| `@pattern.irrefutableLetElse` | `@error` |
| `@pattern.nonExhaustive` | `@error` |
| `@pattern.unreachableArm` | `@error` |
| `@pattern.unsupportedCoverage` | `@error` |
| `@pattern.invalidConstant` | `@error` |
| `@effect.outsideCeiling` | `@error` |
| `@effect.invalidReference` | `@error` |
| `@effect.duplicateRoot` | `@error` |
| `@effect.invalidAwait` | `@error` |
| `@external.unknownSymbol` | `@error` |
| `@external.ownerMismatch` | `@error` |
| `@external.signatureMismatch` | `@error` |
| `@data.invalidExtension` | `@error` |
| `@data.invalidShape` | `@error` |
| `@data.invalidValue` | `@error` |
| `@data.duplicateField` | `@error` |
| `@data.duplicateKey` | `@error` |
| `@project.staleLock` | `@error` |
| `@project.staleApproval` | `@error` |
| `@project.busy` | `@error` |
| `@project.dependencyCycle` | `@error` |
| `@project.entryOutsideTarget` | `@error` |
| `@project.invalidEntrySignature` | `@error` |
| `@project.reservedUnitName` | `@error` |
| `@project.duplicateName` | `@error` |
| `@project.overlappingTargetRoots` | `@error` |
| `@project.notFound` | `@error` |
| `@project.invalidTargetRoot` | `@error` |
| `@project.ioError` | `@error` |
| `@runtime.invalidHostValue` | `@error` |
| `@runtime.invalidCheckedProgram` | `@error` |
| `@runtime.memoryExhausted` | `@error` |
| `@style.casing` | `@warning` |
| `@contract.unusedEffect` | `@warning` |
| `@contract.unproved` | `@error` |
| `@contract.refuted` | `@error` |
| `@contract.unsupportedPredicate` | `@error` |
| `@contract.obligationLost` | `@error` |
| `@contract.invalidPredicate` | `@error` |
| `@contract.invalidConsequence` | `@error` |
| `@grant.invalidBinding` | `@error` |
| `@grant.bindingCycle` | `@error` |
| `@grant.requiredUnavailable` | `@error` |
| `@grant.acquisitionFailed` | `@error` |
| `@grant.invalidPolicy` | `@error` |
| `@grant.policyTooComplex` | `@error` |
| `@tool.unavailable` | `@error` |
| `@tool.stalePlan` | `@error` |
| `@tool.invalidPlan` | `@error` |
| `@tool.actionDenied` | `@error` |
| `@tool.limitExceeded` | `@error` |
| `@tool.unsupportedValue` | `@error` |
| `@tool.unsupportedTarget` | `@error` |
| `@tool.missingLinkTool` | `@error` |
| `@tool.missingSdk` | `@error` |
| `@tool.incompatibleToolchain` | `@error` |
| `@tool.linkFailed` | `@error` |
| `@tool.buildFileFailed` | `@error` |
| `@tool.incompatibleArtifact` | `@error` |
| `@test.conflictingFixture` | `@error` |

The compiler owns this closed registry. Each entry has a level, a domain
(the code's first component), a summary, and a **fix capability**, which is
`@safe` or `@none`. Only `@safe` permits an automatic fix; there is no
"review needed" level between them. A diagnostic of a `@safe` code offers
its fix exactly when the text the fix writes is determined and binds no
name the module already binds; otherwise its `fixes` is empty. The
summary's wording is compiler data, not fixed text. Every code in the
registry has at least one trigger row in the tables of this chapter, naming
its condition and its primary span, and every code any chapter cites is in
the registry.

- A project cannot change a level. A command may fail on warnings by policy
  without relabelling them.
- No source declaration and no data file creates a code.
- A retired code is never reused for another meaning. Changing a level is a
  versioned change of the registry.
- `@command.*` results, the six test results of the
  [test command](05-tooling.md#tests-and-selection) (`@test.passed` and the
  others), document format atoms, and the cases of ordinary error types are
  not diagnostics and are not in the registry. `@test.conflictingFixture`
  is a diagnostic code.

### Diagnostic documents and spans

**`DiagnosticDocument`, version 2**, is the closed JSON object
`{schemaVersion, code, level, message, primarySpan, related, notes, fixes}`.

| Field | Content |
| --- | --- |
| `schemaVersion` | `2` |
| `code`, `level` | the exact atoms, as strings with their `@`, as the [JSON projection](05-tooling.md#versioned-envelope-and-results) spells every code |
| `message` | text for a person |
| `primarySpan` | a `SpanDocument` |
| `related` | array of `{span, message}` |
| `notes` | array of strings |
| `fixes` | array of `{description, safe, expectedRevision}`; empty when the code's fix capability is `@none` |

A diagnostic describes a fix and never applies it; the edit is a separate
[plan](05-tooling.md#transactional-edit-plans) that still checks revisions.

**`SpanDocument`** is `{sourceId, start, end, startPosition, endPosition}`.
`start` and `end` are half-open UTF-8 byte offsets on character boundaries,
with `start` ≤ `end`. A position is `{line, column}`, with a one-based line
and a column counted in Unicode scalars. Positions are for display; edits
use offsets.

- Every span names its source. A related span may be in another document. A
  producer given one unnamed source may use a `null` `sourceId`.
- A failure with no location has `sourceId` `null`, offsets 0 and 0, and
  position 1:1. A tool MUST NOT invent a location or blame an unrelated
  declaration.
- Diagnostics sort by source, then primary start and end, then registry
  order.
- One fault is reported once. A later phase does not report the same
  introduction again, and a form already reported is not reported again for
  the same operand.
- Tests assert codes, levels, spans, related identities, defined notes, and
  fixes. They do not assert message punctuation.

### Availability, discovery and resolution

**Unavailable is not invalid.** A valid command or construct that the tool's
profile does not support is `@tool.unavailable`. Malformed input keeps its
ordinary code. A missing conformance handler is an unavailable observation,
not a passing one. A smaller profile never gives source a different meaning.

The span of an unavailable construct is the whole form, opener to closer. A
nested expression with its own span owns its own diagnostic. A nested type
with no node of its own uses its parameter or declaration. An existing form
is never reported at the empty location. An unavailable command uses the
command-line context.

| Condition | Code |
| --- | --- |
| no `project.vibon` at or above the workspace | `@project.notFound` |
| the nearest `project.vibon` is malformed (no search continues above it) | its data or syntax code |
| a file with the wrong extension | `@data.invalidExtension`, at offset 0 of that document |
| a target or test root that is missing, not a directory, absolute, or escapes | `@project.invalidTargetRoot`, the target's `root` value; for the test root, offset 0 of the source `tests` |
| target roots that overlap each other or `tests` | `@project.overlappingTargetRoots`, the later target's `root` value, or the `root` value of the target that overlaps `tests`; no related span |
| a target or dependency named `tests`, `std`, or `workspace` | `@project.reservedUnitName`, the target's `name` value or the dependency's key |
| two different units with one name anywhere in the snapshot, including a transitive dependency named like a root target | `@project.duplicateName`, the later name in discovery order, a target's `name` value or a dependency's key, related to the earlier one |
| a dependency key that names no target of its package, or a binary target | `@name.unknownSymbol` or `@name.wrongEntityKind`, the key |
| a path dependency whose directory holds no `project.vibon` | `@project.notFound`, its `path` value |
| other project input or output failure; a move of a write that failed after another succeeded, related to the document and the system's reason, the documents before it written; a directory flush that failed after a move, related to the directory, the moved document written and not durable; a destination that does not name the staged object after its rename, related to the document | `@project.ioError` |
| module enumeration or read failure, unreadable or dangling entry; a move of a write that failed after another succeeded, related to the document and the system's reason, the documents before it written; a directory flush that failed after a move, related to the directory, the moved document written and not durable; a destination that does not name the staged object after its rename, related to the document | `@module.ioError`, at offset 0 of the entry's project-relative path |
| an invalid source path segment | `@module.invalidSegment`, at offset 0 of that source |
| two source paths that differ only by case | `@module.caseCollision`, at offset 0 of the later path in source-identity order; no related span |
| a link that leaves the source root | `@module.pathEscape`, at offset 0 of the entry's project-relative path |
| one source identity for two modules, including dependency inputs | `@module.sourceIdCollision`, at offset 0 of the project module |
| an import cycle | `@module.importCycle`: primary span on the later edge, related spans along the cycle |
| a dependency cycle | `@project.dependencyCycle`, the entry that closes it in discovery order, related along the cycle; an entry that names its own package has no related span |
| a `.vib` file beside a directory of the same name that holds a module | `@module.fileDirectoryCollision`, at offset 0 of that source |
| a path whose unit is not visible to the importing module, or that reaches no module | `@module.unknownPath`, the reference |
| a lock whose `project` digest or dependency set differs from the project; a missing vendor directory or vendored content whose content hash differs from the lock | `@project.staleLock`, the lock's `format` field or the lock entry |
| the approval the caller pinned with `--expect-approval` is missing, has another identity, or is stale: its entry claim, pinned files, selection, or toolchain no longer match the snapshot | `@project.staleApproval`, the approval's `format` field when the document exists, else no location; related to each voiding cause and, for a pinned file, offset 0 of that file |
| a local package whose coordination file another vibra command holds for longer than the bound, or whose coordination file is no regular file with one link | `@project.busy`, no location (`@project.ioError` at the file for the second); nothing was read or changed, and the caller retries |
| a target `entry` whose first part is not the target's name | `@project.entryOutsideTarget`, the `entry` field |
| an `entry` that is not a module-level `proc` with an entry signature, or that has a bare `requires` | `@project.invalidEntrySignature`, the `entry` field, related to the declaration |
| access to a private declaration, a static member reached through its type included | `@name.privateAccess`, the reference, or the member's name in the path, related to the declaration |
| use of a hidden constructor, pattern, or field read | `@name.inaccessibleRepresentation`, the use, related to the type |
| a name that resolves to nothing: a path part, a `where` key, an `impl` member or choice that is no member of the interface, an entity reference slot | `@name.unknownSymbol`, the name |
| an entity of the wrong kind: an import of a member, an `impl` target of the wrong kind, a bound that is not an interface, a typed data slot | `@name.wrongEntityKind`, the reference |
| a repeated module, import, local, test, or `where` key name; an associated type chosen twice in one `impl`; a field repeated in a record type or a record value | `@name.redeclaration`, the later name, related to the earlier |
| two members of one owner with one name, an associated type and another member of its interface included; a callable member supplied twice in one `impl` | `@name.memberCollision`, the later name, related to the first |
| a repeated type parameter; an associated type with the name of a visible type parameter | `@name.genericRedeclaration`, the later parameter, the associated type, or the `impl` head |
| a reserved word in a label position | `@name.reservedLabel`, the word |
| a module of the `@tests` unit that declares a `test` and has no import that resolves to `@std.assert` | `@module.missingRequiredImport`, at its first test's name |
| a test outside `@tests`; outside `@tests`, a use of a declaration bound to an [assertion row](06-runtime.md#assertion-operations) | `@module.testOutsideTests`, the whole `test` declaration; `@module.assertionOutsideTests`, the use |

Resolution reads only the captured source graph.

### Syntax and data diagnostics

| Condition | Code and primary span |
| --- | --- |
| a byte-order mark, invalid UTF-8, or NUL | `@syntax.invalidEncoding`, the offending bytes |
| two adjacent tokens, each of the classes identifier, reserved word, number, atom, string, character, or doc string, with nothing between them; a bracket or `:` beside a token never triggers it | `@syntax.missingSeparator`, a zero-width span at the second token |
| an empty, multi-scalar, or surrogate character literal; one with no closing quote on its line | `@syntax.invalidCharacterLiteral`, the token, which ends before the line break |
| a terminated string with a malformed or unsupported escape | `@syntax.invalidStringLiteral`, the token |
| an unknown numeric suffix, an integer suffix on a float body, or trailing token text | `@syntax.invalidNumericLiteral`, the token |
| a malformed identifier or atom | `@syntax.invalidName`, the token; the token gets no `@syntax.invalidForm` |
| a form the grammar does not admit; a doc string outside `doc`; a tag outside a section's closed set; a VIBON form outside the data grammar | `@syntax.invalidForm`, the smallest enclosing construct |
| a `(` where a top-level form or a statement is expected | `@syntax.invalidForm`, once, the balanced parenthesized form |
| `as` outside a `use` | `@syntax.invalidForm`, the `as` |
| a `use` after another top-level form | `@syntax.invalidForm`, the `use` |
| a `fn` or `proc` without `do` that is neither an abstract interface member nor an external definition | `@syntax.invalidForm`, its closer |
| an identifier other than `true` and `false`, a doc string, or a character that starts no token in a VIBON document | `@syntax.invalidForm`, the token |
| an application in a VIBON document | `@syntax.invalidForm`, once, its first token |
| a reserved word as a VIBON field name | `@syntax.invalidForm`, the word |
| a VIBON field or entry with no value | `@syntax.invalidForm`, the name or key and its `:` |
| a VIBON document that holds no value | `@syntax.invalidForm`, the whole document |
| a section before the declaration's name, or after `do` | `@syntax.invalidForm`, that section |
| a test's parameter vector that is not one bare-name parameter, reported by the reader; one whose type does not resolve to `@std.test.TestWorld`, reported by the checker | `@syntax.invalidForm`, the `takes` section |
| a reserved word in a declaration or binder position; a prelude name declared as a type, interface, type parameter, or binder; a reserved type head declared | `@name.reservedDeclaration`, the name |
| a repeated record field in VIBON | `@data.duplicateField`, the later field |
| a repeated dict key in VIBON, after decoding | `@data.duplicateKey`, the later key |
| a VIBON `format` the reader does not implement; a literal of the right form whose value a schema slot does not admit; fields that relate wrongly | `@data.invalidValue`, the value |
| a missing required field, an unknown field, or a value of the wrong form in VIBON | `@data.invalidShape`, the field or the value |

### Type and interface diagnostics

| Condition | Code and primary span |
| --- | --- |
| an argument that does not fit its slot, a wrong arity, an unknown, duplicate, or missing label; a constructor pattern of the wrong shape; an argument for a `Self` parameter outside the receiver slot that does not have the receiver's type, or that is supplied through an interface value | `@type.argumentMismatch`, the argument, the application, or the pattern |
| a tuple pattern or a record pattern whose shape is not that of the subject's type | `@type.mismatch`, the pattern |
| a wrong type-argument count, an unknown or repeated label, a label repeated in the inputs of a `Fn` or `Proc` type, a label in an `impl` target, or an interface value type with an open associated type | `@type.typeArgumentMismatch`, the label or the type application |
| application of a value that is not applicable | `@type.notApplicable`, the callee |
| a field read of a value without that field | `@type.unknownRecordField`, the field name |
| a literal that does not fit its type | `@type.numericOutOfRange`, the literal |
| a module value whose initializer reaches itself | `@type.initializerCycle`, the `let`, related along the cycle |
| a declared type whose expansion repeats | `@type.infiniteSize`, the whole declaration whose expansion first repeats, `type` to `endtype` |
| a type nested more than 64 levels, a declared callable's own type and a closed type an instantiation makes included | `@type.depthExceeded`, the written type, the expression whose type it is, a callable's deepest written parameter or result type, or the call, reference, widening, construction, or written type that gives the closed type argument |
| a generic callable that reaches itself at a type built around one of its own type parameters | `@type.expandingInstantiation`, the call or callable reference with the expanding type argument, related along the cycle |
| an inadmissible dict key type | `@type.invalidDictKey`, the key type, or the first key when none is written |
| `try` on a wrong carrier, in a callable with another carrier, or directly in a test | `@type.invalidTry`, the `try` |
| a fallible value left unused as a statement | `@type.unhandledFallible`, the statement |
| an `impl` inside an interface that targets a type of the same module; an `impl` whose target is `Any` or `Encodable` | `@type.redundantImplementation`, the `impl` head, or the target |
| a default member supplied again by an implementation | `@type.defaultOverride`, the member's name, related to the default |
| an abstract member or an associated type an implementation does not supply | `@type.missingAbstractMember`, the `impl` head, related to the contract member |
| two implementations of one receiver whose targets unify | `@type.overlappingImplementation`, the later `impl` head, related to the earlier |
| two implementations still candidates at a call | `@type.ambiguousImplementation`, the application |
| a contract member with no receiver slot whose written result type does not contain `Self` | `@type.undispatchableContractMember`, the member's name |
| a contract member whose written result type places `Self` outside the [`Self` map](02-type-system.md#interfaces), found when the interface declaration is checked, whether or not the interface is used as a value | `@type.unsupportedSelfPosition`, the result type |
| a destination-dispatched call with no expected type | `@type.ambiguousDestination`, the application |
| `From` and `TryFrom` sources of one receiver that unify | `@type.redundantConversion`, the later `impl` head, related to the earlier |
| a receiver or destination with no implementation for the selected key; a call on a type parameter of a member its bound does not give; a label-bound parameter that fails its own bound | `@type.unsatisfiedBound`, the operand or the expected type, related to the interface or bound |
| an implementation member whose signature, kind, or row differs from its contract member | `@type.mismatch`, where [Implementations](02-type-system.md#implementations) places it, related to the contract member's name, or to the contract's bound for a differing bound the contract writes |
| a declared type or case named in value position without being applied, whatever is expected there; a widening whose label differs from the implementation's choice; a label-bound parameter fixed to two types; a deferred associated equality or a complete result that disagrees after selection; a destination-dispatched call whose expected type has no position for `Self` or gives `Self` two types, at the application | `@type.mismatch`, the differing type or expression |

### Binding, return and pattern diagnostics

Every row is an error with no automatic fix.

| Condition | Code and primary span |
| --- | --- |
| a `let` where a statement is not allowed | `@syntax.misplacedBinding`, the `let` |
| a missing `=`, expression, or required `endlet`; crossed or missing closers | `@syntax.invalidForm` or `@syntax.unmatchedDelimiter`, the form or token |
| a repeated section; a section the declaration does not admit | `@syntax.duplicateSection`, the keyword of the later section; `@syntax.invalidSection`, the section |
| a `let` or parameter pattern that can fail, with no `else` | `@pattern.refutableBinding`, the pattern |
| a `let … otherwise` whose pattern cannot fail | `@pattern.irrefutableLetElse`, the pattern |
| an `else` of a `let` that can complete normally | `@type.mismatch`, the `else` body; an `else` that is one expression statement already reported by the next row at the same span is not reported again |
| an expression statement whose type is neither `Void` nor `Never` and is not fallible, such as a plan whose `await` was forgotten, its value unused as [Bodies and statements](01-source-language.md#bodies-and-statements) defines | `@type.mismatch`, the statement |
| a callable body that can run off its end | `@type.missingReturn`, the body; an empty body is the zero-width span right after `do` |
| a `return` operand of the wrong type | `@type.mismatch`, the operand |
| a `return` outside a callable, in a module value, or directly in a test | `@type.invalidReturn`, the `return` |
| a statement after one that cannot complete; a `return` of a `Never`-typed call is no fault | `@type.unreachableCode`, the first such statement, related to the earlier one |
| a name bound twice, or shadowing | `@name.redeclaration`, the later name, related to the earlier |
| a keyword or prelude name used as a binder | `@name.reservedDeclaration`, the name |
| a prelude spelling used for a module value, function, or import | `@name.reservedValueSpelling`, the introduction |
| a pattern name that resolves to a module value or function that is not constant | `@name.redeclaration`, the name, related to that declaration |
| a labelled default that is not constant | `@type.notConstant`, the expression |
| a `match` that does not cover its type | `@pattern.nonExhaustive`, the `match`, with one uncovered shape |
| coverage the checker cannot decide for this type | `@pattern.unsupportedCoverage`, the `match`, or the `let` or parameter pattern |
| a constant pattern whose value is or holds a float, `void`, a dict, or a function | `@pattern.invalidConstant`, the constant pattern |
| an arm that is repeated, already covered, or uninhabited | `@pattern.unreachableArm`, the arm's pattern |
| a type argument the call does not determine, including one still undetermined when no bound is resolvable | `@type.ambiguousInference`, the application |
| a type argument that does not meet its bound, written, inferred, or an `impl` target's argument; an argument of an interface at a call that does not meet its parameter's bound | `@type.unsatisfiedBound`, the actual type as written, or the operand or expected type that fixes it, related to the bound |
| an `impl` for `Never` or for an anonymous type | `@name.wrongEntityKind`, the whole `impl` |

- An explicit `return` in tail position is the normal spelling and is never
  reported as redundant.
- One form yields at most one `@type.unreachableCode`.
- An invalid binding position is reported in place of the type errors it
  would cause downstream.

### Contract, effect and authority diagnostics

| Condition | Code and primary span |
| --- | --- |
| a bare guard is disproved | `@contract.refuted`, the predicate, related to the argument or return that refutes it |
| a bare guard is not established by the rules | `@contract.unproved`, the predicate or the failing application, related to the name of the guarded declaration |
| a predicate outside the certified fragment | `@contract.unsupportedPredicate`, the predicate |
| a predicate of the wrong type or shape | `@contract.invalidPredicate`, the predicate |
| a consequence of the wrong type, not constant where required, or not pure | `@contract.invalidConsequence`, the consequence |
| a conversion to a plain callable type that would hide a bare `requires` | `@contract.obligationLost`, the conversion, related to the guard |
| a type invariant that is not a predicate over the representation | `@type.invalidInvariant`, the `invariant` |
| a row, or a target's `effects` list, names one interface twice, under any spelling | `@effect.duplicateRoot`, each later entry, related to the first |
| the owner of an interface member written in the member's own `performs` | `@effect.duplicateRoot`, that entry, related to the interface's name, since the owner's own entry is never written |
| a row entry or an `effects` entry that is not an operation interface, one that resolves to nothing included | `@effect.invalidReference`, the entry |
| a body performs an interface outside its ceiling | `@effect.outsideCeiling`, the first `await` that contributes it |
| `await` outside a `proc` or test, or of a value that is not a plan; an `await` that is both is reported once, and its operand never as `@type.mismatch` | `@effect.invalidAwait`, the `await` |
| a ceiling written on a body (a `proc`, an anonymous `procLambda`, a `test`, or the additive `performs` of a default member) names an interface the body cannot perform, except where [Effect ceilings](03-effects.md#effect-ceilings) withholds the warning | `@contract.unusedEffect` (warning), the entry |
| the result operand of a written `Proc` or `Intent` type whose row is omitted is a tuple of at least one component, each an operation interface | `@type.suspiciousRow` (warning), the type |
| an `external` section outside the embedded library | `@syntax.invalidSection`, the section |
| an external symbol not in the registry | `@external.unknownSymbol`, the symbol |
| an external member on the wrong interface | `@external.ownerMismatch`, the symbol, related to the owner |
| an external member whose signature or row differs from the registry | `@external.signatureMismatch`, the declaration, with the expected signature |
| an entry row or startup step row outside the target's `effects` | `@effect.outsideCeiling`, the target's `effects` field in the project file, once per interface of the entry's row, related to its `performs` entry, and once per startup step, related to the recipe, as [Targets](04-programs-and-packages.md#targets) states |
| an `effects` entry that neither the entry nor a startup step performs | `@contract.unusedEffect` (warning), that entry of the list |
| a missing, extra, ill-typed, or unapproved grant binding; an unknown, repeated, or missing `after` name; a `source` leaf of the wrong kind | `@grant.invalidBinding`, the binding, its field, or the `grants` record; a missing or extra key is related to the parameter its first part names, if any |
| a cycle in `after` | `@grant.bindingCycle`, each entry of `after` that closes a cycle, as [Targets](04-programs-and-packages.md#targets) finds it, related along the shortest chain that Targets defines |
| a required grant refused at startup, in a case its issuer lists as a refusal | `@grant.requiredUnavailable`, the leaf's binding recipe in the project file; a startup result, not a check result |
| an acquisition that fails at startup, in a case its issuer lists as a failure, for a required or an optional grant | `@grant.acquisitionFailed`, the leaf's binding recipe in the project file; a startup result, not a check result |
| an invalid policy, or a policy naming another root | `@grant.invalidPolicy`, the policy value |
| a policy over the size or depth limit | `@grant.policyTooComplex`, the policy |

An `@effect.outsideCeiling` is reported once per body and interface. Its
related spans are its **witness chain**: the shortest chain of calls from
the reporting `await` to an operation member of the interface, ties in
source order. Each hop is one related span with the note
`performs <root> via <callee>`. The first hop is the operand of the
reporting `await`; each later hop is an awaited operand in the body of the
callee before it.

- A hop whose callee is not statically known is marked indirect: its note
  ends with ` (indirect)`. Such a callee is a callback (a procedure value
  bound to a name, which the note names), a stored plan or any other plan
  value, or an interface member applied at an open or `Self` receiver or
  through an interface value. A member applied at a closed receiver is
  statically resolved and is not marked.
- An operand that has an error of its own is one indirect hop at the
  operand.
- A chain that reaches no operation member of the interface ends at the
  first hop it cannot follow: a plan value or a callback, which the chain
  never traces back to where the plan was built, a member of another
  interface, or a `proc` whose body performs the interface nowhere.
- A chain that meets only cycles keeps its hops up to and including the
  first repeated one.
- The chain is never empty.

The query expansion `effectWitnesses` returns the same chain.

A grant that denies a request at run time returns the operation's typed
error. That is never a diagnostic and never a trap. A check-time failure of
a guard is never turned into a run-time error value by a tool.

### Integer facts

The sixth discharge rule of [Guards](02-type-system.md#guards) uses exactly
the facts below and no other arithmetic reasoning. `x`, `y`, and `z` are
values of one sized integer type. The relations are the results of that
type's `Ordered.compare` and `Equatable.equal`, written here in mathematical
notation, which is not source syntax. For the sized integer types, and for
them only, the checker reads each of these default members of `Ordered` as
its defining relation, so the facts apply to a predicate written with one:
`(less x y)` is x < y, `(lessOrEqual x y)` is x ≤ y, `(greater x y)` is x > y,
`(greaterOrEqual x y)` is x ≥ y, and `(inRange x low high)` is low ≤ x and
x ≤ high. Each reading of ≤ or ≥ also gives its converse: x ≤ y is y ≥ x.
`min` and `max` are not relations and are not covered.

| ID | From | The checker may conclude |
| --- | --- | --- |
| INT-1 | x < y | not (x = y); x ≤ y; y > x |
| INT-2 | x > y | not (x = y); x ≥ y; y < x |
| INT-3 | x = y | y = x; x ≤ y; x ≥ y |
| INT-4 | x ≤ y and y ≤ x | x = y |
| INT-5 | x ≤ y and not (x = y) | x < y |
| INT-6 | x < y and y ≤ z, or x ≤ y and y < z | x < z |
| INT-7 | x ≤ y and y ≤ z | x ≤ z |
| INT-8 | two integer constants | their comparison, by evaluation |

No fact relates the result of an arithmetic operation to its operands:
`add` saturates, so `(add x 1) > x` is not a fact. No fact covers `F32`,
`F64`, or a user implementation of `Ordered`. Adding a fact is a versioned
change to this table, with a positive case and a nearest negative case.

### Runtime and tool failures

| Condition | Code and primary span |
| --- | --- |
| impossible typed IR, descriptor, or continuation; an unknown engine trap; a defect of the embedded standard library found at load | `@runtime.invalidCheckedProgram`, the source origin when known, otherwise none |
| an invalid, stale, foreign, or wrong-kind boundary value; an unsealed access; a malformed trusted result | `@runtime.invalidHostValue`, the source origin when known, otherwise none |
| memory exhaustion | `@runtime.memoryExhausted`, no location; a host event, not a trap |
| a name that departs from the casing convention | `@style.casing` (warning), the name |
| a valid command or construct outside the tool's profile; a driver the platform does not support, at admission | `@tool.unavailable`, the whole form, the command-line context, or, for a driver, the target's `name` value |
| a plan whose workspace or document revision no longer matches | `@tool.stalePlan`, no location |
| a plan that is ambiguous or overlapping: two operations whose slots nest or overlap, or a subject one of whose parts selects several candidates and no ordinal settles which | `@tool.invalidPlan`, no location; for an ambiguous subject, one related span per candidate in source order |
| an MCP or tool action the server's permissions, or an approval the caller pinned, deny | `@tool.actionDenied`, no location; for a pinned approval, related to every voiding cause in the order of the approval's `causes` list |
| a tool limit reached, with an unknown, incomplete status | `@tool.limitExceeded`; the deferred predicate under [diagnostic feedback](05-tooling.md#diagnostic-feedback), or the predicate when the limit stopped an obligation, whose status is then `unknown` and which gets no `@contract.unproved`; for [source nesting](05-tooling.md#program-arguments-execution-and-evaluation), the first token in source order nested more than the limit, the document's only diagnostic; for a test item that exhausts its work, attributed to the item; otherwise no location |
| a value that cannot be shown: a function, a plan, or a grant, including one an interface value holds | `@tool.unsupportedValue`, the observed expression when one exists; for the root of an [`interpret` case](#case-operations-and-inputs), its whole declaration |
| an unsupported or non-host build triple | `@tool.unsupportedTarget`, no location |
| a missing platform linker, including the Linux compiler driver | `@tool.missingLinkTool`, no location |
| a required SDK or sysroot absent at discovery, including missing C library startup or link files queried through the Linux compiler driver | `@tool.missingSdk`, no location |
| a missing SDK, compiler or linker version pin, unrecognized installed version or version mismatch | `@tool.incompatibleToolchain`, no location |
| a selected linker that fails to start or runs and fails | `@tool.linkFailed`, no location |
| a failed build file or directory operation, unsafe destination or publication lock timeout | `@tool.buildFileFailed`, no location |
| a pre-link archive target or launcher mismatch, missing or mismatched archive digest pin, build pair verification mismatch, or an artifact whose ABI, registry, or identities the runtime cannot admit | `@tool.incompatibleArtifact`, no location |
| a [conflicting fixture](04-programs-and-packages.md#test-worlds-and-grants) of `TestWorld.directory`: a `files` key that is empty or a proper prefix of another key | `@test.conflictingFixture`, the `await` of the call; the test is `@test.invalid` |

- Both traps mean the toolchain or runtime is wrong, not the program's
  input. A trap has a source origin only when the runtime can identify the
  failing operation; it never blames arbitrary source.
- A tool limit is never also reported as a false predicate.
- A value that cannot be shown gives an encoder error or a structured test
  failure, with `@tool.unsupportedValue` where a diagnostic is shown.
- Native build failures name the exact target and toolchain. They are tool
  outcomes, not exit codes of the program.

Checked division and remainder return typed errors. There is no trap for a
failed guard, for division by zero, or for an unobservable value. This is
the contract for supported source; it does not promise that an operating
system failure, a defective driver, or a program that does not terminate can
never end a process.

## Recovery

The parser keeps a lossless syntax tree and recovers after a malformed form,
so that diagnostics and queries stay useful in an unfinished file.

- A recovery step consumes input or returns. It MUST NOT build an
  unambiguous node from ambiguous tokens.
- Later phases use the valid subtrees and suppress errors that only repeat
  an earlier one. They never fill an unknown proof or effect with a
  successful value.
- A closer that does not match the innermost open construct is resolved by
  kind. If a construct of the closer's kind is open, every construct inside
  it closes as missing and the closer closes that construct, with one
  `@syntax.unmatchedDelimiter` at the closer, related to the innermost
  opener. So an `endfn` met while a `match` is open inside a `fn` closes
  the `match` as missing and then the `fn`. If no construct of the closer's
  kind is open, nothing closes: the closer is kept as its ordinary token
  leaf inside an `@error` node of the
  [tree](#persistent-observations), and the same code is reported at it.
- Missing operands, crossed or missing closers, repeated or unknown labels,
  items with no whitespace between them, invalid tokens, and ambiguous
  applications are errors. A `:` in the wrong place is not reinterpreted.
- A malformed literal and a well-formed literal that is out of range are
  different errors. An unterminated quote is `@syntax.unmatchedDelimiter`
  only. An unknown numeric suffix is `@syntax.invalidNumericLiteral`. A
  malformed identifier is `@syntax.invalidName`. `_` is the only discard.
- Each fact is `exact`, `recovered`, or `unavailable` on its own. A valid
  node beside a recovery stays exact. A partial performed row is not an
  exact ceiling.
- The formatter keeps ambiguous bytes. A name-case convention gives
  `@style.casing`; formatting never renames and never reorders evaluation.

## Conformance corpus

The implementation MUST maintain a corpus of Vibra cases that is independent
of any backend and organized by the rule each case tests. A case has a
stable rule identity, an operation, its inputs, a profile, and the expected
verdict, diagnostics, and observations. Expected results are written from
this specification. They are never regenerated from an engine's output.

### Case operations and inputs

| Operation | Inputs | Observation |
| --- | --- | --- |
| `reader` | one `.vib` or `.vibon` document | the lossless tree, recovery, diagnostics; optionally a structural query or format |
| `projectDecode` | exactly one `project.vibon` | the typed decode and diagnostics, with no discovery |
| `sourceGraph` | one confined tree with its `project.vibon` | the source graph snapshot |
| `resolve` | the same | resolved identities, imports, and references |
| `workspaceCheck` | the same; no single-source input | the static result; optionally checked types and obligations |
| `format` | the same, plus one document | the formatted text and diagnostics |
| `query` | a captured workspace, a subject, an offset, options | the versioned query result |
| `edit` | a captured workspace, `operations`: one file holding the VIBON operation list | the edit plan, previewed |
| `interpret` | one pure module, checked as a one-module workspace, and `entry`: the function it calls | the canonical result or an observation failure; no host world |
| `eval` | one confined tree with its `project.vibon`, a subject, `arguments`: files each holding one `@value.v2` document | the canonical result document, or an observation error, or the diagnostics of a refused or limited evaluation |
| `workspaceRun` | the same tree, one binary target | one `@targetRun.v2` document: startup, the entry's result, and the ordered audit trace in the supplied world |
| `workspaceTest` | the same tree | one suite result with each test's trace, each test in a fresh world |
| [`workspaceBuild`](#public-build-cases) | one confined tree, optional target and platform selectors | the public build response and the selected pair, without execution |

- A case with several kinds of input states its operation.
- A case names its inputs with the keys `source` (a source document),
  `project` (a project document), `data` (a list of data documents), `tree`
  (a confined tree, whose project document is `<tree>/project.vibon`), and
  `hostWorld` (a host world document). An `interpret` case names `entry`
  under `inputs`: a declaration reference, written as an atom as
  `project.vibon`'s `entry` and `eval`'s `subject` are, to a function
  without parameters, positional or labelled, that the source's module
  `@app.main` declares at its top level, such as `entry = '@app.main.main'`.
  A case without `entry`, or whose `entry` names no such function, is
  malformed. A `query` case names `subject` (an
  atom, a position, or `@workspace`), `include`, and `expand` under
  `inputs`; its expectation `query` is the VIBON projection of the payload,
  and `index` an `@index.v2` document. An `edit` case names `operations`;
  its expectation `edit` is the projection of the `edit` payload. An `eval`
  case names `subject` and `arguments`; its expectation `eval` is a
  `@value.v2` document, or, for a result that cannot be shown, its
  expectation `observationError` is the observation error record of a test
  record. The VIBON projection of a JSON document is a
  function of the JSON text alone, on the lexical domain the tool's
  documents use: an object with at least one member whose every key is a
  non-empty identifier that is not a reserved word is a record, any other
  object a dict from `Str`, the empty object included, the fields or
  entries of either sorted by the UTF-8 bytes of their keys; an array a
  list; a string a string; a number written as an integer with no fraction
  and no exponent within `-9007199254740991` to `9007199254740991` is mapped
  by its value to the `u64` literal when non-negative and to the `i64`
  literal when negative, and any other number is outside the domain and
  refused, the case reported malformed; `true` and `false` the booleans;
  `null` the atom `@null`. A projected expectation is compared as decoded
  values.
- Paths are relative to the case, confined, and checked by extension. The
  loader captures the tree first; a handler reads only that capture.
- `interpret`'s entry is a fixture for observing values. It is not an
  exception to the entry contract of a binary. A check that refutes the
  source is observed alone, and nothing is called.
  When the source checks but the selected function's result type is not
  `Encodable`, the request is refused with `@command.invalidInput`. As for
  an invalid `eval` input, the case expects `refuted`, no additional
  diagnostic and no result. No executor runs.
- An `interpret` case's expectation `result` is the `@value.v2` document of
  the root's result. A result that cannot be shown, one that holds a
  function, a plan, or a grant, has no document: the root returned, so the
  verdict is the check's, and the run adds one diagnostic,
  `@tool.unsupportedValue` at the whole declaration of the root, after the
  check's. Such a case expects that diagnostic with its level and span and
  states no `result`; a case that states both is malformed. Every executor
  of the case is compared with that expectation.
- The observed verdict of a check is `accepted` with no error;
  `unsupported` when every error is `@tool.unavailable`; otherwise
  `unknown` when an error is `@contract.unproved` or `@tool.limitExceeded`,
  as for the [command status](05-tooling.md#versioned-envelope-and-results);
  and `refuted` otherwise. An `interpret` run that ends in a host event is
  `unknown`, and the case observes the event and its diagnostic, which has
  no location. An `interpret` run that ends in a trap is `unknown`, and the
  case observes the trap's diagnostic by its code, its level and its origin,
  and no result.
- `workspaceRun` and `workspaceTest` may name one `@hostWorld.v2`
  document, inside the case directory and outside the source tree. Without
  it the default deterministic world applies. Every test and every executor
  gets a fresh copy. A malformed world fails only its case, once, and never
  becomes an empty permissive world. World data describes inputs; the fake
  broker issues the grants.
- A `formatted` expectation, the text a `reader` or `format` case formats,
  is compared byte for byte; it is source text, not a snapshot.
- An expected verdict is `accepted`, `refuted`, `unknown`, or `unsupported`.
  A case passes when its observed verdict equals the expected one and every
  other expectation is met. A case for a static rule includes a passing
  example and the nearest failing one.
- A handler that does not exist is unavailable and fails any gate that needs
  it.

### Public build cases

A `workspaceBuild` case MUST name the `nativeV1` profile. Its closed
`[inputs]` table contains `tree`, `project` equal to `<tree>/project.vibon`,
and optionally `target` and `triple`.
Each selector is one nonempty string argument. Omission leaves the
argument out. In `triple` only, the case spelling `host` supplies the
runner's exact host triple to `--target`. All other arguments pass
literally, including invalid selectors. The adapter MUST use the
installed driver on a fresh private copy of the captured tree. It takes
no tools, fault selectors, output paths or worlds from the case.

Alongside the usual verdict and diagnostic expectations, `[expect]`
names `commandResult`, the exact command result atom as a string. Only
success requires and permits `target` and `semanticIdentity`, the selected
binary atom and independently calculated portable digest as strings.
Success is `accepted`, invalid input and a refuted check are `refuted`,
and an incomplete check or operational refusal is `unknown`. A trap or
unavailable command fails the case. A runner lacking required host
prerequisites MUST report the missing coverage even if the expected
result is a refusal.

Validate the [response](05-tooling.md#build-results), exit, status,
revision, approval facts, diagnostics and payload against the inputs and
expectations. A [driver refusal](05-tooling.md#native-driver-refusals)
expects no `source` and `span = { start = 0, end = 0 }`. The adapter MUST
check that the emitted `primarySpan.sourceId` is null as well as checking
both byte offsets. A zero-width span in a source file would be a location.

On success independently resolve the [selection](05-tooling.md#build-publication),
hold the generation through the last read, recompute the slot and both
file digests, decode and re-encode the
manifest and compare its evidence, executable path and identities with
the capture, installed profile, files and response. On a selector or
pre-publication refusal the fresh tree MUST have no selected pair.
The adapter MUST NOT launch the executable. A public case never counts
as a differential execution or a runtime admission observation.
The controlled cases below exercise failures unavailable through source.

### Controlled driver cases

The test suite MUST read the separate `conformance/driver/<fault>/case.toml`
corpus. Each case tests the [driver refusal order](05-tooling.md#native-driver-refusals).
The directory names the rule instance. The closed TOML tables below have
only required string fields. Reject malformed cases before any build.

- Root fields are `operation = "driverBuild"` and `profile = "nativeV1"`.
- `[inputs]` has `fixture = "minimalBinary"` and one `fault` matching
  the directory. The runner supplies its known-good single binary project,
  host triple and pinned tools. Only the following selectors are valid.
- `[expect]` is the refusal envelope. It has `code` from the table,
  `level = "@error"`, `location = "none"` (the diagnostic document's
  no-location span), `target = "requested"` and `toolchain = "selected"`.
  Compare exactly one diagnostic, including the actual binary name, requested
  triple and toolchain identity from the test setup, independent of the
  driver's output. Never compare free prose or treat an exit status as proof.

| Fault selector | Expected code |
| --- | --- |
| `unsupported-target` | `@tool.unsupportedTarget` |
| `missing-linker` | `@tool.missingLinkTool` |
| `missing-sdk` | `@tool.missingSdk` |
| `version-mismatch` | `@tool.incompatibleToolchain` |
| `file-io` | `@tool.buildFileFailed` |
| `spawn-failure`, `link-failure` | `@tool.linkFailed` |
| `incompatible-artifact` | `@tool.incompatibleArtifact` |

Only the test adapter chooses tools and injects the named fault. It MUST
use fresh private inputs and outputs for each case, isolate child environment
changes, and discard the fixture after testing. Never accept paths, commands,
arguments or environment overrides from a case or invoke a shell. Exercise
the real driver, repair only the injected fault and require a successful
retry through the failed stage and a valid link. A missing prerequisite
cannot count as a successful refusal. These cases do not execute user code
or establish interpreter parity.

### Persistent observations

Snapshots are canonical typed VIBON, never text dumps. Source bytes are
data inside them; source is never parsed as VIBON. A change of shape is a
new major format. Every schema below follows the
[schema rules](04-programs-and-packages.md#schemas): absent optional fields
are omitted, lists are in the order stated, and a **span record** is
`{sourceId: Str start: U64 end: U64}`.

| Format | Defined in |
| --- | --- |
| `@tree.v2`, `@sourceGraph.v1`, `@resolved.v2`, `@types.v2`, `@testRun.v2`, `@targetRun.v2` | below |
| `@index.v2` | the [index](05-tooling.md#index-records) |
| `@type.v2`, `@value.v2` | the [canonical value encoding](06-runtime.md#canonical-value-encoding) |
| `@auditTrace.v2` | the [audit trace](06-runtime.md#audit-trace) |

**`@tree.v2`** holds the lossless syntax tree that a `reader` case compares.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@tree.v2` | required |
| `root` | node | the one document node |

A node is one of two closed records. An interior node is
`{kind: K children: C}`, with `C` a list of nodes in source order that may
be empty. A leaf is `{kind: K text: Str}`, holding the exact text of one
token. The texts of the leaves, concatenated in order, equal the input, so
whitespace and comments are leaves.

One rule decides which productions of the
[source grammar](01-source-language.md#grammar) and the
[data grammar](04-programs-and-packages.md#vibon-data-documents) are nodes:

- The root is the one **document node**, of kind `@source` for a `.vib`
  document and `@data` for a `.vibon` document. It stands for the whole
  document, and no node stands for `module`.
- A **choice production**, one whose body is only alternatives, is never a
  node: `top`, `statement`, `expr`, `unary`, `primary`, `literal`,
  `argument`, `pattern`, `type-expr`, and `data` among them. What a choice
  production matches takes its place: a node, when the chosen alternative
  is a node production, and otherwise the tokens of an alternative written
  inline, which become children of the nearest enclosing node.
- Every other production is an interior node whose `kind` is the
  production's name in camelCase: `@fnDecl`, `@postfix`, `@list`, `@entry`.
- A lexical production is a leaf. A leaf `kind` is `@identifier`,
  `@reservedWord`, `@integer`, `@float`, `@atom`, `@string`, `@docString`,
  `@character`, `@punctuation`, `@whitespace`, `@comment`, or `@missing`.
  The discard `_` is a `@punctuation` leaf, and so is each character that
  starts no token.
- Recovery is recorded with two kinds, never with flags. An `@error` node is
  interior and holds, as their ordinary token leaves, the tokens a recovery
  step consumed without building a form; an unmatched closer is its
  `@punctuation` or `@reservedWord` leaf inside an `@error` node. A
  `@missing` leaf has empty text and stands where a required element was
  not written.
- A document that is not valid UTF-8 has no tree; its observation is its
  diagnostic.

The valid document `[1u8]`, five bytes with no newline, has this tree. The
element is matched by the choice production `data`, so the integer leaf is
a child of the list node:

```vibon
{
  format = @tree.v2
  root = {
    kind = @data
    children = [
      {
        kind = @list
        children = [
          {kind = @punctuation text = "["}
          {kind = @integer text = "1u8"}
          {kind = @punctuation text = "]"}
        ]
      }
    ]
  }
}
```

The malformed document `[1u8}` recovers as follows. No brace form is open,
so the `}` closes nothing and is kept in an `@error` node; the list then
ends without its closer, which a `@missing` leaf marks. Both faults are
`@syntax.unmatchedDelimiter`, at the `}` and at the `[`:

```vibon
{
  format = @tree.v2
  root = {
    kind = @data
    children = [
      {
        kind = @list
        children = [
          {kind = @punctuation text = "["}
          {kind = @integer text = "1u8"}
          {kind = @error children = [{kind = @punctuation text = "}"}]}
          {kind = @missing text = ""}
        ]
      }
    ]
  }
}
```

**`@sourceGraph.v1`** holds exact source bytes and no parsed declaration.
Every graph has the `@tests` unit, even when empty.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@sourceGraph.v1` | required |
| `units` | list of unit records sorted by `name` | every unit of the snapshot |
| `dependencies` | list of dependency records sorted by `name` | every dependency the root project file declares |

A unit record has `name` (atom), `kind` (`@bin`, `@lib`, `@tests`, or
`@dependency`), and `modules` (list of `{path: Atom sourceId: Str
bytesHex: Str}` sorted by `path`, where `bytesHex` is the module's exact
bytes in lower-case hexadecimal). A dependency record has `name` (`Str`,
the dependency's key, which is the name of the library it binds), `kind`
(`@path` or `@git`), `source` (`Str`, the path or URL), `status`
(`@captured`, `@verified`, `@unavailable`, or `@refuted`), and `span` (the
span record of its project entry).

```vibon
{
  format = @sourceGraph.v1
  units = [
    {
      name = @hello
      kind = @bin
      modules = [
        {path = @hello.main sourceId = "src/hello/main.vib" bytesHex = "70726f63"}
      ]
    }
    {name = @tests kind = @tests modules = []}
  ]
  dependencies = []
}
```

**`@resolved.v2`** holds every declaration, import, and reference.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@resolved.v2` | required |
| `package` | record `name: Str`, `version: Str` | the local package |
| `modules` | list of `{path: Atom unit: Atom sourceId: Str}` sorted by `path` | every module |
| `declarations` | list of declaration records sorted by `identity` | every declaration, members included |
| `imports` | list of import records sorted by `sourceId`, `start`, `end` of `span` | every `use` |
| `references` | list of `{span: span record to: Str}` sorted by `span` | every resolved reference, `to` an identity |

A declaration record has `identity` (`Str`); `anchor` (record `package: Str`,
`version: Str`, `module: Atom`, `owner: Str` optional, `kind: Atom`,
`name: Str`, the fields the [type chapter](02-type-system.md#declared-types)
hashes); `access` (`@public` or `@private`); and `span`. An import record
has `span`, `path` (atom), `name` (`Str`, the local name), and `to`
(optional `Str`, the identity of the module or declaration, absent when
resolution failed).

The records are those of the local package: the embedded standard library
contributes none, though a `to` may name one of its identities. A module
has no declaration record; its identity, which an import's `to` names, is
the hash of its [anchor](02-type-system.md#declared-types).
An `impl` block has no declaration record. Each member of one has a record
whose `identity` is the block's identity, `.`, and the member's name; whose
`anchor` is the block's, with the kind `@impl` and the block's target as
`name`; whose `member` (`Str`) is the member's name; and whose `access` is
that of the type or interface the block is nested in. A declaration's span
is its whole form, an import's the whole `use`, and a reference's the bytes
of its path.

```vibon
{
  format = @resolved.v2
  package = {name = "hello" version = "0.1.0"}
  modules = [{path = @hello.main unit = @hello sourceId = "src/hello/main.vib"}]
  declarations = [
    {
      identity = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      anchor = {
        package = "hello"
        version = "0.1.0"
        module = @hello.main
        kind = @proc
        name = "main"
      }
      access = @private
      span = {sourceId = "src/hello/main.vib" start = 0u64 end = 68u64}
    }
  ]
  imports = []
  references = []
}
```

**`@types.v2`** holds checked types and obligations.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@types.v2` | required |
| `moduleValues` | list of `{declaration: Str typeInfo: T}` sorted by `declaration` | the type of every module value |
| `callables` | list of `{declaration: Str signature: G}` sorted by `declaration` | for every `fn`, `proc`, and member, abstract members included, `G` is its [signature record](06-runtime.md#open-signatures): its binders with their bounds, its receiver slot, and its complete callable type with its row, open where the declaration is |
| `implementations` | list of [implementation records](06-runtime.md#open-signatures) sorted by the canonical bytes of `contract`, then of `receiver` | every implementation, with its positional key and its choices |
| `obligations` | list of obligation records sorted by `declaration`, then `span` | every bare guard obligation |

There is one obligation for each site where a bare guard must be
discharged: each call of a callable with a bare `requires`, each
construction of a type with a bare `invariant`, and the bare `ensures` of each
callable, one for its predicate. Only a bare guard has one: a guard with
`else`, a `invariant … else` construction included, writes no obligation
record, even where `GUARD-1` evaluates its predicate. An obligation record
has the fields of this table. The
[`check` payload](05-tooling.md#command-payloads) carries the same record
as JSON, field for field, under the JSON name.

| Field | JSON name | Type | Content |
| --- | --- | --- | --- |
| `declaration` | `declaration` | `Str` | the identity of the declaration that contains the site: the caller, the constructing declaration, or, for an `ensures`, the callable itself |
| `predicate` | `predicateIdentity` | `Str` | the identity of the guarded declaration |
| `kind` | `kind` | `@requires`, `@ensures`, or `@where`; in JSON the string without `@` | the guard |
| `span` | `source` | the span record; in JSON a `SpanDocument` | the site: the call or the construction, and for an `ensures` its predicate |
| `status` | `status` | `@passed`, `@refuted`, `@unknown`, or `@unsupported`; in JSON the string without `@` | the outcome of the discharge |
| `rules` | `ruleIds` | list of `Str` | the identifiers of the discharge rules used, in order: `GUARD-1` to `GUARD-7` of [Bare guards](02-type-system.md#bare-guards), and after a `GUARD-6` the `INT` identifiers of the [integer facts](#integer-facts) it used |
| `dependencies` | `dependencies` | sorted list of `Str` | the identity of the guarded declaration and of every declaration whose checked body or value the discharge read, without `declaration` itself |
| `counterexample` | `counterexample` | optional `Str`; in JSON a string or `null` | the canonical VIBON text of the refuting values |

`declaration` then `span` orders the obligations totally.
A refuted obligation is refuted by evaluation, so its `rules` are `["GUARD-1"]`.
Its counterexample is the [value encoding](06-runtime.md#values) of a record
keyed by the names the predicate reads, the guarded declaration's parameters or,
for an `ensures`, its result name, such as `{kind = @record fields = {x = 0i32}}`;
an anonymous `invariant` predicate gives the refuting value itself. For the
`ensures` of a contract member, `declaration` is the implementation member and
`span` is the contract's predicate, in the interface's module; its
`@contract.unproved` is at the implementation's `return`. An anonymous
callable is no declaration: for its guards, `declaration` and `predicate`
are both the declaration it is written in. A module value is
never generic, so its `typeInfo` is a closed type encoding.

The document is produced whenever the workspace resolves. It holds the
records of the local declarations whose header is decided and of the
implementations written in them, and the obligations of the sound
declarations ([identity](05-tooling.md#snapshot-claim-and-witness-identity)):
what rests on an error the checker recovered from is left out with it, and
nothing else is.

The example is shape only; the identity of `ExitCode` is a placeholder:

```vibon
{
  format = @types.v2
  moduleValues = []
  callables = [
    {
      declaration = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
      signature = {
        binders = []
        typeInfo = {
          kind = @proc
          parameters = []
          labels = [=]
          result = {
            kind = @declared
            path = @std.process.ExitCode
            seed = "sha256:213e3a01ef10d7c10032616f8ab0da9a97fb729b9f98d723f4beb3158a25e2ad"
            arguments = []
          }
          effects = {roots = []}
        }
      }
    }
  ]
  implementations = []
  obligations = []
}
```

**`@testRun.v2`** holds one suite result.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@testRun.v2` | required |
| `result` | atom | the suite's `@command.*` result |
| `tests` | list of test records in discovery order | every selected test |

A test record has `name` (`Atom`, the selector); `result` (a `@test.*` atom);
`failure` (optional record `kind = @assertion` or `@observation`,
`assertion: Str`, `expected: Str` optional, `actual: Str` optional,
`primarySpan`: span record, `observationError` optional record
`code: Atom`, the observation error `@tool.unsupportedValue`, and
`typeInfo: T` optional, the static type of the operand that could not be
shown); `trap` (optional record `trapCode: Atom`, `origin` optional, the
[source origin](06-runtime.md#audit-trace) of the trapping operation); and
`auditTrace` (the test's [`@auditTrace.v2`](06-runtime.md#audit-trace)
document).

```vibon
{
  format = @testRun.v2
  result = @command.ok
  tests = [
    {
      name = @tests.notes."counts the lines of a note"
      result = @test.passed
      auditTrace = {
        format = @auditTrace.v2
        revision = "sha256:5fdc01744c45544c5765d4ec386b7a45bb990bc4b4c0ca415493546c7f36c8ec"
        drivers = [{provider = @hostWorld.v2 version = "0.0.2"}]
        policies = [=]
        redaction = @none
        events = []
      }
    }
  ]
}
```

- Each test has its own complete trace; there is no suite-level trace. An
  invalid or unavailable test has an empty one. Diagnostics are not copied
  into test observations.
- An empty suite has result `@command.ok` and no tests.
- A host event is expected with `expect.hostEvent` and the event's atom. A test
  that exhausts its memory is `@test.exhausted`, and the run's observation keeps
  every other record. A case MUST NOT depend on the exact allocation at which
  memory runs out. A tool limit is expected as unknown, with the limit profile.
- An execution that traps records the code and the source origin, when one
  is known, and no value. Its completed events are kept. The absence of an
  event is never evidence that nothing external happened.

**`@targetRun.v2`** holds one run of a binary target, the observation of a
`workspaceRun` case. A case expects one with the key `expect.targetRun`, as
it expects a `@testRun.v2` document with `expect.testRun`.

| Field | Type | Meaning |
| --- | --- | --- |
| `format` | `@targetRun.v2` | required |
| `result` | atom | the run's `@command.*` result |
| `applicationCode` | optional `U8` | the code the entry returned; absent when it did not return |
| `stdout` | [bytes record](06-runtime.md#values) | every byte the program wrote to standard output |
| `stderr` | bytes record | every byte the program wrote to standard error |
| `startup` | list of startup records in processing order | one per processed leaf |
| `trap` | optional record `trapCode: Atom`, `origin` optional, the [source origin](06-runtime.md#audit-trace) of the trapping operation | the defect trap that ended the run |
| `auditTrace` | an [`@auditTrace.v2`](06-runtime.md#audit-trace) document | the run's whole trace, its startup events first |

A startup record has `binding` (the leaf's atom); `status` (`@released` for
a leaf that was acquired, since every acquired leaf of a finished run is
released, `@refused`, or `@failed`); and `failure` (optional atom, the code
of the startup diagnostic, present exactly when this leaf stopped startup).
A run that ends before startup, for a static error, has an empty `startup`
and a trace without events.

The example is shape only: its identities are placeholders, and the
events of its trace are left out.

```vibon
{
  format = @targetRun.v2
  result = @command.ok
  applicationCode = 0u8
  stdout = {kind = @bytes values = [104u8 101u8 108u8 108u8 111u8 10u8]}
  stderr = {kind = @bytes values = []}
  startup = [{binding = @out status = @released}]
  auditTrace = {
    format = @auditTrace.v2
    revision = "sha256:5fdc01744c45544c5765d4ec386b7a45bb990bc4b4c0ca415493546c7f36c8ec"
    target = @hello
    drivers = [{provider = @hostWorld.v2 version = "0.0.2"}]
    policies = [=]
    redaction = @none
    events = []
  }
}
```

### Rule identities and example coverage

A rule identity is a section prefix and a descriptive suffix in lower case
with hyphens. The prefixes are `CHARTER`, `SRC-READER`, `SRC-CALLS`,
`SRC-DECL`, `SRC-EXPR`, `SRC-FMT`, `TYPE-NOMINAL`, `TYPE-NAMES`,
`TYPE-INFER`, `TYPE-GENERIC`, `TYPE-INTERFACE`, `TYPE-CONVERT`,
`TYPE-CONTROL`, `EFFECT`, `PROJECT`, `TOOL`, `RUNTIME`, `DIAG`, `CONTRACT`,
and `GRANT`, each under `V1-` or `V2-`. A `V1` identity is kept only for a
rule that did not change. A changed or new rule gets a `V2` identity. An
identity is never reused; a removed rule stays in the index as retired.

Every accepted source example in this specification is a corpus case, or is
marked schematic when it is not complete grammar. Every error rule has a
focused negative case. Marking a required behavior schematic does not
implement it.

## Required coverage

These are minimum obligations. None of these tests exists yet.

1. **Reader and format.** Every literal category and the Unicode boundaries;
   whitespace separation; unmatched and crossed closers; malformed names and
   retired forms; recovery followed by a valid declaration; source and data
   kept apart by extension; comments and doc strings; every byte kept in the
   tree; formatting is idempotent and renames and reorders nothing.
2. **Registry.** Every code is produced by a focused case and has exactly
   one entry; levels, domains, and fix capabilities match; result and format
   atoms are not entries; fixes respect revisions.
3. **Names and graphs.** Separate namespaces; field reads against paths;
   import names and `as`; private access; no shadowing; prelude
   reservations; source-identity and case collisions; link escapes; cycles
   of imports, packages, startup recipes, and module values rejected;
   recursive functions and finite recursive types accepted.
4. **Bindings and patterns.** `let` with and without a written type; names
   visible only after the binding and absent in `otherwise`; sibling scopes reuse
   names; exact-length list and tuple patterns; omitted record fields;
   constants against binders; `_`; parameter patterns that cannot fail;
   coverage and unreachable arms for variants, `Bool`, products, and open
   literal types; no coverage inferred from a `invariant` predicate; a constant
   construction the checker evaluates, with unknown and refuted
   counter-cases.
5. **Control and inference.** `return` on every path; nested returns leave
   the nearest callable; tests reject `return` and `try`; `let … otherwise` whose
   `else` cannot complete; `Never`; `try` on `Option` and `Result` with the
   exact error type; expected types flow inward only; an ignored fallible
   value against an explicit discard; ambiguous numbers, empty collections,
   and generics; no numeric promotion.
6. **Applications and values.** Any expression as callee; operands in
   written order; labels and defaults; captures; constructors and wrong
   arity, unknown, and repeated fields; projection and lookup add no effect;
   constructors and projections are not function values; same shape,
   different declared type; record identity ignores field order while
   evaluation keeps written order; dict keys, later duplicate wins, key
   order, canonical encoding; empty list and dict with and without context.
7. **Interfaces and generics.** Abstract and default members; missing
   member and choice, unknown and repeated member and choice, overridden
   default, overlap, and orphan errors; one bound per parameter; applied
   and labelled bounds, a label bound to a parameter with its inferred
   choice and its agreement failure; receiver and destination dispatch with
   the complete substituted result, `TryFrom` with two sources and two
   error choices included; distinct identities for applied interface,
   receiver, and member; `From` and `TryFrom` overlap and the fixed
   conversion error; no call-site type arguments; the two widenings, with
   no chaining, no container covariance, a differing label rejected, and
   never from an interface value; an interface value implements no
   interface; `Self` results in the `Self` map allowed, `Self` elsewhere in
   a result rejected at the declaration, and other `Self` inputs rejected
   through an interface value; a label in an `impl` target rejected; a
   choice naming an associated type of its own `impl` rejected. No
   algebraic law is assumed of a user `Ordered` or `Equatable`.
8. **Pure library.** Shared `Iter` algorithms; `next` returns a remainder of
   the same type; lazy `map`, `filter`, `skip`, `take`; strict left `fold`;
   short-circuit operations do not drain; explicit implementations for
   `List`, `Dict`, `Str`, `Option`, `Bytes`; `Ordered` defaults with one
   comparison and left-biased ties; the shared lexicographic helper; ASCII
   `trim`; eager `Bool` operations against `if`. `Result` is not iterable.
9. **Contracts.** Each discharge rule and each integer fact, with a passing
   and a nearest failing case; bare `requires`, `ensures`, and `invariant`;
   unproved and refuted; the certified fragment, with a call of a total
   compiler primitive evaluated on constant operands; every return, including
   through `try`; a rejected `requires … else` skips the body and `ensures`;
   an `ensures … else` consequence differs from the candidate, is evaluated
   once, and is not checked again; a constant `invariant … else` error, with the
   constructor's type unchanged when the check is folded; no circular proof,
   no proof from samples; conversion to a callable type keeps `else` guards
   and rejects a hidden bare `requires`.
10. **Effects and authority.** Complete rows through callbacks, records,
    closures, and plans; owner plus additive row on interface members; no
    `await` in a `fn`; building against running a plan; guards with `else`
    run on each `await`; each `await` is a new invocation, with no implicit
    retry; wrong, omitted, and duplicate rows; shortest witnesses; required
    and optional grants; brands; forged, stale, and foreign grants;
    narrowing against interface views; limits never reset.
11. **Policies and drivers.** Whole rules stay correlated; restriction keeps
    the parent; normalization and size limits; a read-only directory chosen
    at run time with a `.txt` rule; the real name of an entry; a rejected
    `RelativePath` is `(ScopeError.invalidPath)`; prefix by names, not by
    string; reparse points, links, mounts, renames, and a
    replaced root; no cached intermediate handle; hard-link and
    opened-object limits shown at approval; shared counters under siblings.
    The reserved HTTP rules: correlation, prefixes, queries, rebinding, and
    redirects. Passing in the fake world does not qualify a real adapter.
12. **Host registry and entry.** Every operation, with success and each
    typed error, in fresh worlds; standard input read twice; output captured
    under test; sorted directory entries; create and replace; invalid paths
    and text; present and absent variables; exact arguments; fake clock
    steps and random vectors. Events are recorded once, in order; a trap or
    exhaustion invents no event; projections restore no authority. The
    startup order on a permuted `grants` dict in which acquiring the first
    ready leaf makes a lexically earlier leaf ready; startup failure;
    optional absence, including an absent `source` leaf; release order; and
    non-zero exit codes stay distinct from tool exits and traps.
15. **Persistent data.** Every schema of this specification decodes its
    example and round-trips it to identical canonical bytes; every hash
    vector; both float widths round-trip through `@value.v2`, including
    `-0.0`, the three non-finite values, and a NaN with a payload
    canonicalized to `@nan`; decoded-key duplicate detection across
    spellings; an unsuffixed number typed by its slot and rejected by a slot
    without a number type; the validation order, one fault reported once;
    the source-preserving formatter keeping comments and order where
    canonical serialization does not.
13. **Runtime and native.** Tail calls through direct, indirect, and
    cross-module callees, closures, interface members, and `return await`
    reuse their activation for at least 100,000 transfers. Non-tail
    recursion 100,000 deep completes within context memory, with no native
    stack frame per activation. Unbounded recursion ends in the memory host
    event. Deep release is iterative; live and peak storage are accounted at
    counts that differ by ten; module values initialize once per run. A
    pending `ensures … else` or widening prevents a tail transfer.
    A built executable exits with the four fixed statuses of its platform for
    its own endings and passes application codes through; invocation ordinals
    and source origins agree across executors; an interface value round
    trips through `@value.v2` with its held type, and one holding a callable
    gives the observation error.
14. **Tooling and approvals.** One engine and one revision across CLI and
    MCP; exact, recovered, and unavailable facts; roles by slot; stable
    implementation identities; bounded output; schema validation; stale and
    replaced plans and a dirty tree rejected; a changed policy, test body,
    helper, fixture, or selection stated as voiding the approval that pinned
    it, and refused under a pin, while the code under repair stays editable;
    no identity change on a body edit, and a visible one on rename or move;
    edits across files written document by document under one exclusive
    hold, each replacement atomic, every vibra command reading before or
    after; an interrupted write reported with each document's `written` and
    `durable`, never as applied when a move failed; vendored and escaping
    paths denied; MCP permissions make no grant.

## Conformance profiles

A profile is a versioned statement of what a tool supports. It is not a
dialect and not a release number. A valid feature outside a profile is
reported unavailable; the same source never means something else under a
smaller profile.

| Profile | Covers | Case operations |
| --- | --- | --- |
| `readerV2` | the source and VIBON readers, recovery, canonical format, syntax diagnostics | `reader` |
| `staticV2` | `readerV2` plus names, types, guards, effect rows, project and binding validation | `projectDecode`, `sourceGraph`, `resolve`, `workspaceCheck` |
| `interpreterV2` | `staticV2` plus reference execution, the operation registry, fake and system worlds | `interpret`, `eval`, `workspaceRun`, `workspaceTest` |
| `toolingV2` | `staticV2` plus the query, edit, schema, CLI, and MCP contracts in the reported inventory | `format`, `query`, `edit` |
| `nativeV1` | `staticV2` plus verified execution IR, the native runtime, code generation, linking, launch, and native observations | `workspaceBuild`, `driverBuild` (test-only), plus the executable cases of `interpreterV2` on native code |
| `fullV2` | everything a release requires: language, library, projects, tooling, interpreter, and native targets | none of its own: it includes every profile |

Each [case operation](#case-operations-and-inputs) is the own operation of
exactly one profile. A case names the profile its operation belongs to; a
case manifest that names any other is malformed, and loading the corpus
rejects it. A profile that
includes another covers that profile's operations as well. The
[`help` inventory](05-tooling.md#command-payloads) is derived from this
table: a command's `profiles` are the profiles of the operations it offers.
`help` and `reference` offer no case operation; their own operations `help`
and `reference` belong to `toolingV2`, whose CLI contract covers them.

`nativeV1` does not include `interpreterV2`; a differential gate needs
both. The interpreter serves `run`, `test`, `eval`, and compile-time
evaluation.

### Differential execution

An executable case is an `interpret`, `workspaceRun`, or `workspaceTest`
case whose program the check accepts, however its run ends. It has one
expected result, written from the
specification, and not one per backend.

- Each required executor runs it in its own fresh, equivalent world. The
  comparison covers canonical values, exit codes, typed errors, assertion
  outcomes, trap codes and origins, startup results, and the ordered audit
  events. For a `workspaceRun` case the compared observation is the
  `@targetRun.v2` document, and executors agree when the documents are equal
  as decoded values, the `message` of a `failure` aside. A mismatch names
  the executor and the first difference.
- The executors are the interpreter and native code, with the execution-IR
  stepper used to isolate lowering defects.
- The harness records how a native run ended, and the comparison reads the
  ending there. The record holds the application code of an entry that
  returned, and no code for any other ending, so the two stay distinct where
  they have the same [exit status](06-runtime.md#entry-outcome). The status
  MUST be the one the recorded ending has on that platform. It decides an
  ending by itself only between memory exhaustion and refused admission, when
  the record is the same for both. A process that a signal terminated has no
  exit status, and its run fails the comparison, whatever it wrote.
- Every stepper and native case runs with an unbounded scheduler quota and
  with a quota of one. The observations MUST agree. Equal step counts
  between engines are not required.
- A memory or tool limit is recorded, and is never a portable threshold or
  a proof of termination.
- v0.0.3 MUST qualify on Windows x64 (`x86_64-pc-windows-msvc`), Linux
  x86-64 (`x86_64-unknown-linux-gnu`) and macOS arm64 (`aarch64-apple-darwin`).
  Each host MUST run every executable case under both `interpreterV2`
  and `nativeV1`. Keep one manifest and one expectation per case.
  Count the profile that actually ran it. A more inclusive handler,
  a successful build or a stepper result cannot substitute for either run.
  The stepper MUST also match to localize lowering defects.
- A missing, pending, unavailable, unexpectedly unknown or mismatched
  required result MUST fail that target. Expected memory exhaustion
  counts as a match only with the complete observation for its operation,
  including the host event and any required diagnostics or records.
- Every admitted source form lowers, verifies, and emits completely, or the
  profile fails. A program is never partly executed.
- The parity inventory lists every executable case once, with its owner. A
  listed match that fails, fails the gate. The parity inventory is
  `conformance/native-parity.tsv`: one row per executable case, one column
  for the stepper and one per platform, each cell `matched` or `pending`
  with its owner.
- A new feature updates the IR instruction, its verification, the runtime,
  lowering, the stepper, the generator, the observations, and the cases
  together.
- For each natively accelerated library function, shared sample vectors
  compare the interpreter running its Vibra body, the interpreter and native
  runtime running the accelerator, and a native executable. Agreement on
  those vectors is sampled evidence, not proof.

The runner reports, per profile and executor, the counts of passed, failed,
unknown, and unavailable cases. A case is unknown when its observed verdict
is `unknown` and it expects another verdict. There is no "skipped" count
that reads as success, and a missing executor is reported missing. Expected
results are never regenerated from native or stepper output to make a
failure pass.

## Required implementation suites

Two independent suites are mandatory.

- **Host-language tests** cover algorithms, parsers, adapters, and failure
  paths.
- **Vibra conformance tests** cover observable language, project, tooling,
  and runtime behavior. Continuous integration runs the corpus through a
  real profile handler in its own job; a failed, unknown, or unavailable
  required case fails the job.

Both run offline once dependencies are acquired. Required jobs:

- formatter idempotence;
- every JSON producer against its schema;
- decode and canonical round-trip of every persistent format;
- every example of this specification;
- interpreter and native parity;
- reproducible builds from two clean checkouts at different paths, with
  pinned toolchains;
- a snapshot per registry major version that fails if an existing row
  changes;
- architecture tests that semantic, checking, lowering, and execution code
  reaches host effects only through the registry and provider path.

Fuzzing covers the lexer and parser recovery, formatting, the project, lock,
build, policy, approval, and world decoders, CLI and MCP inputs, the
external registry, the execution-IR verifier, and artifact admission. A
finding is closed by a reduced regression case, never by ignoring a seed or
loosening a decoder.

When concurrency is added, its suites add recorded schedules, backpressure,
exit, late replies, ownership stress, and evidence of real progress on two
workers. A replay that passes does not show that every interleaving was
explored.

## Full conformance gate

A `fullV2` claim requires all of the following.

- The linked evidence of every milestone the release requires.
- No contradiction between chapters and no placeholder decision.
- Every example classified and exercised.
- A complete registry with one entry per code.
- Every machine schema versioned and validated by its producer.
- Every persistent format validated and round-tripped.
- Both suites passing on the published platforms.
- Complete [interpreter and native parity](#differential-execution) on
  every required host, unchanged by yielding. A pass on one host MUST NOT
  cover a missing result on another.
- Reproducible offline builds from different paths, before signing.
- Canonical formatting of the repository's own source.
- An audit of target, driver, policy, and authority admission.
- A statement of what the release supports and excludes.

Passing tests is necessary and not sufficient. These properties need a
written review, each with a named owner: no ambient effects in source, sound
removal of discharged guards, no amplification of grants, private
representations kept private, a closed set of host operations, confinement
to the opened object, and no access to the native bridge from outside it.

A model-writing pilot of the syntax is not conformance, driver feasibility,
a security proof, or the clean-machine acceptance of the CLI.

## Exclusions and retired surfaces

Not part of this language, and not accepted under any compatibility mode:

- untagged unions and implicit union inference;
- type ascription and `as` narrowing;
- tuple indexing and variadic calls;
- loops and assignment;
- call-site type arguments;
- a source form for declaring diagnostics;
- traps for failed guards, for integer division, and for unobservable
  values;
- grants made from decoded data;
- proof by sample, a general solver, and cost guarantees;
- static identity of a resource instance.

Their codes are retired and never reused: the union, `as`, narrowing, and
tuple-index codes, the redundant-return code, `@style.argumentOrder`,
`@runtime.divisionByZero`, `@runtime.unobservableFunction`, and
`@syntax.retiredForm`, because the toolchain never detects a retired
surface.

Full conformance does not claim an operating-system sandbox for foreign
native code, freedom from toolchain or host failure, exploration of every
schedule, or recovery of every service from a crash.
