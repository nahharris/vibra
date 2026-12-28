# Build and test feedback

Infrastructure experiment based on `585c7679c`, 2026-12-28. The owner
requested optional macOS checks on PRs, adopted the [latency targets](../ci.md)
and authorized test redesign and affected checks. [PR #521](https://github.com/nahharris/vibra/pull/521)
is the first implementation. Its measurements must distinguish the initial
macOS change from the selector and test changes. Bazel remains an experiment
to evaluate after measuring the Cargo path.

## Measure the outcome

Start the clock at PR creation. Stop at the first instant all required
checks have passed for one revision that was current at that instant.
Track head and tested merge SHA together. Never combine different
revisions. Keep elapsed time through retries and superseded runs. Report
PRs closed without green and still-open PRs separately. Also measure
each new head to green so time spent editing a draft is visible.

Report median and p90 by change type, with counts. Separate ordinary PRs
from stacked and standing integration PRs. Break down the last finishing
dependency chain by scheduling delay, setup, cache transfer, compilation,
execution and artifact handling. Use job eligibility and start times for
queue estimates. Count runner-minutes separately.

Two useful traces from the previous policy illustrate different costs.

- [#503](https://github.com/nahharris/vibra/actions/runs/52279446413)
  took about 28 minutes from first job start to last finish. Windows
  finished after about 18 minutes. Its [conformance integration tests](https://github.com/nahharris/vibra/actions/runs/52279446413/job/161705772431)
  alone spent 686 seconds executing after compilation.
- [#517](https://github.com/nahharris/vibra/actions/runs/52197885025)
  ended on Windows. About 11 minutes elapsed between the repair job
  finishing and the seven-second standalone job starting. Preserve the
  clean machine boundary when experimenting with scheduling.

These are job log intervals. Establish a new PR-open baseline after the
macOS change before attributing any gain to Bazel.

### Initial sample before affected checks

At 14:19:40 UTC on 2026-12-28, 13 of 17 PRs opened since December 26
had reached green. Three were still open without green, including the
first revision of #521, and one closed without green. None of the 13
met the target for its change class. The eight full-class milestone
steps took a median 1h45m from opening to green, including edits,
cancellations and reruns. This measures the experience of opening a
draft, including time spent changing it.

Only [#516](https://github.com/nahharris/vibra/actions/runs/52193320611)
passed on the opening revision's first attempt. It opened at 00:13:36
UTC on December 28. macOS started seven seconds later and finished last
at 00:47:50, for 34m14s elapsed. This test change had one or two other
repository runs in progress. One observation cannot establish a typical
time for this load, and repository activity misses other users of the
same runner pool.

Use the same PR opening window to investigate the sample with the
[latency reporter](../../../.github/scripts/ci_latency.py).

```sh
python .github/scripts/ci_latency.py --repo nahharris/vibra \
  --since 2026-12-26 --until 2026-12-28T14:19:40Z --limit 24
```

The window selects PRs. Later changes to their file lists and run
outcomes can change the report. For comparisons, retain the timestamped
JSON from each run and compare successful first revisions within the
same class, PR kind and load group. Report missing groups explicitly.

## Redesign around the behavior under test

1. Keep the [two independent suites](../../spec/07-diagnostics-and-conformance.md#required-implementation-suites).
   Use small host fixtures for algorithm and failure paths. Exercise
   language behavior with real Vibra programs and independent expectations.
   Keep fresh interpreter, stepper and native observations at the required
   quotas on every scheduled host.
2. Profile [the slow host tests](../../../crates/vibra-conformance/tests/it/differential.rs)
   separately from the corpus. For example, prove that a runner refuses
   to regenerate expectations using a tiny read-only corpus and a mismatched
   expectation. Keep an independent whole-corpus immutability check around
   the actual qualification run. Measure discovery, copying, linking and
   execution before deciding which work to share. Keep writable inputs private.
3. Move [workflow text checks](../../../crates/vibra-conformance/tests/it/differential/complete.rs)
   to infrastructure checks. Compare the expected host set for the trigger
   with actual results carrying the tested SHA, host, target, executor,
   quota and case identities. Reject missing, duplicate or stale results.
   Demonstrate that a missing runner fails even when its name survives in
   a comment, and that an equivalent build command passes.
4. Give examples, schemas and inventories explicit owners and targets.
   Keep exact-byte checks for canonical formats. Move prose consistency
   checks out of compiler tests. A change to a specification example must
   reach its executable check. Prose in an unrelated paragraph should
   avoid recompiling the compiler. Preserve every real regression with a
   failing control before retiring the old assertion.

## Bazel decision and handoff

First compare the redesigned Cargo path against a Bazel build of the public
CLI, the distinct system and harness archives, the conformance runner and
one slow integration suite. Use matching revisions on independent hosted
machines. Exercise cold builds, warm cross-run reuse, one edited case, a
shared compiler change and a toolchain change. Include cache transfers and
misses. Require trusted cache writers and separate host, toolchain,
feature and profile inputs. Keep clean reproduction, installed packages
and execution observations independent of cached verdicts.

Compare both paths with identical coverage. Expand the graph only after
measuring an improvement in time to green on representative changes and
checking the slow end of the distribution. Preserve the public `vibra build`
contract and three-host release evidence.

For finer selection than the [initial scopes](../ci.md), use
[Wyram's evidence review](https://github.com/nahharris/wyram/issues/222).
Run full suites while recording proposed checks. Compare both sides of
renames and deletions, include generated and non-code inputs, and run in
full on uncertainty. Exercise deliberate regressions and clean recoveries.
Review omissions, extra work and timing before expanding the selected sets.
In particular, individual language fixtures have nonlocal readers. Keep
them on full CI until those dependencies can be tracked.
