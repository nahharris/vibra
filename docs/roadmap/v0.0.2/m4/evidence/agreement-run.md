# M4: the agreement run

The record of step [37](../steps/37-agreement-run.md), under the
[registration](agreement-registration.md), which was merged as `544b7dbb`
before any command below ran.

**Verdict: `agrees`.** Each of the five conditions of the registration holds.

| Condition | Outcome |
| --- | --- |
| 1. every command exits as registered, with its counts, on Windows | holds: eight of eight |
| 2. 45 lines of `slice_agrees` end in `agrees` on Windows | holds, in commands 6 and 7: nine of the interpreter, 18 of the stepper, 18 of native code |
| 3. on Linux and macOS the 27 lines agree, the 18 print the reason, and the four jobs pass | holds on both |
| 4. each test of the other clauses passes where it runs | holds |
| 5. nothing changed under a frozen path | holds: `git diff --stat` from the freeze commit to this record is empty |

## Windows

A new worktree at `9c2e65109d722744bcc0589c0be4127505ad2e48`, clean before the
first command and after the last, with no `target` directory at the start.
2026-12-14, 20:43:57 to 21:01, UTC-3. Intel Core Ultra 7 155H, 32 GB, Windows 11
build 26300, `rustc` 1.96.1. No command was run twice, and nothing interrupted
one.

| # | Command | Exit | Wall time | Peak memory | Output |
| --- | --- | --- | --- | --- | --- |
| 1 | `cargo fmt --all --check` | 0 | 16.8 s | 67 MiB | [empty](runs/windows-1.txt) |
| 2 | `cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings` | 0 | 95.8 s | 4,226 MiB | [output](runs/windows-2.txt) |
| 3 | `cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system` | 0 | 20.3 s | 1,318 MiB | [output](runs/windows-3.txt) |
| 4 | `cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness` | 0 | 20.5 s | 1,346 MiB | [output](runs/windows-4.txt) |
| 5 | `cargo test --locked --offline -p vibra-build --all-features` | 0: 43 passed, 0 failed, 0 ignored | 195.9 s | 3,974 MiB | [output](runs/windows-5.txt) |
| 6 | `cargo test --locked --offline -p vibra-conformance --all-features` | 0: 216 passed, 0 failed, 1 ignored | 301.1 s | 5,682 MiB | [output](runs/windows-6.txt) |
| 7 | `cargo test --locked --offline -p vibra-conformance --all-features differential` | 0: 38 passed, 0 failed, 0 ignored | 131.1 s | 2,278 MiB | [output](runs/windows-7.txt) |
| 8 | `cargo run --locked --offline -p vibra-conformance --bin vibra-conformance -- --root conformance/cases` | 0: 1,747 passed | 240.3 s | 2,040 MiB | [output](runs/windows-8.txt) |

The times hold the builds each command needed. The memory is the peak committed
by the whole process tree, measured with a job object of Windows. No output has
a line `NOT RUN`. Command 8 ends:

```text
interpreter: 361 matched, 0 pending, 0 unavailable, 0 failed
stepper: 19 matched, 0 pending, 342 unavailable, 0 failed
native: 19 matched, 0 pending, 342 unavailable, 0 failed
conformance total: 1747 passed, 0 failed, 0 unknown, 0 unavailable
not compared on native: the diagnostics of a run, each with its code, level, source and span
```

## Linux and macOS

Attempt 3 of the workflow run
[49416273672](https://github.com/nahharris/vibra/actions/runs/49416273672),
2026-12-14, 23:43 to 23:56 UTC, all sixteen jobs of it successful. Each job
checked out `12845d1`, the merge of the freeze commit into `c6d5012c`. Its tree
is `3c912ffc`, which is the tree of the freeze commit.

| Job | Linux, `ubuntu-26.04` | macOS, `macos-26-arm64` |
| --- | --- | --- |
| `lint` | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318324), [output](runs/linux-lint.txt) | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318136), [output](runs/macos-lint.txt) |
| `test` | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318428), 1,982 tests, [output](runs/linux-test.txt) | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318338), 1,982 tests, [output](runs/macos-test.txt) |
| `test vibra-conformance` | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318658), 216 passed, 0 failed, 1 ignored, [output](runs/linux-test-vibra-conformance.txt) | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318344), 216 passed, 0 failed, 1 ignored, [output](runs/macos-test-vibra-conformance.txt) |
| `conformance corpus` | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125318172), 1,747 passed, [output](runs/linux-conformance-corpus.txt) | [passed](https://github.com/nahharris/vibra/actions/runs/49416273672/job/152125317912), 1,747 passed, [output](runs/macos-conformance-corpus.txt) |

On each of the two, `slice_agrees` prints 27 lines that end in `agrees` and 18
that say `NOT RUN: no native target on this platform`, and the corpus runner
prints `interpreter: 361 matched`, `stepper: 19 matched`, none failed, and
`native: missing (no native target on this platform)`.

Attempts 1 and 2 were made before the registration and are no part of this run.
In both, the corpus job of macOS got no runner and ran nothing. No job of
attempt 3 was started again.

The job `test` also runs the tests of the file adapter, which have nothing to do
with native code. 30 of their lines on Linux and 21 on macOS say `NOT RUN` with
a reason of the file system, such as a junction, which only Windows has. The
registration spoke only of the tests that need an executable, and those print
the registered reason.

## No operation is submitted twice

From the `submissions:` lines of [command 6](runs/windows-6.txt). Every dispatch
is `fs.readText`. The five lists of a case, the interpreter once and the stepper
and the executable at both quotas, have the same operations and ordinals, and no
ordinal appears twice in a list.

| Case | Dispatches in each list | Ordinals |
| --- | --- | --- |
| `slice-exit-guard-replaces` | 2 | 4, 6 |
| `slice-file-missing` | 1 | 4 |
| `slice-guard-refuses` | 0 | |
| `slice-invalid-path` | 0 | |
| `slice-limit-exact` | 2 | 4, 6 |
| `slice-optional-absent` | 0 | |
| `slice-reads-twice` | 2 | 4, 6 |
| `slice-required-refused` | 0 | |
| `slice-tail-await` | 2 | 5, 8 |

## The outputs

They are whole, as plain text. Four things were changed in them: the paths of
the checkout and of the home directory are written `<checkout>` and `<home>`,
the colours and time stamps of CI are removed, spaces at the end of a line are
removed, and line ends are `LF`.
