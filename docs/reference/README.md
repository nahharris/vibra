# Reference documents

The toolchain prints its reference documents itself, with
`vibra reference KIND`. Each document is computed at the call from the
implementation's own tables: the reader's grammar tables, the diagnostic
registry, the support inventory, and the published schemas. The command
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

`vibra reference card` is not available in this release: the command
answers `@command.unavailable`.

### `examples`

`vibra reference examples` is not available in this release: the command
answers `@command.unavailable`.
