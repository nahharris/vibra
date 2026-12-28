# 2. Keep one fully prepared target

[Raw pairs](02-session.csv) from [session.py](session.py), Windows x64
release binaries. Compare the parent's fresh `vibra run @app` process to
writing `interpret` through reading its response from this resident process.
This includes recapture and fresh execution on each request. Session setup
and the first request (block zero) are outside the warm medians. This
measures a workflow change including process startup and output differences.
It does not estimate the time saved inside the checker alone.

| Unchanged input | Parent ms | Session ms | Median paired ratio | Wins |
| --- | ---: | ---: | ---: | ---: |
| start | 65.07 | 1.51 | 43.27x | 11/11 |
| tree511 | 110.47 | 8.93 | 12.51x | 11/11 |

Run `python session.py PARENT_VIBRA CURRENT_VIBRA_DEV examples/m2-baseline OUT.csv session`
using the [generated projects](../reproduce.md) and an unused output path.
Randomized order, one warmup pair, eleven measured pairs. The harness checks
successful exits, hit flags and absence of publication. The CLI integration
test `session_recaptures_edits_and_never_runs_a_stale_target` exercises a valid
edit, rejection, restoration, unknown request and EOF. Test and measurements
used a disposable checkout with the [local tools](../m3/setup.py).
No claim about p95, RSS under long edit sequences or cross-host latency.
