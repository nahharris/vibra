# What makes FTLC fast, and what transfers to Vibra

Measurements and implementation · 28 December 2026 · [Methods, raw data and rerun](reproduce.md)

**[Six implemented pipeline changes](pipeline/README.md)** compares each layer with its parent and measures the whole edit loop.

**[What would make the next edit fast?](redesign/README.md)** reports session reuse, native startup and the next pipeline experiments.

**[Implemented stack and verification](implementation.md)** compares the new compiler with the original CLI.

**[Earlier measurements of the M3 CLI](m3/README.md)** cover first builds,
replacements, failed edits, allocation counts and the cost of verifying
and publishing the executable. [Reproduce or audit those results](m3/reproduce.md).

This first comparison and the [deeper profile](profile/README.md) used
the M2 harness at `f592a5598`. The [M3 public build](../../../v0.0.3/m3/README.md)
subsequently added publication and reproducible linking. The timestamp
finding below concerns those earlier commands only.

**Start with the intrinsic registry index.** The [deeper profile](profile/README.md)
measures repeated symbol lookup, function reuse after an edit and the
linker's internal work. It updates the priority of the experiments below.
Shared library syntax and parallel compilation remain useful. A new
backend would leave the two largest costs of a tiny build untouched.

## Implemented in the compiler

The first change indexes external symbols, shares clean syntax within a
command, partitions disjoint overlap candidates and propagates direct
constant aliases through a work list. Publication can reuse one validated
manifest per slot. Every selection still reads the current files and
checks the current executable. No persistent cache or relaxed verifier
is involved. The timings below belong to the experiments at the named
revisions. They are not an estimate of the sum of these changes.

## What we measured

FTLC 0.4.28 on experimental Windows x64 and Vibra's release-built M2
compiler and release harness on the same laptop. A build starts inside
the compiler and ends with a linked executable. Each number is a median
of 11 measured rounds after one warm-up. The programs ran after timing.
The FTLC build cache was off. No public Vibra build command was assumed.

| Fresh process, ms | FTLC default O3 | FTLC O0 | Vibra | Of which Vibra preparation |
| --- | ---: | ---: | ---: | ---: |
| Return success | 17.2 | 7.2 | 279.7 | 147.0 |
| 31 helpers | 17.1 | 6.9 | 284.1 | 148.6 |
| 511 helpers | 15.1 | 8.9 | 490.5 | 202.2 |

The generated cases use the same balanced call tree, input, unsigned
64-bit checked additions with zero on overflow, and expected result.
They test compiler scaling. Inputs are constant, so the optimizer can
remove calls. In a separate FTLC `--facts` run only three non-runtime
functions remained for the 511 helpers plus main, with 4,878 code bytes
between them. The C input was 26,949 bytes and Vibra's 57,786. Vibra
builds a resumable program with source origins, a launch record and a
harness that supports trace and counter checks. These measurements show
the latency of two different products on similar tasks. They cannot
estimate how fast FTLC would compile Vibra or how fast either output runs.

