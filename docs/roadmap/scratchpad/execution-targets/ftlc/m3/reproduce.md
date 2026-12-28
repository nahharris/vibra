# Replaying the M3 experiments

[Findings](README.md) · [Computed tables](results.txt) · [Audit program](summary.py)

## Two ways to check

Run `python -B summary.py` here to recompute the report from the six
JSONL files with Python 3. No build or network is needed. Assertions
must be enabled. To regenerate the measurements on the same type of
host, use a fresh checkout of this PR and run from its root in PowerShell 7.3+.

```powershell
$here = 'docs/roadmap/scratchpad/execution-targets/ftlc/m3'
& "$here/replay.ps1" -Python (Get-Command python -CommandType Application | Select-Object -First 1).Source
```

The [driver](replay.ps1) expects a real Python installation, the Rust
toolchain and cached locked dependencies, Git and tar. It fetches the
allocation probe with Cargo. The successful path needs the Windows SDK
10.0.22621.0 and MSVC 14.43.34808 selected by discovery. It expects
the unmodified profile to refuse this host. On a release host keep the
shipped pins and adjust the stock-build expectation before collecting
a new, separately labelled series. No system toolchain changes are needed
for the stored-data audit.

The driver consolidates the individual commands used here. It leaves
generated inputs, compilers, staged workspace histories and raw output
under ignored `tmp/`. Its disposable archive uses Vibra
`585c7679c7a8cae4d8729ac799e15022b58caee6`. Run in a fresh checkout
for each repetition. The scripts modify compiler files only inside the
archive. Never apply the probe scripts to a live checkout.
The commands were run in stages. Regenerating the sources from the archive
matched the measured copy on 990 files including crates, the final lockfile
and the source fixtures. The wrapper itself was syntax checked.

## What ran

28 December 2026, Intel Core Ultra 7 155H (22 logical processors),
Windows x64 build 26300, rustc 1.96.1, Python 3.14.2. Release settings
from the repository. The same 26,417,082-byte system runtime was packaged
beside each executable. No Harness archive, LLD substitution or parallel
codegen patch in this series. These are local file fingerprints for audit.
Rebuilding a compiler at another path may change its digest.

| File or variant | SHA-256 |
| --- | --- |
| System archive | `a9d027d1b4aa0c4d309064086da80aa367a587ad2c12d745ae982b8786b39de3` |
| stock | `33082f9b07052810f3f1943f125fd4ce66ee5a35b0aaf2d3b3f520971a7e10f4` |
| local | `9b1182a7b068e04f52ac1828b7e5b5262774ce9fc8df32d8777b559f42110383` |
| timed | `82abe6b8b202a7f9b27d2f5773e7ad94df398c8648a999aa178b1d7e1d70c898` |
| counts | `cdea27840e27d4f1c541f5caa79294d7f25894e42c0cfa31f3b340207a175051` |
| pub | `fba4f2331e3b03c2e333e1a695d4ec7b1eef5c53455eea79fa57ee6094de1ce8` |
| stats_alloc 0.1.10 crate | `5c0e04424e733e69714ca1bbb9204c1a57f09f5493439520f9f68c132ad25eec` |

[Setup](setup.py) changes the three Windows version strings in the
research profile and reuses the original balanced-tree generator.
[Fixtures](fixtures.py) adds fan-out imports, ordered and reverse
alias chains, distinct receivers implementing one default method,
invalid programs and a changed exit code. The fan-out cases check all
modules. The leaf functions are outside the executable entry closure.

[Instrumentation](instrument.py) reuses the earlier registry, parsing
and stage probes. It adds [candidate grouping](buckets.rs) and a
dependency order for direct aliases. [Allocation counting](count.py)
only runs in the separate counts executable. [Publication](publication.py)
restores the original allocator and lockfile, adds finer markers and
tests a single-entry exact-byte cache for successful manifest reads.
An environment variable selects each experiment in the archive only.

| Mode | Meaning |
| --- | --- |
| stock / local | Uninstrumented release / same CLI with local pins |
| scan | Instrumented control, original registry scan, no parse reuse |
| index | Add immutable ordered registry lookup |
| std | Index plus library syntax reuse |
| share | Index plus library and local syntax reuse |
| bucket / order | share plus only grouping / only direct-alias scheduling |
| all | share plus both algorithms |
| reread / memo | all plus detailed publication markers, without / with manifest reuse |

The scan arm includes the probe's shared-root representation and counters.
The two overlap paths use the same candidate loop with one group in the
control. Both folding paths materialize an order vector. The stock and
local comparisons show how much the instrumented program actually saved
relative to an uninstrumented baseline. Observer effects remain.

## Raw observations and scope

[Collector](collect.py) launches a fresh process for every observation.
The timer starts immediately before spawning and ends after collecting
the CLI output. The outer clock includes probe reporting. Execution
and comparison happen afterwards. Within each block, shuffle the case
groups and arms with seed 520 (521 for empty). Keep block zero in raw
files and exclude it from performance summaries. Report the median arm
times, the median of the matched differences and the median of the
matched percentage changes separately. Wins are paired wall reductions.
The sample is small, descriptive and single-host. No tail, cold disk,
cross-host or significance claim.

| Raw file | Rows | Scope |
| --- | ---: | --- |
| [times](times.jsonl) | 480 | Ten blocks of CLI check and build, existing slots after warm-up |
| [empty](empty.jsonl) | 48 | Eight blocks, new workspace and empty slot per arm via [empty.py](empty.py) |
| [publication](publication.jsonl) | 32 | Eight blocks on existing histories with refined markers |
| [alloc](alloc.jsonl) | 18 | One counted pass per case and variant, no timing inference |
| [parity](parity.jsonl) | 46 | Refusal, seven invalid inputs and five successful pairs |
| [changes](changes.jsonl) | 10 | [Edit sequence](edits.py) through two independent histories |

The original parity collection overlapped the counts build. The edits
started during the last publication block. The wrapper serializes those
steps. Background load, filesystem caching and endpoint protection were
uncontrolled. Peak working set and CPU counters describe the compiler
process only. Child work, including the linker, contributes to wall time.
The Win32 process CPU timer is coarse. Cycle counts are not elapsed time.

- `wall_ns` and timed `stages` use nanoseconds. `cpu_us` is kernel plus
  user time, `cycles` is QueryProcessCycleTime and `peak_ws` is bytes.
  `work` lists fold attempts, rounds, candidate pairs, unifier calls,
  parse requests and hits, summed across library and project checks.
- Each marker ends an interval. Repeated names accumulate, including
  resolution for evidence. `paths` also includes staging path setup.
  `image` is the first read after link. `read_image` covers rereading
  and comparing linker inputs. `evidence` is the remaining interval
  after nested markers. `commit` includes lock, verification, retirement
  and cleanup until split by the publication probe. Do not compare
  those residual intervals directly between binaries. `reads` entries
  are [hit flag, elapsed ns] within outer intervals.
- Counted stages list allocations, reallocations, bytes allocated and
  bytes freed. Growth and shrinkage count by their byte differences.
  Totals cover markers inside main, exclude child heaps and the final
  report, and measure traffic rather than live or peak heap.
- The runner checks expected result codes, parses JSON and hashes sorted
  JSON with only the generated executable path normalized. It hashes
  both files, checks the reported artifact identity, launches each
  successful executable and compares exit code and stdout/stderr digests.
  The summary checks consistency across files, including warm-ups.
  The source revision and diagnostic arrays stay in the hashed response.
  Hashes let a rerun compare outcomes without publishing binaries,
  local paths or machine-specific temporary directories.
