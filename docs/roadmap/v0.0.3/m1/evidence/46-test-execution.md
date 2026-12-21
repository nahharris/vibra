# Step 46 — Test execution

M1 / X3-18 on `m1/46-test-execution`. The [guide](../steps/46.md) covers
the [test world](../../../../spec/04-programs-and-packages.md#test-worlds-and-grants),
the standard operation inventory in chapter 03 and evaluation in chapter 06.
The branch starts at `b22af74d` and incorporates step 76 at `80bbb519`.
The final affected run uses `7e981736a1551e080d08442951e93d41b8c141ab`.
The fixture and its hand-written expected report were frozen at `4d2ee9b0`.

A parameterized test starts with a sealed root issued by a fresh broker.
The same broker handles the six members and any operations on fake grants.
World calls themselves produce no host events. A conflicting directory
fixture invalidates only its test at its await. A missing checked table
cannot certify reachable capabilities. Empty suites remain valid.

The private test input carries the fixture and trace identity. Private root
frame v2 carries an optional audit trace and the conflict origin. The
public test report, diagnostics and standard host positions are unchanged.
ABI 22 appends the harness routine `nexus_world`. The archive symbol
check found one definition in the harness and none in the system library.
See [raw verification logs](46-logs.zip) for archive hashes and tool versions.

## Coverage

- `V2-RUNTIME-test-world-fixtures` covers the six members, defaults,
  labelled fixtures, an empty path and a passing test after the conflict.
  `V2-PROJECT-test-takes-renamed` binds the root by position.
- `test_root::world_output_is_local_and_the_write_is_submitted_once`
  observes a single stdout event and a fresh empty output in the next test.
  `test_runner::a_selector_selects_one_test` covers both missing selections.
- One form and six host operation rows move to supported on Windows.
  Linux and macOS stay pending for M2. The stepper and linked harness run
  with unbounded and one-step quotas. The interpreter supplies the reference.
- An empty dictionary default lowers to the empty collection. A dictionary
  literal with fewer than two entries needs no runtime key comparison.
  Static cycle checks retain all potential comparator calls. Multiple keys
  retain the comparator path. The computed conflict still reaches
  `list.next`. Other fixtures still need further `assert.equal` types.

## Verification


The merged probe of all 132 workspaceTest cases found 42 matches and 90
unavailable on each of stepper and Windows native. None was refused for
the world itself. The unavailable set consists of 83 assertion types,
four reduction-limit cases, two list.next uses and one open associated
type. The probe uses the differential judge at both quotas. Raw logs and
the two small probe sources are in the archive.

In addition to the two cases above, `V2-GRANT-equatable-brand-equal`,
`V2-TYPE-INFER-empty-dict-expected` and `V2-TYPE-NOMINAL-dict-key-tuple`
match on both executors. Per executor, 144 pending cells become 140
and 336 matched become 341 including the new case. Linux and macOS
each have 481 pending cells. No claim of platform qualification.

Windows x86_64 MSVC, rustc and Cargo 1.96.1. Both archives built separately
by `affected.ps1`. The same script selects the reverse dependency closure
(16 crates) and runs all targets and features, the corpus, format check and
Clippy. Commands use locked offline dependencies. The Linux cross-lint
and warnings-as-errors workspace documentation run separately. The
test selection includes build, differential and coverage tests. CI owns
full workspace and other-platform validation.

## Results on x86_64-pc-windows-msvc

- `pwsh -NoProfile -File ..\v003-m1-briefs\affected.ps1` exited 0.
  Both archive builds, tests, corpus, fmt and Clippy each exited 0.
  Host tests passed 3,477 with 0 failures and 5 ignored. This includes
  308 passed and 1 ignored in the conformance integration binary.
- `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases`
  passed 1,882 with 0 failed, 0 unknown and 0 unavailable overall.
  Interpreter matched 481. Stepper and native each matched 341 with
  140 unavailable and 0 failures. No first difference.
- `cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings`
  and `cargo doc --locked --offline --workspace --no-deps --all-features`
  with RUSTDOCFLAGS=-D warnings exited 0 on 8743a09c, before the
  last two inventory rows changed. No Rust changes since.
- `cargo test --locked --offline -p vibra-conformance --all-features test_root::world_ -- --nocapture`
  selected two tests, both passed. The final run includes both again.
- `dumpbin /linkermember:1` exited 0 on each archive. Rust 1.96.1,
  Cargo 1.96.1. The raw archive records hashes in archives46.log.
