# 9. Emit a private PE image without running the linker

The opt-in grant-free Windows x64 MSVC worker now builds a PE32+ image
from the current program object and the pinned entry object. The driver
does not discover Visual Studio, probe its tools or start link.exe. The
ordinary native request, publication and test harness keep their linkers.

## What changed

[Image writer](../../../../../../crates/vibra-build/src/worker_pe.rs) uses
the locked object crate. It lays out code and read-only data, resolves
the generated descriptor, writes the bridge DLL import table and indirect
jumps, applies AMD64 relative and absolute relocations, and emits base
relocations for ASLR. Code is executable and read-only. Data and imports
are non-executable. Windows enters the pinned shim directly and the DLL
performs system admission. Program code still runs in a fresh child.

This is a narrow writer for compiler-owned inputs. There is no arbitrary
object path, archive search or external linker fallback. Nonempty sections
are limited to .text, .rdata and .rdata$.refptr. Each combined code or
read-only input region is limited to 512 MiB, alignment to 4096 bytes and
imports to 4096 names of at most 256 bytes. Unsupported inputs fail the
request. The trusted installation still requires all three worker files
and the archive pin. The import library remains part of the package check.
[Build and exercise it](../../../../../../crates/vibra-build/worker.md).

## Changed source through child exit

Use the [Windows release setup](../reproduce.md). Run [session.py](session.py)
with the two executable paths, generated m2-baseline directory, a fresh CSV
path and the final three arguments below. Run [audit.py](audit.py) to
recompute means, medians, win counts and two-pair group results.
Both arms receive the same command in an already-running session. Block zero
warms it. Every measured request changes the revision, checks the expected
alternating exit and rules out an unchanged-target hit or release publication.
The second pair of each group reverses the first pair's randomized order.

| [Step 8 worker vs direct writer](09-direct.csv), direct 40 balanced | Median ms | Mean ms | Mean saving | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| start | 108.10 → 51.29 | 109.94 → 52.26 | 52.5% | 40/40 |
| tree511 | 165.03 → 110.00 | 164.82 → 111.41 | 32.4% | 40/40 |

Both binaries in the isolated trial used the local SDK 10.0.22621.0 and
MSVC 14.43.34808 profile in a disposable build. That trial preceded the
final import allowlist tightening and alignment lint cleanup. Rebuilding
the shim with a zero-argument system entry yielded byte-identical COFF.
The final comparisons below use the repository profile for the new CLI
and the existing locally built runtime. The #538 baseline needs the local
linker profile. There is no release qualification claim.

## All three changes against #538

| Command, fixture | Mean ms | Mean saving | Faster groups |
| --- | ---: | ---: | ---: |
| [Interpreter](09-all-edit.csv), start | 11.98 → 10.73 | 10.5% | 49/50 |
| Interpreter, tree511 | 35.86 → 28.17 | 21.4% | 50/50 |
| [Worker](09-all-worker.csv), start | 116.37 → 55.10 | 52.7% | 20/20 |
| Worker, tree511 | 176.57 → 110.69 | 37.3% | 20/20 |

Use `edit 100 balanced` and `direct 40 balanced`, respectively.
The tree interpreter median was 31.05 ms and only 53/100 individual
pairs were faster. The 30 ms budget is not consistently met. The worker
still exceeds 50 ms. The timings cover capture through exit, including
checks, execution and cleanup. They do not isolate process creation or
generalize to arbitrary edits, cold builds, different hosts or tail latency.

[Retention](09-retention.csv) from [edits.ps1](edits.ps1) covers 1,000
distinct interpreted edits. Median working set rose from 34.94 MiB in the
first 100 to 47.39 MiB in the last 100, peaking at 51.36 MiB. As in
[step 4](04-declarations.md#retention), the source width changes at edit
489. This is one process history, not a bound on retained memory.

## Correctness evidence

- [13 live replies against clean #538 processes](09-parity.jsonl) include
  width changes, a rename, invalid inputs and recovery.
- The installed [worker test](../../../../../../crates/vibra-build/worker_test.py)
  passed with PATH and Visual Studio discovery pointed at absent directories.
  It covers repeat launch, five mismatched pins, three separately pinned
  invalid objects, recovery, grant refusal, malformed requests and cleanup.
- 17 incremental type-checker tests and the installed CLI recapture test passed.
- 89 build library tests, 44 architecture and ambient-read checks, and
  Clippy for the build driver passed. The three focused static conformance
  cases passed with caching disabled. Their IDs are V2-TOOL-worker-entry,
  V2-TOOL-session-recapture and V2-TOOL-dev-preserve-build. They check the
  input projects. Native launch is exercised separately by the installed test.
