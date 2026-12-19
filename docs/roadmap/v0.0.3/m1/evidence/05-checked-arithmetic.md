# 05 Checked arithmetic (X3-10)

Registration at base 6f8c4231. Chapter 06 Integer operations and Canonical
value encoding govern the 60 checked integer rows and the two obsolete
division trap suites in step 05. Preserve plain saturation. Unknown rows
remain refused before emission and unsigned negation has no rule.

Run every registry vector through the context and check the nested tags,
allocation rollback and retry. V2-RUNTIME-checked and single-result roots
under V2-RUNTIME-checked-* must return accepted with the specified value
at both quotas. Witness divisionByZero, overflow, invalidShift, signed
minimum remainder zero and negative remainder. A separate injected defect
retains its origin.

## Final merged verification

[Commands and exits](runs/05/merged/summary.txt) · [Logs](runs/05/merged/)

Commit `2a567855` merges step 13 and the interpret entry cases through
`03d31608`. Commit `0a711f44` also includes the step 75 planning changes
through `fb86bf77`. Only roadmap prose changed between the two runs.
The archive identities below were unchanged. ABI 11 is the successor to
the integration branch's ABI 10. The frame version is unchanged.

All final gates exited zero. The workspace passed 3,845 tests across 46
targets with zero failures and six ignored. Build passed 48, differential
42, coverage 28, boundary 46 and the focused selection three. Formatting,
Windows and Linux Clippy and documentation passed. The boundary and
focused commands initially met a Windows lock on the running corpus
executable and passed after it exited. The logs retain both attempts.

The corpus passed 1,805 cases with zero failed, unknown or unavailable.
The interpreter matched 409. The stepper and Windows each matched 156,
with 253 unavailable, zero pending comparisons and zero failed. Relative
to the merged base, parity grows from 398 to 409 rows. Each measured
column moves from 143 to 156 matched and 255 to 253 pending. Gap rows
move from 467 to 465 and M1 obligations from 263 to 201. All previously
matched cells remain matched. Linux and macOS execution remain with M2.

## First sweep before integration

### Implementation and scope

At `6809f225` on `6f8c4231`, the execution IR checks the operand count
and classes, including a U32 shift count for 64-bit operands. Generated
code and the stepper share Nexus. ABI 11 appends rows 64–123, from
`i8.addChecked` through `u64.shiftRightChecked`. No frame layout,
diagnostic, compiler registry signature or persistent format changed.

The checked path widens to i128 and tests the declared range before
encoding. A product outside i128 is overflow too. A zero divisor is tested
first. The signed minimum divided by −1 overflows its type, but the
remainder is zero. A shift at or beyond the width is invalid even for zero.
The runtime builds a one-field Result with an integer or a fieldless error
variant. The store takes ownership of the inner allocation on insertion.

### Evidence

- `every_vector_of_every_integer_row_matches_through_the_context` checks
  registry samples, result tags, field counts, payloads and reclamation.
  `checked_arithmetic_at_each_width` checks extrema and signed rounding.
  `checked_arithmetic_releases_a_partial_result_before_retry` runs out of
  memory between allocations, checks live bytes and retries in the same frame.
- `checked_arithmetic_returns_typed_results_on_every_executor` checks the
  [original tuple](../../../../../conformance/cases/RUNTIME/V2-RUNTIME-checked)
  and all eleven new roots with prefix `V2-RUNTIME-checked-`. The suffixes
  are `div-min`, `div-zero`, `neg`, `product`, `rem-min`, `rem-negative`,
  `rem-zero`, `shift-floor`, `shift-overflow`, `shift-width` and `zero-all`.
  The last checks both zero-divisor operations at every width. The expected
  VIBON uses the library seeds from the existing fixture and chapter 06
  values. The interpreter checks the same documents as the stepper and
  Windows at quotas one and unbounded.
- `the_checker_rejects_what_an_integer_type_has_no_operation_for` checks
  unsigned negation. `atk_native_trap_origin` checks a malformed host reply
  at the await span separately. Unimplemented rows still fail by symbol
  before emission in the code generator's totality suite.
- The parity inventory grows from 395 to 406 cases. Stepper and Windows
  each go from 138 to 151 matched and 257 to 255 pending. Linux and macOS
  remain pending for M2. The gap inventory goes from 467 to 465 rows,
  with 264 to 202 M1 obligations. Sixty intrinsic rows now have Windows
  support and two obsolete trap suites have successors in `HOMES`.

### Verification

[Commands and exit codes](runs/05/summary.txt) and [raw logs](runs/05/)
use `RUSTFLAGS` and `RUSTDOCFLAGS` set to `-D warnings`. Rust 1.96.1
(31fca3adb), Cargo 1.96.1 (356927216), x86_64-pc-windows-msvc.
Linux is lint-only. Archive SHA-256 values for this run follow.

- System `E10D4AF38E5C9CC9B233B53074690CE6591A6DEF54529E4B01DFE62F3C58C233`
- Harness `765F55A94ADBEE5DF8DC9E11531DBC7E7E95D231C617E6AD3CD5B0D723B29F66`

The first differential sweep at `6809f225` found one stale pending row.
[The countdown](../../../../../conformance/cases/PROJECT/V2-PROJECT-test-reductions-within)
uses `U64.subChecked` and stops on underflow. Both executors matched it.
At `474d3302` the inventory includes this measurement and the differential
and coverage reruns passed. The first workspace run found five obsolete
ABI and row-count expectations in bridge tests. Commit `599853b7` updates
only these fixtures. A retry overlapped the running corpus executable,
which Windows would not replace. The next run waited for its exit.
The failed attempts are retained as `4-before-countdown`,
`6-before-abi-fixtures` and `6-lock` in the logs.

The corpus passed all 1,802 cases with zero failed, unknown or unavailable.
The interpreter matched 406 executable cases. The stepper and Windows
each matched 151 with 255 unavailable, zero pending comparisons and zero
failures. Native workspaceRun diagnostics retain the runner's documented
comparison exclusion. Neither Linux nor macOS execution was measured.

Workspace at 599853b7 passed 3,828 tests in 46 targets, with six ignored and zero failures.
