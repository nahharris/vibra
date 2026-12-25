# M2 step 09 · Memory events

[Step 09](../steps/09.md) covers [activations and memory](../../../../spec/06-runtime.md#activations-and-memory)
and [entry outcome](../../../../spec/06-runtime.md#entry-outcome) under C6.1.
Windows x86_64-pc-windows-msvc, rustc 1.96.1, dev system and harness
archives, generated code in fresh linked processes. Base `1207f5497`.

## Observations

The tests in `crates/vibra-build/tests/it/memory.rs` use quota one and
unbounded for every harness input. At each limit the two target documents
must agree. The harness reports `@command.operationalFailure` with no trap
or application code. The accompanying diagnostic identifies
`@runtime.memoryExhausted`. The target document has no separate diagnostic
field. Both launchers must give `RuntimeEnding::MemoryExhausted.status()`.

- `a_recursion_with_no_base_case_is_the_host_event_natively` keeps an
  addition pending at every call. It exhausts 65,536 and 4,194,304 bytes.
  A returned error would propagate through `try` to the entry's `let … else`
  and return seven. Neither that return nor a success is accepted.
  The system archive runs once with no arguments, unbounded quota and
  `SYSTEM_MEMORY_LIMIT` (256 MiB). A preliminary run of the same recursion
  took 1.515 seconds with 284,401,664 bytes peak process working set
  (Windows PeakWorkingSet64 sampled every 25 ms). This includes process
  overhead. Neither figure is a pass threshold.
- `finite_recursion_recovers_with_more_memory_natively` uses one executable
  with a base case and 1,000 additions. At each quota only the byte limit
  changes. The small run exhausts and the large one returns zero only if
  the computed answer is 1,000. Neither test pins a failing allocation.
- `an_allocating_loop_keeps_live_and_peak_storage_constant_natively`
  constructs a pair as a list and checks its length on each tail step.
  Under 65,536 bytes the 10,000 and 100,000 runs agree on live and peak
  live bytes. The peak exceeds the final live size. The shared root reader
  checks the answer, retained storage and counters across quotas.

## Distinct endings

- Tool limit — `reduction_limits_are_observed_at_both_quotas` exercises
  the project reduction cases. The CLI test
  `a_reached_reduction_limit_is_unknown` checks `@tool.limitExceeded`,
  unknown status and incomplete evaluation (inspected, not rerun).
- Deadline — `a_hanging_child_is_killed_at_its_deadline_and_the_next_runs`
  checks a killed child and a healthy successor.
- Trap — `a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin`
  checks the defect status and source origin on linked code.

## Accounting and verification

The step moved the Windows `memoryHostEvent` cell alone. Windows gaps fell
from three to two of 411. The Linux cell moved after step 02, once the three
`memory::` tests had passed on `ubuntu-latest` in the
[test job](https://github.com/nahharris/vibra/actions/runs/51779482288/job/160075334029)
of #462. macOS keeps its 411 gaps. All 527 parity
rows remain matched on Windows and the stepper and pending on both other
hosts. Existing case `V2-RUNTIME-memory-exhausted` is unchanged. No runtime,
language, schema, manual or diagnostic change.

Focused Windows commands (exit zero) follow. Full suites, corpus and
other hosts are reserved for PR CI.

~~~powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-build --all-features --test it -- memory:: a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin atk_native_exit_status_linked
cargo test --locked --offline -p vibra-conformance --all-features --target-dir target/step01 --test it -- coverage::gaps::the_owner_moves_to_m2_with_the_windows_cell coverage::gaps::every_gap_has_an_owner coverage::gaps::atk_native_gaps_complete_and_true item_13 every_test_of_the_remainder_list_is_a_row_or_has_a_home parity_agrees_with_the_gaps reduction_limits_are_observed_at_both_quotas a_hanging_child_is_killed_at_its_deadline_and_the_next_runs
cargo clippy --locked --offline -p vibra-build -p vibra-conformance --all-targets --all-features --target-dir target/lint -- -D warnings
cargo fmt --all --check
git diff --check
~~~

## Results on the other platforms

The macOS cell moved with step 03: the three `memory::` tests passed in the
[run of step 03](03-macos-process.md#measurement).
