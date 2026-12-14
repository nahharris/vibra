# M4: the registered agreement

The registration of step [36](../steps/36-agreement-registration.md). It fixes
what the run of step [37](../steps/37-agreement-run.md) is, and what its
outcome means, before that run is made.

| | |
| --- | --- |
| Freeze commit | `9c2e65109d722744bcc0589c0be4127505ad2e48`, step 35 |
| Frozen until the run is recorded | `crates`, `stdlib`, `conformance`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.cargo` |
| Registered by | the integrator, Opus 5.5 |

Every registered command has passed before: each step ran them, and the merged
tree of step 35 passed them on Windows
([fix-breadth](fix-breadth.md#validation-of-the-merged-tree)). So this is no
experiment whose outcome is unknown. It is one complete run, from a clean
checkout, whose meaning is fixed here and whose whole output is kept.

## What is compared

The nine cases of the slice:

| Case | Expected document, bytes |
| --- | --- |
| `V2-RUNTIME-slice-exit-guard-replaces` | 4,854 |
| `V2-RUNTIME-slice-file-missing` | 3,793 |
| `V2-RUNTIME-slice-guard-refuses` | 2,392 |
| `V2-RUNTIME-slice-invalid-path` | 2,392 |
| `V2-RUNTIME-slice-limit-exact` | 4,927 |
| `V2-RUNTIME-slice-optional-absent` | 1,872 |
| `V2-RUNTIME-slice-reads-twice` | 4,843 |
| `V2-RUNTIME-slice-required-refused` | 1,991 |
| `V2-RUNTIME-slice-tail-await` | 4,843 |

| Executor | Quotas | Runs | Where |
| --- | --- | --- | --- |
| interpreter | none: it has no scheduler, and is run once | 9 | Windows, Linux, macOS |
| reference stepper | unbounded, one | 18 | Windows, Linux, macOS |
| linked executable, profile `harness` | unbounded, one | 18, of nine builds | Windows |

Each run is compared with the expectation of its case, by the one comparison of
[Q1](../spec-questions.md#q1-what-agree-compares): the `@targetRun.v2` documents
are equal as decoded values, the `message` of a startup failure aside. The
document holds the result, the exit code, the standard streams, the startup
list, a trap, and the audit trace. On the executable the status of the process
must be the one [Q9](../spec-questions.md#q9-the-exit-status-of-each-ending)
gives the document's ending.

## The commands

On Windows, in a new worktree at the freeze commit, with no `target` directory,
one at a time, in this order, with `RUSTFLAGS='-D warnings'` and the dev and
test profiles as the workspace defines them:

| # | Command | Guides | Expected |
| --- | --- | --- | --- |
| 1 | `cargo fmt --all --check` | 27, 31, 32, 33 | exit 0 |
| 2 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 27, 31, 32, 33 | exit 0 |
| 3 | `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 27 | exit 0 |
| 4 | `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 27, 31, 32 | exit 0 |
| 5 | `cargo test --locked --offline -p vibra-build --all-features` | 27 | exit 0; 43 passed, 0 failed, 0 ignored; no `NOT RUN` |
| 6 | `cargo test --locked --offline -p vibra-conformance --all-features` | 31, 33 | exit 0; 216 passed, 0 failed, 1 ignored; no `NOT RUN`; the 45 lines below |
| 7 | `cargo test --locked --offline -p vibra-conformance --all-features differential` | 32 | exit 0; no test fails, none is ignored; no `NOT RUN` |
| 8 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 31 | exit 0; the lines below |

Commands 3 and 4 come before the tests because a test links whatever archive
is there, and nothing checks its age (B-11 of the [review](review-breadth.md)).
The worktree is new, so no archive can be older than its source.

The ignored test of command 6 is
`facts_cost::recording_the_facts_costs_less_than_a_fifth`, a bound on times
that is run alone and is no part of the agreement.

**`differential::slice_agrees`**, in commands 6 and 7, prints 45 lines of the
form `slice_agrees: <case> <executor> <quota>: agrees`, in that order of
executors: nine `interpreter unbounded`, then for each case `stepper unbounded`
and `stepper one`, then for each case `native unbounded` and `native one`.

**Command 8** prints, after its profiles:

```text
interpreter: 361 matched, 0 pending, 0 unavailable, 0 failed
stepper: 19 matched, 0 pending, 342 unavailable, 0 failed
native: 19 matched, 0 pending, 342 unavailable, 0 failed
conformance total: 1747 passed, 0 failed, 0 unknown, 0 unavailable
```

and then the line that says what is not compared on native code.

## The tests of the other clauses

| Clause | Tests, all in commands 6 and 7 or in 5 |
| --- | --- |
| no host operation is submitted twice | `atk_native_submit_once_quota_one`, `atk_native_yield_every_checkpoint`, `the_exact_limit_on_the_executable`, `a_refused_dispatch_is_in_the_list`, `atk_native_exhaustion_kind` of `differential::submission`; `both_reads_succeed_within_a_limit_of_two_on_the_system` of `vibra-build` |
| the quota changes nothing, and was applied | `atk_stepper_quota_invariance`, `atk_native_quota_invariance`, `submission::a_native_run_is_held_to_its_quota` |
| the status is the ending's | `the_status_of_a_native_run_is_the_one_of_its_ending`; `atk_native_exit_status_linked` of `vibra-build` |
| the inventories | `atk_parity_inventory_complete`, `atk_parity_matched_must_match`, `every_windows_cell_says_what_native_code_did`; the tests of `coverage::gaps`, `atk_native_gaps_complete_and_true` first |
| a match cannot be empty | `a_run_without_a_document_to_compare_is_no_match`, `a_row_of_a_case_that_is_not_executable_fails_the_runner`, `every_answer_of_the_observer_is_judged` |

## Linux and macOS

They run in CI, in the workflow run
[49416273672](https://github.com/nahharris/vibra/actions/runs/49416273672) of
the freeze commit, all of whose jobs are run again, as one new attempt, after
this registration is merged. That run checks out the merge of the freeze
commit into `main`. `main` (`c6d5012c`) is an ancestor of the freeze commit, so
the tree is the freeze commit's.

| Job | Platforms | What it holds of the commands |
| --- | --- | --- |
| `lint` | Linux, macOS | 2; and 1 on Linux, since formatting does not depend on the platform |
| `test` | Linux, macOS | 3, 4, and the tests of 5 within one command for the workspace |
| `test vibra-conformance` | Linux, macOS | 6, with `--all-targets`, and so the tests of 7 |
| `conformance corpus` | Linux, macOS | 8 |

There:

- the 27 lines of the interpreter and the stepper say `agrees`, and the 18 of
  native code say `NOT RUN: no native target on this platform`;
- command 8 prints the interpreter and stepper lines above and
  `native: missing (no native target on this platform)`;
- the tests that need an executable print `NOT RUN` with that reason, and the
  others pass.

## Agreement

The verdict is `agrees` when all of this holds:

1. every command exits as the table says, with its counts, on Windows;
2. `slice_agrees` prints its 45 lines, each ending in `agrees`, on Windows;
3. on Linux and on macOS, the 27 lines agree, the 18 print the reason, and the
   four jobs pass;
4. each test of the other clauses passes where it runs;
5. `git diff --stat` of the frozen paths between the freeze commit and the
   commit that records the run is empty.

## Failure

Anything else is `differs`, with the first difference. In particular:

- any line that differs, any test that fails, on any platform;
- any `NOT RUN` on Windows;
- a count below its registered number;
- a change under a frozen path before the run is recorded.

A command that ran is not run again to obtain another result. A fix reopens
step 35 and needs a new registration.

A job that GitHub cancels because no runner took it has run nothing and has no
result. It is started again, and the record says how often. The same holds for
a run on Windows that the machine ends from outside, with what ended it. A job
that started and failed is a failure.

## Bounds

Only what the code decides: nine builds and 18 runs of an executable in
`slice_agrees`, 45 lines, and no document of the slice larger than 4,927 bytes
as expected. No time and no amount of memory is a bound.

For information: on 2026-12-14, in an unoptimized build of the step 31 tree,
`slice_agrees` alone took 7.6 to 8.0 s and at most 240 MiB for the whole
process tree, linker and executables included. In the run of the whole
workspace on the step 35 tree the tests of `vibra-conformance` took 202 s and
those of `vibra-build` 18 s. Machine: Intel Core Ultra 7 155H, 32 GB, Windows
11 build 26300, `rustc` 1.96.1. The run records the wall time of each command
and its peak memory, as information too.

## What is not claimed

- One slice: nine programs. Ten more cases of the corpus match on native code
  and are compared by command 8. Nothing is claimed of any other program.
- Executables on Windows x64 alone, linked with the MSVC tools of the machine.
- No `vibra build`: the pipeline runs under tests, and the command answers that
  it is unavailable.
- No reproducible executable. The object file is deterministic; the linked file
  is not claimed to be.
- Diagnostics are not compared on native code, since an executable writes them
  as text. For three matched cases that expect some, the document is compared
  and they are not.
- What only shared code decides (the launch sequence, the broker, the world, the
  writer of the document) is held by the hand-derived expectations and not by
  the agreement, as the [review](review-breadth.md#the-questions-of-the-step)
  says.
- No row that `conformance/native-gaps.tsv` marks `gap`: 340 of its 425 rows on
  Windows, and every row on Linux and macOS.
