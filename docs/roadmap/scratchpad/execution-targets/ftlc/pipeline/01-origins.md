# 1. Read ordinary source origins directly

The launch path still checks the byte count, structure, depth, row limit
and digest. For ASCII source IDs without escapes, decode the exact row
shape and check the canonical spelling against the original bytes.
On any miss use the previous schema reader, including its error order.
The executable changes because the runtime changes.

Using the [paired protocol](../redesign/reproduce.md), run the previous
and current system archives with identical release CLIs on Windows x64.
The production reader archive digest was
`0905066171c0e427b45924a38ab3a84df508b2a1a1fde1baccfabb81db1923a7`.
Both used the research machine's SDK and MSVC versions. Parent #529 and
this branch differ in the runtime reader and study files only.

| Tree511, median ms after warm-up | Parent | Reader | Median paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| Existing image launch through exit | 82.79 | 13.10 | 83.8% | 11/11 |
| Fresh copy launch through exit | 203.22 | 130.08 | 36.8% | 11/11 |
| Full development command | 845.78 | 793.05 | 0.5% | 5/9 |

[Launch samples](01-launch.csv) and [development samples](01-dev.csv).
The whole command result was noisy and inconclusive, including on start.
Do not infer a compile-time improvement. The 20 launch-data integration
tests and a new differential test passed. The reader has no new wire form.
Replay with the two branches' system archives instead of the research patch.
