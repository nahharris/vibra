# Build driver and host assumptions

The third audit of [step 18](steps/18.md), after the
[bridge](../m1/bridge-audit.md), the [verifier](../m1/verifier-audit.md) and the
[filesystem](filesystem-audit.md). It covers what
[vibra-build](../../../../crates/vibra-build/src) trusts, and in one table what the
three targets trust of their hosts. `vibra-build` has no `unsafe`.

## Where the driver reads the machine

`system.rs` is the one module that reads a variable, starts a process or touches
a file (`the_build_driver_reads_the_machine_in_one_module`). Every program is
started by an absolute path, without a shell, without standard input, and with
the environment cleared to the variables below (`run`).

| | Windows | Linux | macOS |
| --- | --- | --- | --- |
| Variables read | `ProgramFiles(x86)`, `SystemRoot`, `ProgramData` | none | none |
| Programs asked | `vswhere.exe` under the program directory, `reg.exe` under the system directory | the driver, its `ld`, `/usr/bin/getconf` | `/usr/bin/clang`, `/usr/bin/xcrun` |
| Their variables | `SystemRoot`, `ProgramData` | `PATH=/usr/bin:/bin`, `LC_ALL=C` | none |
| Linker started | `link.exe` of the toolset found | the first of `/usr/bin/cc`, `gcc`, `clang` | `/usr/bin/clang` |
| Its variables | `TMP`, the work directory | the two above and `TMPDIR`, the work directory | `TMPDIR`, the work directory |
| Files given to it | the object, the archive, and the libraries of three `/LIBPATH` directories | the object, the archive, and what the driver finds by itself | the object, the archive, and the SDK of `-isysroot` |

`Sources::from_machine`, `CcSources::from_machine`, `link_environment` and
`cc_environment` hold these facts. The tests are
`the_linker_environment_is_the_temporary_directory_only`,
`the_environment_of_the_driver_is_fixed`,
`the_first_driver_is_used_and_asked_in_the_fixed_environment`,
`the_linker_is_found_without_path`, and the literal commands
`the_link_command_is_the_recorded_literal_list`,
`the_link_command_of_linux_is_a_literal_list` and
`the_link_command_of_macos_is_a_literal_list`.

## What is checked before the linker starts

| Check | Function | Test |
| --- | --- | --- |
| the target is the host's | `require_host` | `a_triple_that_is_not_built_is_an_unsupported_target` |
| a pinned version is the one found | `LinkTools::select` | the driver cases of [12](evidence/12-driver-diagnostics.md) |
| the driver is for the machine | `CcToolchain::discover` | `a_driver_for_another_machine_is_refused`, `the_machine_of_a_driver_is_that_of_the_target_or_refused` |
| the driver and its linker answer | `CcToolchain::discover` | `a_driver_that_fails_or_answers_nothing_is_named_with_its_output` |
| the libraries and start files are there and can be opened | `Toolchain::discover`, `CcToolchain::discover` | `missing_libraries_follow_linker_discovery`, `a_link_input_that_is_absent_is_named` |
| the SDK is there | `missing_sysroot` | `an_absent_sdk_is_no_absent_driver` |
| the object, the tools and the archive are of the target, and the archive is of the profile | `write_and_link`, `Contents::mismatch` | `a_part_of_another_profile_is_refused_before_the_link`, `an_archive_is_known_by_its_first_object_and_its_symbols` |
| no earlier output is left | `link_object` | `file_failure_removing_the_previous_executable` |

What the checks do not see:

- The architecture of an archive is that of its first known object. The rest is
  left to the linker, which refuses or warns.
- A file that is no archive passes to the linker
  (`what_is_no_archive_or_holds_no_object_is_not_known`), whose refusal is
  `@tool.linkFailed`.
- No content is compared with a digest: neither the driver, nor the linker, nor a
  library, nor our own archive. A file replaced between its check and its use is
  used.

## Assumptions

Tested means that a test of this repository would fail on that target if the
assumption were false. Everything else is trusted, for the reason given.

