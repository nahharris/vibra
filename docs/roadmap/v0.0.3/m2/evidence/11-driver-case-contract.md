# M2 11 · Driver case contract

Registered against fe65018169b4ebd01c293e53199e624e4a4671f6 before implementation.
X3-21, C3/C3.1 and proposed C3.2. Test-only driver reader for
`conformance/driver/missing-sdk/case.toml` expects `@tool.missingSdk`,
`@error`, no location. Reject unknown fields, unsupported operations and
external commands before a clean read. Register `@tool.incompatibleToolchain`
at the same level and location. No executable inventory keys change.
Step 12 owns observed failures and repaired builds.

## Verification

Windows x86_64-pc-windows-msvc, rustc 1.96.1. Tested e5681f8a9514845a85124c4a5ddefc9128030837
with the requested prose follow-up 46cb252ba23320e568487f43b659645dfe78a36b
during the suite. Only chapter readers rerun after that change.

~~~powershell
pwsh -NoProfile -File ../v003-m2-briefs/affected.ps1 *> target/affected.log
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
cargo test --locked --offline --all-features -p vibra-cli --test it -- inventory:: reference::
cargo test --locked --offline --all-features -p vibra-schema --test it -- approve_payload::
cargo test --locked --offline --all-features -p vibra-conformance --test it -- diagnostic_registry:: coverage::m1:: coverage::m2:: coverage::m3:: coverage::m4::
git diff --check origin/v0.0.3/m2
~~~

All exited 0. Both local bridge builds (target/nexus-system and
target/nexus-harness, feature harness), fmt, test-build, Windows clippy,
test and corpus each exited 0. Across 20 affected crates 4063 passed,
0 failed, 5 ignored. Includes driver::canonical_driver_fixture and
driver::malformed_cases_do_not_affect_a_clean_retry. Follow-up selections
passed 24, 4 and 18 respectively. Corpus 1929 passed, 0 failed, unknown
or unavailable. Stepper and Windows native each matched 527 with 0 pending,
unavailable or failed. No first difference. Inventory unchanged, no new
quota run or Linux/macOS execution. The existing workspaceRun exclusion
for native run diagnostics remains. Local logs in target/affected/*.log,
target/linux.log, target/doc.log and target/spec-*.log. No real driver
refusal is counted here.

At landing the integrator removed a rule of the diagnostic schema that named
only the two new codes, with its test. The registry fixes their level, and the
schema constrains no other code that has no location. The tests of the crates
that read the schema were run again.
