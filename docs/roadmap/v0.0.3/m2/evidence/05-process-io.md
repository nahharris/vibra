# Step 05. Process I/O

[Guide](../steps/05.md) ·
[Host calls](../../../../spec/06-runtime.md#host-calls) ·
[Entry outcome](../../../../spec/06-runtime.md#entry-outcome) ·
[Startup order](../../../../spec/04-programs-and-packages.md#startup-order)

## Tests

`crates/vibra-build/tests/it/smoke.rs` runs linked processes of the `system`
archive. Each aspect is `smoke_<target>_<aspect>` for `windows`, `linux` and
`macos`, with one body. On another host the test prints NOT RUN, which is no pass.

| Aspect | What is held |
| --- | --- |
| `paths` | The object, the executable, the working directory and a granted directory have a space and `日` in their paths. A relative and an absolute argument open the directory. From another working directory the relative one is refused |
| `arguments` | None, and seven in order without argv zero, two of them empty and one outside ASCII. One that is not Unicode is `notUnicode` for the call, and `@grant.acquisitionFailed` when a directory leaf reads the arguments, whichever of them it names |
| `streams` | A read of five bytes, then to the end, of 0, 3, 6 and 180,000 bytes. Both outputs hold exactly the bytes written, with `\n`, `\r\n`, `0x00`, `0x1A` and `0xFF` |
| `status` | 0, 1, 104 and 255, with nothing on standard error |
| `closed_pipe` | [Below](#closed-pipe) |

## Closed pipe

The archive defines the C `main`, so the start code of Rust's standard library,
which ignores `SIGPIPE`, does not run.
[Run 51780925374](https://github.com/nahharris/vibra/actions/runs/51780925374) of
`dcb5b198f` on `ubuntu-latest` (`ubuntu-26.04`, 20261214.36.1), a temporary
workflow that this branch no longer has, built the runtime twice:

| Measurement | Result |
| --- | --- |
| `SigIgn` of a step's shell | `0000000000001000`: the runner ignores `SIGPIPE`, and its children inherit that |
| Runtime of step 07, started with the default disposition | ended by signal 13. `smoke_linux_closed_pipe` failed |
| The same test with the repair | passed |

So the status 7 of [step 02](02-linux-process.md#closed-pipe) came from the runner.

`std::process::Command` sets `SIGPIPE` to its default in a child before it
executes the program (`std/src/sys/process/unix/unix.rs` of Rust 1.96.1, in both
of its ways to start one). The test does not rely on that reading. A shell started
the same way sends itself the signal, and must be ended by it. The second start
goes through a shell that ignores the signal, where the same control must survive.
The test holds, for each start:

- the write is the typed `closed`, and the program returns its own status;
- with standard error closed too, both writes are errors and the status is the
  program's;
- a failed startup whose line nobody can read keeps the status of its ending.

**The repair.** `ignore_broken_pipes` in `crates/vibra-nexus-bridge/src/entry.rs`
is the first statement of `main`, in both profiles, on Linux and macOS. It is
`entry.rs#3` of the [bridge audit](../../m1/bridge-audit.md#source-inventory). The
bridge now names `libc`, which the archive already held.

**What is inherited.** The runtime sets the disposition whatever its parent left,
and changes nothing in the parent. A program that the process executes would
inherit it. No provider starts one, and `std::process::Command` gives a child the
default. The harness never starts a process either.

## Closed descriptors 0 to 2

They stay closed. 04 "Startup order" refuses the leaf of a stream the process does
not have, so the runtime opens nothing in its place, unlike the start code of
Rust's standard library. What the process opens itself must not take the number:

| Opened | Above 2 by |
| --- | --- |
| A directory root | step 07 |
| A file or a directory below a root | this step: `openat` of `crates/vibra-fs-scope/src/sys.rs` moves it as `open` does |
| A copy of another standard stream | `try_clone_to_owned` of `std`, which asks for 3 or more |
| The random source | nothing is opened: `getrandom` 0.3.4 makes a system call on both systems. [One case is left](#left-open) |

Before this step a file opened for writing in a process without standard error had
number 2 while it was open, so a line written there in that time, such as that of
a panic, would have gone into the file. This was found by reading and shown for
the descriptor alone:
`an_open_never_takes_the_number_of_a_closed_stream` failed in the run above
without the change to `openat`, and passed with it. It closes standard input in a
child of its own.

### Left open

Where a Linux kernel lacks the `getrandom` call or a sandbox refuses it, the crate
opens `/dev/urandom` for reading and keeps it. In a process started without a
standard stream that descriptor can take the stream's number, and a stream leaf
acquired after the random leaf would then be acquired and not refused. A write to
it fails, since it is open for reading alone, and a read of standard input would
give random bytes. This comes from reading the crate and was not reproduced.

## The suite row

`the_output_path_may_contain_spaces_and_non_ascii` was the last row of its kind.
Its successor is a test per target, and a pass on one says nothing of another, so
an entry in `HOMES`, which removes the row, would have closed macOS unmeasured.
`TARGET_HOMES` in `tests/it/coverage/gaps.rs` names the three tests and keeps the
row. `WINDOWS_GAPS_OF_M2` had no other row and is gone.

| Cell | State | Evidence |
| --- | --- | --- |
| Windows | supported | `smoke_windows_paths`, local run |
| Linux | supported | `smoke_linux_paths`, the run above |
| macOS | supported | `smoke_macos_paths`, [run of step 03](03-macos-process.md#measurement) |

## What was measured

| Target | Result |
| --- | --- |
| Windows x86-64 | the five aspects passed |
| Linux x86-64 | the five aspects, the closed-stream test of step 07 and the suite of `vibra-fs-scope` passed in the run above |
| macOS arm64 | the five aspects passed in the [run of step 03](03-macos-process.md#measurement) |
