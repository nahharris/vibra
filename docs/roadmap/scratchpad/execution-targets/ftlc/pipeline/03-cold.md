# 3. Move embedded library contract review to the compiler build

The compiler build runs the actual library loader and full contract review.
A successful review allows the matching compiled-in sources to skip that
last step on load. They still undergo parsing and identity checks. Custom
inputs always receive the full review. The [loader study](../library-image/)
isolates this work. These measurements cover the user's whole first request.

Run [cold.py](cold.py) with the parent and current release `vibra-dev` paths,
the generated `examples/m2-baseline` directory and an unused CSV path. Each
randomized pair starts two processes and times preparation through shutdown.
Verify equal revisions, success, no reuse and no stderr. Exclude block 0.
Same local Windows x64 tool substitutions as [step 2](02-session.md).

| Run and project | Parent median ms | Current median ms | Median paired ratio | Wins |
| --- | ---: | ---: | ---: | ---: |
| [Concurrent builds](03-cold.csv), start | 245.71 | 118.81 | 1.33x | 19/21 |
| Concurrent builds, tree511 | 226.53 | 184.74 | 1.25x | 21/21 |
| [Repeat](03-repeat.csv), start | 65.51 | 42.15 | 1.52x | 21/21 |
| Repeat, tree511 | 144.59 | 113.10 | 1.27x | 21/21 |

Machine load varied substantially. Use the within-run comparisons.
These are cold processes with warm filesystem caches. The cost moves into
building the compiler. Repeating an unchanged request already benefits
from a live process, so these savings cannot be added to step 2.

The second [rebuild](../library-image/build.csv) after touching the checker
took 1.97 to 6.30 s in development and 24.28 to 33.27 s in release.
These are individual observations. The extra build work can matter more
to someone modifying the compiler than to someone using it. An edited
embedded option module with the previous manifest digest caused the
build script to refuse prevalidation. The runtime still reports the
defective library. A separate release run passed 301 checker unit tests
and 83 integration tests. Use [audit.py](audit.py) for the paired medians.
