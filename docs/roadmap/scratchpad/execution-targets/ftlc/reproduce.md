# Reproducing the Windows measurements

[Findings](README.md) · [Fresh processes](fresh.csv) · [Emission and linking](paired.csv) · [Syntax reuse](reuse.csv) · [Combined](combined.csv)

Run `python summary.py` in this directory to summarize the recorded samples.
The Python files need only the standard library. Times are microseconds on
disk and milliseconds in the report. Round zero warms each arm and is
excluded. Every later round contributes one observation per arm and case.
The summary prints the median of each arm, then the median of the eleven
within-round differences and percentage reductions. These are distinct
statistics. The central seven differences show spread, with two observations
trimmed from each end. They are descriptive, not a confidence interval.

## Environment

28 December 2026, Intel Core Ultra 7 155H, 22 logical processors,
Windows NT 10.0.26300.0, rustc 1.96.1 (31fca3adb), MSVC 14.43.34808,
SDK 10.0.22621.0, Rust's LLD 22.1.2, Python 3.14.2.
Vibra `f592a5598e052f4ff613107ceecb4bd522325e1f` and main
`73eee2b79ce5bf0e8c4c372ff1f92024ff94485b` had the same tree.
The release harness archive on this machine had SHA-256
`57885a2c5d92981316d59e94450fd86b1392f4c54689d9d7c5b2cfb5db710fc4`.
The FTLC Windows binary matched the pinned [release checksums](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/checksums.txt).

From the repository root with that revision in Git, use PowerShell 7 with
Python on PATH, the locked crates available locally and MSVC installed.
These commands create a new disposable source tree. Run them in order.
The probes splice research code into that copy only. They make no change
to the normal compiler, stored M2 baseline or selected toolchain.

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$src = (Resolve-Path docs/roadmap/scratchpad/execution-targets/ftlc).Path
$lab = (New-Item -ItemType Directory -Path ("tmp/ftlc-" + [guid]::NewGuid())).FullName
$rev = 'f592a5598e052f4ff613107ceecb4bd522325e1f'
git archive --format=tar -o "$lab/tree.tar" $rev Cargo.toml Cargo.lock rust-toolchain.toml crates stdlib docs/spec examples/m2-baseline conformance docs/roadmap/v0.0.3/m2/evidence/baseline-x86_64-pc-windows-msvc.tsv
Push-Location $lab
tar -xf tree.tar
cargo build --locked --offline --release -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness-release
$archive = (Resolve-Path target/nexus-harness-release/release/vibra_nexus_bridge.lib).Path
cargo run --locked --offline --release -p vibra-conformance --bin baseline -- --check $archive
$lld = (Get-ChildItem -Recurse "$(rustc --print sysroot)/lib/rustlib" -Filter lld-link.exe | Select-Object -First 1).FullName
$ftlc = "$lab/ftlc.exe"
curl.exe -fsSL https://rysana.com/ftlc/releases/0.4.28/ftlc-x64-windows -o $ftlc
if ((Get-FileHash $ftlc).Hash -ne '2c666f9048abde8be4886bdf8ddb9a7e3f00d90681a8db58f6032fcf817b3b47') { throw 'FTLC checksum mismatch' }
python "$src/prepare.py"
cargo build --locked --offline --release -p vibra-conformance --example probe
python "$src/fresh.py" $ftlc $archive $lld
./target/release/examples/probe.exe $archive $lld 11 start tree31 tree511 array-fold effectful-walk m3-demo-tests > paired.csv
python "$src/reuse.py"
cargo build --locked --offline --release -p vibra-conformance --example probe
python "$src/check_reuse.py" $archive $lld
python "$src/combined.py" $archive $lld
python "$src/timestamps.py" $archive $lld
python "$src/summary.py"
Pop-Location
```

## Reading the probes

- [prepare.py](prepare.py) generates both languages and adds timers around
  lowering, verification, record preparation and emission. Object time
  includes these stages and their cleanup. [probe.rs](probe.rs) uses the
  [M2 harness helpers](../../../../../crates/vibra-conformance/src/bin/baseline.rs)
  for snapshot capture, interpreter execution and native observation.
  Worker count zero selects the original serial path. The alternate arm
  uses [scoped threads](parallel.rs) on contiguous batches of contexts,
  up to six workers. It retains all contexts until assembly. This can raise
  peak memory. It is a successful-input experiment and panics on backend errors.
- [fresh.py](fresh.py) shuffles case and arm together each round. Each
  compilation starts in its own process. FTLC reports internal seconds
  with `--time=json`. Its `optimize` includes machine code generation and
  `codegen` covers final assembly and writing, as shown in
  [the driver](https://github.com/rysana-os/ftlc/blob/17864652475cad8da4daf2b5b71571fd75eecd27/src/driver/main.cpp#L3284-L3420).
  The source arm points `FTLC_LIBIMAGE` at an absent file, triggering the
  verified source fallback. The other FTLC arms use the embedded image.
  All use `--cache=off`. Facts are separate invocations because recording
  them changes optimization paths. Every generated C executable must exit zero.
- The four-way run keeps the Vibra process alive, captures the source
  anew, and randomizes arm order per case and round. Source preparation
  includes snapshot, resolution, checking, entry and authority processing.
  Link time covers object write, archive inspection and external process.
  Only the link executable changes in the LLD arm. It bypasses normal
  driver selection for this experiment. It does not establish an approved
  profile or a valid build record. Every object must match the serial
  control byte for byte. Every executable must match the interpreter's
  target-run document and serial native counters.
- [reuse.py](reuse.py) and [reuse.rs](reuse.rs) put the same shared-root
  representation in both arms. [check_reuse.py](check_reuse.py) runs
  first and second preparation in each fresh process, then compares both
  objects. [combined.py](combined.py) measures first preparation through link
  in fresh processes. Both scripts shuffle case order and arm order within
  a case, and compare object, document and counter digests across runs.
  All execution checks and hashes follow the measured intervals.
- No compiler process startup, tool discovery, runtime archive construction,
  program execution or OS cache flush is included. The laptop was not
  reserved or frequency-locked. Compare arms within a run. Absolute times
  drifted across runs. These samples do not measure editor latency,
  throughput on large multi-package projects or generated-program speed.
