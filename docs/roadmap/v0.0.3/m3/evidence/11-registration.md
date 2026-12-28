# M3 release audit registration

Record the step 11 freeze commit and tree before the sweep. Preserve
the exact test and package sources, including the workflow and scripts.
Record GitHub's tested merge tree and compare it with the frozen tree.
A content change requires another sweep of affected checks.

## What counts

Use the hosted Windows x64, Linux x86-64 and macOS arm64 jobs and the two
fresh Windows VMs. Capture the job, attempt, image, tool versions, checkout
and hashes of each CLI, system archive, harness archive and package.
Fetch locked dependencies first. Keep Cargo offline and the conformance
cache disabled throughout. A cached compilation does not substitute for a
test. A cancellation before any steps is unmeasured. Repeat that job on
the same head and record both attempts.

Count the unfiltered Rust summaries of the workspace with all targets and
features. On Linux and Windows combine the main host suite and the
separate CLI, workspace, types and conformance jobs. On Linux count the
schema crate only in the main job. On macOS count the single workspace
command. Keep doctests, the unoptimized stack budget, focused selections
and release-mode probes separate. Require every test binary to report
a result. Record all ignored tests and inspect every line containing
`NOT RUN`, including the form with the case name before the colon.
A passing Rust summary can include an unmeasured branch.

Start from the [M2 omissions](../../m2/evidence/13-registration.md#not-run).
The two retirement checks also need a case alias. Record whether the
filesystem permitted a substitution of the held executable, coordination
file and output root separately. Require positive measurements on a host
that permits each substitution. No case of the corpus, test of the host's
own target or installed profile check can be omitted.

For each host require the complete corpus once with the development
archives, then independently with the release package and optimized
harness. Require all 1,940 cases, including 11 public builds, and all 527
executions on each of interpreter, reference stepper and linked process.
Require both unbounded and single-unit quotas on the latter two, matching
each expectation. Record counts of yields. Identify every changed case
or count before accepting any departure. Require zero pending, failed,
unexpectedly unknown or unavailable results. An expected memory event
must include all the information its operation requires.

## Checks to locate in the job logs

| Subject | Independent controls |
| --- | --- |
| Descriptor and launcher | `admission::the_previous_abi_is_refused_before_any_code_runs`, `admission::a_recipe_the_broker_cannot_decode_is_refused_before_any_driver`, `admission::constants_symbols_and_origins_are_validated` and the real altered object in the [identity trial](03-identity.md) |
| Closed bridge | `hygiene::the_routine_table_is_the_set_of_exported_symbols`, `hygiene::every_bridge_unsafe_site_has_an_audit_row`, `hygiene::the_bridge_holds_no_authority`, `misuse::a_misused_host_transfer_is_a_defect_that_reaches_no_driver`. Repeat misuse in release mode with and without harness support. |
| Runtime limits | `depth::non_tail_recursion_a_hundred_thousand_deep_completes_natively`, `memory::a_recursion_with_no_base_case_is_the_host_event_natively` and `memory::finite_recursion_recovers_with_more_memory_natively` |
| Drivers | `broker::atk_forged_token`, `broker::atk_stale_derived_grant`, `authority_startup::an_unknown_outcome_is_submitted_once_at_both_quotas`, `driver::adapter::controlled_refusals_and_repairs` and the [Linux fallback trial](11-streams.md) |
| Errors and exits | `exit_codes::atk_native_exit_status_table`, the host variant of `a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin`, the [four standalone process outcomes](07-runtime.md#process-expectations) |
| Publication and schemas | [Recovery and retirement](13-publication.md), malformed archive pins and selection records, foreign manifest beside a relocated program, complete CLI schema tests and actual installed JSON help |
| Capability and parity | `coverage::gaps::atk_native_gaps_complete_and_true`, `coverage::gaps::parity_agrees_with_the_gaps`, exact profiles per execution, no interpreter command selecting the build driver |

Require the two raw output comparisons, relocated launches, refusal and
repair with the installed release tools on every host. Preserve the
complete Mach-O signature. Compare package versions, prerequisite lists,
release names, toolchain records, license and installed help. Repeat the
[installation trial](07-package.md) on a fresh Windows VM, then check
the standalone digest on the second VM. Check that v0.0.1 evidence
is unchanged against the base of M3.

Record the [M2 assumptions](../../m2/exit.md#open-and-trusted) one by
one. Keep measured behavior, controlled inputs and trust in the host
separate. A deployment minimum in a binary cannot extend the list of
tested operating systems. Run no publishing or tag operation.
