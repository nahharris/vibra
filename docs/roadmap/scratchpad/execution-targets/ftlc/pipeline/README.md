# Compiler experiments in the development stack

[Design and budgets](../redesign/README.md) · [Reproduction environment](../reproduce.md) · [Audit the CSVs](audit.py)

Windows x64 release builds, generated tree511. Time in milliseconds.
Each row is its own experiment. The times are medians by arm and
the savings are medians of within-pair percentages. Timings include other
build activity on the machine. These samples do not establish p95.
Do not sum the savings or compare a warm request to an unrelated cold compiler.

| Layer | Timed interval | Parent | Change | Paired saving | Wins |
| --- | --- | ---: | ---: | ---: | ---: |
| [1. Origins](01-origins.md) | Launch an existing executable | 82.79 | 13.10 | 83.8% | 11/11 |
| [2. Session](02-session.md) | Unchanged run, fresh CLI vs warm interpreter | 110.47 | 8.93 | 92.0% | 11/11 |
| [3. Library](03-cold.md) | First preparation through shutdown, repeat trial | 144.59 | 113.10 | 21.1% | 21/21 |
| [4. Declarations](04-declarations.md) | Literal edit through interpreted exit | 82.93 | 44.23 | 42.6% | 31/31 |
| [5. Functions](05-native.md) | Literal edit through static native exit | 535.75 | 501.17 | 5.6% | 19/21 |
| [6. Runtime](06-worker.md) | Literal edit through native exit, prelinked runtime | 499.30 | 187.20 | 62.0% | 21/21 |
| [7. Parsing](07-parsing.md) | Literal edit through interpreted exit | 43.47 | 33.61 | 29.5% | 28/51 |
| [8. Assembly](08-assembly.md) | Literal edit through interpreted exit | 33.63 | 28.42 | 7.0% | 60/120 |
| [9. Direct PE](09-direct.md) | Literal edit through worker exit | 165.03 | 110.00 | 32.3% | 40/40 |

For steps 7 and 8, running first strongly affects the timings. See the
[combined comparison with balanced ordering](09-direct.md#all-three-changes-against-538)
before interpreting the medians. The tree511 mean fell from 35.86 to
28.17 ms for the interpreter and 176.57 to 110.69 ms for the worker.

## Worker follow-ups

[10. Staging and loader profile](10-staging.md) ·
[11. Translation replay](11-translation.md) ·
[12. Verifier worklist and combined trials](12-verification.md#steps-1012-together)

Against step 9, mean worker time fell 7.7% on tree511 and 17.1% on
tree1023. Individual backend gains overlap staging. Compare the combined
trial before extrapolating to other programs.

## What a developer waits for through step 6

Comparing the first layer's one-shot development command to the last
layer's warm worker on the same alternating edits gave **750.36 to
232.41 ms** (3.32x paired). The fresh JSON interpreter command versus
the warm interpreter request gave **222.65 to 58.59 ms** (3.19x).
See the [separate paired trials](06-worker.md#whole-workflow-against-the-reader-only-branch).
These two workflows differ in startup costs and output contracts.

The unchanged interpreter reached its 15 ms goal. The 30 ms interpreted
edit and 50 ms native edit goals remain open. [Step 4](04-declarations.md#retention)
adds memory, and [step 3](../library-image/README.md#build-cost) adds time
to the compiler's own build. The full command effect in step 1 and the small
program effect in step 5 were inconclusive. A faster emitter alone would
leave most of the native cost in place.

## Verification scope

The selected session and worker corpus rows passed. The installed tests
cover rejection and recovery, no mutation of an existing release pair,
worker pin mismatches, grant refusals and temporary stage cleanup. The
checker, syntax, generator, bridge and architecture suites were exercised
separately. The timing probe is run only in a disposable source copy.
The Windows measurements used the local MSVC 14.43.34808 and SDK
10.0.22621.0 substitutions in disposable copies where needed. The
repository's release pins and publisher are unchanged. A full cross-host
qualification remains outstanding.
