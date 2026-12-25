# v0.0.3 implementation handoff

**Proposed design for review.** The release [gate](README.md#release-gate)
and the three milestone READMEs define scope. Each tracking row links to a
guide. Read the brief, the common procedure below and the corresponding
[Nexus validation lines](../nexus/plan-v0.0.3.md) together. Step numbers
are local to a milestone. X3 numbers remain stable across the release.

## Resume design

Draft based on main at `23e6d6e1`. The owner accepted the [test seams](design.md#testing-decisions)
and left all three breakdowns open for review. Resume at the
[decision round](contracts.md#decision-round). Check M1 03 and M3 02
for scope, then verify the graph with `python docs/roadmap/check_design.py`.
After scope and breakdown approval, [M1](m1/README.md#step-table) 01 checks
the M4 rulings against the integration base. Step 02 is independent test
infrastructure. Nothing in this draft starts implementation.

## Start a session

1. Read [AGENTS.md](../../../AGENTS.md), the [charter](../../spec/00-charter.md),
   [execution model](../execution.md), [Nexus design](../nexus/design.md),
   [decisions](../nexus/decisions.md) and [review queue](contracts.md).
   Check the current spec and integration tip against the linked guide.
2. Start with [M1](m1/README.md#step-table), then [M2](m2/README.md#step-table),
   then [M3](m3/README.md#step-table). Require approved milestone scope
   and the prior exit on refreshed main. Use the table’s direct blockers
   and contract queue. Check actual PRs and ancestry. Work within a milestone
   may overlap where prerequisites permit. Recheck shared inventory and
   verifier edits after merging. Only X3-08 investigation may overlap M1
   across milestones.
3. Use one branch and PR per step from refreshed `origin/v0.0.3/mN`.
   Follow the execution model for bootstrap, standing draft and integration.
   Mark the row in progress with branch and PR. In the completing PR mark
   landed conditional on merge, then backfill the actual merge SHA at the
   next update. Never infer exit from a full table.
4. Before coding, record the selected rule, involved inventory keys, intended
   test and case IDs, expected observation and closest refusal. If a review
   question blocks that behavior, land its specification resolution first.
   Split an oversized row in the table before starting. Preserve its gate.

## One vertical change

Paths in guides start at `crates/vibra-<crate>/src/` unless qualified.
Each brief gives the change and probes after writing failing tests.
Resolve `tests/it/coverage` under `crates/vibra-conformance/`.
For paths beginning with docs or .github, start at the repository root.
Apply the relevant rows of this matrix.

- **Reference.** Hand-derive an accepted case under `conformance/cases` and
  a focused Rust failure path. Run the interpreter first. Check the nearest
  ill-typed input against chapter 07 for code, level and span, with a valid
  following form still checked. Format twice and recheck the accepted case.
  For a driver-only step substitute malformed input followed by a clean
  retry. No source grammar or formatter change is planned.
- **Lowering.** Start at `lower/lib.rs` (`lower_with_leaves`, reachable
  preflight, `form::SLICE` and `form::REFUSED`), then `layout.rs` and
  `emit.rs`. Take only checked inputs. Check an unsupported reachable body
  even on a dead branch. Refuse the whole program before any action.
  Preserve deterministic refusal order and source origins.
- **Execution.** For new instructions change `exec/kinds.rs`, `text.rs`
  and `verify.rs` together. Test text round-trip, malformed arity, classes,
  resume target, slot reuse, ownership at joins and bounds before allocation.
  Implement in `nexus/context.rs`, `store.rs` or `intrinsic.rs`, then
  `nexus-eval/lib.rs`, `codegen/function.rs`, `services.rs` and the
  required `nexus-bridge/routines.rs` entry. Verify before emission.
  Exercise generated code in a linked process. Check live storage returns
  to retained module roots after success, failure and cancellation.
- **Observation.** Use [differential execution](../../spec/07-diagnostics-and-conformance.md#differential-execution).
  Each executor/quota gets a fresh equivalent world. Run interpreter once,
  stepper and linked process each unbounded and at one. Compare each to
  the same expectation. Report first differing field, case, executor and
  quota. Compare decoded run documents with only the specified failure
  message exception. Include typed errors, assertion results, startup,
  exit, trap origin and ordered completed events. Count broker submissions
  independently so identical output cannot conceal a repeated write.
  Registry changes also run the four paths of the shared vectors in
  `ir/external/vectors.rs` and the named Nexus family test.
- **Publication.** M1 and M2 use existing source diagnostics and public
  schemas. Private observation changes need version checks, malformed and
  truncated input tests. Changes to observable contracts follow the review
  queue. Update canonical prose, [manual and feature map](../../manual/features.md)
  for programmer-visible changes, schemas and CLI inventory together.
  Evidence and infrastructure rows add no language behavior. Use a corrupted
  fixture and restored control to prove their checks fail and recover.

## Accounting

At [M4 exit](../v0.0.2/m4/exit.md#handoff-to-v003-m1), 19 of 361 executable
cases matched on Windows and the stepper. Of 425 capability rows, 336 had
M1 as first owner, 88 M2 and one M3. The [M4 follow-up](https://github.com/nahharris/vibra/pull/450)
removes the cleanup row, yielding 424 total and 335 M1 at `c3bb8b20`.
Recount at every handoff. These are
different denominators. Neither count is a coverage target.

- [Parity](../../../conformance/native-parity.tsv) follows accepted
  `interpret`, `workspaceRun` and `workspaceTest` programs, including failed
  executions. Recompute from `conformance/parity.rs` and the current corpus.
  Add new cases immediately. Never remove a failure or downgrade a match.
- [Gaps](../../../conformance/native-gaps.tsv) follow capabilities. Update
  `crates/vibra-conformance/tests/it/coverage/gaps.rs` enumeration, truth
  checks and successor tests alongside their implementation. A provider
  bound at startup does not prove an operation can be called. A native
  library routine does not prove the execution IR accepts its intrinsic.
  Check each distinction with a negative mutation.
- Promote only measured cells. A feature used by several cases can leave
  some pending on another feature. Run `Inventory::conflicts_with` and the
  inverse coverage checks. Transfer remaining platform debt to M2. Before
  closing any row completely, use the existing all-supported
  representation in [C1](contracts.md#c1-inventory). Track newly exposed
  gaps by capability and named step in the PR. Exit sweeps include new rows.

### Partial capabilities

At M4, `parity.rs` collects detailed usage mainly for workspace runs.
For each new root collect the actual reachable uses from checked evidence.
Treat missing preparation evidence as a failed comparison. Cover the
stepper separately. A pending cell with an agreeing run stays pending
until the inventory is updated. A mismatch still fails.

In M1 03 extend the coverage audit so a supported subcase can be measured
while the residual refusal remains explicit. Give accepted and residual
subcases distinct tested predicates and keys if the old key conflates them.
Preserve the old obligation and account for both directions in the audit.
For example, constructing a scalar record at 09 does not prove a record
holding a plan at 55. A probe of the latter must still fail closed until
that step. Likewise test the later interface-plan and closure combinations.
Recompute operation reachability whenever an argument type becomes available.
Update the frozen M4 truth checks alongside each change.

## Verification and handback

From a clean repo root with pinned dependencies available, build separate
archives before running linked tests. Check each exit status individually.

```powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-build --all-features
cargo test --locked --offline -p vibra-conformance --all-features differential
cargo test --locked --offline -p vibra-conformance --all-features coverage
cargo test --locked --offline --workspace --all-targets --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --target x86_64-pc-windows-msvc
```

Also run the [lint, documentation and boundary checks](../nexus/validation.md#before-merging-a-package).
Record nonempty focused selections. A zero exit with missing native lines
cannot qualify a platform. Preserve raw logs for each gate under the
milestone's `evidence/` or link immutable CI artifacts. Register the fixture,
expected observations and freeze SHA before the sweep, as in
[M4](../v0.0.2/m4/evidence/agreement-registration.md). Rerun affected
checks after changes. Record this block in the PR and link it from the row.

```text
Milestone / step / X3 / branch / PR / integration base / tested SHA
Spec sections / decisions / changed keys / Rust tests / corpus IDs
Target / tool and archive identities / quotas / commands and exit codes
Host passed, failed, ignored / corpus passed, failed, unknown, unavailable per executor
Pending before and after / first difference or none / evidence links
Review and CI state / actual merge SHA when known / next row and blockers
```
