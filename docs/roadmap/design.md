# Release and milestone design

Use this workflow for new designs and for changes to existing plans. For a
single feature, work inside its owning release. Keep shipped records intact.
The [authority order](../../AGENTS.md#authority-order) applies throughout.

This adapts Matt Pocock’s grilling, domain-modeling, codebase-design,
to-spec, to-tickets and writing-for-agents practices to Vibra. The repo is
the tracker. The procedure below works without a skill installation.

## 1. Resume from evidence

Read the [roadmap](README.md), owning release, [glossary](../../GLOSSARY.md),
affected chapters, prior exit record and outstanding rulings. Check the base
against refreshed main and inspect the implementation and both suites.
Record the tested baseline separately from planned support. For a resumed
session, identify the last decision, its dependencies and any new evidence
that invalidates it. Stop this step when each claimed starting capability
has evidence or an explicit unknown.

## 2. Resolve decisions with the owner

Maintain a release-local `contracts.md`. Give each decision a stable ID,
status, blocking decisions, affected steps, a concrete counterexample,
options, recommendation and reason. Look up facts yourself. Ask the owner
one numbered round containing only independent choices whose prerequisites
are settled. Phrase each so yes accepts the recommendation. Record the
answer and its source immediately. Recompute the next round from the
answers. Keep unrelated drafting moving.

A proposal, owner direction, approved normative change and verified behavior
are distinct. Record each transition with its evidence. Silence leaves a
choice open. Reopen dependent decisions when a premise changes. Resolve
conflicting active contracts together before implementing affected steps.

Challenge overloaded terms with an example. Record settled vocabulary in
the glossary. Keep design rationale beside its owner. For a surprising,
costly trade-off, preserve the alternatives, consequences and reason in the
existing decision ledger or milestone README. Link to the decision once.

## 3. Describe the behavior

Link `design.md`, `contracts.md` and `handoff.md` from the release README.
Use the [native release](v0.0.3/design.md) as a worked example. Describe the problem, solution and
exclusions. Use the headings `## User stories` for numbered outcomes,
`## Implementation decisions` and `## Testing decisions`.
Map stories to steps and gates. Keep changeable paths and commands in the
handoff or step guides.

For each module, name the caller, smallest useful interface, invariants,
failure modes and complexity kept private. Challenge each new seam by
naming its real adapters. Prefer the highest existing interface that can
show the behavior. Explain which faults need a lower test and why. Check
the chosen seams with the owner before treating them as agreed.

## 4. Review the work graph

Use the [execution model](execution.md) for vertical slices, exceptions,
step evidence and branches. Size each PR for a fresh agent to demonstrate
one outcome. Split a step if success needs another unmerged PR. Each
milestone README owns one step table, one status per row and the gate map.

Use the [M1 table](v0.0.3/m1/README.md#step-table) as the template.
Keep its six columns in order. Give each brief a two-digit or longer ID
and a local link like `steps/01.md`. Write `—` for no local blockers.

Use comma-separated local IDs for direct technical blockers. Record prior
milestone gates, external prerequisites and contract IDs separately.
Explain each edge by asking what would fail without it. Shared files may
require coordination without creating a technical dependency. The final
evidence step must depend transitively on every promised step.

Each linked brief under `steps/` has a matching numbered title, an outcome, applicable
spec sections, entry points, ordered tasks, checkable acceptance criteria,
a negative control and validation instructions. Use `## Work` and
`## Acceptance` with a Markdown checklist. Link shared checks instead
of duplicating them. Keep status and blockers in the table. Test the
handoff from a fresh checkout using only the linked material.

Present the numbered breakdown, outcomes and blockers for owner review.
Ask about size, missing dependencies and splits. Record approval or open
objections. Keep drafts clearly marked until reviewed. Preserve earlier
IDs when adding steps. Use the recorded graph to find eligible work.

## 5. Verify and leave a restart point

Run `python docs/roadmap/check_design.py` from the root with Python 3.10+
and `git diff --check`. CI checks v0.0.3 and new release directories.
The v0.0.1 and v0.0.2 records stay historical. Existing v0.0.4 and v0.0.5
sketches adopt the layout when their first design files or step tables appear. A passing check cannot establish agreement,
sound dependencies or implementation evidence.

In the handoff record the base, design state, unanswered questions, next
eligible work and exact checks. Before implementation, confirm the owner
has accepted the scope, test seams and breakdown, and that each applicable
spec prerequisite has landed. A design-only change claims no release gate.
