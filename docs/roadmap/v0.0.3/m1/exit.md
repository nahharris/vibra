# M1 exit record

The evidence that M1 meets the [exit evidence](README.md#exit-evidence) of its
README. The sweep ran at the freeze commit `c115cda0` under the
[registration](evidence/60-registration.md) of step [60](steps/60.md), and the
[raw logs](evidence/60-logs.zip) hold the whole output of every command.

## Status

Every exit clause is met on Windows. The interpreter, the reference stepper
and the linked Windows process each match all 527 executable cases, the last
two at a quota of one and unbounded. No cell of the stepper or Windows column
is pending, and no gap row is M1's.

One registered condition was [written too widely](#departure-from-the-registration);
the integrator accepted the departure. No clause is unmet and nothing is open.

## Exit clauses

| Exit clause | Status | Steps | Evidence |
| --- | --- | --- | --- |
| The parity inventory lists every executable case once, and every interpreter, stepper and Windows cell is matched, unbounded and at quota one | met: 527 rows, 527 distinct | 01 to 63, 68 to 76, 80 to 82 | command 3; `atk_parity_inventory_complete`, `atk_parity_matched_must_match`, `every_windows_cell_says_what_native_code_did`. The interpreter has no scheduler, so it runs once. That the quota was applied: `atk_stepper_quota_invariance`, `atk_native_quota_invariance`, `a_native_run_is_held_to_its_quota` |
| Expectations are written from the specification and not regenerated from a candidate's output | met, on the [record below](#expectations) | every step with a case | `atk_differential_no_regeneration`, the history of `conformance/cases`, the step evidence |
| The demo | met | [64](evidence/64-demo-fixture.md) | `V2-RUNTIME-demo-optional-granted`, `V2-RUNTIME-demo-optional-refused` and `V2-RUNTIME-demo-division` in command 3; the four tests of `differential::demo` in commands 4 and 5 |
| Rejections before execution | met | [65](admission.md), [78](evidence/78-admission-before-input.md) | the [table below](#rejections-before-execution) |
| Two written audits | met; two rows of the first lag the code | [66](verifier-audit.md), [67](bridge-audit.md), [79](evidence/79-frame-bounds.md), [80](evidence/80-assertion-values.md), [81](evidence/81-constants.md), [82](evidence/82-residual-gaps.md) | what the verifier guarantees, held by `the_verifier_suite_has_a_rejected_program_for_every_rejection_of_every_rule`, `every_verify_error_kind_has_a_rejected_program` and `every_borrowed_operand_list_is_bounded_by_the_frame`; every `unsafe` site of the bridge, held by `every_bridge_unsafe_site_has_an_audit_row` |
| Both suites pass for the claimed profile, with commands, commit and counts | met | 60 | [the sweep](#the-sweep) |

## The sweep

Windows 11 build 26300, Intel Core Ultra 7 155H, `rustc` 1.96.1,
`x86_64-pc-windows-msvc`, ABI 28. Run at `642f11a7`, which adds only the
registration to the freeze commit
`c115cda0e6d04e79c6dff3e9cf49e4097ae9fe3a`. One command at a time, the
workspace packages cleaned first and the observation cache disabled.

| # | Command | Exit | Seconds | Counts |
| --- | --- | ---: | ---: | --- |
| 1 | `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | 12 | |
| 2 | `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | 11 | |
| 3 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases --no-cache` | 0 | 250 | 1,929 passed, 0 failed, unknown or unavailable |
| 4 | `cargo test --locked --offline --workspace --all-targets --all-features --no-fail-fast` | 0 | 657 | 46 test binaries: 4,171 passed, 0 failed, 6 ignored |
| 5 | `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0 | 226 | 54 passed |
| 6 | `cargo test --locked --offline -p vibra-conformance --all-features coverage` | 0 | 25 | 33 passed |
| 7 | `cargo fmt --all --check` | 0 | 4 | |
| 8 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | 19 | |
| 9 | 8 with `--target x86_64-unknown-linux-gnu --target-dir target/linux-lint` | 0 | 19 | |
| 10 | `cargo doc --locked --offline --workspace --no-deps --all-features`, `RUSTDOCFLAGS=-D warnings` | 0 | 14 | |

Archives (SHA-256): system
`09FCBDE92C8680E16AF225A3FABCBA5CF4DDB609CAD187D5B3317FCFDEE59807`, harness
`80C597A0A087302703DB78A80DBAFFAFC1DA543A51F0256793759FCE2FC96845`.

No case reached the 120-second deadline, and nothing was run twice.

| Profile | Passed | Failed, unknown, unavailable |
| --- | ---: | ---: |
| `readerV2` | 181 | 0 |
| `staticV2` | 873 | 0 |
| `interpreterV2` | 566 | 0 |
| `toolingV2` | 309 | 0 |

The 527 executable cases are 348 of `interpret`, 40 of `workspaceRun` and 139
of `workspaceTest`:

| Executor | Quotas | Matched | Pending | Unavailable | Failed |
| --- | --- | ---: | ---: | ---: | ---: |
| interpreter | one run | 527 | 0 | 0 | 0 |
| stepper | unbounded and one | 527 | 0 | 0 | 0 |
| Windows | unbounded and one | 527 | 0 | 0 | 0 |

The six ignored tests are three children that another test or probe starts
(`no_handle_kept_child`, `recursion::child`, `stack::probe`), two probes that
take minutes and print a table (`recursion_probes`, `stack_per_level`), and
one bound on times that is run alone (`recording_the_facts_costs_less_than_a_fifth`).
None was run separately here.

### Departure from the registration

The registration allows no `NOT RUN` line on Windows. Command 4 printed 13, so
that condition did not hold as written. The same 13 are in the
[run of step 01](evidence/runs/01/6-workspace.txt), before M1 changed any
code. None concerns an executor, an executable or a conformance case:

| Lines | Reason |
| ---: | --- |
| 10 | `ATK-posix-*`: the Windows file adapter makes no POSIX call |
| 1 | the directory target of a platform without a driver |
| 2 | probes of `vibra edit` where Windows refuses the rename of a file or directory that is held open |

The condition was meant for the native lines, as in the
[M4 registration](../../v0.0.2/m4/evidence/agreement-registration.md), and
should have said so. The registration stays as committed, and the integrator
accepted the departure.

## The inventories

`conformance/native-parity.tsv`, against the base of M1 (`1413e191`):

| Column | Base, 361 rows | Now, 527 rows |
| --- | --- | --- |
| stepper | 19 matched, 342 pending | 527 matched |
| Windows | 19 matched, 342 pending | 527 matched |
| Linux | 361 pending, v0.0.3-m2 | 527 pending, v0.0.3-m2 |
| macOS | 361 pending, v0.0.3-m2 | 527 pending, v0.0.3-m2 |

No row was removed, and no Linux or macOS cell of a base row changed.

`conformance/native-gaps.tsv` went from 424 rows, 335 of them M1's, to 411
rows, none M1's:

| Owner | Rows | What remains |
| --- | ---: | --- |
| v0.0.3-m1 | 0 | |
| v0.0.3-m2 | 410 | Linux and macOS. Three are also Windows gaps: `nonTailRecursion`, `memoryHostEvent` and the suite `the_output_path_may_contain_spaces_and_non_ascii` |
| v0.0.3-m3 | 1 | `build`, the command |

24 rows left the file: 19 suites with a named successor and 5 residual forms.
11 joined it and are supported on Windows: 5 forms and the 6 test-world
operations. [82](evidence/82-residual-gaps.md) holds the four forms the
lowering still refuses, which no checked source reaches.

## Expectations

- The runner has no option that writes an expectation.
  `atk_differential_no_regeneration` runs the comparison on a read-only copy
  of the corpus and finds no operation that writes a file in its sources.
- Between `1413e191` and the freeze commit, one landing changed files of
  existing cases: [75](steps/75.md), which made an `interpret` case name its
  root as chapter 07 now requires. It added `entry` to all 263 `interpret`
  cases of the time, 213 of them older than M1, and changed no expectation of
  those 213. In one case of M1's own, `V2-TOOL-interpret-entry-first`, the
  program and the rule it tests changed too, and its result with them, from
  `1u8` to `2u8`.
- The new cases state their derivation in their step's evidence. One field is
  an exception on record: the `revision` of
  `V2-RUNTIME-float-assert-nan`, the content hash of the case's own tree, was
  read from the interpreter ([07](evidence/07-floating-point.md)).

This history shows what landed. Corrections inside a step before its squash
are known only from that step's evidence.

## The demo

One program of two modules, `app.main` and `app.ticks`. Its expectations were
committed before its first run and have not changed.

| Clause | Where the program shows it |
| --- | --- |
| an indirect tail call across modules | 1,000 rounds through a callback passed over the import edge. Peak activations are 4 at 100, 1,000 and 10,000 rounds, on the stepper and in the linked process, at both quotas |
| a plan stored and awaited twice | invocations 6 and 9, whose second read sees the first write |
| an optional grant | `@mirror`, granted in one world and refused in the other |
| a guard that returns its consequence | invocation 5, which has no event |
| a scoped file operation in the audit trace | the file events 7, 8, 10, 11 and 12, and 13 where the leaf is granted |

## Rejections before execution

Every test below passed in command 4. The [admission table](admission.md) has
each mutation and its entry, expression and test root.

| Rejection | Tests |
| --- | --- |
| invalid execution IR | `admission_checks_every_root_before_emission` |
| a stale ABI or registry, an unknown symbol, a mismatched policy requirement | `atk_native_admission_before_startup`, `admission_matrix`, `the_system_profile_refuses_the_object_of_a_root_at_its_launch_record` |
| the same before any input is read | `a_refused_program_reads_no_input`, `an_admitted_root_still_reports_a_malformed_input` |

## CI at the freeze commit

[Run 51341840431](https://github.com/nahharris/vibra/actions/runs/51341840431),
attempt 1, for `c115cda0`. All Windows and Linux jobs passed. The Windows
corpus job printed the counts of command 3. On Linux the interpreter and the
stepper matched 527 each, with
`native: missing (no native target on this platform)`. On macOS the two test
jobs passed, and `lint` and `conformance corpus` were cancelled before their
first step, so the run as a whole is not green and there is no macOS corpus
result at this commit. No exit clause of M1 rests on it.

## What is not claimed

- Windows x64 alone, linked with the MSVC tools of the machine. Linux and
  macOS are M2's.
- No `vibra build`, no optimizer and no concurrency.
- The diagnostics of a `workspaceRun` case are not compared on native code,
  since its executable writes them as text. Those of an `interpret` root are.
- 527 cases are the executable cases of the corpus and no proof about every
  program. What only shared code decides is held by the expectations and not
  by the agreement of the executors.
- The times are of one run and are no bound.
