# Reproducing the resident and launch experiments

Windows x64, optimized release code, rustc 1.96.1. Use an unused scratch
directory on a trusted machine. [audit.py](audit.py) reads the four
recorded CSVs with Python 3.10+ and assertions enabled. It checks row
coverage and recomputes the tables. Each median omits block zero. Paired
differences and percentages use the within-block samples before taking
the median. Process benchmarks time spawn through captured completion.

Use the compiler at `485ea23f64739e21e9efa8e26aa0e79d67148102` in the
[stack](https://github.com/nahharris/vibra/stack/523). Keep the probes
in this directory. Use [the same local Windows pins and trusted generated
trees](../implementation.md#replay) as the implementation replay. The two
CLIs were the same uninstrumented binaries measured there. Their SHA-256
digests were `c12c5cb1214e9eee151d727f71b03a11ed7e90051e3d8d7d32fef234fece0132`
and `d9358d1abccd857ed8f8360e558bb12e740c78e127f469088dc0b7979043c534`.
Use local SDK substitutions only in the disposable compiler source tree.
No changes to release requirements.

## Session

[session_probe.rs](session_probe.rs) links the release workspace and host
libraries. The original run used rustc with the matching rlibs from the
stack's release build. To avoid selecting hashed rlib names, copy the file
to `crates/vibra-workspace/examples/session_probe.rs` in the disposable
tree. Run from that tree with absolute paths for both arguments.

```text
cargo run --release --offline --locked -p vibra-workspace --example session_probe -- EXAMPLES NEW_SCRATCH > resident.csv
```

The first sample of each block follows a file write. The next two
alternate order across blocks. Each uses a fresh syntax cache and
recaptures the filesystem. An exact hit reuses only the last prepared
target. The run comparison checks the target-run document and exit
value for deterministic, grant-free fixtures. The invalid edit after
block 5 is an untimed control. The probe deliberately lacks IPC, general
invalidation and cross-workspace sharing. It is unsuitable as a service.

## Native launch and the complete local loop

Extract a second clean archive of the same stack revision with
`Cargo.toml Cargo.lock rust-toolchain.toml crates stdlib docs/spec conformance`
and keep its `tree.tar` in the extracted root. Use it to build the system
archive twice. Copy both locally built CLIs into each of two empty
directories CONTROL and READER. From the archive root, with PROBES,
CONTROL and READER replaced by absolute paths, run the following.

```text
cargo build --locked --offline --release -p vibra-nexus-bridge
python crates/vibra-build/package_archive.py target/release CONTROL
python -B PROBES/reader_patch.py
cargo build --locked --offline --release -p vibra-nexus-bridge
python crates/vibra-build/package_archive.py target/release READER
cargo test --locked --offline --release -p vibra-host --test it -- launch_data::
```

The [patch](reader_patch.py) inserts [the experimental reader](common_origins.rs)
only in the extracted copy. The control archive digest was
`e7d3a3e8cd5ad1e2c7838c75455a6228df1fe4f54208e520e16bb0a8d7fa50f6`,
the reader archive digest
`86917ab318978251d5bd351e122f51959eeeb4d32f4210239827811ecb2da242`.
All 20 launch-data tests passed. This is focused evidence only.

Use [launch_probe.py](launch_probe.py), [reader_pairs.py](reader_pairs.py)
and [dev_pairs.py](dev_pairs.py) with EXAMPLES pointing to the generated
`examples/m2-baseline`. Run in a fresh directory. These probes build and
execute only the generated programs. Each output path must be unused.

```text
python -B PROBES/launch_probe.py CONTROL/vibra.exe EXAMPLES launch.csv
python -B PROBES/reader_pairs.py CONTROL/vibra.exe READER/vibra.exe EXAMPLES pairs.csv
python -B PROBES/dev_pairs.py CONTROL/vibra-dev.exe READER/vibra-dev.exe EXAMPLES devpairs.csv
```

Launch-only runs check the emitted digest and the application result.
The copy timer excludes writing and deletion. The separate development
timer covers the entire command including private linking and cleanup.
The initial launch study used the matching original control installation.
The paired study rebuilds the runtime and checks matching portable
semantic identities. The binaries differ between runtime variants.
The copy study varies path and freshness, without attributing the effect
to any specific file service. The resident study and process studies
use different boundaries and cannot be added or used as paired samples.
Copy the audit script beside the fresh CSVs to audit a replay.
