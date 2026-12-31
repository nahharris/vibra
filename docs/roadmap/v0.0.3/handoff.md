# v0.0.3 implementation handoff

**Resume native qualification at M3 and syntax implementation at M4.** The release [gate](README.md#release-gate)
and the four milestone READMEs define scope. Each tracking row links to a
guide. Read the brief, the common procedure below and the corresponding
[Nexus validation lines](../nexus/plan-v0.0.3.md) together. Step numbers
are local to a milestone. X3 numbers remain stable across the release.

## Resume design

**Syntax, 2026-12-29.** The owner [approved all six decisions](contracts.md#final-syntax-decisions),
including the [six-step graph and test boundaries](m4/README.md#step-table).
Base `origin/main` at `c40049505`. Integrate locally on `v0.0.3/m4` and
use one standing draft PR to main. Run focused checks and batch pushes.
Keep the [keyword choices](contracts.md#keyword-decisions) and
[applied selectors](m4/surface.md#associated-constant-lookup). Preserve the
[44-session study](m4/composition/README.md) separately from step 05.

Verify the [M3 macOS replay](m3/README.md#macos-follow-up) before claiming
its gate. The owner authorized local work without waiting for CI. M4 starts with [01](m4/steps/01.md), including the charter
change for anonymous enums, coordinated grammar and machine schemas,
diagnostics and independent positive and negative vectors. Use the target grammar on the local integration branch. Keep the cutover
local until its consumers agree. No release qualification is claimed.

The [integrated checks](m4/data-checks.md#integrated-windows-checks)
record the syntax and tooling cutover. The six new executable cases matched
locally on all three executors. The [new pilot](m4/heldout/README.md)
records first replies and one repair per failed source. The
[composition replay](m4/composition/README.md) checks the approved forms.
Keep [PR 548](https://github.com/nahharris/vibra/pull/548) in draft.
Finish installed Windows validation using the pinned toolchain and run
the full Linux and macOS comparisons before closing the release gate.
Do not promote pending cells from another host's results.

Run `python -B docs/roadmap/check_design.py`,
the offline [study checks](m4/study/README.md#reproduction-and-limits),
the [keyword graders and identifier inventory](m4/keywords/README.md#reproduce),
the [type assignment grader](m4/type-slots/README.md) and [semantic checks](m4/README.md#semantic-checks),
`python -B docs/roadmap/v0.0.3/m4/pilot/score.py` and `git diff --check`.
Use the common validation commands below for implementation.

**Base checked 2026-12-27.** `origin/main` at `73eee2b79` includes
[M1](m1/exit.md) via [#452](https://github.com/nahharris/vibra/pull/452)
and [M2](m2/exit.md) via [#454](https://github.com/nahharris/vibra/pull/454).
The merge tree matches `f592a5598`, the M2 exit commit. The registered
[three-host sweep](m2/exit.md#the-sweep) tested `e6c702e24`. Only CI and
M2 records changed between that freeze and the merge. The
[logs](m2/evidence/13-logs.zip) show 1,929 passing corpus cases on each
host and 527 matches per executor, with no pending, unavailable or failed
execution. These counts describe M2.

**Historical M3 assignment.** [Standing PR #503](https://github.com/nahharris/vibra/pull/503)
collects the M3 step PRs. [M3 01](m3/steps/01.md) records the
[owner answers](contracts.md#decision-round) and the
[independent vectors](m3/evidence/01-build-contract.md) and merged as
`b5565d348`. [#505](https://github.com/nahharris/vibra/pull/505) records
the [three private builds](m3/evidence/12-pinned-pair.md) and merged as
`dc8b9d31a`. [#506](https://github.com/nahharris/vibra/pull/506) covers
[publication](m3/steps/13.md) and its [recovery matrix](m3/evidence/13-publication.md).
It merged as `6eb494a80`. [02](m3/steps/02.md) exposes `vibra build` in
[#507](https://github.com/nahharris/vibra/pull/507). The eleven
[public cases](m3/evidence/02-public-build.md#hosted-observations)
passed on all three hosts. The [updated inventory and relocated binaries](m3/evidence/02-public-build.md#after-inventory-promotion)
passed on all three hosts at `5cb0f512b`. After [final verification](m3/evidence/02-public-build.md#final-verification)
#507 merged as `7259c882e`. [03](m3/steps/03.md) records the
[identity and admission results](m3/evidence/03-identity.md#hosted-observations)
on all three hosts at `05c927c29` in [#509](https://github.com/nahharris/vibra/pull/509).
It merged as `32c93ad35`. [04](m3/steps/04.md) removes Windows linker
timestamp variability in [#510](https://github.com/nahharris/vibra/pull/510).
The [Windows comparison](m3/evidence/04-reproduction.md#windows-comparison-with-brepro)
matched both files across clean checkouts and after archive repair.
The 13 checks passed and #510 merged as `bce27af08`.
[05](m3/steps/05.md) in [#511](https://github.com/nahharris/vibra/pull/511)
repeated the [Linux comparison](m3/evidence/05-linux.md#hosted-observations)
with only loopback available and verified compiler selection after repair.
It merged as `27db89c07` after all 13 checks passed.
[06](m3/steps/06.md) reproduced [the signed Mach-O pair](m3/evidence/06-macos.md#signed-comparison-after-the-linker-change)
and refused the alternate SDK. [#513](https://github.com/nahharris/vibra/pull/513)
merged as `4eed40ceb`. [Stack #515](https://github.com/nahharris/vibra/stack/515)
continues with installation (#514). Merge each step into
the standing branch once verified. Preserve the [test seams](design.md#testing-decisions).
The release owner approved [C5](contracts.md#c5-qualification) on the
[three measured hosts](m3/evidence/08-qualification.md#host-table).
Enforce both profiles in 09, verify the installed inventory in 10 and
repeat the complete matrix on the release candidate in 11.

For M3 use GitHub-hosted checks for all test execution.
Under the [PR check policy](../execution.md#branch-and-pull-request-model),
request macOS separately when checking a candidate before integration.
Keep the [C5 matrix](contracts.md#c5-qualification) complete for qualification.

The following commands describe runner work and the earlier baseline.
From the repository root, check the design and the inherited portable
identity first. The last command should select the `build_identity` tests
(15 at this base). Run the linked checks below after building both archives.

```powershell
git merge-base --is-ancestor f592a5598 HEAD
python docs/roadmap/check_design.py
git diff --check
cargo test --locked --offline -p vibra-workspace --test it -- build_identity::
```

### Windows baseline on 2026-12-27

Local `x86_64-pc-windows-msvc`, Rust 1.96.1, code at `73eee2b79`.
The two [archive builds](#verification-and-handback) and the following
checks exited 0. The first attempt to run a conformance integration test
while the corpus was active failed before testing. Windows denied Cargo's
attempt to replace the running executable. The retry ran after it exited.

| Check | Observed |
| --- | --- |
| `build_identity::` above | 15 passed |
| `cargo test --locked --offline -p vibra-build --all-features --test it -- discovery:: refusal:: profile::` | 26 passed |
| `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --no-cache` | 1,929 passed, zero failed, unknown or unavailable. Interpreter, stepper and native each matched 527. Both quotas agreed, with 472 yielding at one. |
| `cargo test --locked --offline -p vibra-conformance --all-features --test it -- driver:: architecture_boundary:: coverage::gaps:: diagnostic_registry:: spec_examples:: --nocapture` | 68 passed, including the eight controlled refusals and successful retries |
| `cargo test --locked --offline -p vibra-schema --all-features` | 82 passed for the existing schemas |

These were focused host tests and the independent corpus without a
qualification target. The full workspace and the three-target sweep were
not repeated. No M3 capability changed.

## Start a session

1. Read [AGENTS.md](../../../AGENTS.md), the [charter](../../spec/00-charter.md),
   [execution model](../execution.md), [Nexus design](../nexus/design.md),
   [decisions](../nexus/decisions.md) and [review queue](contracts.md).
   Check the current spec and integration tip against the linked guide.
2. Refresh main and verify the M2 exit is an ancestor of the M3 base.
   Check actual PRs, the table's direct blockers and the contract queue.
   Work within M3 may overlap where prerequisites permit. Recheck shared
   inventory and verifier edits after merging.
3. Bootstrap `v0.0.3/m3` from refreshed main with planning files only.
   Once published, use one branch and PR per step from refreshed
   `origin/v0.0.3/m3`. Keep the standing draft into main open throughout
   M3, following the [execution model](../execution.md#branch-and-pull-request-model).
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
- **Publication.** Private observation changes need version checks, malformed and
  truncated input tests. Changes to observable contracts follow the review
  queue. Update canonical prose, [manual and feature map](../../manual/features.md)
  for programmer-visible changes, schemas and CLI inventory together.
  Evidence and infrastructure rows add no language behavior. Use a corrupted
  fixture and restored control to prove their checks fail and recover.

## Accounting

At [M2 exit](m2/exit.md#the-inventories) all 527 parity rows matched in
all four columns. Of 411 capability rows, 410 were supported everywhere.
The three remaining gaps were the `command` / `build` cells. In M3 step
02 the installed command ran on each host. The inventory now records
411 supported rows, zero gaps per host and 527 unchanged parity rows.
Recount at every handoff. The eight [driver cases](../../../conformance/driver) have
their own test adapter and contribute to neither count.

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
  inverse coverage checks. When closing a row, use the all-supported
  representation in [C1](contracts.md#c1-inventory). Track newly exposed
  gaps by capability and named step in the PR. Exit sweeps include new rows.

The [command audit](../../../crates/vibra-conformance/tests/it/coverage/gaps.rs)
checks the command table, reads the installed CLI's JSON help, and runs
a fresh public case. Only a native host can verify its own build cell.

## Verification and handback

From a clean hosted checkout with pinned dependencies available, build
separate archives. The public CLI and in-process tests each need a
sibling system archive and pin. As in the [installation step](../../../.github/scripts/install-cli.sh),
use fresh destinations. Never refresh a pin in an existing installation.
Check each exit status individually.

```powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo build --locked --offline -p vibra-cli --bin vibra
python crates/vibra-build/package_archive.py target/nexus-system/debug target/debug
python crates/vibra-build/package_archive.py target/nexus-system/debug target/debug/deps
cargo test --locked --offline -p vibra-conformance --all-features --test it -- driver:: architecture_boundary:: coverage::gaps:: --nocapture
cargo test --locked --offline -p vibra-build --all-features
cargo test --locked --offline -p vibra-conformance --all-features differential
cargo test --locked --offline -p vibra-conformance --all-features coverage
cargo test --locked --offline --workspace --all-targets --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --target x86_64-pc-windows-msvc --no-cache
```

On Linux and macOS use `python3` for the packaging commands.
Use the actual [host triple](README.md#supported-targets) in the last
command. Run the Cargo commands in sequence. On Windows a running corpus
executable can prevent Cargo replacing it for an integration test.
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
