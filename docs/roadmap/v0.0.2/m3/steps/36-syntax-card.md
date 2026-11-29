# Step 36: syntax-card

Kind: vertical. `vibra reference card` and `vibra reference examples`: the
syntax card rendered from the grammar tables and a template, and the
checked examples, each embedded in the binary and run through the engine
for its registered verdict, the three shapes the pilot's models got wrong
among the negative ones.
Depends on: 35.
Crates: `vibra-cli`, `docs/reference`.

## Prerequisites

- Read: [M2 pilot registration](../../m2/pilot/registration.md) "Card,
  `endlet` arm" (the card this one replaces, hand-written there);
  [M2 pilot observation](../../m2/pilot/observation.md) "Exploratory";
  [01 Design of the surface](../../../../spec/01-source-language.md#design-of-the-surface);
  [questions](../spec-questions.md) Q38, Q55.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-types/src/check/mod.rs:378` | `pub fn check_source` | checking a one-module example |
| `crates/vibra-workspace/src/semantic.rs:110` | `pub fn check_snapshot` | checking a project example |

From 35: `reference::data` and the payload. Proposed: `reference::card`,
`reference::examples`, `card-template.md` embedded with `include_str!`,
`crates/vibra-cli/reference/examples/` embedded with `include_dir!` or a
generated table.

## Files owned

- `crates/vibra-cli/src/reference/card.rs`
- `crates/vibra-cli/src/reference/examples.rs`
- `crates/vibra-cli/src/reference/card-template.md`
- `crates/vibra-cli/reference/examples/`
- `crates/vibra-cli/tests/it/reference_card.rs`

## Ordered tasks

1. The template: the sections of the M2 card (shape, values and types,
   declarations, statements, patterns, return and try, comparisons,
   guards, procedures, plans, grants, an example), with every list of
   reserved words, constructs and closers, sections, tag values, type
   heads, and prelude names rendered from `data::grammar()` and the
   library manifest, never typed by hand; `reference card` answers the
   rendered Markdown as `text` with `format: markdown`. Invariant: a token
   the card names exists in the reader's tables.
2. `examples/`: each accepted example of the card as a `.vib` file or a
   project tree, and the negative examples, each with its registered
   verdict and codes in `examples/examples.tsv` (`path`, `verdict`,
   `codes`). The negative examples include the three shapes of the pilot:
   a record bound with a tuple pattern (`@type.mismatch` at the pattern),
   a `RelativePath` used without its import (`@name.unknownSymbol`), and a
   module beginning `module @pilot.gate` (`@syntax.invalidForm` at the
   token). `reference examples` answers a VIBON list of `{path, verdict,
   codes, source}` with every example's source embedded.
3. The test `reference_card::examples_give_registered_verdicts` runs each
   example through `check_source` or `check_snapshot` and compares verdict
   and codes; `reference_card::card_lists_from_data` compares each list of
   the rendered card with the table it is rendered from.
4. `docs/reference/README.md` gains the two kinds' paragraphs, which the
   test of step 35 then requires.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-reference-example-verdicts` | negative | one example's registered verdict changed in the table | `examples_give_registered_verdicts` fails naming it | README: "checked examples … checked against the engine" |
| `ATK-reference-card-lists-from-data` | negative | a reserved word added to the template by hand | `card_lists_from_data` fails naming the list | Q38 |
| tuple pattern on a record | negative | `let {first second} be pair endlet` where `pair` is a record | `@type.mismatch` at the pattern; the card's pattern section shows the record form `{first: f second: s}` | 07 Binding diagnostics; pilot observation |
| missing import | negative | `RelativePath([])` without `use @std.fs.RelativePath enduse` | `@name.unknownSymbol`; the card's declarations section shows the import | 04 Modules and imports |
| invented first line | negative | a module beginning `module @pilot.gate` | `@syntax.invalidForm` at `module`; the card's shape section says a file declares no module | 01: "There is no module declaration" |
| every accepted example checks | positive | each accepted example | `accepted` | 07: "Every accepted source example in this specification is a corpus case, or is marked schematic" |
| examples answered | positive | `vibra --format json reference examples` | the list with one entry per row of `examples.tsv`, `format: vibon` | 05 Command payloads: `reference` |
| JSON validates | positive | both envelopes | validate | 05 |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-cli --all-features
cargo run --locked --offline -p vibra-cli -- --format json reference card
cargo run --locked --offline -p vibra-cli -- --format json reference examples
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; `git status --short docs/reference` prints nothing after
the two commands.

## Stays unavailable

Nothing new; every `reference` kind is available.

## Excluded

A card per arm (the pilot is over); prose about semantics beyond the
template.

## Completion evidence

- [ ] `crates/vibra-cli/reference/examples/examples.tsv` lists every
      example with its verdict; the three pilot shapes are among the
      negatives.
- [ ] The two tests were seen to fail on a hand edit.
- [ ] The validation commands exit 0.
