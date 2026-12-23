# M1 step 65 · Admission rejections

[06 Native execution](../../../spec/06-runtime.md) and
[07 Differential execution](../../../spec/07-diagnostics-and-conformance.md)
govern this evidence step. Mutate the in-memory ABI object or its execution
IR, keeping the source fixed. Each cell names the test and its expected
result. A, H and S expect one stderr diagnostic
`@tool.incompatibleArtifact` (1004), naming the row's fact. V expects
`VerifyErrorKind::ReadOfEmpty(Slot(0))` before emission.

| Fact and mutation | Entry | Expression | Tests |
| --- | --- | --- | --- |
| ABI, previous version | A | H | H |
| Registry, previous major or excessive minor | A | H | H |
| Registry, require unknown `net.connect` | A | H | H |
| Counts, overstate or understate functions or blocks | A | H | H |
| Types, unknown form or forward component | A | H | H |
| Implementations, reserved bit or absent member function | A | H | H |
| Target, replace triple or CPU baseline | A | H | H |
| Origins, wrong digest or undecodable bytes with matching digest | A | H | H |
| Launch record, corrupt recipe identity or flip harness root tag alone | A | H (missing table) | H (extra table) |
| Launch record, send harness object to system | — | S | S |
| Policy, exceed ceiling or omit startup requirement | A | H (require file read) | No binding ceiling in a test world |
| Entry shape, rename leaf or require a root operand | A | H | H |
| Execution IR, remove the write feeding a return | V (entry) | V (entry) | V (second function) |

- **A** [atk_native_admission_before_startup](../../../../crates/vibra-nexus-bridge/tests/it/launch.rs)
  uses both profiles. **S** [the_system_profile_refuses_the_object_of_a_root_at_its_launch_record](../../../../crates/vibra-nexus-bridge/tests/it/root.rs)
  uses system. Both check zero driver constructions, calls and steps,
  empty stdout and absent counters.
- **H** [admission_matrix](../../../../crates/vibra-nexus-bridge/tests/it/root.rs)
  runs the harness at quota one and unbounded. Each control emits its own
  frame. Neither harness root has startup bindings. With no initializer
  and zero calls of the counted root step there is no host dispatch.
  Empty stdout excludes both program output and a frame. Shared facts
  reuse the [entry mutations](../../../../crates/vibra-nexus-bridge/tests/it/admission.rs)
  where the tables agree. Each refusal is taken with empty, valid and
  malformed standard input, gives one diagnostic for all of them, and
  leaves the input unread.
- **V** [admission_checks_every_root_before_emission](../../../../crates/vibra-exec/tests/it/main.rs)
  checks a valid two-function program before each mutation. The verifier
  sees no root record. Without a Verified value the emitter cannot build
  an object, so no host event, output or frame can occur.

The [root record](README.md#harness-roots-and-private-observation) is the
only root selector. H changes the tag while retaining the original fields.
Replacing the entire record with another valid one for the same functions
selects that root. There is no second identity to compare at admission.
No new admission rule, code, language case or inventory cell follows.

## Admission before input

The harness admits an object before it reads standard input
([step 78](steps/78.md)). A shared fact that does not hold refuses the
object as entry admission does, before the root record is looked at. An
object without a root record then passes entry admission before its world is
read. A refusal therefore ends 1004 with the diagnostic of its fact,
whatever the input holds. The `system` launcher builds the driver that
reads the process only after admission.

An admitted object with an input that is not its own still ends 1000 with
its input fault, with zero steps and empty stdout. Controls that the harness
does not know end 1000 before admission.

- [a_refused_program_reads_no_input](../../../../crates/vibra-nexus-bridge/tests/it/launch.rs)
  breaks every fact of an entry at both quotas.
- [admission_matrix and an_admitted_root_still_reports_a_malformed_input](../../../../crates/vibra-nexus-bridge/tests/it/root.rs)
  cover both roots at both quotas.
## Verification

Step 65, exit evidence on `m1/65-admission-rejections`. Registered at
14c07dd8, merged 9f50ba7f once at 7ba56f65, tested code frozen at
7923eecd932a541f2c80c84f03b67cef041932e8. Step 59 from 225405da was
already on the local branch. The comparison base still lacked it.
Windows x86_64-pc-windows-msvc, Rust and Cargo 1.96.1, ABI 27, root
frame v4. [Raw logs and archive SHA-256 identities](evidence/65-logs.zip)
include the separate temporary input probe. Its zero exit checks absence
of execution and output only. The probe was removed before the affected
test suite compiled the bridge tests.

~~~powershell
pwsh -NoProfile -File ../v003-m1-briefs/affected.ps1 -Base 9f50ba7f50c3330edaf776eaf4cbe9287ce20e2d
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline --workspace --all-targets --all-features --target x86_64-unknown-linux-gnu --target-dir target/linux-lint -- -D warnings
$env:RUSTDOCFLAGS = '-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
pwsh -NoProfile -File ../v003-m1-briefs/check-table.ps1
git diff --check 9f50ba7f
~~~

All exited 0. Both archives, seven affected crates (927 passed, zero
failed, one ignored), corpus, fmt and Clippy passed. All four named
tests ran. Corpus totals were 1,908 passed, zero failed, unknown or
unavailable overall. Interpreter matched 506, stepper and Windows
native each matched 502 with four unavailable each, unchanged. Zero
pending or failed per executor and no first difference. Linux and macOS
execution remain with M2. Landing of this evidence is conditional on
integration.
