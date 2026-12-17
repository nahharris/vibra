# Step 23: launcher

Kind: vertical. The launcher of an executable runs the launch sequence of
`vibra-host`: admission, the decoded launch record, startup, the entry
through `Run`, release, and an exit status that is a function of the
ending's category, by one table for both profiles. The `system` profile
reads nothing but its embedded record; the `harness` profile reads a
world and writes one `@targetRun.v2` document. The step also links the
first executables, from two hand-built programs, one that returns a code
and one that traps, so that linking and every status a case cannot reach
are proven before the lowering is complete.
Depends on: 18.
Crates: `vibra-nexus-bridge`, `vibra-build`.

## Prerequisites

- Read: [questions](../spec-questions.md) Q2, Q6, Q7, Q9, Q12, Q19;
  [architecture](../architecture.md) sections 2 and 4, rows I11, I16,
  I17, I18, I22, I23; [06 Entry outcome](../../../../spec/06-runtime.md#entry-outcome);
  [06 Native execution](../../../../spec/06-runtime.md#native-execution),
  "Profiles"; steps 03, 13, and 18's guides.

## Entry points

| Existing | Symbol | Use |
| --- | --- | --- |
| `crates/vibra-nexus-bridge/src/launcher.rs:23` | `pub const EXIT_COMPLETED: i32 = 0;` | the old statuses, replaced by the table of Q9 |
| `crates/vibra-nexus-bridge/src/launcher.rs:122` | `pub(crate) fn run_admitted<T>(` | replaced by a call of `vibra_host::launch::launch` |
| `crates/vibra-nexus-bridge/src/launcher.rs:225` | `pub unsafe fn launch_system(` | the `system` profile |
| `crates/vibra-nexus-bridge/src/harness.rs:304` | `pub fn observation(execution: &Execution, observed: Option<&Observed>) -> String {` | removed: the one writer is `vibra-host`'s |
| `crates/vibra-nexus-bridge/src/lib.rs:175` | `pub use launcher::{` | the crate's root, the launcher's since step 14: the old statuses leave its exports |
| `crates/vibra-nexus-bridge/src/harness.rs:349` | `pub unsafe fn launch_harness(` | the `harness` profile |
| `crates/vibra-nexus-bridge/src/entry.rs:34` | `pub extern "C" fn main(_argc: c_int, _argv: *const *const c_char) -> c_int {` | the process entry of both archives |
| `crates/vibra-host/src/system.rs:217` | `pub fn new(inputs: SystemInputs) -> Self {` | the system driver |
| `crates/vibra-host/src/world.rs:815` | `pub fn decode_world(` | the harness's world |
| `crates/vibra-host/src/world.rs:1116` | `pub fn output(&self) -> Output<'_> {` | the two streams of a world run |
| `crates/vibra-build/src/link.rs:19` | `pub const SYSTEM_LIBRARIES: [&str; 6] = [` | bound to what `rustc` reports for the archive |
| `crates/vibra-build/src/link.rs:69` | `pub fn link_command(` | the link command, a value |
| `crates/vibra-build/src/toolchain.rs:59` | `pub fn discover(sources: &Sources) -> Result<Self, BuildError> {` | the linker and the SDK, never from `PATH` |
| `.github/workflows/ci.yml:36` | `os: [ubuntu-latest, windows-latest, macos-latest]` | the check job's matrix: the two archive builds precede the tests |

## Files owned

- `crates/vibra-nexus-bridge/src/lib.rs`
- `crates/vibra-nexus-bridge/src/launcher.rs`
- `crates/vibra-nexus-bridge/src/harness.rs`
- `crates/vibra-nexus-bridge/src/entry.rs`
- `crates/vibra-nexus-bridge/tests/it/main.rs`
- `crates/vibra-nexus-bridge/tests/it/exit_codes.rs`
- `crates/vibra-nexus-bridge/tests/it/dump.rs`
- `crates/vibra-nexus-bridge/tests/it/hygiene.rs`
- `crates/vibra-nexus-bridge/tests/it/launch.rs`
- `crates/vibra-build/src/link.rs`
- `crates/vibra-build/src/toolchain.rs`
- `crates/vibra-build/src/lib.rs`
- `crates/vibra-build/tests/it/`
- `.github/workflows/ci.yml`

## Ordered tasks

1. One function runs both profiles and answers an `Exit`: admit the
   descriptor; a refusal is `Exit::Refused` with its fact, and no driver
   is built. Otherwise build the driver the profile names, call
   `vibra_host::launch::launch` with the decoded plan, shape, ceiling,
   and header and with `Run` over the generated functions, and answer
   `Exit::Launched` with the ending. The process writes the diagnostic of
   the exit and ends with `exit_status(&exit)`, the table of Q9: the
   application code for a return; 1001 for a defect trap, of the program
   or of startup; 1002 for memory exhaustion, of the program or of
   startup; 1003 for a leaf that stopped startup; 1004 for refused
   admission, of the descriptor or of the binding plan. A plan the launch
   sequence refuses because the profile's driver has no driver for a
   provider is `@tool.unavailable` at the target's `name` value, the code
   and the location the same refusal has under `vibra run`: the line
   gives the span the admitted launch record carries, in the form of Q6.
   A refused descriptor is `@tool.incompatibleArtifact`, with no
   location. Remove the old status constants (`0`, `3`, `5`, `6`), the
   retired `@command.program-failed` spelling, and the stale comments and
   tests of `launcher.rs` and `tests/it/exit_codes.rs`, replacing them
   with the one category table (`exit_status`) and Q6's one-line stderr
   format (`<code> <message>` and, when known, `<sourceId>:<start>..<end>`,
   with nothing written to standard output by the runtime). Invariant: the
   launcher holds no startup, release, policy, or trace code of its own;
   `exit_status` is a `match` with no wildcard over `Exit`, so it is
   total, the 1004 of a refused descriptor is one of its rows and no
   constant beside it, and an executable has no ending outside it; both
   profiles call the one function.
2. `system`: the driver is the system driver; the quota is unbounded and
   the limit is the memory profile's; an ending of the process itself
   writes one line per diagnostic to standard error, in the form of Q6,
   with a trap's origin taken from the admitted origin table as a span
   record. Invariant: the profile reads the process's arguments,
   environment, and standard input only through a driver for a leaf that
   grants them.
3. `harness`: the world is read from standard input under the bounds the
   module has; the quota is the first argument, `one` or `unbounded`; the
   limit is the second, when given. Remove the unversioned `(record …)`
   observation writer, its retired atoms, its constant status `0`, and the
   bare-ordinal `origin: 1` / `origin: 2` expectations in
   `tests/it/hygiene.rs`. The harness runs the entry under `Watched`,
   writes exactly one `@targetRun.v2` document via
   `vibra_host::launch::document` to standard output, when the ending has
   one (with every trap and event origin resolved to a span record and no
   numbered origin ordinal), and writes to standard error one line with
   the counters and the recorded dispatches, each as its operation,
   ordinal, and room. It exits by `exit_status`, like the `system`
   profile. Its own failure, an input that is not a world or an argument
   it does not know, is no `Exit`: no program was admitted or run. The
   harness then exits 1000, the instrument's status for its own malformed
   input. The value is outside the application codes 0 to 255 and outside
   chapter 06's four, so that a reader of a status cannot take the
   instrument's failure for a code of the program or for one of its
   endings; it is this archive's alone, and the `system` profile has no
   such status. Invariant: the module exists only under the `harness`
   feature, and nothing of it is reachable from the `system` profile.
4. The archives: `cargo build --locked --offline -p vibra-nexus-bridge`
   into the target directory `target/nexus-system`, and the same with
   `--features harness` into `target/nexus-harness`. `vibra-build`
   exposes `native_target()`, which answers the triple this host links
   for or the reason it has none, and `archive(profile)`, which answers
   the archive's path or the command that builds it. The link command's
   system libraries are compared with a list the step's report takes
   from `rustc`.
5. The first links: two hand-built verified programs with no leaf, one
   that returns a code and one whose block ends in a Trap terminator with
   an origin of a hand-written origin table, are each emitted, linked
   against each archive, and run. On Windows a missing archive or tool
   fails the test with the command that provides it; elsewhere the test
   prints `NOT RUN: no native target on this platform` and passes.
6. CI: the two archive builds run before the tests, on every platform:
   no other build compiles `main`.

## Positions

| Rule | Positions, each with a positive and a negative row |
| --- | --- |
| the status table | a returned 0, 7, and 255; a defect trap of the program; a driver fault at acquisition, which is a defect trap; exhaustion of the program; a grant the broker has no room to record, which is exhaustion; a refused required leaf; a refused descriptor; a refused binding plan, by a provider the driver lacks; against: the harness's own malformed input, which is none of them |
| release | after each ending that acquired a grant; against: a refused descriptor acquires and releases nothing |

## Test matrix

| Row | Kind | Input | Expected | Specification |
| --- | --- | --- | --- | --- |
| `ATK-native-exit-status-table` | negative | every position of the status table, through the launcher of each profile in process with step functions written by hand; a scan of the launcher for a status written outside `exit_status`; then a copy of the table that sends a startup fault to 1003 | the statuses of Q9, equal on the two profiles; a refused descriptor is a variant of `Exit` and its 1004 a row of the table; a driver fault at acquisition is 1001 and a full grant table 1002; the scan finds none; the copy fails both | 06: "Memory exhaustion, startup failure, and tool failure keep their own categories and MUST NOT appear as a returned application code." |
| `ATK-native-release-every-ending` | negative | the same endings on a driver that records acquisitions and releases | every acquired grant released once, in reverse order, at each ending | 04 Startup order |
| `ATK-native-admission-before-startup` | negative | a descriptor refused for each fact, on a driver that counts every call | the refused status; the diagnostic names the fact; the driver saw no call; no step ran | 06: "Before startup or any program action, the runtime MUST check the runtime ABI; the registry major, minor, and required symbols; the function and block counts; the entry's shape; the identity of the source-origin mapping; the target and CPU profile; and the driver and binding policy requirements." |
| `ATK-native-bridge-no-ambient` | negative | a scan of the bridge's source for the environment, arguments, the clock, and the filesystem, outside `entry.rs` and the `harness` module | none; `entry.rs` passes its arguments only to the profile | 06: "The shipped launcher uses the system profile and the approved binding recipes." |
| `ATK-native-profile-separate` | negative | the crate built without the feature; the signature of `launch_system` | no `harness` item exists; the function takes no world, quota, or limit | 06: "A separate test archive may provide a harness profile, with deterministic worlds and a versioned observation document." |
| `ATK-native-origin-record` | negative | a trap with an origin and one without, through both profiles | the diagnostic line and the document hold a span record or no origin; a scan of both for a bare ordinal finds none | 06: "The observation holds the exact trap code and the source origin record, or no origin when none is known, and every executor MUST agree on them." |
| the harness document | positive | a hand-written program with one bound leaf that returns a code, under a world, at both quotas | one `@targetRun.v2` document on standard output, with the startup record and the trace of the acquisition, equal at both quotas; counters only on standard error | questions, Q7 |
| Q6 diagnostic line and no retired launcher spelling | negative | every non-application ending of `Exit` through the launcher; a scan of `launcher.rs` and `tests/it/exit_codes.rs` for `@command.program-failed` and the old `3`/`5`/`6` status constants | standard error holds one line (`<code> <message>` plus `<sourceId>:<start>..<end>` when known), standard output is empty, and the scan finds none | questions, Q6, Q9 |
| no unversioned harness record or numbered origin | negative | a trapping program and a returning program through the harness; a scan of `harness.rs` and `tests/it/hygiene.rs` for `(record ` and bare `origin:` ordinals | stdout decodes as `@targetRun.v2` with span records, exit status matches `exit_status`, counters stay on stderr, and the scan finds no unversioned record or bare ordinal | questions, Q7, Q17; 06: "Nothing numbers origins." |
| the first executable | positive | the hand-built program that returns a code, linked against each archive and run, on Windows | each process exits with the program's code; the harness executable also writes its document; elsewhere the reason line | 06: "Generated objects link with a static runtime archive that contains the Nexus kernel, the shared host and native implementations, and the launcher." |
| a linked executable traps | positive | the hand-built program that traps, linked against each archive and run, on Windows | each process exits 1001; standard error holds the line of Q6 with the trap's code and the span of its origin; the harness executable's document holds the `trap` record with that span, and no bare ordinal; elsewhere the reason line | 06: "The observation holds the exact trap code and the source origin record, or no origin when none is known, and every executor MUST agree on them." |
| the harness's own failure | negative | the harness executable given bytes that are no world, and an unknown argument; a scan of the source outside the `harness` module for the value | status 1000; no document; one line on standard error; the scan finds none | 06: "A separate test archive may provide a harness profile, with deterministic worlds and a versioned observation document." |
| a provider with no driver | negative | a hand-written program whose plan names a provider the profile's driver has none for, through the launcher of each profile in process | `Exit::Launched` with the launch sequence's refusal `Unavailable`; the line holds `@tool.unavailable`, the message, and the span of the target's `name` value as the launch record carries it, `sourceId:start..end`; status 1004; the driver acquired nothing and no startup event exists | 07: "the whole form, the command-line context, or, for a driver, the target's `name` value" |
| the harness reports its dispatches | positive | a hand-written program with two bound leaves, the second from the first's startup read, that makes two requests, in process under the harness profile | the counters line lists the entry's two dispatches with their ordinals and rooms, and not the startup read; the `system` profile's source does not name `Watched` | questions, Q12 |
| the link libraries | positive | `SYSTEM_LIBRARIES` against the list in the test | equal | questions, Q19 |

## Diagnostics and schema changes

`@tool.incompatibleArtifact` is written by the launcher, with status
1004. The harness's unversioned record is replaced by `@targetRun.v2`. No
schema changes. `@tool.unavailable` is written for a provider the
profile's driver lacks, with status 1004 too. The statuses 1001 to 1004
are chapter 06's; 1000 is the harness's own, the status of an instrument
for its own input, and belongs to no chapter.

## Validation

```powershell
$env:RUSTFLAGS='-D warnings'
cargo fmt --all --check
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-nexus-bridge -p vibra-build --all-features
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --workspace --no-deps --all-features
cargo rustc --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness -- --print native-static-libs
```

Read: all exit 0. Platforms: Windows runs every row. Linux and macOS run
every row but "the first executable", which prints
`NOT RUN: no native target on this platform`; the two archive builds run
there too and prove the archive compiles.

## Stays unavailable

`build`; an executable of a checked program (26, 27); Linux and macOS
executables.

## Excluded

The build pipeline (26); the system executable on a real directory (27);
signing, installers, and reproducible executables.

## Completion evidence

- [ ] Each row is a test, named in the report; each `ATK-` row was seen to
      fail with its protection removed (a release skipped on the trap
      path; the driver built before admission; an environment read added
      to the launcher).
- [ ] The report pastes the libraries the last command of the validation
      block prints, and the wall time and peak memory of each archive
      build.
- [ ] The `unsafe` blocks the step touches are listed with the invariant
      each relies on.
- [ ] The validation commands exit 0 on Windows, and on Linux or macOS
      with the reason line.
