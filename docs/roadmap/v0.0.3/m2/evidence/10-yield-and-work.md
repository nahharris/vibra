# M2 10 · Yield and work

Based on 91730329d0b0869991b548bdd33a139182809697. X3-21, chapter 07
Differential execution and chapter 06 Native execution and Scheduling. No
observable contract, inventory key, corpus case or expectation changes.

## What is counted

- `Stats::charged` holds the units given to `Context::add_charge`, without the
  unit each checkpoint costs, so it is the same at every quota. It exists under
  the feature `counters` of `vibra-nexus`, which the bridge's `harness` feature
  enables and the shipped archive does not.
- Each exported routine counts its calls under its own name, under `harness`
  alone. The position is found at compile time, and a name that is not in
  `ROUTINES` does not compile.
- The line of the harness is now `counters: yields N, charged N, peak frames N,
  tail transfers N, peak live N, live N; routines: [nexus_call N, ...];
  dispatches: [...]`. `routines` has those that were called, in the order of
  `ROUTINES`. `differential::counters` reads it into `Counted` and refuses a
  line with a part missing, repeated, out of place or zero.
- The frame of a harness root (`@rootFrame`) is unchanged. It has neither
  counter: a baseline that needs them reads a program built by `build_target`.

## What is compared

- `yield_everywhere` compares the two quotas of every inventory row with each
  other, through `compare_quotas`: result, trap and origin, events, status and
  dispatches. A run at one that passed a checkpoint must have yielded: one that
  held a second frame, made a tail transfer or dispatched. It asserts that each
  row was compared or refused at both quotas for one reason, and prints the
  numbers.
- One sweep for each executor observes every row at both quotas. It serves
  `yield_everywhere`, `the_whole_corpus_is_classified` and
  `every_host_cell_says_what_native_code_did`, so the corpus runs no more often
  than before.
- `a_departure_between_the_quotas_is_reported` makes four departures from the
  runs of `V2-RUNTIME-slice-reads-twice` on each executor: a quota ignored at
  one, yields at an unbounded one, a dropped last event and a second dispatch.
  Each is one failure with its case, executor, quota and path. The control has
  none.
- `a_long_primitive_charges_its_work` joins two lists of 100,000 elements that
  the source builds by doubling. By hand the program copies 387,500 elements
  before the join and 200,000 in it. Measured: 587,500 units, and 0 with empty
  lists, on the stepper and in the Windows process at both quotas. At a quota
  that lasts until the join the stepper yields once, after the step of the join.
- `the_system_archive_has_no_counter` looks for the two counting functions in
  both archives. The harness archive has both and the system archive neither.

## Verification

Windows x86_64-pc-windows-msvc, on the step's tree. Focused selections alone:
the suites, the corpus and the other platforms run in the CI of the pull
request. `yield_everywhere`, `the_whole_corpus_is_classified` and
`every_host_cell_says_what_native_code_did` sweep the inventory and were **not
run** locally.

~~~powershell
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline -p vibra-nexus-bridge --features harness --test it -- hygiene:: launch::
cargo test --locked --offline -p vibra-build --test it -- linked::the_system_archive_has_no_counter executable::native_tail_awaits
cargo clippy --locked --offline -p vibra-nexus -p vibra-nexus-bridge -p vibra-conformance -p vibra-build --all-targets --all-features -- -D warnings
$env:RUSTDOCFLAGS='-D warnings'
cargo doc --locked --offline --no-deps --all-features -p vibra-nexus -p vibra-nexus-bridge -p vibra-conformance
cargo fmt --all --check
~~~

All exited 0: 35 and 2 tests passed. With `VIBRA_CONFORMANCE_NO_CACHE=1` the
`it` binary of `vibra-conformance` passed these selections, each in a process of
its own: `a_departure_between_the_quotas_is_reported`,
`a_long_primitive_charges` (2), `a_native_run_is_held_to_its_quota`,
`counters` (1), `cache` (4), `the_demo_is_its_template`,
`field_roots_match_on_native_code_at_both_quotas`, `an_injected_frame` and
`every_value_kind_compares_and_renders_on_every_executor`.

Linux and macOS: not run here. No cell of the inventory moves with this step.

## Results on the other platforms

`yield_everywhere` compared all 527 rows of the stepper and of native code with
no difference on Windows, on Linux, and on macOS in the
[run of step 03](03-macos-process.md#measurement).
