# Step 12: semantic-facts

Kind: vertical. The checker records one fact per node where it decides it,
each semantic field with its own status: role, context, expected and
observed type, the identity bound or referred to, the application or
pattern fact. It exports the checked edges of every choice it makes, and it
finalizes a body's facts after the body's verdict. Nothing reads them yet
but the checker's own tests; step 16 projects the facts and step 13 the
edges.
Depends on: 02.
Crates: `vibra-types`.

## Prerequisites

- Read: [05 Structural position and semantic envelope](../../../../spec/05-tooling.md#structural-position-and-semantic-envelope)
  (roles, contexts, locals, identities, the application and pattern facts;
  "Each semantic field is `{status, value}`"); [07 Recovery](../../../../spec/07-diagnostics-and-conformance.md#recovery)
  ("Each fact is `exact`, `recovered`, or `unavailable` on its own");
  [05 Snapshot, claim and witness identity](../../../../spec/05-tooling.md#snapshot-claim-and-witness-identity)
  ("however far"); [architecture](../architecture.md) "Boundary types"
  (Facts), rows I3, I18, risk 9; [questions](../spec-questions.md) Q5, Q46.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-types/src/check/expr.rs:592` | `pub(crate) struct BodyChecker` | the checker of bodies; the hook of step 02 is called where a type is final, with the dispatch inputs |
| `crates/vibra-types/src/check/expr/dispatch.rs:48` | `Selected(usize, Vec<Option<Type>>),` | the implementation the checker selects for a call through an interface, the source of a checked edge |
| `crates/vibra-types/src/check/expr/dispatch.rs:1089` | `fn contract_target(` | the selection site; step 02's `record_choice` call there carries the chosen function, the receiver, and every type argument |
| `crates/vibra-types/src/check/expr/dispatch.rs:473` | `fn select_one(` | the conformance solver; step 02's `record_choice` call in the goal loop that accepts its evidence carries the implementation and its full assignment |
| `crates/vibra-types/src/check/pattern.rs:308` | `pub(crate) fn match_coverage` | patterns and their bindings |
| `crates/vibra-types/src/check/declare.rs:781` | `pub(crate) fn declare` | headers |
| `crates/vibra-types/src/check/mod.rs:78` | `pub struct CheckResult` | `facts()`, `checked_edges()` |
| `crates/vibra-resolve/src/snapshot.rs:180` | `pub struct VisibleLocals` | the locals the resolver already records per position |

Proposed: the body of `check::facts`.

## Files owned

- `crates/vibra-types/src/check/facts.rs`
- `crates/vibra-types/src/check/tests/facts.rs`

## Ordered tasks

1. `NodeFact` as the architecture shapes it, each field a `Fact<T>` with
   its own status; `Facts` keyed by source and span; recording through
   the four hooks of step 02 only. Invariant: the shared checker files
   make no fact decision; a fact is recorded once per node.
2. Roles by slot: `@atomValue`, `@entityReference`, `@codeReference`,
   `@literal`, `@localBinding`, `@discard`, `@declaration`, `@application`,
   `@unknown`; contexts by enclosing form (the sixteen of the chapter).
   The role and the context of a node are `exact` whenever the grammar
   slot is known, whatever the checker found.
3. Types: `expected` with whether it was written, `observed`; both open
   type encodings over the enclosing signature's binders; a declared type
   by path and identity, never expanded. A type the checker could not fix
   is `recovered`; one it never reached is `unavailable`.
4. Identities: a declaration's canonical identity; a local as
   `binder:<sourceId>:<start>-<end>`; `_` none.
5. Application fact `{kind, callee, calleeType, positional, labels,
   resultType, dispatch}` with the six kinds; `dispatch` `{contract,
   member, receiver, selection, destination}` from the inputs the hook
   carries, `unavailable` when the call failed before a selection; a
   `proc` application has kind `@procPlan` and an `await` a fact of its
   own with the plan's row. Pattern fact `{kind, scrutineeType, bindings,
   constructor}`.
6. Checked edges, exported from the `record_choice` hook of step 02 at the
   two sites of `check/expr/dispatch.rs` where a choice is final:
   `{from, to, kind, site, instantiation}` for every selected
   implementation member (`@implementationMember`, from `contract_target`
   with a `Selected` view), every default member instantiated for a
   receiver (`@defaultMember`, from `contract_target` when the default is
   taken), every `impl` a bound of the enclosing signature or of a selected
   implementation relies on (`@conformance`, from the goal loop of
   `evidence`, one per accepted goal, so an implementation whose bounds
   rest on two more implementations gives three edges at one application),
   and every member the checker supplies without source
   (`@generatedMember`); `from` the enclosing declaration, `to` the selected
   declaration (an `impl` member's identity by the one derivation of Q46),
   `site` the node the choice was made at (its source and span), and
   `instantiation` the canonical text of the receiver and of every interface
   and member type argument the hook carried, the full instantiation and
   not the callable type the checker keeps, so a type parameter that
   disappears from the final callable type still distinguishes two choices.
   Two sites that select one declaration at different instantiations are two
   edges, and two sites that select one declaration at one instantiation are
   two edges with distinct sites; nothing downstream rebuilds a choice from
   a table of `{from, to, kind}` or from the four node hooks. A call whose
   selection failed exports no edge. Invariant: an edge is exported only
   after the selection is final, from the hook that finalized it, and this
   step edits `facts.rs` alone: the hook sites are step 02's.
7. `finish_body(declaration, verdict)`: the effect facts of the body are
   finalized here; a rejected body's performed row and every effect fact
   of its nodes are `unavailable`; the other facts of its nodes keep the
   status each has.
8. Measure: the checker's time and memory on the three largest corpus
   trees with and without recording, a host test asserting less than one
   fifth more of each.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a fact per node, a status per field | an expression; a pattern; a header; a `let` binder; a labelled argument; a `performs` entry; against: a call that fails to type (exact role, recovered type, unavailable dispatch); a node in a rejected body (effects unavailable) |
| a checked edge per choice, with its site and instantiation | a selected implementation member; an instantiated default; a bound's conformance; two sites selecting one declaration at two instantiations; two sites selecting one declaration at one instantiation; against: a direct call (no checked edge, a source reference) |

## Test matrix

Host tests over `check_source` and small workspaces.

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| literal role | positive | `1i32` as an argument | role `@literal`, context `argument`, observed `@i32`, expected `@i32` written false, each `exact` | 05: "A role comes from the grammar or schema slot" |
| atom value against entity reference | positive | `@std.io` in an expression and in a `use` | `@atomValue` then `@entityReference` | 05: "`@std.io` is an atom value in an expression and an entity reference in an import" |
| local binding identity | positive | `let x be 1i32 endlet` then `x` | the binder's identity `binder:src/app/main.vib:<start>-<end>` on both nodes | 05: "A local uses `binder:<sourceId>:<start>-<end>`" |
| discard | positive | `let _ be f() endlet` | role `@discard`, no identity | 05: "`_` has the discard role and no identity" |
| expected written | positive | `let x: I32 be 1i32 endlet` | the initializer's expected type written true | 05: "whether the expected type was written" |
| application fact | positive | `double(n)` | kind `@function`, callee `double`'s identity, `positional: [@i32]`, `resultType: @i32` | 05 Application fact |
| plan fact | positive | `double(n)` with `double` a `proc`, then `await` of it | `@procPlan` on the application; the `await` node's fact has the plan's type and row | 05: "Applying a `proc` member builds a plan and performs nothing. An `await` is reported separately" |
| constructor fact | positive | `User(name: "a" id: UserId(1u64))` | `@constructor`, `resultType` `User`; with a `where … else` type, `Result(T E)` | 05: "A constructor's `resultType` is `T` for a bare `where` and `Result(T E)` for `where … else`" |
| dispatch fact | positive | `Ordered.compare(a b)` at `I32` | `dispatch.selection: @static`, `destination: false`; a `From` destination call has `destination: true` | 05 Application fact, `dispatch` |
| mixed statuses on one node | positive | `double("x")` where `double` takes `I32` | role `@application` and context `exact`; `observedType` `recovered`; `dispatch` `unavailable` | 05: "Each semantic field is `{status, value}`"; 07 Recovery: "Each fact is `exact`, `recovered`, or `unavailable` on its own" |
| lookup and projection | positive | `xs(0u64)` and `user.name` | `@collectionLookup`, `@recordProjection` | 05: the six kinds |
| pattern fact | positive | `case Shape.circle(radius: r)` | kind `@variant`, bindings `[r: @f64]`, constructor `circle`'s identity | 05 Pattern fact |
| contexts | positive | one node in each of the sixteen contexts | the context named | 05: the context list |
| recovered beside exact | positive | two declarations, one with a type error | the sound one's facts are `exact`, the broken body's typed fields `recovered` | 07 Recovery: "A valid node beside a recovery stays exact" |
| effects finalized after the verdict | positive | a `proc` body with a type error in its last statement | after `finish_body` the body's performed row is `unavailable`; before it no effect fact is readable | 05: "A rejected body never shows exact rows or proofs" |
| checked edge: selected implementation | positive | `Display.render(x)` at `I32` with `impl Display for I32` | one edge `@implementationMember` from the caller to the `impl`'s `render` | 05: "a change to the body of anything a declaration resolves to, however far"; Q5 |
| checked edge: default member | positive | a call of a default member of `Ordered` at `I32` | one edge `@defaultMember` to the default's declaration | Q5 |
| checked edge: conformance | positive | `fn show(T) given {T: Display}` applied at `I32` | one edge `@conformance` from the caller to the `impl Display for I32` | Q5 |
| checked edge: two sites, one declaration | positive | one body applying a generic default member of `Ordered` twice, at `I32` and at `I64`, and twice at `I32` | four edges `@defaultMember` to one declaration, each with its own `site`; the two at `I32` differ by site alone and the two instantiations differ by `instantiation`; exchanging the two sites in the source exchanges the edges | Q5: "two sites that select one declaration at different instantiations are two edges" |
| checked edge: a member type argument distinguishes two choices | positive | a default member with a labelled `List(U)` parameter, selected twice for one receiver with `U` as `I32` and as `Str` | two edges whose `instantiation` texts differ in `U`. A member whose `U` no parameter or result mentions cannot be written: chapter 02 refuses it (`@type.undispatchableContractMember`) and could not infer `U` | Q5; 02 "Contract calls", "Inference and checking" |
| checked edge: several conformances at one application | positive | `fn show(T) given {T: Display}` applied at `Pair(I32 Str)` where `impl Display for Pair(A B) given {A: Display, B: Display}` | three `@conformance` edges at the one site: the `Pair` implementation and the two implementations its bounds rest on, each with its own `to` and `instantiation`; removing the `B: Display` bound drops one edge | Q5; the goal loop of `evidence` |
| no edge for a direct call | positive | `double(n)` | no checked edge: the source reference is the edge | Q5 |
| no edge after a failed selection | negative | a call with no implementation for its receiver (`@type.unsatisfiedBound`) | no checked edge from that call | Q5: an edge is exported only after the selection is final |
| no fact outside the hooks | negative | `git grep` for `facts::record` and `facts::finish_body` | six call sites, the two of `expr/dispatch.rs` included; `git diff --stat` of this step names no file under `check/expr/` | architecture, "The seams of step 02" |
| cost | boundary | the three largest corpus trees | the least time of seven checks with recording is within one fifth of the least time without; the bytes the facts keep are estimated, since `unsafe` is forbidden and no allocator can count; the test is ignored in a run of the whole suite and run alone | architecture, risk 9 |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-types -p vibra-workspace -p vibra-cli -p vibra-conformance --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0; the corpus is unchanged.

## Stays unavailable

Every semantic include: nothing projects the facts yet.

## Excluded

The projection (16); effects (21); the witness graph (13).

## Completion evidence

- [ ] Each row is a test, named in the report; the cost row's numbers are
      in the report.
- [ ] `git diff --stat` names only the two files owned.
- [ ] The validation commands exit 0.
