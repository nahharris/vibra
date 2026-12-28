# The implemented stack on Windows x64

[Raw observations](implemented.jsonl) and [paired runner](recheck.py).
These are fresh release builds of the compiler path in the PRs, without
instrumentation. The baseline CLI is the uninstrumented M3 local control
from `585c7679c`. The cumulative implementation is `6c3d5a875` on #529.
Both use the same freshly built system archive and local SDK substitutions.
These observations do not qualify the release pins or other platforms.

| Fresh process, median ms | Baseline build | Stack build | Paired saving | Stack dev including execution |
| --- | ---: | ---: | ---: | ---: |
| start | 758.8 | 569.8 | 23.2% | 425.4 |
| tree511 | 1,454.7 | 1,034.1 | 28.9% | 711.2 |

Both normal builds produced byte-identical images and manifests across
arms and equal JSON after replacing only the generation path. Every
program exited zero with empty streams. The normal build timer stops at
CLI exit, before independently running the image. The development timer
includes launch, execution and cleanup. It creates no publication slot.
The median paired reduction for development versus the stack's normal
build was 22.6% and 28.7% respectively. On one small-program pair
development took longer. A separate smoke test published the start program,
edited it to return 7 and then to pass a Bool instead of U8. The launcher
returned 7 then refused the type error. Staging was empty and the original
published files remained identical after each invocation.

The constructed reduction-limit case took 1,679.7 ms to check and 79.9 ms
with `check --feedback` (95.3% paired reduction). Both exited 1, reported
`@tool.limitExceeded` and refused acceptance. The limit changed from
`compileTimeReductions` to `feedbackGuardFolds`. Feedback does less work
and cannot establish exhaustion of the full budget. This result does not
describe typical checks.

Each full build beat its baseline in 5/5 measured pairs per fixture.
The reduction is the median of the within-block percentages. Exclude
block 0 as warm-up. Five blocks on one laptop are directional evidence.
They cannot isolate contributions, establish tail latency or close the
order-of-magnitude gap. See the per-layer experiments for attribution.

## Replay

Use trusted, fresh archives of each revision containing the inputs in
[m3/replay.ps1](m3/replay.ps1), with the tar file named `tree.tar` at
each extracted root. Run [setup.py](m3/setup.py) there on this host only
(SDK 10.0.22621.0 and MSVC 14.43.34808 in place of 10.0.26100.0 and
14.52.37025). Do not apply instrumentation or prototype patches. Build
each with `cargo build --locked --offline --release -p vibra-cli`.
Put the baseline CLI and both stack executables in separate baseline and
stack directories. Package the **same** stack system runtime into both
directories with `crates/vibra-build/package_archive.py`. The archive
digest for this run was
`e7d3a3e8cd5ad1e2c7838c75455a6228df1fe4f54208e520e16bb0a8d7fa50f6`.
Pass the stack's generated examples and an unused output name.

```text
python -B recheck.py baseline/vibra.exe stack/vibra.exe stack-source/examples/m2-baseline new.jsonl
```

The runner checks results, compares hashes, executes only the generated
examples and writes one line per timed observation. The original M3
experiment scripts expect the original compiler tree. Replay those
from the pre-implementation research revision `8f9dc2da5`.
