# Step 29: fix-semantics

Kind: evidence. The findings of the second gate that were ruled `fix`,
each with a test that fails before its fix. No other step runs beside this
one, so it may touch any file of steps 11 to 27.
Depends on: 28.
Crates: `vibra-ir`, `vibra-exec`, `vibra-lower`, `vibra-nexus`,
`vibra-nexus-eval`, `vibra-codegen`, `vibra-nexus-bridge`, `vibra-build`,
`vibra-host`.

## Prerequisites

- Read: `docs/roadmap/v0.0.2/m4/evidence/review-semantics.md`, which step
  28 writes; the guide of each step a finding names.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-exec/src/verify.rs:123` | `pub fn verify(program: &Program) -> Result<(), VerifyError> {` | a finding in a rule adds its rejected program here |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/fix-semantics.md`
- `crates/vibra-exec/src/verify.rs`: P-01, N-03, P-04
- `crates/vibra-nexus-bridge/src/{abi,admission,entry,generated,routines}.rs`:
  P-02, P-03, P-04, P-06, P-07
- `crates/vibra-nexus/src/{context,lib}.rs`: N-02, P-03
- `crates/vibra-codegen/src/{descriptor,emit}.rs`: Q-02
- `crates/vibra-host/src/launch_data.rs`: N-01, N-04
- `crates/vibra-ir/src/{constant,module_set}.rs`: Q-03, task 3
- `crates/vibra-lower/src/{emit,layout,lib}.rs`: Q-01, Q-05, task 3
- `crates/vibra-build/src/{error,pipeline,system}.rs`: Q-04, Q-05, Q-06
- `crates/vibra-conformance/tests/it/architecture_boundary.rs`: Q-08
- the tests of these crates, P-05 and Q-09 among them
- `docs/roadmap/v0.0.2/m4/architecture.md`: I2, I13, Q-08; the guides
  [26](26-build-pipeline.md) (Q-05, Q-10) and
  [27](27-archive-link.md) (Q-07)

## Ordered tasks

1. For each finding ruled `fix`: write the test that shows it, see it
   fail, fix it, and record the finding, the test, and the commit.
   Invariant: a fix in an instruction keeps its four parts together; a
   fix changes no slice expectation.
2. Record each tabled finding with its owner; a tabled finding about a
   form of the slice is a row of the gap inventory's notes for step 33.
3. After the fix of Q-03, an unused implementation of a host interface
   stops refusing a call on a grant (Hannah's decision, beside the
   findings). A value of a package's type becomes a value of a host
   interface only by `Expr::WidenToInterface`, since a constant holds no
   value of an interface with operations; a constant can hold a value of
   any other interface, and the rule does not cover those. So a receiver
   of a host interface can hold a type that implements it only when a body
   the entry reaches widens a value to that interface. Without one, the
   call's target is the host-bound member, whatever the set implements.
   The theory is rapid type analysis: the targets and the reachable bodies
   are one least fixed point. Invariant: the checker's flow facts keep
   every target they have, and a program with a reachable widening is
   refused as before.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| each fixed finding | negative | the finding's input | its test fails before the fix and passes after | execution model |
| an implementation nothing widens to | positive | an imported module implements `DirReadText` and the entry reads through a grant only; the model's body holds a refused form | the program lowers, the model's member is not among its functions, and the stepped result is the interpreter's | 03: "dispatch on a sealed receiver selects them" |
| a widening the entry reaches | negative | the same module, and a reachable body that passes the model as a `DirReadText` | refused by name before any instruction | 06 Native execution |
| nothing regressed | positive | the tests of every package a fix touched; the parts test of step 22; the corpus | pass | execution model |

## Diagnostics and schema changes

None expected; a finding that needs one is a specification question
first.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo test --locked --offline -p vibra-codegen --all-features
```

Read: all exit 0, and beside them the package tests of every crate a fix
touched, one command per package, named in the evidence document.
Platforms: the three; Windows for a fix under the linked rows.

## Stays unavailable

The comparison of the three executors.

## Excluded

A change no finding asks for, beside task 3.

## Completion evidence

- [ ] The evidence document lists every finding with its test and commit,
      or its owner.
- [ ] The validation commands exit 0.