[Rysana's headline](https://rysana.com/ftlc) compares against GCC 16 at
O3 across projects. The RocksDB animation uses one thread for GCC and
Clang. Its separate small-program comparison includes running the program.
None is a Vibra measurement. FTLC's [compile-only files](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/docs/command-line.md#output)
hold source and definitions for FTLC, so comparing `-c` to native COFF
emission would miss work.

## How FTLC saves work

1. **Start from prepared library data.** The [driver](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/driver/main.cpp#L2982-L3008)
   selects needed headers and loads a library image. Forcing the source
   fallback raised the 511-helper median from 15.1 to 22.4 ms. The
   embedded image won 11 of 11 rounds. Lexing and preprocessing rose
   from 1.4 to 7.4 ms. [Arena allocation and interned names](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/support/common.h#L106-L139)
   also exist, but we did not isolate their contribution.
2. **Schedule by estimated work.** Reachable functions are [lowered in
   waves](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/ir/lower.cpp#L411-L440).
   Passes [order functions by size](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/ir/pipeline.cpp#L18-L31)
   and [limit the worker count](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/support/parallel.h#L72-L81).
   At O3 on 511 helpers, one versus six workers took 21.7 versus
   14.5 ms. Six won all 11 rounds. On the empty program both took
   about 15 ms and six won only three rounds.
3. **Optimize the whole program and finish each function once.**
   [Inlining, constant propagation, memo lookup, identical-function reuse
   and final code generation](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/ir/pipeline.cpp#L1044-L1120)
   work together. Optimized bodies go straight to the backend and can be
   released. There is still an AST, IR, optimization and relocation work.
   The optional [build cache](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/driver/main.cpp#L3609-L3652)
   is separate from the embedded library image.
4. **Own final executable layout.** The [x64 writer](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/arch/x64/codegen.cpp#L8854-L8884)
   reserves space, appends code in order and calls its own image writer.
   Final assembly and writing took 1.6 ms on 511 helpers. FTLC controls
   the runtime and [does not accept arbitrary precompiled libraries](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/docs/differences.md#building).
   Its [Windows profile](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/docs/targets/x64-windows.md)
   emits fixed-address PE files. Removing Vibra's linker would mean taking
   responsibility for the Rust runtime archive, relocations, system
   imports, platform profiles and reproducibility.

## What Vibra actually spends

The following run keeps the compiler process alive and recaptures the
project each time. The standard library loader is already initialized.
Columns are independent medians in ms and need not sum to the total.
Record preparation and cleanup are included only in the total.

| Serial, MSVC | Capture and check | Lower | Verify | Emit | Write and link | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| start | 50.6 | 0.07 | 0.01 | 0.35 | 110.7 | 168.9 |
| tree31 | 47.8 | 0.50 | 0.31 | 8.6 | 109.0 | 166.2 |
| tree511 | 103.7 | 5.65 | 7.78 | 130.5 | 121.2 | 376.7 |
| array-fold | 76.9 | 2.50 | 1.48 | 72.1 | 152.3 | 311.5 |
| effectful-walk | 53.5 | 0.95 | 0.21 | 11.3 | 126.8 | 190.7 |
| m3-demo-tests | 69.0 | 2.11 | 0.81 | 42.6 | 151.6 | 266.6 |

The verification column times the execution IR verifier. Cranelift's
verifier remains inside emission. Even deleting execution IR verification
entirely could save only about 8 ms on the largest tree. On start,
eliminating all emission could save less than half a millisecond.

### What to retain

- The [workspace contract](../../../../spec/05-tooling.md#one-workspace-engine)
  calls for a single lossless, checkable view with stable diagnostics.
  Reuse the same syntax across consumers. Preserve effects, grants,
  contract checks, source identities and diagnostic spans.
- [Tail transfers](../../../../spec/06-runtime.md#tail-calls) and
  [observable determinism](../../../../spec/06-runtime.md#determinism-and-observability)
  constrain optimizations. [Nexus decisions N2 and N11](../../../nexus/decisions.md)
  explain the dispatcher, indexed slots and resumable functions.
  [The current generator](../../../../../crates/vibra-codegen/src/lib.rs)
  emits bridge calls, checks status and records resume points. These are
  implementation choices serving real requirements. Equivalent fast paths
  remain possible after parity testing.
- [Cranelift settings](../../../../../crates/vibra-codegen/src/target.rs)
  pin a CPU baseline, enable verification and set optimization to none.
  FTLC O3 and a release build of the Vibra compiler refer to different
  things. Rust optimizes the compiler binary. Cranelift's setting controls
  the program it emits. Turning up that setting alone cannot expose the
  semantics behind opaque bridge calls.
- Keep runtime work separate. The [M2 baseline](../../../v0.0.3/m2/performance-baseline.md)
  counts 75,000,037 bridge calls on the million-step tail loop. This
  motivates a runtime experiment on slot access and status checks. It
  establishes neither their share of runtime nor a speedup. That baseline
  used a dev compiler and started after preparation.

## Isolated Vibra experiments

**1. Share parsed standard-library modules.** [The loader](../../../../../crates/vibra-types/src/stdlib.rs#L635)
already memoizes library validation with OnceLock. Yet
[resolution](../../../../../crates/vibra-resolve/src/graph.rs#L194) parses
the embedded modules, and [checking](../../../../../crates/vibra-types/src/check/mod.rs#L452)
[parses them again](../../../../../crates/vibra-types/src/check/declare.rs#L74).
The prototype shares successful lossless roots only in standard-library
mode, matching source identity and exact bytes. It keeps diagnostics,
resolution, checking and verification in place.

| First preparation, ms | Control | Reuse | Paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| start | 191.3 | 153.3 | 39.6 | 9/11 |
| effectful-walk | 186.4 | 137.8 | 28.9 | 11/11 |
| array-fold | 250.9 | 175.7 | 48.6 | 10/11 |
| tree511 | 288.1 | 242.7 | 27.4 | 10/11 |

A second preparation saved a paired median of 5.5–15.2 ms. Both arms
use the same shared-root representation. For implementation, have the
validated library own immutable parsed modules and pass them explicitly.
Avoid the experiment's global mutex and unbounded retention of source IDs.
Test invalid libraries, edits under the same ID, diagnostic ordering,
non-library mode and memory use.

**2. Parallelize the independent part of [emission](../../../../../crates/vibra-codegen/src/emit.rs#L228).**
Translate serially to keep symbol IDs stable, compile up to six contexts
concurrently and commit bytes and relocations in original order. With
MSVC unchanged, tree511 emission fell from 130.5 to 64.5 ms and total
time from 376.7 to 305.8 ms, winning all 11 total-time pairs.
For m3-demo-tests emission went from 42.6 to 23.6 ms and total time
improved in 9/11 pairs. On effectful-walk emission nearly halved but total
time improved in only 5/11 pairs. On start emission rose from 0.35 to
0.64 ms. Use a work threshold, bounded queues and stable error ordering.
The experiment does not establish the best threshold or worker count.

**3. Measure linking separately.** The [build driver](../../../../../crates/vibra-build/src/pipeline.rs#L346)
writes a native object, inspects a runtime archive and starts a platform
linker. Substituting Rust's LLD for MSVC with the same arguments and serial
emission saved a paired median of 14–30 ms in that stage across six cases.
That is the measured benefit of a different external linker. An in-process
writer has no measured Vibra speedup here. Test a pinned profile and
reproducible output before considering a default change.

## Do the improvements survive a whole build?

The [combined trial](combined.csv) starts a fresh compiler process for
each arm. It uses the same shared-root representation in all arms.
The prototype shares library trees and parallelizes emission on all cases
except start, which keeps serial emission. The third arm also selects LLD.
Times below are **median savings within each randomized round**, compared
with a fresh control in that round. A positive number means a faster build.
The laptop slowed during testing, so these are new controls and no isolated
timings have been added together.

| Program | Same linker | Wins | With LLD | Wins |
| --- | ---: | ---: | ---: | ---: |
| start | 14.8 ms (4.9%) | 8/11 | 42.9 ms (15.6%) | 10/11 |
| array-fold | −0.2 ms (−0.1%) | 5/11 | 47.3 ms (11.3%) | 8/11 |
| m3-demo-tests | 46.9 ms (13.3%) | 10/11 | 78.5 ms (22.3%) | 11/11 |
| tree511 | 119.6 ms (21.5%) | 9/11 | 103.8 ms (16.0%) | 9/11 |

The two clearest same-linker gains were the repository's m3-demo-tests
and the synthetic tree511. On array-fold the same-linker change did
not reliably improve total time. Keep a single large function and many
small functions in the benchmark suite. Check peak memory and repeated
edits before choosing a scheduling policy. LLD helped several workloads
but did not consistently add to the gain.

**Correctness boundary.** The stock release baseline passed `--check`
on all eleven M2 programs. In all 144 combined builds, including warm-ups,
the object, interpreter document and native counters matched across arms
for each case. Every native run matched the interpreter. The linked PE
images differed even in repeated control builds. In separate
[two-build checks](timestamps.py) of start, every changed byte was in
the COFF timestamp or the MSVC debug directory timestamp. The tested
link commands therefore leave executable reproducibility open. These are
local Windows harness experiments, with no claim of a release gate,
full conformance, other-platform parity or generated-code speedup.
