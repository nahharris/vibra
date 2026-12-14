# Step 27: archive-link

Kind: vertical. The fixture as linked executables: built by the pipeline,
linked against the `system` and the `harness` archive, and run. The
executable's own endings exit with their fixed statuses, the `system`
executable reads a real directory through its embedded recipe and ignores
everything else, and a platform without a native target says so.
Depends on: 26.
Crates: `vibra-build`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q2, Q9, Q12, Q19;
  [architecture](../architecture.md) section 4, "Platforms", and rows
  I18, I23, I29; [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  "Profiles"; step 23's guide and report.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-build/src/link.rs:123` | `pub fn run_link(` | the link step |
| `crates/vibra-build/src/link.rs:112` | `pub fn link_environment(work_dir: &Path) -> Vec<(OsString, OsString)> {` | the linker's whole environment |
| `crates/vibra-build/tests/it/discovery.rs:1` | `//!` | discovery as a function of its sources, which the hidden-tool row uses |
| `crates/vibra-build/tests/it/unsupported.rs:1` | `//!` | another host or target is a typed error |
| `.github/workflows/ci.yml:36` | `os: [ubuntu-latest, windows-latest, macos-latest]` | the three runners; the executable rows run on one |

## Files owned

- `crates/vibra-build/tests/it/`
- `.github/workflows/ci.yml`

## Ordered tasks

1. The linked rows use one helper: `linked(case, profile)` builds the
   case's target with `build_target` once per test process and answers
   the executable's path, or the reason from `native_target()`. A row
   that receives a reason prints it and passes only when the host is not
   Windows. Invariant: no test decides its platform by a condition of its
   own.
2. The `harness` executable: each of the nine fixture cases is run with
   its world on standard input; the process status and the document are
   read. This step compares statuses and the result atom only; the whole
   document is step 31's.
3. The `system` executable: the fixture is built as it is, its directory
   an `@argumentPath` of its arguments leaf, and run with one argument,
   the path of a directory the test creates. It is run again with the
   harness's quota and limit arguments after that one, a world on
   standard input, and environment variables named like the harness's
   options. Both runs read the file, write nothing but the program's
   output, and exit with the program's code.
4. The statuses the fixture can reach from outside are reached: a
   returned code; exhaustion under a small limit, through the harness; a
   refused required leaf, on the harness by its world and on the system
   executable by an argument that names no directory; and a refused
   descriptor, built by giving the generator's inputs an ABI version one
   higher. No world makes the fixture trap: 1001 on a linked executable
   is step 23's hand-built program, and this step has no row for it.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the executable's status | the harness executable at 0, 7, 9, 1002, 1003, and 1004; the system executable at 0, at 1003 (its argument names a directory that does not exist), and at 1004 (the raised ABI); against: the same endings never exit with a status of the old table; 1001 is step 23's linked trap |
| the platform | Windows with its tools; against: Windows with discovery's sources emptied, Linux, macOS |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-exit-status-linked` | negative | the linked executable of each profile at each of its positions of the Positions table | the status of Q9 at each, the same number on both profiles for one ending; standard error holds one diagnostic line for 1002, 1003, and 1004 and none for a returned code | 06: "A built executable on Windows" |
| `ATK-native-system-ignores-environment` | negative | the linked system executable, run with its directory argument alone and run with the harness's quota and limit arguments after it, a world on standard input, and the variables that would redirect the harness | equal output and status in both runs; the directory read is the one the recipe's argument index names, and nothing else of the environment decides anything | 06: "The shipped launcher uses the system profile and the approved binding recipes." |
| `ATK-native-not-run-reason` | negative | `native_target()` and the helper with discovery's sources emptied, on every host | on Windows the row fails with the missing tool's name; elsewhere it prints `NOT RUN: no native target on this platform`; never a silent pass | 06: "An executable MUST be qualified on the platform it targets: Windows x64, Linux x86-64, and macOS arm64." |
| the nine cases exit as expected | positive | each fixture case's linked harness executable under its world | the status that the case's expected result and code imply | 06 Entry outcome |
| a duplicate is visible on the system executable | positive | the system executable of the limit-exact program on a real directory that holds the file | status 0: both reads succeeded within a limit of two, which a third dispatch would have exceeded | questions, Q12 |
| a refused descriptor starts nothing | negative | the executable with the raised ABI version, in a directory the test watches | status 1004, before a startup refusal of the same program could give 1003; the directory is unchanged; the diagnostic is `@tool.incompatibleArtifact`. A file opened for reading is not visible here: `atk_native_admission_before_startup` of the bridge counts the driver calls and finds none | 06 Native execution |
| the executable is self-contained | positive | the system executable copied alone to an empty directory and run | the same status; no archive or object is needed at run time | 06 Native execution |

## Diagnostics and schema changes

None. `@tool.incompatibleArtifact` is observed on standard error of a
linked executable for the first time.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-build --all-features
```

Read: all exit 0. Platforms: Windows runs every row. On Linux and macOS
`ATK-native-not-run-reason` runs, and every other row prints
`NOT RUN: no native target on this platform`.

## Stays unavailable

`build`; executables on Linux and macOS; a reproducible executable;
signing.

## Excluded

The byte comparison of the document (31); a clean machine without the
MSVC tools, which v0.0.3 qualifies.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (the old status table restored in
      a copy; an environment read added to the launcher; the helper's
      reason swallowed).
- [ ] The report gives, on Windows, the wall time and peak memory of the
      test command and the size of each executable.
- [ ] The validation commands exit 0 on Windows, and on Linux or macOS
      with the reason lines.
