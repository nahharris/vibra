# Step 60: the registered sweep

The registration of step [60](../steps/60.md), committed before any command
below ran at this commit. It fixes what the run is and what its outcome means.

| | |
| --- | --- |
| Freeze commit | `c115cda0e6d04e79c6dff3e9cf49e4097ae9fe3a` |
| Frozen until the run is recorded | `crates`, `stdlib`, `conformance`, `docs/spec`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo` |
| Machine | Windows 11 build 26300, Intel Core Ultra 7 155H, `rustc` 1.96.1, `x86_64-pc-windows-msvc`, no other build running |

The outcome is not unknown: the tree of the freeze commit is that of
`6f526189f`, on which its author ran the same suites in parallel parts. This
is one complete run, one command at a time, with its whole output kept.

## What is compared

The 527 executable cases of `conformance/native-parity.tsv`, each against its
own expectation:

| Executor | Quotas | Observations |
| --- | --- | ---: |
| interpreter | one run: it has no scheduler | 527 |
| reference stepper | unbounded, one | 1,054 |
| linked Windows process, profile `harness` | unbounded, one | 1,054 |

A case matches an executor only when it matches at every quota of the
executor. A run at quota one that dispatches must also have yielded.
Each process has the runner's default deadline of 120 seconds.

## The commands

One at a time, in this order, after `cargo clean -p` of every workspace
package in each target directory. `VIBRA_CONFORMANCE_NO_CACHE=1` is set for
all of them, so no observation is replayed.

| # | Command | Expected |
| --- | --- | --- |
| 1 | `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | exit 0 |
| 2 | `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | exit 0 |
| 3 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --no-cache` | exit 0; 1,929 passed, 0 failed, unknown or unavailable; each executor 527 matched, 0 pending, unavailable or failed |
| 4 | `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | exit 0; 4,171 passed, 0 failed, 6 ignored; no `NOT RUN` |
| 5 | `cargo test --locked --offline -p vibra-conformance --all-features differential` | exit 0, nonempty |
| 6 | `cargo test --locked --offline -p vibra-conformance --all-features coverage` | exit 0, nonempty |
| 7 | `cargo fmt --all --check` | exit 0 |
| 8 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | exit 0 |
| 9 | 8 with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | exit 0 |
| 10 | `cargo doc --locked --offline --workspace --no-deps --all-features`, `RUSTDOCFLAGS=-D warnings` | exit 0 |

## Failure

Any other exit, count, `NOT RUN` on Windows, or change under a frozen path is
a failure and goes to the step that owns it. A case that reaches the deadline
is run alone once, and both runs are recorded. No expectation, inventory cell
or deadline changes here.
