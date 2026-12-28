# What would make the next edit fast?

Unscheduled proposal and experiments, 28 December 2026. The [stack](https://github.com/nahharris/vibra/stack/523)
through `485ea23f6` supplies the compiler. [Current measurements](../implementation.md)
and [new trials](reproduce.md) are separate. No new production command,
release decision or changed guarantee is implied.

## User stories

1. I edit a private function and want correct diagnostics and a fresh run immediately.
2. I need native behavior while iterating and can opt into a private local run.
3. I need a distributable executable with verifiable evidence, crash recovery
   and identical bytes under the same pinned inputs.

The [FTLC comparison](../README.md#what-we-measured) timed compile through
link inside the process. FTLC O3 took 15.1 ms on the constant 511-helper
tree and retained three non-runtime functions. Vibra's earlier backend
trial emitted 514 functions. The figures below include different products.
Report process start, checked answer, object ready, executable ready, selected
pair and application exit separately. Keep a constant tree for optimization
and add a runtime-dependent input plus a many-file application before
setting a competitive target.

## What the experiments change

### A checked target can outlive one invocation

[Probe](session_probe.rs) · [72 observations](resident.csv)

A single process recaptures the same trusted, grant-free project and
compares complete revision records. An unchanged input can reuse one
`PreparedTarget`. Every run gets a new driver, interpreter and startup.
In each block the edit alternates exit 0 and 1. The probe compares
the entire target-run document across edit, exact hit and forced rebuild
and checks that an invalid edit misses and fails preparation. These are
internal measurements without command startup, IPC or CLI rendering.

| Median ms, 11 blocks after warm-up | Small | Tree511 |
| --- | ---: | ---: |
| Same input, force preparation again | 24.61 | 59.82 |
| Same input, exact reuse and fresh execution | 1.26 | 7.88 |
| First request after changing one literal | 24.61 | 72.56 |
| Of the edit, capture and key comparison | 1.22 | 18.16 |
| Of the edit, preparation | 21.66 | 51.59 |
| Of the edit, interpreter, startup and observation | 0.07 | 0.68 |

The first request after writing the file always runs first. Capture
includes reading, nesting checks and constructing the key. Do not assign
the difference to any one of these. Even eliminating preparation entirely
would put the tree edit close to a 20 ms budget on this host. An editor
already holding the text can test an immutable in-memory snapshot for
feedback. A command that promises to read disk must still capture disk.

### The launch path has its own scaling problem

[Initial launch study](launch.csv) · [Paired reader trial](pairs.csv) · [End to end](devpairs.csv)

The runtime admits the source origin table before entry. Each row maps
an instruction to a source and span. The generic decoder constructs a
syntax document, checks a schema, converts rows and serializes them again.
The [experimental reader](common_origins.rs) handles the ordinary ASCII
form directly after existing size and structural checks. It compares
canonical re-encoding with the exact input and falls back to the original
reader on any miss. Digest verification is unchanged. This changes the
runtime archive and therefore executable bytes. It requires qualification.

| Median process launch through exit, ms | Existing image | Existing with reader | Newly written copy | Copy with reader |
| --- | ---: | ---: | ---: | ---: |
| Small | 6.57 | 6.42 | 69.36 | 69.81 |
| Tree31 | 11.78 | 6.80 | 81.65 | 76.20 |
| Tree127 | 26.05 | 8.36 | 104.06 | 89.03 |
| Tree511 | 78.55 | 12.20 | 185.96 | 123.19 |

All 11 tree511 pairs improved for both modes. Each copy uses the same
bytes as its arm's existing image, written before timing. File freshness
and path change together. No claim about which Windows component causes
the difference. The 20 launch-data integration tests passed, including
noncanonical spellings, bounds, escapes and Unicode.

| Full vibra-dev including execution, ms | Control | Reader | Paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| Small | 394.46 | 403.08 | −1.6% | 3/9 |
| Tree511 | 678.91 | 625.67 | 9.5% | 9/9 |

On the tree, the paired median saving is 64.47 ms. There is no reliable
small-program benefit. The [first launch study](launch_probe.py) also
measured the existing one-shot interpreter, 62.05 ms on small and
97.52 ms on tree511. Reusing a long-lived compiler warrants a prototype.

## Implementation decisions

The proposed common pipeline is immutable inputs → declaration facts →
checked target. Give checking, execution, native emission and evidence
separate consumers. Share immutable inputs and pure results only.

1. **Keep a bounded workspace session.** Start with one process per
   workspace owner, one active request and explicit teardown. Key reuse on
   workspace identity, input records, target and coverage, compiler and
   library identities, and semantic options. Re-evaluate pins, approval
   state and limits for each request. Reject stale completion by generation.
   Keep host grants, open streams, mutable runtime state and incomplete
   feedback out of the cache. The measured single-entry probe assumes a
   fixed target and defaults. It is not a general cache implementation.
2. **Move reuse to the declaration that changed.** Parse changed regions
   with a safe full-file fallback. Separate stable declaration identity,
   signature, body, constant, contract, effect, implementation selection,
   provenance and span fingerprints. Record actual reads, including
   negative lookups and candidate sets. Recompute affected recursive groups
   to a fixed point. Propagate to consumers only when a fact they read
   changes. An edit to an ordinary leaf can leave caller typing intact
   while invalidating a folded caller or an approval witness. A whitespace
   edit can preserve machine instructions and still require new origins,
   workspace revision, launch record, evidence and final image.
3. **Make cold checking cheaper too.** Prepare a toolchain-bound library
   image containing validated, project-independent facts. Compare it with
   source loading, and fall back on any mismatch. Keep project-specific
   coherence and instantiations live. Replace the two whole body walks
   with provisional evaluation of layout dependencies, then final checking
   and a work list for any body that consumed a provisional fact. Instrument
   first-pass reads before removing any walk. Test a dense representation
   with interned names and arena-backed nodes at this boundary.
4. **Choose the output late.** For a quick functional run, reuse the
   approved interpreter with fresh launch state. For native development,
   prototype a prelinked runtime worker in a separate process consuming
   verified functions, relocations and current descriptors. Compare a
   fresh child per run with a prestarted single-use child. Preserve process
   isolation, admission, resource release and observability. This would
   reopen [Nexus decisions](../../../../nexus/decisions.md) on native
   packaging and the bridge. The test stepper remains an oracle. Keep the
   existing temporary executable for native file and loader parity.
5. **Avoid regenerating machine code.** Cache verified relocatable units
   under code, ABI, target, settings and transitive specialization inputs,
   with symbols remapped at assembly. Do not key on transient indices.
   Recheck whole-program layout and ownership. The [earlier edit](../profile/README.md#one-changed-literal)
   reused 513 of 514 functions, yet full linking still took 316 ms.
   Separately, test checked-IR simplification before emission for pure,
   bounded computations. Preserve budgets, overflow, traps, effects,
   audit events and source attribution. Compare constant and runtime inputs.
6. **Keep the release path independent.** Generate evidence from the
   same target-filtered dependency facts and stream canonical output.
   Validate every current executable and manifest. Overlap independent
   work with linking without changing refusal order. Test reuse of processed
   runtime inputs against the pinned linker. A new image writer or skipping
   the required linker would need a separate specification and platform
   decision. Never bypass publication, locking, recovery or read-back.
   Measure how much time is outside code generation before considering a
   replacement emitter.

## Testing decisions

Proposed go/no-go budgets, not forecasts. The first two concern editor
latency. Native generation and durable publication have separate clocks.

| Order | Experiment | Gate before expanding |
| --- | --- | --- |
| 1 | Reader and admission | Differential equality against the generic reader on all valid and malformed inputs tested, unchanged fault order, repeated cross-host launch benefit. |
| 2 | Resident check and interpreter | Under 15 ms median on an unchanged tree including transport. Fresh output, no reused authority. Compare memory after 1,000 edits. |
| 3 | Declaration invalidation | Under 30 ms median on a tree leaf edit. Compare clean diagnostics, origins, obligations, effects, grants and witnesses after every edit. Include changed indices, overloads, cycles, failed edits and restore. |
| 4 | Native worker and code reuse | Under 50 ms median for a warm leaf edit through native exit. Establish isolation and parity before exposing any mode. |
| 5 | Cold and published builds | Compare source and library-image loading, functions emitted and time through verified selection on the same hosts. Require reproducible files, recovery tests and measured gains on real programs. |

Use at least 100 randomized observations per workload for p95, measure
CPU and peak memory separately and publish all regressions. These small
Windows trials do not establish tail latency. No full-check diagnostic
is traded away. Any optional analysis remains explicitly incomplete.
