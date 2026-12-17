# Step 28: review-semantics

Kind: evidence. The second gate: an independent review of the execution
IR's additions, the runtime, the generator, the bridge, the launcher, the
lowering, and the pipeline, before the comparison is built on them. The
reviewer did not write steps 11 to 27.
Depends on: 25, 27.
Crates: none.

## Prerequisites

- Read: [architecture](../architecture.md) section 3; the guides and
  reports of steps 11 to 27; chapter 06 from "Callable contract
  execution" to "Native execution".

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-nexus-bridge/src/lib.rs:201` | `pub const ROUTINES: &[Routine] = &[` | the surface generated code can call |

## Files owned

- `docs/roadmap/v0.0.2/m4/evidence/review-semantics.md`

## Ordered tasks

1. Attack each invariant I1 to I18, I22 to I27, and I30 of the
   architecture with an input its rows do not hold, and record what
   happened.
2. Read every `unsafe` block of the bridge that steps 14 to 23 added or
   touched, against the invariant its step's report gives it.
3. Questions: can a program reach a host operation without a grant the
   launch sequence installed? Can a step end between a dispatch and its
   commit? Can a plan be changed after it is built? Is there a checked
   form that lowers to something the interpreter does differently, on a
   position no row holds? Does any index of a variant come from anywhere
   but a checked type? Can the launcher be made to read a recipe from
   outside the executable? Is a refusal ever partial?
4. The nine expectations again: the case directories are unchanged since
   the rebase gate, or each changed field is derived anew, one sentence
   per field, as that gate did.
5. Rule on each finding: fixed in step 29, or tabled with an owner.

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| every invariant was attacked | positive | the review document | each listed invariant has an input and an outcome | architecture, section 3 |
| every unsafe block was read | positive | the blocks the reports list | each has a verdict | 06: "The bridge and the file-scope adapter are the only places in the workspace's source that contain unsafe or foreign-ABI operations." |
| the expectations are the gate's | negative | `git diff --stat` of the nine case directories since the rebase gate's commit | empty, or every changed field listed with its sentence and a verdict | 07: "Expected results are never regenerated from native or stepper output to make a failure pass." |
| every finding is ruled | negative | the findings | none without `fix` or `tabled` and an owner | execution model |

## Diagnostics and schema changes

None.

## Validation

```powershell
git diff --check
```

Read: exits 0. Platforms: none; the step writes a document.

## Stays unavailable

The comparison of the three executors.

## Excluded

Fixing a finding; the whole audit of the bridge's `unsafe`, which v0.0.3
owes.

## Completion evidence

- [ ] The review document names its reviewer and the commit it read.
- [ ] Every finding has an input, a severity, and a ruling.
