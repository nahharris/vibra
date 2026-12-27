# v0.0.4 implementation handoff

[Plan](README.md) · [Owner decisions and specification queue](contracts.md) ·
[Execution model](../execution.md) · [Design process](../design.md)

## Start here

The owner approved the seven-milestone, 100-step plan for specification work
in [decision P4](contracts.md#library-expansion). All rows start unimplemented.
The numbered tables own live status. The specification prerequisites own
the observable decisions. Start with [M1 01](m1/steps/01.md) at integration.
Then [02](m1/steps/02.md) and [08](m1/steps/08.md) can progress independently.
The session contract can progress independently of the CBOR pins.

Design base was refreshed main `73eee2b79` plus the initial scope commit
`afc5442c3`. At inspection, the separate v0.0.3 M3 branch at `dc8b9d31a`
still had an open release gate and changes to chapters 04–07. Recheck the
actual merge base, commands, approval pins, artifact and semantic identity,
manifest, publication and native ABI before starting. Resolve discrepancies
in the specification first. The sessions run only on the interpreter.

| Starting claim | Evidence to inspect and limit |
| --- | --- |
| Executable parity | [v0.0.3 M2 exit](../v0.0.3/m2/exit.md) records 527 cases on three targets at its freeze. Recount on the new base. This does not evidence sessions or workers. |
| Local packages | [Dependency capture](../../../crates/vibra-workspace/src/dependencies.rs), [Rust tests](../../../crates/vibra-workspace/tests/it/dependencies.rs) and [unavailable Git case](../../../conformance/cases/PROJECT/V2-PROJECT-git-dependency-unavailable/case.toml). Reconcile the refusal only when the positive path lands. |
| One-shot tools | [Manual inventory](../../manual/features.md), [tooling chapter](../../spec/05-tooling.md) and [CLI inventory](../../../crates/vibra-cli/src/inventory.rs). The target MCP contract exceeds current delivery. Persistent REPL and redefinition are explicitly excluded until revised. |
| World and audit | [World rules](../../spec/06-runtime.md#host-world), [provider tests](../../../crates/vibra-host/tests/it/world.rs), [fixture case](../../../conformance/cases/RUNTIME/V2-RUNTIME-test-world-fixtures/case.toml) and [library origin](../../../conformance/cases/RUNTIME/V2-RUNTIME-trace-library-origin/case.toml). Input documents and completed calls alone cannot restore an activation. |
| Actor foundations | [Kernel](../../../crates/vibra-actors/src/kernel.rs) and [scripted replay tests](../../../crates/vibra-actors/tests/it/replay.rs). Source contracts, complete scheduler replay and native execution remain unqualified. |

## Integration order

After the preceding exit, branch the milestone from refreshed main. Branch
each small change from its refreshed integration tip. Follow the lowest
eligible unfinished number. Check actual merges, direct blockers, external
inputs and approved contracts before starting. Shared paths alone create no
technical edge. Keep unrelated changes outside the branch.

| Branch | Entry and first eligible work | Required exit |
| --- | --- | --- |
| v0.0.4/m1 | v0.0.3 exit → [01](m1/steps/01.md) | [45](m1/steps/45.md) verified offline upgrade, protected repair and paired tools |
| v0.0.4/m2 | M1 exit → [14](m2/steps/14.md) and [18](m2/steps/18.md) | [46](m2/steps/46.md) interactive drafts and world isolation |
| v0.0.4/m3 | M2 exit → [23](m3/steps/23.md) | [47](m3/steps/47.md) byte investigation and full host inventory |
| v0.0.4/m4 | M3 exit → [36](m4/steps/36.md) | [44](m4/steps/44.md) repair with branches, restart and promotion |
| v0.0.4/m5 | M4 exit and M1 CBOR pair → [01](m5/steps/01.md) | [21](m5/steps/21.md) offline consumer and library quality matrix |
| v0.0.4/m6 | M5 exit → [01](m6/steps/01.md) | [15](m6/steps/15.md) schedule and source coverage |
| v0.0.4/m7 | M6 exit and qualified native baseline → [01](m7/steps/01.md) | [14](m7/steps/14.md) all release gates |

Local tables keep the original 01–44 IDs for the first four milestones
and add 45–47 for their new evidence checks. M1 48–50 qualify the CBOR
releases before 06. Original M5 and M6 moved to M6 and M7 with local IDs
unchanged. References always include the
milestone. Earlier milestone inputs appear in the guide instead of the local
blocker column. Nexus package numbers remain unchanged. Treat its stage
numbers as architecture references. The milestone tables govern
merge order and group checker and executor work by source behavior.

## Library delivery

Use the [package boundaries and quality gate](libraries.md) for M1 48–50
and M5. Test package changes in their owning checkout. Register the exact
package pin and independent consumer in Vibra only after that release is
available. Freeze package commands and corpus inputs at the contract step.
Validate actual sync once with an approved source, then disconnect for
the consumer build, tests and run. Before M5 exit exercise both configuration
formats and the independent reader on every target. Archive the registered
precision, size and runtime budgets with their measurements.

## Vertical slices

1. Read AGENTS.md, the charter, the linked spec sections, applicable
   [queue rows](contracts.md#specification-queue) and the guide. The guide
   names starting files at the design base. Locate their successors if
   needed. Record excluded behavior and prerequisites in the change.
2. For a specification prerequisite, cover every affected chapter including
   diagnostics, cases, schemas, closed inventories, exclusion changes and
   version transitions. Review golden documents and refusal examples. Do
   not advertise an unimplemented operation. Record accepted rulings and
   implementation blockers in the queue.
3. For a behavior change, write an independent corpus expectation and Rust
   regression before implementation. Include a normal case, the guide's
   negative control, recovery after failure and the exact boundary with an
   adjacent outside case. Check diagnostic code, level, origin, schema and
   stable formatting or explicitly justify inapplicability. Verify the
   expected failure first.
4. Implement the smallest public operation through the shared engine.
   For each session outcome include both clients, malformed and stale inputs,
   denied authority, cancellation, pagination and completeness. For each
   concurrent source operation include static admission, dynamic outcomes,
   trace and replay. Keep unused profiles unavailable with honest diagnostics.
   M7 also requires verifier, lowering, stepper, code generation, linked
   runtime and negative IR controls for each instruction family.
5. Update canonical prose, rule IDs, diagnostics, schemas, capability
   inventory, [manual and feature map](../../manual/features.md) and relevant
   gate evidence in the same change. Use the native parity inventory for
   accepted executable programs, including new cases. Track unqualified
   native behavior explicitly until M7. Never erase an earlier obligation.
6. Infrastructure and evidence exceptions cannot change user behavior.
   Run focused harness regressions for infrastructure. Freeze expected
   outcomes before evidence sweeps and preserve discrepancies.

## Verification

For design-only changes run from the repository root in a clean checkout
with Python 3.10 or newer. Verify local links, table/brief agreement and
cross-milestone entry requirements in addition to the graph check.

```powershell
python -B docs/roadmap/check_design.py
git diff --check
```

For specification prerequisites also validate affected schema, registry,
reference and example readers. For executable changes start with the owning
package and replace the example package as needed. Run applicable archive
builds before linked tests. Check each exit separately. Use the repository's
pinned dependencies and the [validation rules](../nexus/validation.md).
A missing tool or zero selected tests is incomplete evidence.

```powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-workspace --all-features
cargo test --locked --offline -p vibra-conformance --all-features coverage
cargo test --locked --offline -p vibra-conformance --all-features differential
cargo test --locked --offline --workspace --all-targets --all-features
cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --target x86_64-pc-windows-msvc
```

For Linux use `x86_64-unknown-linux-gnu` and for macOS `aarch64-apple-darwin`
on those hosts. Refresh commands against the closing v0.0.3 release.
Before any milestone exit require both full suites and relevant platform,
schema, approval, diagnostic and boundary regressions. Real provider runs
use isolated disposable resources, separate from offline deterministic
cases. For M6 and M7 attach the named [Nexus validation](../nexus/plan-v0.0.4.md)
per package. Record unavailable tooling and any skipped checks explicitly.

## Handback

Record milestone, step, story, contract references, branch and PR, base
and tested SHA, toolchain and target, fixture identities, commands, exit
codes, nonzero test selections, suite counts by status, negative control,
remaining unknowns and immutable evidence. Update the table on merge with
the actual SHA. Record the next eligible step or exact blocker.

For the upgrade pair retain the failing consumer and original protected
selection separately from its repaired successor. M3 and M4 need that same
failure even after M1 passes. The selected library is CBOR. Record the actual upstream and both
release hashes in [M1 48–50](m1/steps/48.md) before 06. The independent
package must bootstrap without the M5 libraries.
No technical behavior or release exit was verified by this planning change.
