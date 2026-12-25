# Step 13. Three-target qualification

**Waiting for the macOS job.**

[Guide](../steps/13.md) · [Registration](13-registration.md) · [Exit record](../exit.md) ·
[Performance baseline](../performance-baseline.md)

Evidence only. The frozen paths are those of `e6c702e24`.

| Target | Sweep, [run 51806725683](https://github.com/nahharris/vibra/actions/runs/51806725683) |
| --- | --- |
| Linux | attempt 1: every command exited 0, with the registered counts and `NOT RUN` lines |
| Windows | attempt 1: the same |
| macOS | attempt 1 found no machine and ran nothing. Waiting |

The [exit record](../exit.md) has each clause with its evidence, the counts, the
departures and what stays open. The new stored set is that of
[Linux](baseline-x86_64-unknown-linux-gnu.tsv). The set of
[Windows](baseline-x86_64-pc-windows-msvc.tsv) has the same 246 rows as before, and the
machine and times of the sweep.

`ci.yml` is frozen until the run is recorded. The comparison of the baseline on Linux
and macOS joins it then, and the temporary workflow leaves.
