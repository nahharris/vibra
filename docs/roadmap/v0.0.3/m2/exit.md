# M2 exit record

The evidence that M2 meets the [exit evidence](README.md#exit-evidence) of its README.
The sweep is that of the [registration](evidence/13-registration.md) of step
[13](steps/13.md), at the freeze commit `e6c702e24`. The
[raw logs](evidence/13-logs.zip) hold the whole output of every command.

## Status

Every exit clause is met on Linux, Windows and macOS. On each target every command of
the sweep exited 0 with the registered counts, and no line departs from the
registration. The interpreter, the reference stepper and the linked process each match
all 527 executable cases, the last two at a quota of one and unbounded. What no machine
measured is [listed](#not-run), as is what stays [open or trusted](#open-and-trusted).

## Exit clauses

| Exit clause | Linux, Windows and macOS | Evidence |
| --- | --- | --- |
| Zero pending and zero failed executable cases on all three platforms | met | command 3, and the [inventories](#the-inventories) |
| Both suites pass, with current schemas and source maps | met | commands 3 and 4. A trap keeps its origin in a linked process: `a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin` |
| The approval and repair regressions of v0.0.2 | met | commands 10, 11 and 13 to 17, [below](#approval-and-repair) |
| Expectations were reviewed against the specification, not regenerated | met | [no expectation changed](#expectations) |
| The record states which host assumptions were tested and which are trusted | met | the [table of assumptions](driver-audit.md#assumptions), and [what stays open](#open-and-trusted) |
| No expectation of this profile is a trap caused by user data. Tests that inject defects are kept separate | met | [below](#traps) |

## The scope

Each test named here passed in command 4 on the three targets, but that a
`smoke_linux_*`, `smoke_windows_*` or `smoke_macos_*` measures only on its own target
and prints `NOT RUN` on the others.

| Item of the [scope](README.md#scope) | Evidence |
| --- | --- |
| Linux and macOS paths | [02](evidence/02-linux-process.md), [03](evidence/03-macos-process.md), [14](evidence/14-mach-o-objects.md). Refused builds, each followed by a clean one: [11](evidence/11-driver-case-contract.md), [12](evidence/12-driver-diagnostics.md), `controlled_refusals_and_repairs` |
| Real processes | [01](evidence/01-exit-status.md), [05](evidence/05-process-io.md), [06](evidence/06-directory-authority.md), [07](evidence/07-startup-broker.md): `smoke_linux_*`, `smoke_windows_*`, `smoke_macos_*`, `authority::*`, `authority_startup::*` |
| Full parity | [04](evidence/04-platform-inventory.md), [10](evidence/10-yield-and-work.md): command 3, which also compares the two quotas |
| Memory | [08](evidence/08-activation-bounds.md), [09](evidence/09-memory-events.md): the tests of `depth` and `memory` |
| Grants and drivers | [16](evidence/16-driver-vectors.md): `driver_vectors`, `system_grants`, `system_handles`. An unknown outcome: `an_unknown_outcome_is_submitted_once_at_both_quotas` |
| Baseline and audits | [performance baseline](performance-baseline.md), [audits](#audits) |

## The sweep

[Run 51806725683](https://github.com/nahharris/vibra/actions/runs/51806725683) at
`b4573888f`, which adds the registration and the temporary workflow to the freeze
commit `e6c702e24fb86f775e8c8e9cb860541f6241b09b`. Each job compared the frozen paths
and found no difference. One command at a time, on a fresh checkout without a cache.
The workflow is `.github/workflows/qualify-m2.yml` at `b4573888f`, and left with this
record.

| Attempt | Linux | Windows | macOS |
| ---: | --- | --- | --- |
| 1 | passed, 33 minutes | passed, 37 minutes | cancelled after 15 minutes, before any step: no hosted machine took the job |
| 2 | not repeated | not repeated | passed, 40 minutes (job 160177365860) |

A job that found no machine is run again whole, as the registration says. There were no
other attempts.

| | Linux | Windows | macOS |
| --- | --- | --- | --- |
| Image | `ubuntu26` 20261214.36.1 | `win25-vs2026` 20261213.340.1 | `macos26` 20261215.0569.1, macOS 26.7.3 |
| Processor | AMD EPYC 9V74, 4 processors | AMD EPYC 9V45, 4 processors | Apple M1 (Virtual), 3 processors |
| Link tools | `/usr/bin/cc` 15.2.0, GNU ld 2.46, glibc 2.43 | MSVC 14.52.37025, SDK 10.0.26100.0 | Apple clang 21.0.0, ld-1267, SDK 26.5 (Xcode 26.6) |
| System archive, SHA-256 | `b3595152f6d3ff08d8c76cbf572b01d1c6c489038cc90554618bd596f7891d41` | `d02d4180df77daf66fedcd34ac20607dc503790b82d8b1c691c39cae33f4729d` | `9d9106fe2766a0ecdbb82a954feaa33e38c36b802c86b3f535a5db0a77ed9ab6` |
| Harness archive, SHA-256 | `da3ee5e1e1bc075d92e1f7148d57e294eb0f893a19453246cbd8b85f3fde0ab7` | `0de21acea36b3c3edfecb6d47cbd086fb3370c9cf9665cd0c7a58d447aaf06ea` | `29446b9c182e70adb97fed073f7868d8fd9acfe74ecae4995e64eb4dadff0558` |

`rustc` 1.96.1. The commands are those of the
[registration](evidence/13-registration.md#the-commands), by its numbers. Each cell is
the exit code and the seconds.

| # | Command | Linux | Windows | macOS | Counts on each |
| --- | --- | ---: | ---: | ---: | --- |
| 1 | system archive | 0, 20 | 0, 30 | 0, 30 | |
| 2 | harness archive | 0, 20 | 0, 31 | 0, 30 | |
| 3 | corpus, `--target`, `--no-cache` | 0, 404 | 0, 423 | 0, 440 | 1,929 passed, 0 failed, unknown or unavailable |
| 4 | tests of the workspace | 0, 972 | 0, 1,101 | 0, 1,270 | 4,299 (Linux, macOS) and 4,278 (Windows) passed, 0 failed, 6 ignored, in 47 binaries |
| 5 | stack budget, unoptimized | 0, 33 | 0, 43 | 0, 39 | 1 passed, 2 ignored |
| 6 | lints | 0, 40 | 0, 54 | 0, 49 | |
| 7 | formatting | 0, 3 | 0, 4 | 0, 4 | |
| 8 | documentation | 0, 13 | 0, 17 | 0, 15 | |
| 9 | `check_design.py` | 0, 0 | not registered | not registered | 112 briefs |
| 10 | approval, `vibra-workspace` | 0, 38 | 0, 52 | 0, 55 | 44 passed |
| 11 | approval, `vibra-cli` | 0, 27 | 0, 38 | 0, 43 | 52 passed |
| 12 | `vibra` | 0, 0 | 0, 0 | 0, 0 | 11 had built it |
| 13 | controls | 0, 143 | 0, 142 | 0, 158 | 26 of 26 |
| 14 | stand-ins | 0, 85 | 0, 89 | 0, 84 | 5 of 5 |
| 15 | invented rows | 0, 25 | 0, 23 | 0, 22 | 8 of 8 |
| 16 | seed check | 0, 18 | 0, 18 | 0, 17 | 5 of 5 |
| 17 | replay | 0, 18 | 0, 17 | 0, 16 | 0 departures |
| 18 | release harness archive | 0, 20 | 0, 32 | 0, 29 | |
| 19 | baseline against the stored set | not registered | 0, 26 | not registered | 246 rows |
| 20 | baseline, `--write` | 0, 77 | 0, 39 | 0, 54 | 246 rows |
| 21 | baseline, `--check` with the dev archive | 0, 15 | 0, 11 | 0, 10 | 246 rows |

| Profile | Passed on each | Failed, unknown, unavailable |
| --- | ---: | ---: |
| `readerV2` | 181 | 0 |
| `staticV2` | 873 | 0 |
| `interpreterV2` | 566 | 0 |
| `toolingV2` | 309 | 0 |

| Executor | Quotas | Linux | Windows | macOS |
| --- | --- | --- | --- | --- |
| interpreter | one run | 527 matched | 527 matched | 527 matched |
| stepper | unbounded and one | 527 matched | 527 matched | 527 matched |
| linked process | unbounded and one | 527 matched | 527 matched | 527 matched |

Nothing was pending, unavailable or failed. The two quotas agree in every match, and
472 cases yielded at a quota of one. No case reached its deadline.

The ignored tests are the six registered. They were not run apart, except the children
that their parents start.

### NOT RUN

Command 4 printed 55 lines on Linux, 45 on macOS and 32 on Windows, each one that the
[registration](evidence/13-registration.md#not-run) lists, with its reason. No other
command printed one. **The test harness counts a test that prints such a line as
passed**, so the totals of command 4 include tests that measured nothing, or a part, on
that target. None is of a conformance case or of an executable of the host's own target.

**Measured on no target:**

- a rename to a real second device. The seam of the adapter drives that refusal on Linux
  and macOS;
- a volume mounted from another machine, by NFS or SMB. Linux and macOS had no such
  mount, and there the seam drives the branch. Windows refused a root on its
  own disk, through its own administrative share on `\\localhost`
  (`a_root_on_a_remote_volume_is_unsupported`), and no server elsewhere;
- a build for a directory target without a driver, since each of the three has one.

The rest ran on at least one target. What is of one system, such as a junction, a short
name or a POSIX call, ran where it exists. A real mount below a root was refused on
Linux and macOS (`atk_posix_mount_crossing_refused`).

## Approval and repair

The run of v0.0.2 asked a model for each line. **It was not repeated**, and no model or
person took part. The deterministic part ran on each target, for the first time on Linux
and macOS:

- the 44 and 52 tests of `approval` and `approve_write`;
- the 26 controls: a stale edit, a replaced test, a changed policy and a changed claim
  are refused under the pin, and the reference repair is graded `repaired`;
- the stand-ins, the invented rows and the check of the recorded seed;
- a replay of [the recorded run](../../v0.0.2/m3/repair/observation.md). Each of its 10
  lines had the committed decision and exit code, the listings before and after are the
  committed ones, and the grade is `repaired`.

The clause F11 of the grader, which reads the commits of the recorded run, was skipped.

## The inventories

Against the exit of M1 (`451c0336`). No row was added or removed in either file.

| `native-parity.tsv`, 527 rows | Base | Now |
| --- | --- | --- |
| stepper, Windows | 527 matched | 527 matched |
| Linux | 527 pending, v0.0.3-m2 | 527 matched |
| macOS | 527 pending, v0.0.3-m2 | 527 matched, by [step 03](evidence/03-macos-process.md#measurement) |

| `native-gaps.tsv`, 411 rows | Base | Now |
| --- | --- | --- |
| Windows | 407 supported, 4 gaps | 410 supported, 1 gap |
| Linux | 411 gaps | 410 supported, 1 gap |
| macOS | 411 gaps | 410 supported, 1 gap |
| Owner | 410 v0.0.3-m2, 1 v0.0.3-m3 | 1 v0.0.3-m3 |

The one gap is `command` `build`, of [M3](../m3/README.md).

## Expectations

**No file under `conformance/cases` changed** between `451c0336` and the freeze commit,
so no expectation of M1 was altered, added or removed. `atk_differential_no_regeneration`
shows that the harness writes none.

What did change under `conformance`:

| Files | Step |
| --- | --- |
| eight cases of `conformance/driver`, new, of a corpus of their own | [11](evidence/11-driver-case-contract.md), [12](evidence/12-driver-diagnostics.md) |
| the cells of the two inventories | 02, 03, 05, 08, 09 |

The specification changed in two steps: the exit statuses on Linux and macOS
([01](evidence/01-exit-status.md)), and the refusals of the build driver with their
cases ([11](evidence/11-driver-case-contract.md)). The integrator reviewed the diff of
each step before it landed.

## Traps

The [specification](../../../spec/06-runtime.md#traps) has two traps,
`@runtime.invalidCheckedProgram` and `@runtime.invalidHostValue`. Both mean that the
toolchain or the runtime is wrong, and it says that no user data can cause one.

The corpus was searched for them. **No case expects either code, nor
`@command.trap`.** A division by zero, an overflow, an index out of range and a refused
operation are values, or errors as values, in the cases that have them. Six cases
expect `@runtime.memoryExhausted`, which the specification calls a host event and no
trap: `V2-RUNTIME-memory-exhausted`, `V2-RUNTIME-run-exhausted`,
`V2-RUNTIME-await-unbounded`, `V2-RUNTIME-trace-trap-no-event`,
`V2-PROJECT-test-exhaustion-isolated` and `V2-TOOL-eval-memory-exhausted`. So no case
needs an interpretation of the clause.

The tests that inject a defect are host tests in `crates`, and none is a case of the
corpus. On linked processes they are
`a_wrong_reply_in_the_demo_is_the_same_trap_on_every_executor`,
`a_reply_of_the_wrong_kind_is_the_defect_trap_at_its_await`,
`a_fault_at_a_startup_read_enters_nothing` and
`a_linked_executable_ends_in_the_trap_and_the_span_of_its_origin`.

## The demo

The program of M1, unchanged ([19](evidence/19-combined-demo.md)). In the sweep it
matched on each target in both worlds on every executor
(`the_demo_matches_in_both_worlds_on_every_executor`), left its bytes in real
directories (`the_demo_leaves_its_final_bytes_on_the_system`), and gave the same trap
and origin for four wrong replies on the interpreter, the stepper and the linked
process.

## Audits

Of step [18](evidence/18-audits.md): [bridge](../m1/bridge-audit.md),
[verifier](../m1/verifier-audit.md), [filesystem](filesystem-audit.md), and
[build driver and host assumptions](driver-audit.md). These hold them to the code:
`every_bridge_unsafe_site_has_an_audit_row`, `every_unsafe_site_has_an_audit_row` and
`every_audit_row_names_tests_that_exist`.

### Open and trusted

- **The random source on Linux.** Where the system refuses `getrandom`, the crate opens
  `/dev/urandom`, which can take the number of a closed standard stream. That stream's
  leaf is then acquired, though the specification has it refused. Known from reading
  the crate, not reproduced and [not repaired](driver-audit.md#the-random-source).
- **Relative paths given to `link.exe`.** One that begins with `@` reads as a file of
  options. No command passes a caller's path yet. [M3](../m3/README.md) owns it.
- **Trusted, without a test:** that the linker does what it says, the system's own
  directories, the wall clock, that random bytes are unpredictable, faults of the
  clock, of entropy and of single reads and writes, an overflow of the main thread's
  stack, and that a flushed file and a renamed entry survive a power loss. The
  [table](driver-audit.md#assumptions) has each, with its reason.
- **macOS 11.0** is the minimum that the executable states. Only macOS 26 has run one.

## CI at the freeze commit

[Run 51805602228](https://github.com/nahharris/vibra/actions/runs/51805602228), of the
standing pull request [454](https://github.com/nahharris/vibra/pull/454) at
`e6c702e24`: all 13 jobs passed, `macos (macos-26)` among them. On macOS it holds the
lints, the corpus with 1,929 passed and 527 matched by each executor, and 2,850 tests
passed, 0 failed, 2 ignored.

It takes the place of no command of the sweep. On macOS it leaves out the suites of
`vibra-cli`, `vibra-workspace` and `vibra-types`, the unoptimized stack budget, the
documentation, the repair scenario and the baseline, and it uses a build cache.

## Departures from the registration

None in what the commands gave. In how the run was made:

- The registration was committed in `cf477cd90` with a stray NUL byte in one sentence.
  `c5c60f559` corrected that sentence before any command ran. No condition changed.
- [Run 51806622556](https://github.com/nahharris/vibra/actions/runs/51806622556), the
  first, stopped at the check of the workflow itself. No command of the sweep ran.
- The macOS job of attempt 1 found no machine. Attempt 2 ran it whole, about 40 minutes
  after the other two began.

## What is not claimed

- Three targets, each on one hosted image with the link tools of that image.
- No `vibra build`, no optimizer, no concurrency and no cross-compilation.
- 527 cases are the executable cases of the corpus and no proof about every program.
  What only shared code decides is held by the expectations, and not by the agreement
  of the executors.
- That a yield repeats no host action is no promise of exactly-once behavior outside,
  nor of durability across a crash.
- The times are of one run on shared machines and are no bound.
