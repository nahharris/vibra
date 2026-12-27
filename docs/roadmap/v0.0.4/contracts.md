# v0.0.4 decision register

[Release](README.md) · [Stories](design.md) · [Handoff](handoff.md)

Owner direction is recorded from the 2026-12-27 design conversation. The
first two choices preceded the release planning rounds numbered 1–7 below.
The first three-milestone breakdown was superseded at answer 5. The original
M1 decisions now cover M1–M4. Numbers in the last column refer to the
[step tables](README.md#design-handoff). Approval of a plan does not approve
a spelling, schema, command or implementation. No v0.0.4 gate is evidenced.

## Reviewed direction

| ID | State and source | Depends on | Decision, counterexample and alternative | Applies to |
| --- | --- | --- | --- | --- |
| D01 | Owner, scope request | — | Invest in instrumentation and MCP. An editor can navigate to a failure without explaining a corrupted byte. Defer the editor client. | M1 08–13, M3, M4 |
| D02 | Owner, debugger answer 1 | D01 | Use interpreter execution for all interactive work. Native registers would require three platform contracts before the first investigation. Keep native concurrency parity separate. | M2–M4 |
| D03 | Owner, debugger answer 2 | D02 | Preserve history and fork at a verified call boundary. Old locals can be invalid after a capture changes. Replay earlier or from entry instead of mutating live frames. | M2 17, M3 23, M4 36–38 |
| D06 | Owner, request to include interactive programming and worlds | D02, D03 | Support checked expressions in context, reusable results, draft definitions, isolated worlds, candidate comparison and explicit promotion. Patching alone cannot try an expression over a historical local. Preserve fresh eval. | M2, M3 28, M4 |
| D04 | Owner, planning 1 | D01 | Pause visibly at the recording storage bound and offer explicit extension. A rolling window loses the first bad write. Preserve the earliest evidence. | M2 18, M3 23–31 and 47, M4 39 and 43 |
| D05 | Owner, planning 2 | D02 | Cover every supported real interpreter operation. Replays and experiments use no live provider. Simulated fixtures alone cannot reproduce a particular real read. | M2 18, M3 32–35 and 47, M4 39–40 |
| S1 | Owner, planning 3 | D06 | Share a workspace-local service between CLI and stdio MCP. Persist explicitly and reopen after restart. Automatic saves could retain private inputs without a request. | M1 08–13, M2 14–17, M4 39–40 |
| L1 | Owner, planning 4 | — | Use a separately maintained Vibra binary-data library with two pinned revisions. A separate toy bug would leave the upgrade and trace gates disconnected. | M1 02–07 and 45, M3 47, M4 44 |
| P1 | Owner, planning 5 | D01, D06 | Split the 44-step first milestone. Otherwise use of the adapter would wait on time travel. Keep old IDs and add independent exit checks. | M1–M4, former M2/M3 become M5/M6 |
| T1 | Owner, planning 6 | — | Require paired CLI/MCP transcripts, independently authored conformance expectations and real linked processes where applicable. Use Rust controls for invisible faults. A mocked adapter alone cannot prove parity. | All milestones |
| P2 | Owner approved, planning 7 | P1, T1 | Six milestones and 76 steps approved for specification work, including the three new exits. A change in scope or missing technical edge reopens the affected plan. | All tables |

## Specification queue

Each entry is a proposal until its linked prerequisite lands. Preserve the
owner's choices above in any alternative. Record the approved clauses,
review and merge SHA here when available. No product code is eligible from
a roadmap decision alone.

| ID | Depends on | Decision to settle and recommendation | Owner step and affected work |
| --- | --- | --- | --- |
| L2 | L1 | A power loss between tree and lock writes can mix revisions. Specify a staged, recoverable publication and refusal of mixed state. Compare with replacement under exclusive coordination. Define conflicts for transitive names, mixed locks, hashes, build identity and change classification. | [M1 02](m1/steps/02.md) before 03–07 and 13 |
| S2 | S1, T1 | A second client can resume an obsolete stop. Serialize mutations per session under expected revision and generation, while allowing independent readers. Compare with exclusive single-client leases. Set discovery, revocation, request replay, cancellation, inventory and per-operation permissions. | [M1 08](m1/steps/08.md) before 09–13 and M2 |
| E1 | S2, D06 | A retained closure can depend on a replaced definition. Prefer versioned drafts with explicit invalidation over late rebinding. Close form grammar, imports, shadowing, types, expiry, work bounds and promotion through existing plans. | [M2 14](m2/steps/14.md) before 15–17 and historical evaluation |
| W1 | S2, D04, D05 | A checkpoint taken after consuming input must restore cursor and budget too. Specify versioned inputs plus reconstruction events, with optional validated snapshots. Compare full copies. Define intervention profile, visibility, safe capture reservation, retention and fail-closed divergence. | [M2 18](m2/steps/18.md) before 19–22 and recording |
| H1 | E1, W1, D03 | Two calls at one span can refer to different inputs. Prefer branch-scoped occurrence identities and verified alignment over matching sequence numbers. Set stop semantics, historical eval, path evidence, privacy, comparison, fork and reopen rules. | [M3 23](m3/steps/23.md) before 24–35 and M4 |
| C1 | T1, H1 | Follow [N50–52](../nexus/decisions.md) and address every [X4-S1 question](../nexus/plan-v0.0.4.md#x4-s1--concurrency-specification). A timeout can precede a real reply. Prefer explicit late outcomes, per-pair FIFO and checked library operations. Justify any new keyword. A sequential recording cannot specify runnable choices. | [M5 01](m5/steps/01.md) before all concurrency behavior |
| C2 | C1, qualified native ABI | An old descriptor can misread a parked frame. Version the ABI, reject stale descriptors and copy neutral data between pinned contexts. Shared arenas and silent upgrades would break ownership or admission. Set placement, waiting, transfer and comparative evidence schemas. | [M6 01](m6/steps/01.md) before native work |

## External inputs

- The library and revision pair are unselected. Step 06 records provenance,
  permission to redistribute the fixtures, a useful independent consumer and
  an observed upgrade failure. If none qualifies, report the missing input
  and keep L1 open for evidence. Do not silently count an in-tree mock.
- Re-read the v0.0.3 exit, live schema inventory and supported driver matrix
  at integration. Design work can proceed without claiming its future exit.
- M6 requires each actual target and hardware with two or more cores. State
  whether race instrumentation ran and why any platform could not run it.
