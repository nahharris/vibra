# Step 07: canonical-text

Kind: vertical. The canonical source text of one node: the formatter's
tokens with comments dropped and the one layout rule of Q2. It is the text
every claim and witness hashes; it promises the equivalences of that normal
form and no other. The same layout rule, in one function of `vibra-syntax`,
derives the anchor name of an `impl` block from its target's tokens, which
the resolver, the checker, and the slot resolver share, so the anchor, the
key a checked choice records, and the `impl."…"` subject never disagree
(Q46).
Depends on: 02, 03.
Crates: `vibra-syntax`, `vibra-fmt`, `vibra-resolve`, `vibra-types`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  (the vectors); [04 Decoded values and canonical bytes](../../../../spec/04-programs-and-packages.md#decoded-values-and-canonical-bytes)
  ("Canonical serialization"); [01 Canonical format](../../../../spec/01-source-language.md#canonical-format);
  [01 Literals](../../../../spec/01-source-language.md#literals) (doc
  strings are delimited by `"""`); [02 Declared types](../../../../spec/02-type-system.md#declared-types)
  (the `impl` anchor as the batch leaves it);
  [02 Implementations](../../../../spec/02-type-system.md#implementations)
  (the key); [questions](../spec-questions.md) Q2, Q6, Q46.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-fmt/src/lib.rs:43` | `pub fn format_document` | the formatter whose token stream the text is taken from |
| `crates/vibra-syntax/src/cst.rs:370` | `pub fn leaves` | the leaves of a node in order |
| `crates/vibra-syntax/src/cst.rs:364` | `pub fn text` | a leaf's text |
| `crates/vibra-syntax/src/source/section.rs:46` | `pub struct Construct` | the node of one declaration |
| `crates/vibra-resolve/src/identity.rs:202` | `pub fn implementation_name(text: &str) -> String {` | the anchor's name, which collapses white space in raw text and becomes the canonical text of the target's tokens |
| `crates/vibra-resolve/src/lib.rs:80` | `let name = implementation_name(written);` | the resolver's call, which passes the raw span's text and passes the target's tokens afterwards |
| `crates/vibra-types/src/check/interfaces.rs:1003` | `let target = block.target().map_or("", \|target\| {` | the checker's raw target text, which becomes the target's tokens |
| `crates/vibra-types/src/check/interfaces.rs:1011` | `let implementation = self.implementation_identity(module, &host, target);` | the checker's call that names the block for a choice |

Proposed: `vibra_syntax::canonical::canonical_tokens(tokens) -> String`;
`vibra_fmt::fragment::canonical_text(document, node) -> Option<String>`,
`canonical_ordinals(document, node)`, the map from each source token's span
to its ordinal in the canonical text or none, and
`canonical_declaration_text(document, construct)`;
`vibra_resolve::identity::implementation_name(target: &[Token])`.

## Files owned

- `crates/vibra-syntax/src/canonical.rs`
- `crates/vibra-syntax/tests/it/canonical.rs`
- `crates/vibra-fmt/src/fragment.rs`
- `crates/vibra-fmt/tests/it/fragment.rs`
- `crates/vibra-resolve/src/identity.rs`
- `crates/vibra-resolve/src/lib.rs`
- `crates/vibra-resolve/tests/it/anchor.rs`
- `crates/vibra-types/src/check/interfaces.rs`
- `crates/vibra-types/src/check/tests/anchor.rs`

## Ordered tasks

1. `canonical_text`: format the document, locate the node's image in the
   formatted tree (the formatter keeps every token, so the node's token
   sequence is found by position in the leaf order), drop comment and
   whitespace leaves, and join the token texts by the one rule: one space
   between two adjacent tokens, except none after `(`, `[`, `{`, none
   before `)`, `]`, `}`, none before `:` and one after it, none between
   a postfix operand and its application `(` or its `.`, and none inside an
   atom, which is printed as its canonical text (step 03) and counts as one
   token. `canonical_ordinals(document, node)` gives, for each source token
   of the node, its ordinal in that text, or none for a token the formatter
   drops (a comment, the keyword and braces of an empty section), read from
   the same image, so the witness of step 13 maps a use's or a choice's
   origin span to its ordinal after normalization. A document the formatter
   returns unchanged because of recovery gives `None`.
   Invariant: the text has no line ending outside a token and no comment,
   and the tokens are the formatter's.
2. Every token keeps the spelling the formatter gives it: a doc string
   (with its line endings), a string or character literal (an escape stays
   an escape), a number with its suffix; an atom is the one token the
   formatter respells, printed as `Atom::canonical()` (step 03), so
   `@a."\u{41}"` and `@a."A"` are one text. The report records this as the
   consequence of Q2, Q6, and Q62: two spellings of one scalar are two
   texts, and two spellings of one atom are one.
3. Iterative over the tree; no recursion proportional to source nesting
   beyond the formatter's own.
4. `vibra_syntax::canonical::canonical_tokens(tokens)`: the one layout rule
   of Q2 over a run of tokens, comment and whitespace leaves dropped, every
   token's spelling kept except an atom, which is printed as its canonical
   text (`Atom::canonical()`, the one accessor of step 03, as the formatter
   prints it), one space between adjacent tokens except after an opener,
   before a closer, before `:`, around `.`, and inside an atom.
   `fragment::canonical_text` of a type-expression node equals
   `canonical_tokens` of its tokens, which a host test asserts over every
   `impl` target of the corpus, a target with an escaped atom part
   included. Invariant: one function; the formatter's token stream and the
   reader's tokens of one node give equal texts.
5. The anchor of an `impl` block (Q46): `vibra-resolve`'s
   `implementation_name` takes the target's tokens and returns
   `canonical_tokens` of them; the resolver (`lib.rs`) and the checker
   (`interfaces.rs`) pass the target node's tokens, never the span's raw
   text, so `Iter( U8 )`, `Iter(U8)`, and `Iter(// c\n U8)` are one anchor,
   `Feed(@"\u{41}")` and `Feed(@"A")` are one anchor before and after
   formatting, and `Feed(@"a  b")` and `Feed(@"a b")` are two. Every corpus
   observation whose identity changes under the new derivation (a target
   with odd layout or a comment) is rewritten by `revisions.ps1` and
   counted in the report. Invariant: no second derivation of an `impl` name
   exists; a
   `git grep` for the old white-space loop finds nothing.

## Test matrix

Host tests in `vibra-fmt`.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| the witness vector's body | positive | `proc main\n  returns code: ExitCode\n  do\n    return ExitCode(0u8)\nendproc` | `proc main returns code: ExitCode do return ExitCode(0u8) endproc` | 05: the `@witness.v2` vector |
| a comment is dropped | positive | the same with `// note` after `do` | the same text | Q2 |
| layout is dropped | positive | the same on one line, and with three blank lines | the same text | Q2 |
| a doc string stays | positive | `fn f doc """d""" returns n: I32 do return 1i32 endfn` | `fn f returns n: I32 doc """d""" do return 1i32 endfn` (the sections in the canonical order of chapter 01) | Q2; 01 Literals: a doc string is delimited by three double quotes |
| a multi-line doc string keeps its line endings | positive | a `doc` section whose string spans three lines | the text holds the token with its two line endings and no other line ending | Q2: "the text has no line ending outside a token" |
| doc indentation differs | negative | two doc strings with equal processed text and different indentation | two texts | Q6 |
| brackets and colons | positive | `{a: I32 b: Str}` written `{ a : I32 b : Str }` | `{a: I32 b: Str}` | 04 Canonical serialization: "exactly one space between two adjacent elements … one after each `:`" |
| application and projection | positive | `f ( g ( x ) y )` and `user . name` | `f(g(x) y)` and `user.name` | Q2: "none between a postfix operand and its application `(` or its `.`" |
| an escape stays | negative | `"A"` against `"\u{41}"` in a body | two texts | Q6 |
| a line ending inside a string | negative | a string literal with CRLF inside against LF inside | two texts | Q6: "a line ending inside a string or a doc string is data" |
| an expression node | positive | the predicate of a `requires` | its text alone | 05: "each text the canonical source of the expression" |
| an atom with value parts | positive | `@a.( 1 ).(@b)` in a body | `@a.(1).(@b)`: no space inside the atom | Q2; Q62 |
| an atom with an escape | positive | `@a."\u{41}"` in a body, then `@a."A"` | one text, `@a."A"`: the atom is the one token the canonical text respells; a string literal `"\u{41}"` beside it keeps its escape | Q62; Q6 |
| origin to ordinal | positive | `canonical_ordinals` over a body with `performs {}` before a name token and an atom with an escape before another, then the same body formatted | each surviving token maps to the ordinal it has in the formatted source; the three tokens of the empty section map to none; the two spellings give equal maps | Q57: "the ordinals count the tokens of the canonical text after normalization" |
| a recovered document | boundary | a declaration with a missing closer | `None` | 05 Formatting: "Source the parser recovered from ambiguously is kept byte for byte" |
| deep nesting | boundary | 1,024 nested lists on a 256 KiB thread | a text, no overflow | architecture, risk 12 |
| `ATK-impl-anchor-two-singleton-targets` | negative | one type with `impl Feed(@"a  b")` and `impl Feed(@"a b")` | two anchor names, two block identities, two member identities; the checker's two keys are two | Q46; 02: "`Feed(@"a  b")` and `Feed(@"a b")` name two" |
| `ATK-impl-anchor-comment-same` | positive | `impl Feed(U8)`, then `impl Feed(// c\n U8)` (a line comment inside the target), then `impl Feed( U8 )` | one anchor name and one identity for the three; a caller's witness choice records the same identity for each | Q46; 02: "a target holding a comment name one block" |
| `ATK-impl-anchor-atom-respelled-same` | positive | `impl Feed(@"\u{41}")`, then the same module after `fmt`, which prints `impl Feed(@"A")` | one anchor name, one block identity, one member identity before and after formatting; `implementation_name` over the reader's tokens of the unformatted target equals `fragment::canonical_text` of the formatted one; a hook that keeps the raw spelling of the atom part makes them differ and the test fails | Q46: "`Feed(@"\u{41}")` and `Feed(@"A")` are one anchor and one subject key before and after formatting"; Q62 |
| `ATK-impl-anchor-one-derivation` | negative | the host test over every `impl` of the corpus: the resolver's anchor name, the checker's block name, and `fragment::canonical_text` of the target node compared; then a hook that makes the checker pass the raw span | the three agree for every block; with the hook the comment row differs and the test fails; `git grep -n "implementation_name" crates` shows one definition and its three callers (resolve, types, the slot resolver of step 09 once it lands) | Q46: "one derivation" |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-syntax -p vibra-fmt -p vibra-resolve -p vibra-types -p vibra-workspace -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; every crate that depends on `vibra-resolve` is in the
test line; the corpus observations whose identities the new anchor changes
are rewritten and counted.

## Stays unavailable

Unchanged: nothing observable uses the text until step 08; the anchor
change is visible only where a target held odd layout or a comment.

## Excluded

Hashing (08, 13); the formatter's own rules; the slot resolver's use of the
derivation (09).

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The report quotes the layout rule as implemented, states that the
      tokens are taken from the formatter's output, not re-lexed, and shows
      the one definition of `implementation_name` with its callers.
- [ ] The validation commands exit 0.