| Assumption | Target | State | Test, or why it is trusted |
| --- | --- | --- | --- |
| The variables that name the system's own directories are true | Windows | trusted | the caller's environment chooses `vswhere.exe` and `reg.exe`. A caller who can set it can run a program already |
| `/usr/bin` holds the system's tools | Linux, macOS | trusted | only an administrator writes there. `/usr/bin/cc` may be a link that the administrator set |
| The tool linked with does what it says | all | trusted | the versions are recorded and can be pinned, the contents are not checked |
| The selected developer directory is the intended one | macOS | trusted | `DEVELOPER_DIR` is not passed, so the setting of the machine decides |
| `clang` without an SDK says `unable to locate a suitable SDK` (`Sysroot::absent`) | macOS | tested as data, trusted as wording | `a_driver_that_fails_for_want_of_an_sdk_is_no_absent_driver` runs a script with the words of Xcode 26.6, measured once on the runner. Under other words the build is refused still, as `@tool.missingLinkTool`, with the words quoted. An unaccepted licence was not tried |
| The linker signs the executable ad hoc | macOS | tested by hand | `codesign --verify` accepted the file on the runner ([03](evidence/03-macos-process.md#signature)). Every linked test runs its file, but no test reads the signature |
| An edited executable does not start | macOS | not relied on | false on the hosted runner: a file with a changed byte ran. The signature is no protection of ours, and nothing in the runtime rests on it |
| The executable starts on macOS 11.0 | macOS | trusted | the option states it. Only macOS 26 has run one |
| The start code of Rust's standard library is not needed | all | tested in part | [the bridge audit](../m1/bridge-audit.md#the-start-on-posix) names each thing it would do |
| `std::env::args_os` works without it | all | tested | `smoke_windows_arguments`, `smoke_linux_arguments`, `smoke_macos_arguments` |
| A write to a closed pipe is an error | all | tested | `smoke_windows_closed_pipe`, `smoke_linux_closed_pipe`, `smoke_macos_closed_pipe`. On POSIX a control sees the signal |
| An overflow of the main thread's stack ends the process | all | trusted | no handler of ours reports it. The depth of a program is on the heap (`non_tail_recursion_a_hundred_thousand_deep_completes_natively`) |
| A second thread sees what was written before its start, and its end is seen after the join | all | trusted | the standard library promises it. Only the `stack` control of the harness starts one |
| A closed standard stream stays absent | Linux, macOS | tested, but for [the random source](#the-random-source) | `a_stream_the_process_lacks_is_refused_after_a_directory_is_held`, `an_open_never_takes_the_number_of_a_closed_stream`. The first prints `NOT RUN` on Windows |
| The monotonic clock does not go back | all | tested in part | `monotonic_clock_process` reads it in a row. The driver takes the greater of two readings, so a host that went back would stand still |
| The wall clock is right | all | trusted | nothing to compare it with |
| The random source is unpredictable | all | trusted | a test sees that bytes differ, not that they are random |
| Faults of the real clock, of entropy and of any single read or write are answered as the contract says | all | trusted | no test can cause them. The table that both drivers follow is tested with scripted answers: `driver_vectors`, `each_adapter_error_has_its_case`, `atk_counter_refund_unknown` ([16](evidence/16-driver-vectors.md)). Of the real faults, closed pipes, missing files and refused opens are caused |
| The structures and signatures of `libc` and `windows-sys` are the system's | all | trusted | each call is made by a test, which a wrong size would mostly fail |
| A volume that is remote, or mounted below a root, is refused | all | tested where the machine has one | `atk_posix_mount_crossing_refused`, `atk_posix_remote_volume_refused`, `a_root_on_a_remote_volume_is_unsupported` print `NOT RUN` otherwise. The seam drives the branches on POSIX |
| A flushed file and a renamed entry survive a power loss | all | trusted | the order of the calls is tested (`atk_posix_durability_calls`). Windows documents no flush of a directory, and the journal of NTFS is assumed |
| A rename that replaces nothing decides and acts as one | Windows, macOS | trusted | the result is tested (`atk_publish_rename_no_replace`), a race is not. The documentation is silent |
| A lock ends when its last descriptor closes | macOS | tested | `atk_posix_lock_dies_with_process`. Apple's page does not say it |

## The random source

**Trusted, with an open gap on Linux.** `getrandom` answers without a descriptor
on Windows and on macOS, and on Linux through the system call of that name. Only
when that call is missing or refused (`ENOSYS`, `EPERM`), as under a strict
seccomp filter, version 0.3.4 of the crate opens `/dev/random` for a moment and
then `/dev/urandom` for the rest of the process. It takes the lowest free number.

In a process started without a standard stream, that number is the stream's. Then:

- a later acquisition of that stream's leaf succeeds, where
  [the startup order](../../../spec/04-programs-and-packages.md) has it refused;
- a read of standard input gives random bytes;
- a write to standard output or error fails with the typed `other`.

No bytes of the program go anywhere else, because the file is open for reading
only. Memory safety is not involved. Two rare conditions must meet: a closed
stream, and a refused system call. Neither the fallback nor the filter can be
forced in a test without a build flag of the crate or a filter of our own, and
`vibra-host` forbids `unsafe`, so this step repairs nothing. The repair would be a
function of `vibra-fs-scope` that keeps the closed numbers taken while the source
opens, with a test under a seccomp filter on the Linux runner.

## Findings

- **Repaired.** `link_object` dropped the error of a failed removal after a failed
  link, so an output could remain and nobody was told. The one error of the build
  now says that the output remains and why:
  `an_output_that_cannot_be_removed_is_named_in_the_one_error`.
- **Open, for the step of M3 that gives the build a command.** `cc_command` begins
  a relative path with `./`, so that no path reads as an option or as a file of
  options. `link_command` does not: `link.exe` would read a relative work
  directory such as `@work` as a file of options, and the link would fail. No
  command passes a caller's path yet, and the tests pass absolute ones. The
  repair is to make the paths absolute where the command reads them.
- **Open, trusted.** The random source, above.
