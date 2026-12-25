# Step 03. macOS process

[Guide](../steps/03.md) · [Native execution](../../../../spec/06-runtime.md) ·
[Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution)

## Measurement

[Run 51788510323](https://github.com/nahharris/vibra/actions/runs/51788510323) of
`55c657308` on `macos-latest`, arm64, by a temporary workflow of one job, removed
since. The commit holds steps 02, 05 to 10, 14, 16 and 17. The macOS cells were
pending in it. Before the corpus and the conformance suite the job marked those of
every row Windows supports, 527 of parity and 410 of the gaps, in its own copy, so
that a case that disagreed would fail by name.

| Check on macOS | Result |
| --- | --- |
| Corpus | 1929 passed, 0 failed, 0 unavailable. Native: 527 matched, 0 pending, 0 failed |
| `vibra-conformance`, with the inventories | 347 passed, 0 failed, 1 ignored |
| `yield_everywhere` | native: 527 compared, 472 yielded at quota one, 0 refused, 0 differ |
| `vibra-build`, unit and `it` suites | 7 and 122 passed, 0 failed |
| `vibra-codegen`, `it` suite | 49 passed |
| `vibra-nexus-bridge`, `it` suite | 134 passed |
| `vibra-host` | 380 passed |
| `vibra-fs-scope`, `it` suite | 101 passed, 1 ignored |

The two ignored tests are ignored on every platform: a bound on times that is run
alone, and the child of `no_handle_kept`, which its parent runs. A test for another
target printed NOT RUN, 16 of those of `linked` and `smoke` in all. The suites of
the file scope and the host printed NOT RUN for what the machine lacks: junctions,
short names, a remote volume, a second device, a case-sensitive directory, a mount
identifier, and a name that is not UTF-8.

[Run 51778408212](https://github.com/nahharris/vibra/actions/runs/51778408212) of
`91b351d8e`, before steps 05 to 10, 16 and 17 were merged, had agreed on the same
527 cases. It found the two defects below.

## Tools

| Part | Resolved on the runner |
| --- | --- |
| System | macOS 26.7.3 (25G342), Apple M1 (Virtual) |
| Driver | `/usr/bin/clang`, Apple clang 21.0.0 (clang-2100.1.1.101), machine `arm64-apple-darwin25.6.0` |
| Linker | `ld-1267`, the first line of `ld -v`, on standard error |
| SDK | macOS 26.5 (25F70) of Xcode 26.6, by `xcrun --sdk macosx --show-sdk-path` |
| `native-static-libs` of both archives | `-liconv -lSystem -lc -lm` |

The link needs no variable of the environment. The profile gives it `TMPDIR`
alone, the work directory. A build with the command line tools selected in place
of Xcode, and their own SDK, links too.

## The executable

- Mach-O for arm64, with minimum system 11.0 and SDK 26.5. It loads
  `libiconv.2.dylib` and `libSystem.B.dylib`.
- Minimum system 11.0 is what `rustc` builds the archive for. Without
  `-mmacosx-version-min` the linker writes the version of the machine that links,
  26.0 here, and the executable would not start on an older system.
- The object states minimum system 0 and SDK 0 in `LC_BUILD_VERSION`. The linker
  says nothing of it, so the object did not change.
- The same link twice, to one path, gives identical bytes.
- 8.1 MB in the dev profile. With `-dead_strip`, which the profile does not give,
  2.4 MB, and it still ran.

## Signature

The linker signs the file ad hoc (`flags=0x20002(adhoc,linker-signed)`), and
`codesign --verify` accepts it. After one changed byte `codesign --verify` refuses
the file.

The guide says the system kills a changed file. This runner did not: a file with
one byte changed ran, and one whose `hello` was changed to `jello` printed `jello`
and exited 0 without a new signature. One hosted virtual machine says nothing of
another Mac, so the rule stays: sign an edited file again. No test edits a linked
file.

## Two defects

**A library named twice.** The first run linked with `-lSystem` from the list of
`rustc`. Apple's driver adds the same option to every link, and the linker warned:
`ignoring duplicate libraries: '-lSystem'`. The profile now names the list without
it. `the_build_links::macos_arm64` holds the output of the link to nothing at all.

**An absent SDK named as an absent driver.** With the SDK hidden, `/usr/bin/clang`
fails at `-dumpmachine` before it does anything, so the build answered
`@tool.missingLinkTool`. Its answer says what is missing, and `Sysroot::absent`
holds the words. Measured on the runner, with nothing left at the output path:

| Hidden | `/usr/bin/clang -dumpmachine` | Build |
| --- | --- | --- |
| The SDK | `unable to locate a suitable SDK for the system` | `@tool.missingSdk` |
| Xcode and the command line tools | `No developer tools were found, requesting install` | `@tool.missingLinkTool` |
| Nothing, afterwards | answers | links |

The words are those of this version of the tools. Under other words the build
would answer `@tool.missingLinkTool` and quote them.

## Closed pipe

A program started with the default disposition of `SIGPIPE`, and one that inherits
it ignored, get the typed error (`smoke_macos_closed_pipe`, whose control shows
that a shell started the first way is ended by the signal).

## Cells

No case disagrees. The 527 parity cells of macOS are `matched` and 410 gap cells
are `supported`, among them `nonTailRecursion`, `memoryHostEvent` and
`the_output_path_may_contain_spaces_and_non_ascii`. Those 410 rows are supported on
the three platforms and have no owner. One row is a gap: `command` `build`, of
v0.0.3-m3.

## Acceptance

These tests of `crates/vibra-build/tests/it` passed on macOS in the run above.

| Obligation | Test |
| --- | --- |
| The link-driver tests | `linked::the_build_links::macos_arm64`, `linked::the_first_executable_exits_with_the_programs_code::macos_arm64`, `linked::a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin::macos_arm64` |
| The M4 fixture at both quotas | `V2-RUNTIME-slice-reads-twice`, in the corpus and `yield_everywhere` |
| An archive for x86-64 | `profile::a_part_of_another_profile_is_refused_before_the_link` |
| An absent SDK, an absent driver | `profile::scripts::an_absent_sdk_is_no_absent_driver`, `a_driver_that_fails_for_want_of_an_sdk_is_no_absent_driver`, `a_driver_of_macos_without_its_tools_is_an_absent_driver`, and the table above |
| A failing link, then a clean one | `profile::a_refused_link_is_followed_by_a_clean_one` |
| Path escape denied | `profile::a_link_out_of_the_granted_directory_is_denied`, `authority::smoke_host_directory_link` |

## Tests of other steps

Those that printed NOT RUN for want of a target passed on macOS in the same run.

| Step | Tests |
| --- | --- |
| [05](05-process-io.md) | the five `smoke::smoke_macos_*` |
| [06](06-directory-authority.md) | the six `authority::smoke_host_directory_*` |
| [07](07-startup-broker.md) | the nine of `authority_startup`, the closed-stream test among them, and `an_open_never_takes_the_number_of_a_closed_stream` of `vibra-fs-scope` |
| [08](08-activation-bounds.md) | the three of `depth` |
| [09](09-memory-events.md) | the three of `memory` |
| [10](10-yield-and-work.md) | `differential::yield_everywhere` and `differential::submission` |
