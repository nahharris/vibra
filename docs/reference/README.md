# Reference documents

The toolchain prints its reference documents itself, with
`vibra reference KIND`. Each document is computed at the call from the
implementation's own tables: the reader's grammar tables, the diagnostic
registry, the support inventory, the published schemas, and the card
template and checked examples the toolchain embeds. The command
takes no snapshot and reads no file of the workspace, so it prints the same
document in any directory, and its JSON envelope has a `null`
`workspaceRevision`. Nothing generated is committed: this file is the one
file under `docs/reference/`, and it names the command that prints each
document.

In the human format the command prints the document alone, so redirecting
its output writes a file. In the JSON format the envelope's `reference`
payload holds the document as `text`, with its `kind` and its `format`
(`@vibon`, `@json`, or `@markdown`). A `@vibon` document is a closed record
whose first field `format` names its version, in canonical VIBON laid out by
the formatter's rules and ending with one line feed; reading it and
serializing it gives its canonical bytes. Any other `KIND` is invalid input.

## Kinds

### `grammar`

`vibra reference grammar` prints the grammar tables of the reader as one
`@referenceGrammar.v2` record: `reservedWords`, every reserved word;
`constructs`, each opener with its typed closer; `sections`, the section
keywords in canonical order; `admissibleSections`, the sections each
declaration kind admits, in canonical order, where `anonFn` and `anonProc`
are the anonymous `fn` and `proc`; `tagSets`, the closed tag set of each
section whose operand is a tag; `typeHeads`, the reserved type heads; and
`expressionWords`, the reserved words that are ordinary tokens of an
expression.

### `diagnostics`

`vibra reference diagnostics` prints the diagnostic registry as one
`@referenceDiagnostics.v2` record whose `diagnostics` list holds one record
per code, in registry order: `code`, `level`,
`domain`, `summary`, and `fixCapability`, each as the registry holds it.
This is the record `vibra query` answers for a code.

### `commands`

`vibra reference commands` prints the command inventory as one
`@referenceCommands.v2` record whose `commands` list holds one record per
line of the command surface, in its order: `command`,
`operations`, `profiles`, `supported`, and `schemaIds`, the capability
`vibra help` answers in its JSON payload. A command this release does not
support is listed with `supported: false` and empty lists.

### `schemas`

`vibra reference schemas` prints every published JSON Schema as one JSON
object from each schema identifier to the schema, exactly as the toolchain
embeds it and validates its own output against it.

### `card`

`vibra reference card` prints the syntax card, in Markdown: the shape of a
module, its values and types, declarations, statements, patterns, guards,
procedures, plans, and grants, and an example. The card is rendered from a
template embedded in the toolchain, and every list it gives (the
constructs with their closers, the section keywords, the sections each
declaration kind admits, the tag sets, the reserved words, the type heads,
the expression words, the prelude names, and the modules of the standard
library) comes from the `grammar` document and the standard library's
manifest, never from the template. Every code block of the card is a
checked example the toolchain accepts.

### `examples`

`vibra reference examples` prints the checked examples as one
`@referenceExamples.v2` record whose `examples` list holds one record per
example, in the order of the toolchain's table: `path`, `verdict`, `codes`,
and `source`. Each example is a module embedded in the toolchain, checked
as the one module of a one-module library workspace; `verdict` is its
registered verdict, `@accepted` or `@refuted` among them, and `codes` the
codes of every diagnostic its check reports, in order. The negative
examples are the shapes models write wrongly: a record bound with a tuple
pattern, a name used without its import, and a module header. A host test
of the toolchain checks every example and fails when its verdict or codes
differ from the registered ones.
