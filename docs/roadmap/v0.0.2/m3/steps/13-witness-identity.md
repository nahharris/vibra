# Step 13: witness-identity

Kind: vertical. Recursive groups over the resolver's references and the
checker's checked edges, the `@witness.v2` record with each member's
per-use resolutions (`uses`) and checked choices (`choices`), and the
witness identity of every declaration; the 05 witness vector as a framing
test, whose bytes and hash this step recomputes and writes into the
chapter; a dependency's change, spelled or selected, reaches every
dependent and no other; a change of meaning that leaves a body's text and
its set of dependencies unchanged still changes the witness.
Depends on: 07, 12.
Crates: `vibra-workspace`, `conformance/cases`, `docs/spec`.

## Prerequisites

- Read: [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  ("A `@witness.v2` record covers one recursive group", the table with
  `uses` and `choices` as the batch leaves it, the vector);
  [architecture](../architecture.md) rows I3, I23, "The theories";
  [questions](../spec-questions.md) Q2, Q4, Q5, Q6, Q46, Q57.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-resolve/src/snapshot.rs:151` | `pub struct ResolvedReference` | the spelled edges of the reference graph |
| `crates/vibra-resolve/src/snapshot.rs:54` | `pub struct ResolvedDeclaration` | the nodes, with their spans |
| `crates/vibra-resolve/src/lib.rs:118` | `pub fn resolve` | the resolution the engine already has |
| `crates/vibra-types/src/check/mod.rs:80` | `pub struct CheckResult` | `checked_edges()` of step 12 |

From step 07: `vibra_fmt::fragment::canonical_text` and
`canonical_ordinals`; from 12: the checked edges. Proposed: `identity::witness::{Group, groups, WitnessRecord,
witnesses}`; `Identities::witness` filled.

## Files owned

- `crates/vibra-workspace/src/identity/witness.rs`
- `crates/vibra-workspace/tests/it/witness.rs`
- the case directories of the matrix below

## Ordered tasks

1. The reference graph: a node per declaration of every unit (`@std` and
   dependency packages included); an edge from the declaration whose span
   contains a reference to the declaration it resolves to (Q5), and an
   edge for every checked edge the checker exports, from its `from` to its
   `to` (Q5). Members are nodes of their own and their references are also
   their owner's (Q4). Invariant: built in one pass over
   `Resolution::references` and one over `CheckResult::checked_edges`.
2. `groups`: strongly connected components by an iterative Tarjan with an
   explicit stack, components numbered in reverse topological order so a
   dependency's witness exists before its dependent's. Invariant: the
   component graph has no cycle, asserted after construction.
3. `WitnessRecord`: `members` sorted by path spelling, each `{path,
   declaration, body, uses, choices}` with `body` the canonical text of
   the whole declaration; `uses` one entry per name token of that text that
   resolution binds, in token order, `{token, declaration}` with `token`
   the ordinal of the token in the canonical text (every token counted
   from 0, an atom one token, a token the formatter drops none) and
   `declaration` the identity it binds to, the ordinal found by
   `fragment::canonical_ordinals` of step 07 from the span resolution bound,
   so an empty section dropped before the token or an atom respelled
   changes no surviving token's ordinal (Q57); `choices` one entry
   per checked edge whose site lies in the declaration, in site order,
   `{site, kind, declaration, instantiation}` with `site` the ordinal of
   the first token of the edge's `site` node, `kind` the edge kind,
   `declaration` the chosen identity (an `impl` member's by the one
   derivation of Q46), and `instantiation` the edge's `instantiation`, each
   read from the export of step 12 and rebuilt from nothing; `dependencies`
   sorted by
   `declaration`, derived from `uses` and `choices`: one per declaration
   outside the group they name, with that group's witness. Canonical bytes
   through the schema writer; identity = `sha256:` of
   `vibraWitnessIdentityV2`, a zero byte, the bytes. Invariant: the token
   ordinals index the canonical text of step 07, so two spellings of one
   normal form give equal ordinals; the vector's placeholder record, with
   `uses: []` and `choices: []`, hashes to the value the framing test
   computes, which this step writes into the chapter's vector with its
   byte count (Q57).
4. `witnesses` in component order, with a map from declaration to its
   group's witness; every member shares it.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a witness follows dependencies | direct callee; a type in a `let` annotation; a `@std` declaration; a dependency package declaration; a signature reference; a selected implementation member; an instantiated default; a bound's conformance; against: an unrelated declaration |
| a group is one unit | mutual recursion of two `fn`s; a self-recursive `proc`; a cycle closed by a checked edge; against: two independent declarations |
| a witness promises the normal form's equivalences only | a comment; layout; an empty section the formatter removes; against: an escape, a line ending inside a string, an explicit `representation` the formatter keeps, a doc string's indentation |
| equal witness implies equal meaning | an unchanged body whose imports keep their targets; against: two imports' local names swapped; a selected implementation changed in another module; an import that newly resolves; one that stops resolving |

## Test matrix

Corpus rows are `workspaceCheck` trees read by the host test
`witness::corpus_witnesses` as in step 08.

| Case id | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-witness-vector-framing` | positive | the host test builds the chapter's placeholder record: one member with the vector's `body`, `uses: []`, `choices: []`, and `dependencies: []` | the canonical bytes and hash the test computes equal those written in the chapter (this step writes them; the report shows the byte count and hash); the record of the real `hello` tree's `main` has the same `body` and non-empty `uses` and `dependencies` (its `ExitCode`), so the two differ in those fields alone | 05: the witness vector; "their lists are not those of a real program"; Q57 |
| `V2-TOOL-witness-alias-swap-differs` | negative | a module importing `fn a` as `x` and `fn b` as `y`, both `takes {} returns n: I32`, and `fn f` returning `I32.sub(x() y())`; then the two `as` names swapped | `f`'s text, claim, and set of dependencies are unchanged; `f`'s witness differs: `uses` binds the `x` token to `b` where it bound `a` | 05: "Equal witness implies an equal resolved program"; Q57 |
| `V2-TOOL-witness-selection-changes-caller` | negative | `fn show takes {x: Pair} … Display.render(x)` where `Pair` is in another module with `impl Display`; a second `impl` is added and the first removed in that module, both with equal bodies | the caller's `choices` names the new `impl` member; its witness differs although no text of its own module changed | Q57: "a changed selected implementation in another module" |
| `V2-TOOL-witness-two-sites-one-declaration` | negative | a body applying a generic default member twice at `I32` and once at `I64`; then the two `I32` sites exchanged with an `I64` site | three `choices` entries with distinct `site` ordinals and two distinct `instantiation` texts; after the exchange the witness differs while the set of selected declarations is unchanged | Q5, Q57: two sites, one declaration, different instantiations |
| `V2-TOOL-witness-impl-target-comment-same` | positive | `fn show … Display.render(x)` selecting a member of `impl Display( // c\n )`, a line comment inside the target; then the comment and layout inside the target removed | the caller's `choices` records one identity for both; the witness is equal | Q46: a comment in a target changes no anchor |
| `V2-TOOL-witness-impl-target-atom-respelled-same` | positive | a caller selecting a member of `impl Feed(@"\u{41}")`; then the module after `fmt`, which prints `impl Feed(@"A")` | the caller's `choices` records one identity for both; the caller's and the block's witnesses are equal | Q46: one anchor before and after formatting; Q62 |
| `ATK-witness-ordinals-after-normalization` | negative | a body with `performs {}` before a bound name token and an atom `@k."\u{41}"` before another, and the same body formatted; then a hook that counts the source tokens instead | equal `uses` ordinals for the two spellings, taken from `canonical_ordinals`; with the hook the ordinals differ by the dropped section's three tokens and the test fails | Q57: "the ordinals count the tokens of the canonical text after normalization" |
| `V2-TOOL-witness-import-newly-resolves` | negative | `fn f` calling `helper()` with no import that binds it (unresolved), then a `use` added that binds `helper` | `f`'s `uses` gains the token's target; its witness differs | Q57: "an import that newly resolves" |
| `V2-TOOL-witness-import-stops-resolving` | negative | the reverse: the `use` removed | `f`'s `uses` loses the entry; its witness differs; the module's resulting diagnostic is the plan's business | Q57: "or stops resolving" |
| `ATK-witness-uses-per-token` | negative | the host test reads `uses` of a body with two tokens bound to one declaration and compares the ordinals with the canonical text's tokens; then a hook makes the record collapse `uses` into a set | two entries with distinct ordinals; with the hook the alias-swap row no longer differs and the test fails | Q57 |
| `V2-TOOL-witness-dependency-change` | negative | `fn f` calls `fn g`; `g`'s body changes | `g`'s and `f`'s witnesses change | 05: "a change to the body of anything a declaration resolves to, however far, changes the declaration's witness" |
| `V2-TOOL-witness-transitive` | negative | `f` calls `g` calls `h`; `h` changes | all three change | the same, "however far" |
| `V2-TOOL-witness-unrelated-same` | positive | `f` and `k` unrelated; `k` changes | `f`'s witness is equal | 05: "A declaration that is not recursive is a group of one" |
| `V2-TOOL-witness-group-acyclic` | positive | `even` and `odd` mutually recursive | one group with two members, equal witness, `dependencies` without each other | 05: "a cycle of references is one group" |
| `ATK-witness-no-self-dependency` | negative | the host test over the component graph of every corpus tree | no group lists its own witness; the component graph is acyclic | 05: "so no witness depends on itself" |
| `V2-TOOL-witness-member-edit-changes-owner` | negative | `type Box` with member `twice`; `twice`'s body changes | `twice`'s and `Box`'s witnesses change | Q4 |
| `V2-TOOL-witness-member-own-group` | positive | the same tree | `twice` is a member of its own group with its own record | Q4 |
| `V2-TOOL-witness-std-reference` | positive | `fn f takes {s: Str} returns n: U64 do return Str.length(s) endfn` | `f`'s `dependencies` names `Str.length`'s declaration with its witness | Q5 |
| `V2-TOOL-witness-dependency-package` | positive | a `@path` dependency `money` whose `cents` is called | the caller's `dependencies` names `cents`; a change in `cents` changes the caller | Q5; 04 Dependencies and lock |
| `V2-TOOL-witness-signature-reference` | positive | `fn f takes {u: User} …`; `User`'s declaration text changes | `f`'s witness changes | Q5 |
| `V2-TOOL-witness-selected-body-changes-caller` | negative | `fn show takes {x: I32} … Display.render(x)` with `impl Display for I32`; the body of that `impl`'s `render` changes | the caller's witness changes; its `dependencies` names the `impl` member | 05: "however far"; Q5 |
| `V2-TOOL-witness-default-member-edge` | negative | a call of a default member of `Ordered` at `I32`; the default's body changes | the caller's witness changes | Q5 |
| `V2-TOOL-witness-conformance-edge` | negative | `fn show(T) given {T: Display}` applied at `I32`; the `impl Display for I32` changes | the applying declaration's witness changes | Q5 |
| `V2-TOOL-witness-checked-edge-cycle` | positive | `fn a` calls `Display.render` whose selected `impl` member calls `a` | one group holding `a` and the `impl` member | 05: "a cycle of references is one group"; Q5 |
| `V2-TOOL-witness-direct-call-control` | positive | the tree of the previous row with the interface call replaced by a direct call | the same group, through the spelled reference alone | Q5 |
| `V2-TOOL-witness-comment-same` | positive | a comment added in a body | equal witness | Q2 |
| `V2-TOOL-witness-escape-differs` | negative | `"A"` against `"\u{41}"` in a body | different witnesses | Q6 |
| `V2-TOOL-witness-string-line-ending` | negative | a string literal with LF inside, then with CRLF inside | different witnesses; the layout between tokens changed to CRLF leaves it equal | Q6: "a line ending inside a string or a doc string is data" |
| `V2-TOOL-witness-empty-section-same` | positive | `proc p` against `proc p performs {}` | equal witnesses, equal claims | Q6: an empty section is removed by the formatter; 01 Grammar: "the formatter removes it" |
| `V2-TOOL-witness-representation-explicit-differs` | negative | a public type with `representation @public` against none | different witnesses, equal claims | Q6: the formatter keeps the section |
| `V2-TOOL-witness-doc-indentation-differs` | negative | two doc strings with equal processed text and different indentation | different witnesses | Q6 |
| `ATK-witness-deep-chain` | boundary | a chain of 20,000 declarations each calling the next, on a 256 KiB thread | witnesses computed, no overflow | architecture, risk 10; the standing rule on host recursion |
| `ATK-witness-no-self-dependency-with-edges` | boundary | the component graph of a tree whose only cycle is closed by a checked edge | acyclic; the cycle is one group | 05: "The groups form an acyclic graph" |

## Diagnostics and schema changes

Codes: none. Schema: `@witness.v2` gains a decoder; no JSON form.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-workspace -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
pwsh -NoProfile -File conformance/tools/revisions.ps1 -Root conformance/cases -Check
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0.

## Stays unavailable

Unchanged.

## Excluded

Claims (08); the index (33).

## Completion evidence

- [ ] `conformance/rules.tsv` has one `active` row per case id.
- [ ] The report quotes the component algorithm's loop and states it uses
      no host recursion, and quotes where the checked edges join the graph
      and where each use's token ordinal is taken from the canonical text.
- [ ] The vector's bytes and hash are asserted by a named host test and
      written into the chapter by this step; the report shows the diff of
      that one line.
- [ ] The validation commands exit 0.
