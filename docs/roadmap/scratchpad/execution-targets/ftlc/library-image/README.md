# Prevalidated standard library

Experiment, 28 December 2026. Item 3 of the
[redesign](../redesign/README.md#implementation-decisions), in its smallest
form.

## What changed

A cold load of the embedded library took about 46 ms on this host, about
37 ms of it in the last step: the contract review, which type-checks every
body of the library to find a guard or invariant outside the certified
fragment. That verdict depends only on the embedded bytes and on the checker
compiled beside them.

[`crates/vibra-types/build.rs`](../../../../../../crates/vibra-types/build.rs)
compiles the loader and the checker from the same sources as the library and
runs the whole of `load_stdlib_from` on the embedded inputs. When it passes,
it sets `stdlib_prevalidated`, and `load_stdlib` skips the review. Nothing
else is skipped:

- Manifest decoding, digests, parsing, external declarations, roles, core
  types and the prelude are still checked at every load.
- `load_stdlib_from` always runs the review.
- A project is checked as before. That check still includes the library's
  bodies.
- A library that fails at build time leaves the flag unset, so the load
  reviews it and reports the defect. The build warns with the fault.

No verdict is stored between builds, so none can go stale.

This is an attestation, not a serialized image. No checked facts are carried
from the build into the process.

## Cold process times

[Raw rows](pairs.csv), [harness](pairs.ps1), [probe](probe.rs),
[audit](audit.ps1). Windows 11 x64, rustc 1.96.1, `--release`. Base is a
`git archive` of `c899d0dbeec5c75f62d2b2bdadcc115ced4c085a`; treatment is the
same archive with this change's `Cargo.toml`, `build.rs`, `stdlib.rs` and
`loader.rs`. Each sample is a new process. 31 blocks, order alternating,
block 0 omitted. The saving is paired within a block before the median.

| Median ms, spawn to exit | Base | Treatment | Paired saving | Wins |
| --- | ---: | ---: | ---: | ---: |
| `vibra check`, hello | 83.7 | 62.4 | 21.4 (25.9%) | 30/30 |
| `vibra check`, tree31 | 83.4 | 62.0 | 23.8 (28.0%) | 30/30 |
| `vibra check`, tree511 | 133.9 | 106.2 | 25.5 (19.1%) | 28/30 |
| Probe, `check_source` of an empty file | 91.9 | 54.6 | 35.8 (40.1%) | 30/30 |
| Probe, `load_stdlib` only | 53.7 | 17.1 | 36.4 (67.9%) | 30/30 |

Inside the probe, past process start, the load went from 46.0 to 9.6 ms.

The harness fails if the two builds differ in exit code or standard output in
any sample. A program with a type error, checked once by each CLI outside the
timing, gave identical exit codes and JSON.

## Build cost

[Raw rows](build.csv). This is paid by whoever builds the toolchain.

| Seconds, `cargo build -p vibra-types` | Base | Treatment |
| --- | ---: | ---: |
| Clean, dev | 20.1 | 30.6 |
| Clean, release | 29.9 | 45.5 |
| After touching a checker file, dev | 1.8–2.0 | 4.5–6.3 |
| After touching a checker file, release | 22.6–24.3 | 28.8–33.3 |

The checker and the workspace crates it uses are compiled a second time for
the build script, and a checker edit recompiles the script. Running the
script takes about 0.17 s.

## Limitations

- One Windows host, small samples, warm file cache after block 0. Other
  builds ran on the machine during parts of the work: two Cargo or rustc
  processes were present when the timing run started and none when it ended.
  Nothing here establishes tail latency.
- The CLI saving is smaller than the probe's. No measurement here says why.
- Clean-build figures are one sample each.
- A long-lived process loads the library once, so it saves this once.
- `build.rs` names the crate's two top-level modules, `check` and `stdlib`.
  A third one that either of them uses must be added there; until it is, the
  build fails.

## Reproducing

Extract two clean archives of the base revision with `Cargo.toml Cargo.lock
rust-toolchain.toml crates stdlib`, and apply the change to one. Copy
[probe.rs](probe.rs) to `crates/vibra-types/examples/libimg_probe.rs` in
both. Give each its own `CARGO_TARGET_DIR`, and in each run:

```text
cargo build --release --locked --offline -p vibra-types --example libimg_probe
cargo build --release --locked --offline -p vibra-cli --bin vibra
```

`PROJECTS` holds `hello` (a `main` that returns `ExitCode(0u8)`) and copies of
`tree31` and `tree511` from the generated `examples/m2-baseline`.

```text
pwsh -File pairs.ps1 -Base BASE_TARGET -Treat TREAT_TARGET -Projects PROJECTS -Out pairs.csv
pwsh -File audit.ps1
```
