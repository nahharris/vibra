# Step 25: lower-host

Kind: vertical. The last forms of the slice lower: a host-bound member as
a function of one Host transfer, with the reply shape read from the
checked types, and an entry whose parameters are grant leaves, required
or optional. After this step the nine programs of the fixture lower and
verify whole.
Depends on: 22, 24.
Crates: `vibra-lower`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q10, Q22;
  [architecture](../architecture.md) section 2 and rows I3, I27;
  [06 Host registry](../../../../spec/06-runtime.md#host-registry);
  [06 Host calls](../../../../spec/06-runtime.md#host-calls);
  [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome);
  [04 Targets](../../../../spec/04-programs-and-packages.md#targets);
  steps 15 and 21's guides; step 06's report.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-ir/src/module_set.rs:65` | `pub enum HostBinding {` | a member bound to a registered operation |
| `crates/vibra-ir/src/module_set.rs:46` | `pub enum FunctionBody {` | the host body |
| `crates/vibra-ir/src/external/host.rs:266` | `pub enum HostOp {` | the operation and its signature |
| `crates/vibra-ir/src/external/host.rs:444` | `pub enum HostErrorType {` | the cases a shape must name |
| `crates/vibra-ir/src/external/host.rs:91` | `pub enum HostInterface {` | the interface of a leaf |
| `crates/vibra-ir/src/program.rs:113` | `pub fn for_entry(` | the entry and its signature |
| `crates/vibra-host/src/startup.rs:93` | `pub struct EntryShape {` | what the program's entry parameters must equal at admission |
| `crates/vibra-workspace/src/run.rs:850` | `fn arguments(` | the reference: how the interpreter builds the entry's arguments |
| `crates/vibra-lower/src/lib.rs:223` | `pub fn lower` | the entry of the crate, as step 24 leaves it |

## Files owned

- `crates/vibra-lower/`

## Ordered tasks

1. A host-bound member lowers to a function whose one block ends in the
   Host transfer: the grant is the receiver's slot, the arguments are the
   member's, and the resume block Returns the destination. The reply
   shape is computed from the member's checked result type: the indices
   of the cases with the result role, and, for each case the registry
   gives the operation's error type, the index of the case of that name
   in the checked error type. A registered case with no checked case of
   its name refuses the program under the operation's symbol. Invariant:
   no index is a literal of the lowering.
2. The entry's parameters lower to `entry_params`: for each, the leaf's
   name as the binding plan spells it and, for an optional leaf, the
   indices of the `Option`'s two cases. A checked program holds the types
   of the parameters and not their names, so `lower_with_leaves` takes the
   names from the holder of the entry shape. A parameter that is a record of
   leaves is refused by name. The entry's own guards are those
   of step 19. Invariant: the order and names equal the entry shape the
   launch record carries, which admission compares.
3. An operation outside those step 21's reader covers stays in `REFUSED`
   under its symbol. The forms of this step move to `SLICE`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| a host member | the read, called once and awaited twice through a plan; against: an operation the reader does not cover, an error type lacking a registered case |
| the entry | no leaf, one required, one optional, two; against: a parameter that is not a leaf: the checker rejects a value of any other type, and the lowering refuses a record of leaves |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| the fixture lowers whole | positive | the nine programs of step 06 | each lowers and verifies; none is refused | 07: "Every admitted source form lowers, verifies, and emits completely, or the profile fails. A program is never partly executed." |
| the shape follows the checked type | positive | a program whose error type declares its cases in another order than the registry | the shape's indices are the checked type's; the stepped value matches the program's patterns | architecture, section 2 |
| the symbols are the reachable operations | positive | `host_symbols` of each lowered fixture program against the reachability of step 08 | equal sets | questions, Q22 |
| a read, end to end | positive | a program that reads a file through a required leaf and one through an optional leaf, checked from a tree of the test, run by `run_with` on the stepper's `Run` and by the interpreter under one world, at both quotas | equal `@targetRun.v2` documents | 07 Differential execution |
| an uncovered operation is refused | negative | a program that calls another registered operation | refused under the operation's symbol before any instruction | 06 Native execution |
| the entry's parameters equal the shape | positive | each positive position of the entry | `entry_params` equals the prepared target's entry shape, name by name | 06 Entry outcome |

## Diagnostics and schema changes

None.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo test --locked --offline -p vibra-lower --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
```

Read: all exit 0. Platforms: the three, every row.

## Stays unavailable

Every form of `REFUSED`; an executable of the fixture (26, 27).

## Excluded

The differential harness over the corpus (30).

## Completion evidence

- [ ] Each row is a test, named in the report.
- [ ] The report lists `SLICE` and `REFUSED` as the milestone leaves
      them, and gives the text form of the lowered fixture.
- [ ] The validation commands exit 0.
