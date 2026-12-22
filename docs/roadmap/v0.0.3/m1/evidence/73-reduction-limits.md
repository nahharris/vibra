# Step 73 — Reduction limits

M1 / X3-18 · [Guide](../steps/73.md) · [Verification logs](73-logs.zip)

The tested revision on `m1/73-reduction-limits` is
`e07ae82b1ad14a94c5ad4a637fc207d8196f82e7`. The one fetch and merge of
`origin/v0.0.3/m1` found the integration base unchanged at
`62db2de4b174b83d16cf47a18afaa81c36e7738b`. The following commit adds
the evidence and tracker entry. Landing is conditional on integration in #452.

## Observations

[05 Limits](../../../../spec/05-tooling.md#limits), [06 Evaluation](../../../../spec/06-runtime.md#evaluation)
and [07 Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution)
govern these checks. The test context counts checked node entries and world
transfers across scheduler yields. Binary and interpret roots have no test
budget. The eval control retains its separate 10,000,000 reductions.

At unbounded quota and quota one, the stepper and linked Windows harness
agree on all five PROJECT cases below. The first four move from pending to
matched on both executors. No capability row changes.

| Case after V2-PROJECT- | Observation |
| --- | --- |
| test-reductions-limit | Exhausted item, unknown verdict and limit diagnostic |
| test-reductions-other-items-run | Following item passes |
| test-exhausted-after-failed | Earlier failure retained under operational failure |
| test-world-operations-charged | Unknown verdict and diagnostic, no snapshot declared |
| test-reductions-within | Passing tail recursion control |

`V2-TOOL-eval-reductions-limit` remains a reference control. The CLI tests
check incomplete envelopes and limit names. Lowering tests cover origins,
branches, lazy initialization, widening, omitted defaults and repeated
awaits. Nexus tests check exact fit, one short, overflow-safe debits,
unwind, dispatch and receipt order. Host and interpreter tests check UTF-8,
empty and denied writes and typed grant errors. Frame mutations reject
incorrect diagnostics, failure payloads, truncation and the previous frame.
A deliberately wrong diagnostic expectation still launches native code
and fails comparison.

ABI 26 appends nexus_reduce and status 7. The frame advances from v3 to v4.
The unit instruction excludes operands at compile time. Its text is display
only. The bridge routine table supplies its signature to code generation.
The scheduler retains long-operation charges independently of reductions.
The two archives use optimized Nexus development builds so that 100 million
reductions fit within the unchanged 120-second process deadline. Private
test streams are bounded at 128 MiB because completed writes alone exceed
64 MiB in the world case. Public schemas, output limits and exit codes stay
unchanged.

## Checks on x86_64-pc-windows-msvc

Rust 1.96.1 and Cargo 1.96.1. SHA-256 of the system archive was
`B6467CDB0DCB46A103A5DAD6C66E9F7E28D356397BA9D38B00B6B0298951B95C`
and of the harness archive
`6D28CF7279526AE182A3B3F43CC8B3AEA975DDD10AA4C1C46ACC5095905DB58A`.

The integrator's affected.ps1 selected 22 of 22 crates. Both archive builds,
all-target all-feature tests, corpus, fmt and Clippy exited 0. The 46 host
test binaries reported 4,085 passed, 0 failed and 6 ignored. The corpus
reported 1,898 passed, 0 failed, 0 unknown and 0 unavailable with zero cache
hits. The interpreter matched 496. The stepper and Windows each matched
414 of 496, up from 410, with 82 unavailable, 0 pending and 0 failed.
The 423 capability rows retain 19 M1, 403 M2 and one M3 owner.
The runner excludes native workspaceRun diagnostics from comparison.

The following supplemental commands also exited 0. The boundary selection
ran 46 tests and the compile-fail doctest ran one. Linux was linted only.

```powershell
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
cargo test --locked --offline -p vibra-conformance --test it -- architecture_boundary:: diagnostic_registry:: evidence:: ambient_reads::
cargo test --locked --offline -p vibra-exec --doc
git diff --check origin/v0.0.3/m1
```
