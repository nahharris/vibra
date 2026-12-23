# M1 step 59 · Startup matrix

X3-29, branch `m1/59-startup-matrix`, from 328912da. The registered
probes follow 04 Startup order, 06 Audit trace and Entry outcome, and C2b.

- Run the tree of V2-GRANT-binding-each-provider with all resources
  available. Expect 17 released bindings, exactly two startup reads
  (arguments then HOME), zero entry dispatches and code 0. Omission of
  either startup symbol must fail before execution.
- Stop after two acquisitions with a refused required stream or a driver
  failure. Expect no entry or later acquisition. Fail both releases and
  check reverse order, unchanged stdout and status, and two uncoded lines
  following the diagnostic. Compare a successful return as a control.
- Retain V2-RUNTIME-slice-required-refused and V2-GRANT-startup-order-permuted
  as independent corpus controls. No capability or ABI change expected.

## Scope and controls

The existing host launch sequence owns acquisition and teardown across
executors. The checked target already includes startup reads in required
symbols. No runtime, diagnostic, schema, source, manual or boundary change
is needed. The test inputs were frozen at 64d82879 after the single merge
of be2b5b9d (merge commit 56e8e1c7). The first run exposed a test error.
Linked observations keep dispatches in process counters. Reading the
stepper field instead panicked. The corrected test at 0a96434f requires
entry counters and an empty dispatch list. Its focused rerun passed.

- [Build](../../../../../crates/vibra-build/src/pipeline.rs)
  `both_path_reads_are_startup_only_symbols` rejects each missing
  descriptor symbol and each spurious lowered operation independently.
- [Differential](../../../../../crates/vibra-conformance/tests/it/differential.rs)
  `startup_matrix` runs the [provider table](../../../../../conformance/cases/GRANT/V2-GRANT-binding-each-provider/tree)
  with separate fixed, argument and variable directories. The two host
  events occupy zero-based positions 5 and 8 with ordinals 1 and 2,
  no parent and no origin. The test checks the independently derived
  binding order and read positions on each run and compares the complete
  documents for agreement. The static fixture keeps its existing profile.
- [Launcher](../../../../../crates/vibra-nexus-bridge/tests/it/launch.rs)
  `failed_releases_preserve_the_startup_failure` checks both stop codes
  on the third of four leaves. It compares the same ending with and without
  release faults. A-16 leaves the startup message free and the default
  trace unredacted. `startup_read_is_never_replayed` counts actual driver
  actions independently of the trace. The returning program reads arguments
  once more in entry and reads one file. A refused directory permits only
  the first argument read. The system profile and harness exercise both
  paths, the harness at quota one and unbounded.

## Verification

Windows x86_64-pc-windows-msvc, rustc and cargo 1.96.1. The system and
harness archive SHA-256 identities, respectively, are

~~~
20AD9517D6598F969475665312C9DF84266558C1171AFD41A40F9D66013FCE7F
417E136F40F16B1462C165B00DD9E500D6A13BBFF6AD98674F6D2BD7DDE80807
~~~

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1 -Base be2b5b9d0e5d76f9b3dd99fc016737313faebf0b
cargo test --locked --offline -p vibra-conformance --all-features --test it differential::startup_matrix -- --exact
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
git diff --check be2b5b9d
~~~

All final commands exited 0 on the tested code at
`0a96434f5a65d1d09e251f2e302cd0cbf0999239`.
[Raw logs](59-logs.zip) include the initial failure and focused retry.
The affected run selected vibra-build, vibra-codegen, vibra-conformance
and vibra-nexus-bridge. Both archive builds, host tests (541 passed,
zero failed, one ignored), corpus, fmt and Clippy passed. The corpus
reported 1,904 passed, zero failed, unknown or unavailable overall.
The interpreter matched all 502. The stepper and Windows each matched
428, with 74 unavailable and zero failures. No differing observation.
The 74 pending cells per executor remain unchanged. Linux and macOS
execution remain with M2. No inventory keys changed.
