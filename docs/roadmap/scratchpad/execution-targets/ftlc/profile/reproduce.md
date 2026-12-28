# Repeat the compiler profile

[Findings](README.md) · [Stage timings](stages.jsonl) · [One-line edits](edits.jsonl) · [LLD reports](links.jsonl)

Run `python summary.py` here for the stored data. The raw data uses
microseconds except for byte counts, lookup counts, function counts,
exit codes and the integer millisecond values printed by LLD.

## Isolated Windows run

Same hardware, source tree, harness and tools as the [original experiment](../reproduce.md).
Use a fresh lab from that procedure through extraction and building the
release harness. Set `$src` to the parent FTLC research directory and
`$lld` to Rust's lld-link.exe as described there. No FTLC download is needed.
Run in the lab, with Python 3 and PowerShell 7.

```powershell
python "$src/prepare.py"
python "$src/reuse.py"
python "$src/profile/trace.py"
python "$src/profile/index.py"
cargo build --release --locked --offline -p vibra-conformance --example profile
./target/release/examples/profile.exe $archive check
python "$src/profile/run.py" $archive $lld
python "$src/profile/summary.py"
```

The scripts modify the disposable copy. The edit experiment rewrites
one generated file and restores its bytes on success. Use a new lab for
a new trial. [trace.py](trace.py) inserts phase markers and the
[function reuse experiment](cache.rs), [index.py](index.py) adds both
registry paths and a lookup counter. The [driver](profile.rs) extends
the baseline's preparation, reference execution and comparison helpers.
[run.py](run.py) orders trials. All comparisons are local research.

## Boundaries and controls

- The first capture in a fresh process and the next capture in that
  process both read the real project and repeat checking. All arms share
  successful library syntax trees by exact input and use the same
  six-worker limit except start, which uses the serial generator.
  Start's parallel-only counters are zero placeholders. The test binary
  selects one registry algorithm before the first preparation. Both
  include the counter. The first indexed build pays to create the index.
- Each of eight blocks shuffles cases. Start, tree511 and m3-demo-tests
  have randomized adjacent pairs of scan and index processes. Other
  cases use the index. Block zero is discarded. Cold here means a fresh
  process with no prior compiler state. OS caches and machine load can
  vary. Compiler startup, tool discovery, building the harness archive,
  program execution and post-build verification are outside the clocks.
- Stage markers store timestamps on the calling thread. Consecutive
  differences partition preparation. The sum of `std_*` measures the
  first library load through its separate contract check. Project time
  subtracts that and snapshot capture from preparation. It includes
  resolving and checking the library again in the project. The
  `registry_phases` summary aggregates manifest validation, external
  bindings and both function header passes. It includes other work.
  `local_parse` sums the resolver and checker parse windows including
  library cache access. Capture includes a separate nesting parse.
  `object` includes lowering, IR verification, metadata and emission.
  `emit` includes translation, lookup, concurrent compilation, ordered
  definitions and descriptor serialization. `link` includes file output,
  archive inspection and external linking. Aggregates overlap subphases.
- The change case alternates a single literal between 511 and 512 in
  a leaf of tree511. The expected sum in main stays fixed. This forces
  an observable exit-code change between 0 and 1. Each pair recaptures,
  checks, lowers, verifies and links twice. Randomized order compares
  full parallel generation and reuse from the preceding memoized version.
  Control builds leave the saved version untouched. Drop the seed and
  first edit, leaving 11 pairs. Each hit requires the same target,
  function number and equal pre-compilation Cranelift IR in that one
  process. A hit reuses a previous verified compilation's bytes,
  alignment and relocations. It does not rerun Cranelift compilation
  or its internal verifier for that function. This is an experimental
  equivalence test, with no persistent or cross-version cache.
- A separate link probe replays the same object, archive, libraries,
  flags and cleared environment using LLD with `/time /Brepro`. It
  removes the output before timing. The measured wall interval includes
  spawn and wait. The tool reports its internal time in whole milliseconds.
  Phase reports are incomplete breakdowns. The summary uses only fresh
  samples after block zero. The second links also check repeatability.
- Every measured build compares native output with the interpreter and
  checks the expected application code. Each pair compares the exact
  object, target-run document and native counters. The outer runner
  checks object digests by case and exit across processes. LLD images
  are executed and compared with the MSVC observation and counters.
  No timing is a release gate. These experiments cover successful
  compilation on a single laptop, with no production memory bound,
  invalid-program differential suite or cross-platform qualification.
