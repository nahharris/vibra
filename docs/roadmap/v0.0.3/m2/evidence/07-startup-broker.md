# Step 07. Startup and broker

[Guide](../steps/07.md) ·
[Entry outcome](../../../../spec/06-runtime.md#entry-outcome) ·
[Host calls](../../../../spec/06-runtime.md#host-calls) ·
[Startup order](../../../../spec/04-programs-and-packages.md#startup-order)

## The control `driver`

The harness takes one more named control ([step 08](08-activation-bounds.md#harness-controls)
has the rules of all of them). It puts `ControlledDriver`, in
`crates/vibra-nexus-bridge/src/harness.rs`, over the driver of the world.

| Value | The driver |
| --- | --- |
| `observed` | writes down what reaches it |
| `wrongReply:<operation>:<n>` | and answers that call with a value of another type |
| `outcomeUnknown:<operation>:<n>` | and answers that call with `outcomeUnknown` |

`<operation>` is a wire symbol and `<n>` counts, from one, the calls of it that
reach the driver, those of startup included. The world performs the action
before the fault replaces the reply, so a second submission would show in the
output and in the count. The log is the last line of standard error:
`driver: [acquire @host.io.stdout 1, call io.stdoutText 1, release 1]`, each
entry with the number of its resource. A value that spells none of the three is
a failure of the harness, as is the control on an object that holds a root: such
an object has no world of its own. No specification or schema changes.

## Tests

In `crates/vibra-build/tests/it/authority_startup.rs`, on linked processes. Each
harness run is made at both quotas, with the same document, status, diagnostic
and driver log.

| Obligation | Test |
| --- | --- |
| System archive, each row of `PROVIDERS` held while a later required directory is refused: status of a failed startup, one line, no output. With every leaf acquired the same executable writes `entered` | `a_refused_required_grant_enters_nothing_*` (three) |
| A refused directory: required stops, optional is `Option.none()` | the same |
| A closed standard stream: the same two outcomes, with a directory already held | `a_stream_the_process_lacks_is_refused_after_a_directory_is_held` |
| Real clocks and random, by properties | `the_real_clocks_and_random_keep_their_properties` |
| An unknown outcome is submitted once | `an_unknown_outcome_is_submitted_once_at_both_quotas` |
| A wrong reply is the defect trap at its `await`, with the earlier event kept | `a_reply_of_the_wrong_kind_is_the_defect_trap_at_its_await` |
| A failed optional leaf and a refused required one, after three acquisitions: `released` in the document, and the reverse order in the driver's log. Both archives | `an_acquisition_that_fails_releases_the_others_in_reverse` |
| Both faults at a startup read | `a_fault_at_a_startup_read_enters_nothing` |
| The system archive ignores the control and does not hold it | `atk_native_system_ignores_environment` |
| Malformed, unknown and repeated values, before any step | `the_harnesss_own_failure_is_no_ending_of_a_program`, `no_argument_and_no_input_names_a_root` |

Red check: with a broker altered to call the driver twice, the unknown-outcome
and the wrong-reply tests failed. The alteration was removed.

The variables, the arguments, the clocks and random never refuse (04 "Startup
order"), and no input of a process makes the system unable to provide them. Their
rows are covered while held, not by a refusal of their own.

## A defect found by reading: a closed stream on Linux and macOS

`open` gives the lowest free descriptor. In a process started with standard
output closed, a directory leaf acquired first took number 1, and the stream's
leaf then duplicated the directory's descriptor and was acquired. 04 "Startup
order" says a stream is refused when "the process has no such stream". The root's
`open` in `crates/vibra-fs-scope/src/sys.rs` now moves such a descriptor above 2.
Windows has null handles and no such reuse.

The closed-stream test covers this order. It has **not run yet**: it needs a POSIX
shell, and Linux is measured by the CI of the pull request. The defect was not
reproduced before the fix.

## What was measured

Windows x86_64-pc-windows-msvc, both archives. On Windows the closed-stream test
prints NOT RUN: `std` cannot start a process without a standard stream. The host
test `stream_absent` covers the outcome there with a replaced driver input, not a
process. No inventory cell moved, on any platform.

## Results on the other platforms

The nine tests of `authority_startup` passed on Linux in the
[run of the standing branch](https://github.com/nahharris/vibra/actions/runs/51782324259) and on macOS in the
[run of step 03](03-macos-process.md#measurement), the closed stream included.
