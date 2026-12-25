# Step 02. Linux process

[Guide](../steps/02.md) · [Native execution](../../../../spec/06-runtime.md) ·
[Differential execution](../../../../spec/07-diagnostics-and-conformance.md#differential-execution)

## Measurement

[Run 51772856035](https://github.com/nahharris/vibra/actions/runs/51772856035) of
`4a732bc77` on `ubuntu-latest`, x86-64. The Linux cells were still pending in that
commit, so the checks reported each cell that native code made stale.

| Check on Linux | Result |
| --- | --- |
| Parity, `every_host_cell_says_what_native_code_did` | 527 of 527 cases agree, unbounded and at quota one. None refused, none different |
| Gaps, `atk_native_gaps_complete_and_true` | 407 of 411 rows are supported, the rows Windows supports |
| `vibra-conformance` suite | 341 passed, 3 failed, 1 ignored. The 3 failed on the pending cells alone |
| Conformance corpus job | 1929 passed, 0 failed. Its native line counted 527 pending cells, so it is no evidence of agreement |
| `vibra-build` `it` suite | 70 passed, 2 failed |

The third inventory test that failed is `the_cells_are_true_where_the_stepper_is_asked`.
It names the same 407 rows.

The two `vibra-build` failures were `a_refused_descriptor_starts_nothing` and
`atk_native_exit_status_linked`. Both came from `read` in
`crates/vibra-build/tests/it/image.rs`, which read COFF objects alone. It now
reads every format through the `object` crate, and
`the_version_of_an_object_is_edited_in_every_format` holds it for each target on
every host. That job stopped at this binary, so the suites after it did not run
on Linux in this run.

[Run 51772856034](https://github.com/nahharris/vibra/actions/runs/51772856034/job/160054137595)
is a second job on the same commit, which first marked the 527 parity cells
`matched` and the 407 gap cells `supported` in its copy:

| Check | Result |
| --- | --- |
| Corpus | 1929 passed. Native: 527 matched, 0 pending, 0 unavailable, 0 failed |
| `atk_native_gaps_complete_and_true`, `every_host_cell_says_what_native_code_did` | passed |
| `vibra-build` and `vibra-codegen` | the same 2 failures, every other test passed |

## Tools

| Part | Resolved on the runner |
| --- | --- |
| Image | `ubuntu-26.04`, version 20261214.36.1 |
| Driver | `/usr/bin/cc`, `cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0`, machine `x86_64-linux-gnu` |
| Linker | `GNU ld (GNU Binutils for Ubuntu) 2.46`, the first line of `cc -Wl,--version` on standard output |
| C library | glibc 2.43 |
| `native-static-libs` of both archives | `-lgcc_s -lutil -lrt -lpthread -lm -ldl -lc`, the list of the profile |

A built executable is a position-independent ELF file for x86-64. It loads
`libgcc_s.so.1` and `libc.so.6`.

## Closed pipe

A program that writes to a closed standard output pipe got the typed error and
returned its own status, 7, in this run. That says nothing of an ordinary shell:
the runner starts its steps with `SIGPIPE` ignored, and the program inherited it.
Under the default disposition the signal ended the same runtime.
[Step 05](05-process-io.md#closed-pipe) measured both and repaired it.

## Cells

No case disagrees. The 527 parity cells of Linux are `matched`, and 407 gap cells
are `supported`. Their owner stays v0.0.3-m2, which owes macOS. Four rows stay a
gap on Windows and Linux:

| Row | Owner |
| --- | --- |
| `coverage` `nonTailRecursion` | v0.0.3-m2 |
| `coverage` `memoryHostEvent` | v0.0.3-m2 |
| `suite` `the_output_path_may_contain_spaces_and_non_ascii` | v0.0.3-m2 |
| `command` `build` | v0.0.3-m3 |

## Acceptance

These tests of `crates/vibra-build/tests/it` passed on Linux in the run above.

| Obligation | Test |
| --- | --- |
| Native link | `linked::the_first_executable_exits_with_the_programs_code`, `executable::the_cases_exit_as_their_expectations_say` |
| Wrong archive, object or tools | `profile::a_part_of_another_profile_is_refused_before_the_link` |
| Missing driver | `profile::a_missing_driver_names_every_place_that_was_searched` |
| Path escape denied | `profile::a_link_out_of_the_granted_directory_is_denied` |
| Clean retry | `profile::a_refused_link_is_followed_by_a_clean_one` |
