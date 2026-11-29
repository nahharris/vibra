# Step 03: atom-parts

Kind: vertical. The atom of chapters 01 and 04 gains two kinds of part
beside the word: a string literal, and one literal value of the data
grammar in parentheses. The lexer and the parser build the atom as a node
whose canonical text is one spelling; the formatter prints it with no space
inside and removes layout inside a parenthesised part; the VIBON reader
and writer, constant patterns, tag operands, and entity references treat
the new parts as Q62 rules. Nothing else about atoms changes, and the
run-time crates are not touched: the interpreter and the native backend
hold an atom as its canonical text, which the reader now guarantees unique.
Depends on: 02.
Crates: `vibra-syntax`, `vibra-fmt`, `vibra-resolve`, `vibra-conformance`,
`conformance/cases`.

## Prerequisites

- Read: [01 Lexical structure](../../../../spec/01-source-language.md#lexical-structure)
  and [01 Atoms](../../../../spec/01-source-language.md#atoms) as the batch
  leaves them; [04 Decoded values and canonical bytes](../../../../spec/04-programs-and-packages.md#decoded-values-and-canonical-bytes)
  (the data grammar, "Canonical serialization");
  [01 Canonical format](../../../../spec/01-source-language.md#canonical-format);
  [06 Values](../../../../spec/06-runtime.md#values) (an atom's encoding);
  [architecture](../architecture.md) risk 14; [questions](../spec-questions.md)
  Q48, Q62.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-syntax/src/lexer.rs:268` | `pub(crate) fn is_atom(text: &str) -> bool {` | the flat production the new one replaces |
| `crates/vibra-syntax/src/lexer.rs:352` | `'@' if next.is_some_and(continues_word) => {` | where `@` starts an atom; gains `"` and `(` |
| `crates/vibra-syntax/src/data.rs:535` | `TokenKind::Atom if is_atom(text) => DataValue::Atom(text.to_owned()),` | the VIBON reader's atom, which becomes a node with parts |
| `crates/vibra-syntax/src/source/declaration.rs:81` | `pub struct Atom<'a> {` | the typed view of an atom and its `parts()` |
| `crates/vibra-syntax/src/cst.rs:278` | `TokenKind::Atom => Self::Atom,` | the `@atom` kind of the lossless tree |
| `crates/vibra-syntax/src/source/types.rs:825` | `SyntaxKind::Atom => Atom::of(self.head, text).map(TypeForm::Atom),` | an atom in type position (a singleton), unchanged in meaning |
| `crates/vibra-ir/src/encode.rs:149` | `fn write_atom(out: &mut String, path: &str) {` | the writer that prints an atom's text as given: it needs the canonical text and nothing else |
| `crates/vibra-interp/src/encode.rs:180` | `(Type::Atom \| Type::AtomSingleton(_), Repr::Atom(atom)) => {` | the interpreter holds an atom as text and compares by text |
| `crates/vibra-lower/src/lib.rs:804` | `Value::Atom(name) => self.constant(Constant::Atom(name.clone()), dest)?,` | the native backend stores an atom constant as its bytes |
| `crates/vibra-resolve/src/imports.rs:1` | `//!` | the entity references a `use` locator makes; a string or value part names no entity |

Proposed: `vibra_syntax::lexer` lexes `@` followed by `"` or `(` as the
start of an atom and the parser builds `SyntaxKind::Atom` as a node whose
children are the parts (a word leaf, a string leaf, or a parenthesised
value node); `Atom::parts()` returns typed parts (`Word`, `Text`, `Value`);
`Atom::canonical()` the one spelling; `DataValue::Atom` holds the canonical
text; the formatter's atom layout.

## Files owned

- `crates/vibra-syntax/src/lexer.rs`
- `crates/vibra-syntax/src/data.rs`
- `crates/vibra-syntax/src/cst.rs`
- `crates/vibra-syntax/src/source/declaration.rs`
- `crates/vibra-syntax/src/source/expr.rs`
- `crates/vibra-syntax/src/source/pattern.rs`
- `crates/vibra-syntax/src/source/types.rs`
- `crates/vibra-syntax/src/source/shape.rs`
- `crates/vibra-syntax/tests/it/lexer.rs`
- `crates/vibra-syntax/tests/it/data.rs`
- `crates/vibra-syntax/tests/it/atom.rs`
- `crates/vibra-fmt/src/data.rs`
- `crates/vibra-fmt/src/expr.rs`
- `crates/vibra-fmt/tests/it/atom.rs`
- `crates/vibra-resolve/src/imports.rs`
- `crates/vibra-resolve/tests/it/atom_parts.rs`
- the case directories of the matrix below

## Ordered tasks

1. The lexer: `@` followed by a letter, a digit, `_`, `"`, or `(` starts an
   atom. A word part is lexed as today; a string part is the string token;
   a `(` opens a parenthesised part that the parser reads as one `data`
   value of chapter 04 and closes at the matching `)`. The atom is a node,
   `SyntaxKind::Atom`, whose children are its parts and the `.` and
   parenthesis punctuation; a word-only atom keeps one leaf child so every
   existing consumer of `Atom::text()` reads the same text. Faults:
   `@a.`, `@1`, `@a.(b)` (an identifier is not a literal), `@a.("b")` (a
   string part is written as a string literal), `@thing(0)` (a
   parenthesised value is a whole part, so `(` after a word is an
   application, not a part), and an unclosed `(` are `@syntax.invalidName`
   over the atom (Q62). Invariant: the concatenation of the token texts is
   the source; no second tokenizer.
2. `Atom::parts()` returns `Vec<AtomPart>` with `Word(&str)`,
   `Text(String)` (decoded), and `Value(DataValue)`; `Atom::canonical()`
   returns the one spelling: a word as itself, a string as its canonical
   string literal, a value as `(` plus the canonical VIBON text plus `)`,
   joined by `.` with no space. Two atoms are equal when their parts are
   equal in order and kind; the canonical text decides it. Invariant: equal
   atoms have equal canonical texts and different atoms different ones.
3. The VIBON reader (`data.rs`): `DataValue::Atom` holds the canonical
   text; a part's value is read by the same `data` production; nesting
   counts toward the source nesting limit, one level per part. The VIBON
   writer prints the canonical text. The formatter: an atom is printed as
   its canonical text, so layout inside a parenthesised part is removed
   (`@a.( 1 )` to `@a.(1)`) and a comment inside it is kept before the atom
   as a comment the formatter moves out of the token, as it treats a
   comment inside any bracketed form. Invariant: formatting an atom is
   idempotent.
4. Nothing else changes (Q62): a constant pattern matches an atom by
   equality of canonical texts; a tag operand must still be a member of its
   closed set, and a tag with a string or value part is `@syntax.invalidForm`
   over the section as any other operand is; a `use` locator with a string
   or value part names no entity and is `@module.unknownPath` at the
   locator; an atom in type position is still the singleton of its
   canonical text. `vibra-ir`, `vibra-interp`, `vibra-lower`, and
   `vibra-native` are not changed: each receives the canonical text, which
   is what it already stores and compares.
5. The chapter's examples and every corpus case still read; the new rows
   below are added.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| three kinds of part, distinct | a word; a string; an integer, an atom, a record, a list, a dict in parentheses; a nested atom; against: an identifier in parentheses, a string in parentheses, a value after a word with no dot, a trailing dot, a leading digit |
| one canonical text | the same atom spelled with layout inside a part; against: `@a.b` and `@a."b"`, which are two atoms |
| nothing else changes | a tag operand; a `use` locator; a constant pattern; a type singleton |

## Test matrix

Cases under `syntaxV2` (`parse`), `staticV2` (`check`), and `toolingV2`
(`format`), as the row says; a row with no case id is a host test.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `V2-TOOL-atom-word-parts` | positive, `parse` | `let a: Atom be @some.nested.atom endlet` | one `@atom` node with three word parts; the tree equals the one the reader built before this step | 01 Atoms: "A part is a word" |
| `V2-TOOL-atom-string-part` | positive, `parse` | `@tests.main."counts"` as a value | an atom with two word parts and one string part | 01 Atoms: "a string literal" |
| `V2-TOOL-atom-value-parts` | positive, `parse` | `@(0).(0).(1)`, `@(@(@a))`, `@some.(@nested.atom)`, `@({key: @value key2: "value2"})` | each one atom whose parenthesised parts are the values written | 01 Atoms: "one literal value of the data grammar in parentheses" |
| `V2-TOOL-atom-data-document` | positive, `format` of a `.vibon` | `@"some/file/path.vibon".targets.(@gate).effects` | reads as one atom; the canonical text is the input | 04: "an atom's parts are words, strings, or parenthesised values of this grammar" |
| `V2-TOOL-atom-word-after-value-invalid` | negative, `parse` | `@thing(0).foo` | `@syntax.invalidName` over the atom | 01 Atoms: "a parenthesised value is a whole part" |
| `V2-TOOL-atom-identifier-part-invalid` | negative, `parse` | `@thing.(other)` | `@syntax.invalidName` | 01 Atoms: "never an identifier and never an expression" |
| `V2-TOOL-atom-brace-part-invalid` | negative, `parse` | `@this{is: "not"}` and `@neither.["this": @is]` | `@syntax.invalidName` over `@this`, then an `@syntax.invalidForm` as the brace stands alone; the same shape for the second | 01 Atoms: the production |
| `V2-TOOL-atom-string-in-parentheses-invalid` | negative, `parse` | `@a.("b")` | `@syntax.invalidName` over the atom | 01 Atoms: "a string is written as a string literal and never in parentheses" |
| `V2-TOOL-atom-trailing-dot-invalid` | negative, `parse` | `@a.` and `@1` | `@syntax.invalidName`, as before | 01 Atoms: "as `@a.` and `@1` are" |
| `V2-TOOL-atom-word-and-string-differ` | positive, `check` | `match x case @a.b … case @a."b" …` over an `Atom` scrutinee | two distinct constant patterns, no redundancy diagnostic | 01 Atoms: "`@a.b` and `@a."b"` are different atoms" |
| `V2-TOOL-atom-layout-inside-part` | positive, `format` | `@a.( 1 )` and `@a.({ k: 1 })` | formatted to `@a.(1)` and `@a.({k: 1})`; formatting again gives the same | 01 Atoms: "white space inside the parentheses is layout the formatter removes" |
| `V2-TOOL-atom-nesting-limit` | boundary, `parse` | an atom whose part nests lists 1,024 deep | `@tool.limitExceeded` naming `sourceNesting`, as any value | 01 Atoms: "counts toward the source nesting limit" |
| `V2-TOOL-atom-tag-operand-unchanged` | negative, `check` | `visibility @"public"` | `@syntax.invalidForm` over the section | 01: "It MUST be a member of that section's closed tag set" |
| `V2-TOOL-atom-use-string-part` | negative, `check` | `use @app."math" enduse` | `@module.unknownPath` at the locator | 01 Atoms: "a part that is a string or a value names no entity" |
| `V2-TOOL-atom-constant-pattern-value-part` | positive, `check` and `interpret` | a `match` with the arm `case @k.(1)` applied to `@k.(1)` and to `@k.(2)` | the first matches, the second falls through | 01 Atoms: equality of parts in order |
| `V2-TOOL-atom-singleton-type` | positive, `check` | `let a: @tests.main."counts" be @tests.main."counts" endlet` | accepted: the singleton of the canonical text | 02: atom singleton types |
| encoding round trip | positive | `@value.v2` documents holding atoms of each part kind | decode and encode give the canonical text; `vibra-ir`'s `write_atom` is unchanged | 06 Values |
| canonical equality | positive | the host test over `Atom::canonical()` for every row above | equal atoms have equal texts and different atoms different ones; `@a.b` differs from `@a."b"` | Q62 (1) |
| run-time crates untouched | positive | `git diff --stat crates/vibra-ir crates/vibra-interp crates/vibra-lower crates/vibra-native` | empty | architecture, section 1 |
| JSON validates | positive | every envelope of the rows above | validates | 05 |

## Diagnostics and schema changes

Codes: `@syntax.invalidName` (its wording widens to the three kinds of
part), `@syntax.invalidForm`, `@module.unknownPath`. Schema: none; the
`Atom` type of every schema admits the new parts by its canonical text.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-resolve -p vibra-ir -p vibra-interp -p vibra-types -p vibra-lower -p vibra-exec -p vibra-host -p vibra-workspace -p vibra-schema -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; every crate that depends on `vibra-syntax` is in the test
line; the corpus counts grow by the rows above and nothing else changes.

## Stays unavailable

Nothing of this step. A subject that uses the new parts is read by step 09.

## Excluded

Subjects and slots (09); the selector (04); any change to the run-time
representation of an atom.

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id of this
      step.
- [ ] The report quotes the lexer's start rule for `@` and the parser's
      atom node, and shows the `git diff --stat` row empty for the run-time
      crates.
- [ ] The validation commands exit 0.
