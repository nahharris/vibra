# Step 13. Three-target qualification

[Guide](../steps/13.md) · [Registration](13-registration.md) · [Exit record](../exit.md) ·
[Performance baseline](../performance-baseline.md) · [Logs](13-logs.zip)

Evidence only. The sweep ran on the frozen paths of `e6c702e24`, and only `ci.yml` of
them changes here, after it.

| Target | Sweep, [run 51806725683](https://github.com/nahharris/vibra/actions/runs/51806725683) |
| --- | --- |
| Linux | attempt 1: every command exited 0, with the registered counts and `NOT RUN` lines |
| Windows | attempt 1: the same |
| macOS | attempt 1 found no machine and ran nothing. Attempt 2: the same as Linux and Windows |

The [exit record](../exit.md) has each clause with its evidence, the counts, the
departures, what no target measured and what stays open. The logs have a directory for
each target, and `attempts.tsv` lists the jobs of both attempts.

The stored sets of [Linux](baseline-x86_64-unknown-linux-gnu.tsv) and
[macOS](baseline-aarch64-apple-darwin.tsv) are new, each reviewed against that of
[Windows](baseline-x86_64-pc-windows-msvc.tsv): only `objectBytes` differs, in all eleven
programs. The Windows set has the same 246 rows as before, and the machine and times of
the sweep.

After the run was recorded, `ci.yml` got the comparison of the baseline on Linux and
macOS, and the temporary workflow left. The run of this step's pull request is the first
of that comparison, and is no part of the sweep.
