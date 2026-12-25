# Step 17 · Native baseline tool

[Guide](../steps/17.md) · [Windows sample](baseline-x86_64-pc-windows-msvc.tsv) ·
[First baseline](../../../v0.0.1/m4/performance-baseline.md)

This is an engineering check for X3-22. The Windows timings were collected
during concurrent builds and are **not for publication**. Step 13 runs the
tool on each frozen host and publishes the results. No threshold applies.

## Reproduce from the repository root

```powershell
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo build --locked --offline -p vibra-nexus-bridge --features harness --release --target-dir target/nexus-harness-release
cargo run --locked --offline -p vibra-conformance --bin baseline -- --write target/nexus-harness-release/release/vibra_nexus_bridge.lib
cargo run --locked --offline -p vibra-conformance --bin baseline -- --check target/nexus-harness/debug/vibra_nexus_bridge.lib
```

On Linux use `libvibra_nexus_bridge.a` in those same directories. Use the
Cargo output in place. The parent directory identifies dev (`debug`) or
release. The build driver verifies the harness flavor. The tool reports its
own profile from debug assertions under the workspace defaults. For a
release tool add `--release` to both `cargo run` commands before `--`.

The binary asks `native_target` for the host triple. Without a native
profile (currently macOS) it reports NOT RUN and the reason, and exits
unsuccessfully. A missing file also fails `--check` with the triple and
path. Only Windows has a stored set and a comparison in the existing
conformance job. The first write on a new host needs review before enabling
that host's CI comparison.

## What a row means

Each fixture is a separate workspace under `examples/m2-baseline`.
`prepare_target` checks the source. The interpreter runs first in the default
world with `MemoryBudget::DEFAULT` (256 MiB). Every entry checks its answer
and must return application code zero. `build_target` lowers, verifies, emits
and links the checked target against the supplied archive. Before timing,
`run_native` checks the process status against its ending at unbounded quota.
The whole target-run document, including streams and trace, must match the
interpreter. A missing counters frame, failed build or disagreement stops
the write. The process deadline is 120 seconds per launch.

Each unprefixed TSV row gives program, metric and unsigned integer.
`--check` compares the union of the keys, including additions and removals.
It runs each fixture once without timing. Paths and machine identity never
enter the keys. Output order follows sorted maps. Each triple has its own
file because object formats and sizes vary.

- Native object bytes are the emitted object length before linking.
  `peakFrames` and `peakLiveBytes` are the harness entry peaks.
  `calls.*` counts each invoked bridge symbol (absent means zero).
  `charged` counts proportional units excluding checkpoint overhead.
  These object and work measurements replace Wasm module bytes and fuel,
  which have no direct native equivalents.
- Interpreter reductions and peak bytes come from the same execution's
  `Instrumentation`. Peak means the accounted footprint, including values
  allocated since the last measurement. Allocations count positive storage
  charges in `Machine::allocated`, `allocated_whole` and neutral conversion.
  A whole imported value counts once. These are logical allocation events,
  independent of the system allocator.
- Lines beginning with `#` record the environment and medians of eleven
  samples in microseconds. Build starts with the prepared target and includes
  linking. Start launches a program returning immediately. Run repeatedly
  launches the same validated image in fresh processes, including startup,
  harness I/O and observation checks. It excludes building. Each sample
  repeats the result and counter checks. No startup estimate is subtracted.

## Port of the ten workloads

The original list and sources are in Git at `19e9d6df4^` under
`crates/vibra-conformance-v1/src/baseline.rs` and at `79fde1fc8^` under
`examples-v1` and `conformance/v1`. Current binary entries return
`ExitCode`, so the answer checks and wrappers contribute to these counts.
Harness test roots lack step 10's routine and charge counters.

| Program | Preserved work and differences |
| --- | --- |
| deep-tail-walk | Rebuild a bolt record 100,000 times, from 7 to 100,007. Current arithmetic adds one directly on this bounded input. |
| m3-demo-tests | All eight catalog checks share one entry instead of eight test launches. Two bounded totals, default member dispatch, reverse SKU order, three reservation outcomes, stack filter/map/collect and the same deep walk. Uses direct constructors, a part stack and list patterns. |
| non-tail-depth | The sum from `V2-RUNTIME-non-tail-depth` with its entry renamed to depth. Checks 100,000. |
| tail-loop | A million checked decrements and increments, returning one million. |
| array-fold | Fold 1,000 literal ones through the current list iterator. The old slicing implementation is gone. |
| dict-insert | The same 200 pairs in order, key 37 times the one-based index modulo 211. Uses a dictionary literal and counts entries. |
| text-concat | Append "ab" 2,000 times and check length 4,000. |
| float-to-str | Render 1,000 values starting at 0.1, multiplying by 1.0009765625 and adding 0.25 each round. Check total length 17,452. |
| nested-value-5000 | Build two chains of 5,000 singleton lists and compare through the empty tips. Explicit equality walks both chains because lists lack blanket equality. |
| effectful-walk | Port the historical iterator walk to a granted stdout procedure. Stop on error, writing alpha, beta and gamma on separate lines in the default world. No current case with the former name. |

The extra `start` control only returns zero.

## Windows verification

At `e46124e35` and `aa45c0d45` (same executable, the latter adds an
interpreter test), two release-archive writes agreed on all 246 exact rows.
The dev-archive check passed, including in a relocated fixture tree. A
missing host set failed with the triple. Changing only the start median
passed. Changing array-fold objectBytes to zero failed with the program,
metric and observed value 287228. The writes took 102 and 122 seconds
under contention. The million-round loop alone took about 2.4 seconds per
launch in the second sample. All iterations and samples were retained.

All eleven sources passed two format checks and a workspace check each.
The following focused checks passed (36 tests total, zero failed or ignored).

```powershell
cargo test --locked --offline -p vibra-interp allocation_count_charges_each_new_link_and_list_once
cargo test --locked --offline -p vibra-conformance --bin baseline
cargo test --locked --offline -p vibra-conformance --all-features --test it -- ambient_reads::the_runner_starts architecture_boundary coverage::gaps::atk_native_gaps_complete_and_true
cargo clippy --locked --offline -p vibra-conformance --bin baseline -- -D warnings
cargo fmt --all --check
```

No corpus or full-suite run locally. Platform qualification remains with
step 13. This change adds no language behavior or inventory promotion.
