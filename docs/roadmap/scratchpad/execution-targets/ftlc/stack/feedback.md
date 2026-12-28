# How much can partial feedback save?

[Decision P2](contracts.md) · [Experiment 2](development.md) · [Paired observations](feedback.jsonl) · [Runnable control](control.jsonl)

## User stories

1. An editor can surface early diagnostics without waiting for an unusually
   expensive compile-time evaluation.
2. A programmer can tell exactly what was deferred. No partial answer
   can authorize building, running, publishing or declaring a check passed.

## Implementation decisions

**Keep complete checks as the default. Consider a budgeted editor path
only when a full analysis risks a long pause.** The default should still
pursue a full answer. Most measured responses gained nothing from deferral.

The [disposable experiment](feedback_path.py) leaves guard certification,
proof discharge and pattern analysis in place. It skips the last
[constant guard folding step](../../../../../../crates/vibra-types/src/check/contract.rs#L650)
for guards with an explicit consequence, only for one diagnostic request.
A separate private response contains the source revision, diagnostic
array, a deferred-work list, `complete=false` and `runnable=false`.
It deliberately exits with laboratory code 80 and never emits a success
result or executable. No new protocol spelling or public exit code is
approved. The wrapper still serializes and parses a full internal response,
so its overhead is included.

| Case | Full → partial wall ms | Paired saving ms | Faster | Difference in observed diagnostics |
| --- | ---: | ---: | ---: | --- |
| Constant guard reaches the limit | 1,654.2 → 88.5 | 1,571.5 | 5/5 | Lost one `@tool.limitExceeded` |
| start | 78.9 → 86.4 | −6.6 | 2/5 | None |
| tree511 | 133.4 → 130.8 | −4.2 | 2/5 | None |
| 256 provable postconditions | 119.0 → 115.6 | −8.0 | 2/5 | None |
| 256 unproved postconditions | 112.8 → 120.7 | −8.6 | 0/5 | Same 256 findings |
| False postcondition | 76.1 → 86.7 | −9.3 | 1/5 | Same refutation |

Arm medians and medians of paired differences can have opposite signs.
The 94.8% paired reduction on the limit case is specific to a repeated
predicate built to exhaust the budget. The result has strictly less
information. The full and partial runs observed the same workspace
revision. The same binary refused the development executable with the
limit diagnostic intact. Do not infer that removing this fold preserves
all facts or generated code from the seven other diagnostic matches.

### Negotiation boundaries

| Decision | Recommendation | What would go wrong |
| --- | --- | --- |
| Reuse pure internal work | Allow after exact input equality, bounded ownership and deterministic error tests | A stale witness or manifest can pair evidence with a different program |
| Defer expensive folding for feedback | Investigate interruption at a deterministic work budget, mark every dependent answer incomplete, offer full analysis on request | A limit or a newly refutable pattern can be missed |
| Suppress bare obligations or certification | Keep mandatory before execution. An editor can only withhold a verdict | A false postcondition or lost requirement would appear accepted |
| Skip effects, grants, type safety, IR checks or runtime admission | Keep mandatory. No measured case warrants opening these boundaries | A program can acquire the wrong authority, violate execution assumptions or run an incompatible image |
| Elide publication | Only on the separately selected development path under P1 | An apparently recoverable build would be missing evidence and rollback |

**Next experiment.** Start with the full computation. Count evaluator
reductions per site and per revision. When the feedback budget expires,
preserve the continuation or queue a clean full check. Attribute pending
diagnostics to the affected sites, suppress downstream success claims,
and tag the result with revision, requested analysis and budget. Discard
stale completions, bound queues and retained memory, and never share an
incomplete cache entry with a complete consumer. Compare this with
memoizing identical pure predicate calls while still accounting for
logical reductions. Otherwise a cache hit can change a specified limit
and make a failing program pass. Neither mechanism is implemented here.

## Testing decisions

From the same disposable lab after [experiment 3](backend.md), with
the [analysis fixtures](analyses.py) from experiment 2 intact.

```powershell
New-LabVariant feedback_path feedback
& $py -B "$stack/feedback.py"
& $py -B "$stack/audit_feedback.py"
```

[Runner](feedback.py) collects 96 observations across eight fixtures, plus
one executable refusal. [Audit](audit_feedback.py) checks revision equality,
full diagnostic-array hashes, deferred responses and the expected limit
difference. The runner checks absence of a published slot. Copy the two
files from `tmp/runs-feedback` beside the audit and `audit.py` for a rerun.
Five randomized pairs per fixture after block zero. Different machine
load from experiment 2. Compare arms within a series only.

Before a public command, add cancellation during evaluation, stale edits,
concurrent completion, multiple guard sites, pattern dependencies, proof
limits, unknown results, output-budget exhaustion, malformed input and
cross-profile cache tests. Reconcile the [type system](../../../../../spec/02-type-system.md),
command protocol, limit profiles, diagnostic schemas, feature map, both
test suites and the owning release gate together. P4 stays open.
