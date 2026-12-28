# 5. Reuse verified machine code inside the development session

[Emission experiment, work counts and limits](../incremental-native/README.md)
· [Paired session driver](session.py) · [Recompute the table](audit.py)

The CLI enters the function cache only around the development session.
Code generation still consumes freshly verified execution IR. A hit requires
the same target, function ID and full translated Cranelift function including
bindings. The module, relocations against its definitions, current descriptor,
origins and launch record are assembled for every request. No generated code
is persisted. There is no change to the released program's optimization level.

The component experiment reused 513 of 514 functions for a tree leaf edit.
Median emission fell from 92.86 to 17.87 ms (16/16 wins), preserving exact
object bytes. The only function of start changed, so the extra bookkeeping
cost 0.012 ms by paired median. Normal runs do not fill a cache.

## Complete native edit and run

Run `python session.py PARENT_DEV CURRENT_DEV FIXTURES OUT.csv native`
with release builds and the [local Windows setup](../m3/setup.py).
Each arm warms up, then consumes alternating edits ending with program
exit and cleanup. Parent and current revisions and expected exits must
match. The isolated comparison also applies step 5 directly to step 3,
so it does not benefit from changes to the incremental checker.

| Comparison | Parent median ms | Cache median ms | Paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| [Isolated](05-isolated.csv), start | 386.08 | 399.03 | −2.5% | 4/11 |
| Isolated, tree511 | 651.21 | 626.76 | 6.1% | 9/11 |
| [On step 4](05-native.csv), start | 335.37 | 335.21 | 0.6% | 12/21 |
| On step 4, tree511 | 535.75 | 501.17 | 5.6% | 19/21 |

Use 21 as the last argument to [session.py](session.py) to reproduce
the longer comparison. A small edit to a large program benefits from
reusing generated code. The tiny program has no demonstrated end-to-end
gain. The linker, process loader and all preparation outside emission
remain on the critical path. The emission result is much larger than the
observed change to user wait time. Do not multiply those ratios.

The 58 release codegen tests include cached versus clean object bytes
across all three targets, changed and restored bodies, different data,
new function counts, metadata and missing host coverage.
