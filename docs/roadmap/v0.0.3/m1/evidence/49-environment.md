# M1 step 49 · Environment

X3-19 on m1/49-environment for integration PR #452. The assigned base
dd04cf73 already has env.readVar and env.readArgs at host slots 11 and 12,
with text and list replies. Both Windows capability rows are supported.
No new operation, ABI change, public feature, diagnostic or schema change.

## Contract and coverage

[03](../../../../spec/03-effects.md) defines the grants and typed outcomes.
[06](../../../../spec/06-runtime.md#closed-operation-semantics) requires
exact names, authorization before lookup, ordered arguments and one event
per completed call. The tests exercise the existing implementation.

- In broker::env_name_authorization_precedes_lookup_even_for_empty_values
  the grant permits HOME and MISSING. Home returns denied without a driver
  call or receipt. MISSING returns notPresent and HOME returns empty text.
  Each permitted request reaches the driver once and charges zero bytes.
- In reply::tests::environment_arguments_publish_once_only_after_the_result_fits
  the first budget fits the list and two strings. The second fits all
  children but leaves no room for Result. Both return to the frame and
  receiver size with one dispatch, no commit, unchanged resume and empty
  destination. The successful reply survives dropping the receiver and
  commits once after resume advances.
- The [fixture](../../../../../conformance/cases/GRANT/V2-GRANT-test-environment-values)
  frozen at 50b24b50 checks an empty argument between equal Unicode values,
  a final distinct value, an empty HOME, then HOME absent in a fresh test.
  Each trace has invocation 3, parent 1. Argument and variable grants use
  roots 1 and 2 respectively. The expectations adapt the existing argument,
  variable and any-name documents with UTF-8 byte spans and the revision
  computed from snapshot records before execution.

## Measurement and verification

The integration fetch and single merge were already current at dd04cf73.
The final test code is 34784253e7e7bc47f13d74c77725213b73cf41ad.
See [logs](49-logs.zip) for x86_64-pc-windows-msvc, rustc and Cargo
1.96.1. System and harness SHA-256, respectively, follow.

~~~
02342F5F52270257341DA1A0E7281DD775F1AB8DE54E75DC79F66076208DE34D
12E1F3CEAAD031B4C904A6C8BDF5BEDDBD2302E020E7961362BE3264B22604FE
~~~

A temporary focused probe used test_root::matched_everywhere on
V2-GRANT-test-arguments, V2-GRANT-test-variables,
V2-GRANT-test-environment-shared, V2-GRANT-env-name-denied,
V2-GRANT-env-test-any-name and V2-GRANT-test-environment-values.
All six matched the interpreter once and both the stepper and linked
Windows executable unbounded and at one. A copy of the new fixture
formatted identically on the second pass, passed check and passed all
three tests. The broker filter env_name_ passed 3 and the Nexus reply
filter passed 8. The corrected Nexus suite passed all 128.

The standalone corpus exited 0 with 1,893 passed, zero failed, unknown
or unavailable overall. Interpreter matched 491. Stepper and Windows
each moved from 386/490 to 387/491 with 104 unavailable before and
after, zero failures and no first difference. Linux and macOS remain
pending for all 491. The 423 gap rows retain 38 M1, 384 M2 and one M3.
No environment cell needs step 36 for implementation or measurement.
The table check exited 1 solely for "49 landed ahead of 36". Conditional
landing awaits the integrator's dependency update or step 36.

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1 -Base dd04cf735c4b06ecd95a2fa33881fad1f347175a
cargo test --locked --offline -p vibra-nexus --all-targets --all-features
cargo test --locked --offline -p vibra-build --all-features --test it -- --test-threads=2
cargo run -q --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
git diff --check dd04cf73
~~~

Both workspace Clippy commands, documentation and diff hygiene exited 0.
The first Linux lint identified a slice in the allocation test, corrected
by iterating over the first two elements. The first affected run passed
3,260 host tests with five ignored before interruption during the corpus.
An overlapping retry hit a Windows executable lock. The final run started
after the separate corpus process exited.

The final affected run selected 13 crates and exited 1. Both archive
builds, corpus, fmt and Clippy exited 0. Host tests exited 101 with
3,256 passed, four failed and five ignored. The conformance integration
suite passed 321 with one ignored. The final corpus repeated the totals
above. All four failures were at linked.rs:214 in vibra-build. The
two-thread retry passed 48 of 49 and exited 101. Windows refused to
start the generated V2-RUNTIME-slice-reads-twice System.exe in
atk_native_exit_status_linked with OS error 225. The other three
passed on retry. The filtered first failure log cannot establish the
cause for those three. No protection or test was disabled. Recheck the
linked suite on a clean Windows worker before landing. Review, CI and
squash merge remain with the integrator.
