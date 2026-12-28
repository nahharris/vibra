# 7. Incremental source parsing

The existing session cache retains a successful CST per module. An equal-width
edit replacing ASCII digits in one body number relexes the token, verifies
its kind and keeps the spans. The checker still finds changed units in the
new bytes. Shared root identity now certifies that only literal values could
have changed, even after several successful edits. Other changes take the full
parser. No additional cache entries or parser mode changes.

## Windows release measurements

Same [machine, local SDK and compiler substitutions](../reproduce.md) as
the parent. [session.py](session.py) compares the #538 and this development
executable in edit mode with 51 measured pairs, excluding block zero. Use
[audit.py](audit.py) for medians. Means below use every measured request.
The two-arm order is randomized. Both arms verify the new revision and exit.

| Trial | Mean ms, before → after | Median ms, before → after | Faster pairs |
| --- | ---: | ---: | ---: |
| [tree511](07-edit.csv) | 41.18 → 34.69 | 43.47 → 33.61 | 28/51 |
| [tree511, process affinity mask 4](07-affinity.csv) | 55.49 → 46.79 | 59.08 → 40.54 | 27/51 |
| start | 12.84 → 13.11 | 12.67 → 13.01 | 24/51 |
| start, mask 4 | 17.88 → 17.88 | 17.75 → 17.84 | 23/51 |

The mean tree saving is about 16% in both trials. Pair order has a large
effect. Avoid projecting the larger median difference to other projects.
No evidence of a win on start.

[Parser probe](parse.rs) compares full parsing and incremental parsing in
the same binary. Both alternate the same two texts. Each sample averages
20 parses and drops. Build vibra-syntax in release mode, then run from the
probe directory with the Cargo release directory in $release.

```powershell
rustc -O --edition 2024 -L dependency=$release/deps --extern vibra_syntax=$release/libvibra_syntax.rlib parse.rs -o parse.exe
./parse.exe $fixtures/tree511/src/app/main.vib
```

[Raw parser samples](07-parse.csv) give medians of 4.648 ms and 0.0066 ms
(51/51 wins). The latter still scans source bytes. This is a component
measurement for one edit shape only. [Parity](07-parity.jsonl) covers
13 live requests against clean processes, including invalid edits and recovery.
The syntax library's 12 tests passed, including differential CST, diagnostic,
snapshot and fallback assertions.
