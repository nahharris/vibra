# Step 13: launch-data

Kind: vertical. The launch record: the canonical bytes an executable
embeds in order to start, and the decoder that turns them back into the
binding plan, the entry's shape, the ceiling, and the trace header. The
decoder is the only producer of a plan inside an executable, and it
recomputes every identity it reads.
Depends on: 10.
Crates: `vibra-host`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q2, Q8;
  [architecture](../architecture.md) section 2, "Data that crosses a crate
  boundary", and row I15;
  [04 Targets](../../../../spec/04-programs-and-packages.md#targets);
  [04 Startup order](../../../../spec/04-programs-and-packages.md#startup-order).

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-host/src/recipe.rs:394` | `pub struct Leaf {` | what a decoded leaf must equal |
| `crates/vibra-host/src/recipe.rs:482` | `pub struct BindingPlan {` | the plan the launch sequence takes |
| `crates/vibra-host/src/recipe.rs:677` | `pub fn recipe_bytes(` | the canonical bytes of a recipe; the decoder is its inverse |
| `crates/vibra-host/src/recipe.rs:715` | `pub fn recipe_identity(` | recomputed by the decoder |
| `crates/vibra-host/src/policy.rs:1436` | `pub fn decode(bytes: &[u8]) -> Result<Policy, PolicyError> {` | the policy inside a recipe |
| `crates/vibra-host/src/startup.rs:93` | `pub struct EntryShape {` | the entry's row and leaves |
| `crates/vibra-host/src/trace.rs:120` | `pub struct TraceHeader {` | revision, target, and library identity |
| `crates/vibra-workspace/src/binding.rs:404` | `fn build_leaf(` | the builder whose every output must survive the round trip |

Proposed: `vibra_host::recipe::decode`;
`vibra_host::launch_data::{LaunchRecord, RecordedLeaf, RecordError, encode,
decode}`.

## Files owned

- `crates/vibra-host/src/launch_data.rs`
- `crates/vibra-host/src/recipe.rs`
- `crates/vibra-host/src/lib.rs`
- `crates/vibra-host/tests/it/launch_data.rs`
- `crates/vibra-host/tests/it/main.rs`

## Ordered tasks

1. `recipe::decode(bytes)` answers the provider, the resource, the
   policy, the limits, and the order constraints of a leaf from its
   canonical bytes, and rejects bytes that are not canonical. Invariant:
   `recipe_bytes(decode(b)) == b` for every accepted `b`. A round trip of
   the whole launch record preserves every field of a leaf except its
   project span. Recipe bytes alone contain no leaf name, interface, or
   optionality.
2. `launch_data::encode(record)`: a canonical VIBON record with a format
   atom and exactly the fields of the architecture's `LaunchRecord`,
   with leaves in the entry shape's parameter order. The decoded shape
   preserves that order for descriptor admission. The decoder derives
   startup order from the leaf names and `after` lists with
   `BindingPlan::order`. The target's origin is a span record with the
   project file's source id and the start and end of the target's `name`
   value, written as an origin of the origin table is.
3. `launch_data::decode(bytes)`: reads the record under fixed bounds of
   size and count checked before allocation; rejects an unknown format, a
   missing or extra field, a duplicate leaf, a leaf whose interface the
   registry lacks, a recipe that does not decode, and a recipe identity
   that differs from the one recomputed; answers the record, the plan,
   and the entry's shape. It checks the envelope and every recipe identity
   before it decodes any recipe, and its error tells a recipe that does not
   decode, with its leaf, from every other rejection: admission reports the
   two as different facts, in that order. Invariant: the decoder performs
   no host operation and reads no clock, environment, or file.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the round trip | every provider and resource kind; every policy shape of the policy tests; limits present and absent; an optional leaf; zero leaves; against: each field of each changed by one byte |
| bounds | the largest record accepted; against: one byte more, one leaf more, a nesting one deeper |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-recipe-roundtrip` | positive | every leaf the recipe and policy suites build, and the plan of step 06's fixture | encode then decode gives an equal plan, shape, ceiling, header, and target origin; decode then encode gives equal bytes | questions, Q2 |
| `ATK-native-launch-record-tampered` | negative | a record with one byte of a recipe changed; an identity changed; truncated; with trailing bytes; with a leaf twice; with a non-canonical spelling | each rejected, naming the leaf or the field; no plan | 06: "An incompatible change is rejected; it is never run on a best-effort basis." |
| the envelope is judged before a recipe | negative | a record with an identity changed and, in another leaf, a policy of an unknown format | rejected for the identity; with the identity restored, rejected as a recipe that does not decode, naming the leaf | questions, Q8 |
| a record rewritten whole decodes | positive | a recipe replaced by another valid recipe together with its recomputed identity | accepted, and the plan is the new recipe's: the check shows that a record is whole, not that it was approved, which nothing inside the file can show | questions, Q2 |
| the decoded plan starts as the original | positive | `startup::admit` and `start` over the decoded plan under the fixture's world | the startup record of the original | 04 Startup order |
| bounds before allocation | negative | the ten bytes `4294967296`, a numeric `leaves: 4294967296u64` in a record, and a list of 1,025 leaves | VIBON lists have no count prefix. Neither number supplies an allocation length. The decoder rejects the list above the 1,024-leaf bound before allocating its nodes | 06: "Resource bounds are checked before the verifier allocates its own state." |
| no ambient read | negative | a scan of the two modules | no environment, clock, or file call | questions, Q2 |

## Diagnostics and schema changes

None published. The launch record is private to the toolchain and the
runtime of one version; its format atom is checked at admission.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-host --all-features
cargo test --locked --offline -p vibra-workspace --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

An executable that starts: nothing embeds the record before step 18.

## Excluded

The descriptor (18); the launcher (23); any change of how `vibra run`
forms its plan.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (a field left out of the encoding;
      the identity not recomputed).
- [ ] The report pastes the record of the fixture.
- [ ] The validation commands exit 0.
