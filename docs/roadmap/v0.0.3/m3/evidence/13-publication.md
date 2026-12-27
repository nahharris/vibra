# M3 step 13 · Publication and recovery

**Verified on all three hosts.** [Step 13](../steps/13.md) starts at
`dc8b9d31a` on `v003-m3/13-publication` in
[#506](https://github.com/nahharris/vibra/pull/506). The expected
observations below were recorded at `afa417cf` from the merged
[build contract](01-build-contract.md). The three `command build`
gaps remain open. No parity row changes in this step.

## Implementation and limits

The [slot](../../../../../crates/vibra-build/src/system/publication.rs)
checks source roots, dependency directories and revision inputs before
creating output. The project handle anchors walks. The driver checks
the held directories against a fresh walk and validates file names,
link counts and identity. Production names use 16 random bytes and
exclusive creation. The [selection reader](../../../../../crates/vibra-build/src/system/publication/selection.rs)
decodes a typed record, checks the canonical file layout and verifies
both files. A budget callback sees the actual absolute executable path
before the slot lock. The [real pair test](../../../../../crates/vibra-build/tests/it/pair.rs)
also launches from a held generation and refuses the next budget.

The [retirement procedure](../../../../../crates/vibra-build/src/system/publication/retirement.rs)
uses the selection digests and a nonblocking lock on the retired
manifest. A reader should call `release` to see cleanup errors. Dropping
the reader also attempts cleanup. A later writer retries pending work.
Incomplete attempts can leave unselected stages. They never participate
in recovery or authorize removal. No cleanup recursively clears a tree.

The [filesystem adapter](../../../../../crates/vibra-fs-scope/src/lib.rs)
states the remaining POSIX interval between a final name check and
`renameat` or `unlinkat`. The writer lock serializes cooperating processes.
Windows uses handle operations and relies on local filesystem ordering
for directory metadata. A subprocess interruption tests process death,
without simulating a power failure or dishonest storage.

The [host jobs](../../../../../.github/workflows/ci.yml) repeat three
substitutions with captured test output visible. Record each successful
injection separately. If the filesystem prevents moving a held executable,
coordination file or output root, the test checks ordinary operation and
reports the substitution as `NOT RUN`. The executable probe must reach
the point between verification and acquisition of the reader hold.

On Windows, starting an executable by its bare path leaves no reader
hold. A running image can prevent the operating system from deleting
the file. The [Windows adapter](../../../../../crates/vibra-fs-scope/src/windows.rs)
reports that failure. The pending retirement is retried by the next
writer. This can delay builds until the process exits. The linked test
holds its generation through process exit and does not exercise removal
of a running image without a reader.

## Fixture and observation

Use [A](../../../../../crates/vibra-conformance/tests/fixtures/build/first.vibon)
and [B](../../../../../crates/vibra-conformance/tests/fixtures/build/second.vibon)
with their respective pairs. Their slot is the same. The names in these
two selections are deterministic test inputs. Production names must be
fresh. The fixture executables are opaque bytes and are never launched.

Use a new project directory for each case. A separate reader process
opens the slot by target and triple, then records the selected path and
the SHA-256 of each file opened through that generation. Compare all
three to the expected vector. `none` means the reader reports no pair.
`error` means it refuses the operation. Neither outcome yields a path.
Check the filesystem independently after the reader exits.

## Writer interruption cases

The writer attempts B. The first column of outcomes starts empty. The
second starts with A current. The third starts with a damaged current
record and verified A previous. Stop the writer immediately after the
named event, without unwinding or running cleanup. Record the event in
the parent before accepting the child's termination. An exit before the
event is a failed test. A dash means the writer must skip that operation.

| Last event | First | Replace | Recover |
| --- | --- | --- | --- |
| Root created, before parent flush | none | — | — |
| Slot created, before parent flush | none | — | — |
| Generation created, before slot flush | none | A | A |
| Executable written | none | A | A |
| Executable flushed | none | A | A |
| Manifest written | none | A | A |
| Manifest flushed | none | A | A |
| Generation directory flushed | none | A | A |
| Both files verified | none | A | A |
| Response budget accepted | none | A | A |
| Lock created, before slot flush | none | — | — |
| Lock creation flushed | none | — | — |
| Writer lock acquired | none | A | A |
| Previous staged | — | A | — |
| Previous flushed | — | A | — |
| Previous renamed | — | A | — |
| Previous directory flush returned | — | A | — |
| Previous reopened | — | A | — |
| Current staged | none | A | A |
| Current flushed | none | A | A |
| Current renamed | B | B | B |
| Current directory flush returned | B | B | B |
| Current and pair reopened | B | B | B |
| Cleanup finished | B | B | B |
| Lock released | B | B | B |

The table assumes undamaged new bytes. On the last five rows, repeat
with a corrupted B manifest before opening the reader. Expect `none`, A
and A respectively. When a first build leaves a complete, unselected B,
retry with the same bytes and require a fresh path. When previous is the
only usable selection, a writer must never copy damaged current onto it.

### Required sweep counts per host

The [crash sweep](../../../../../crates/vibra-build/tests/publication/crash.rs)
counts stops after completed events. The second column ends just before
the current rename. The third includes that rename and every later event.
Each stop in the third column also requires corruption and repair of
the selected manifest. In the last row the writer publishes C, a new
generation of A's bytes, displacing A while keeping B as previous.

| Initial state | Before rename | From rename | [Injected failures](../../../../../crates/vibra-build/tests/publication/faults.rs) |
| --- | ---: | ---: | ---: |
| Empty | 20 | 6 | 24 |
| A current | 19 | 6 | 25 |
| Damaged current, A previous | 14 | 6 | 20 |
| B current, A previous | 24 | 14 | 38 |
| Total | 77 | 32 | 107 |

The [ordered boundary test](../../../../../crates/vibra-build/tests/publication/guards.rs)
distinguishes opening and acquiring the lock, entering the writer,
reopening current and reverifying the pair. Failure injection precedes
operations. It includes attempts to create the root and slot even when
they exist, and excludes the final cleanup and lock release notifications.
The separate reader and interrupted retirement tests are outside these
counts. The [host observations](#hosted-observations) report where
these assertions have passed.

## Reader cases

Each row also has a complete unselected pair in another directory.
Change its modification time from oldest to newest and repeat.

| Current | Previous | Expected | Reason |
| --- | --- | --- | --- |
| absent | absent | none | Staging supplies no selection |
| damaged record | absent | none | First selection incomplete |
| absent | A | A | Previous verifies |
| B | A | B | Current wins |
| A | B | A | Name order does not elect a pair |
| B | damaged record | B | Previous need not be consulted |
| damaged record | A | A | Only previous verifies |
| damaged record | damaged record | none | Neither verifies |
| B missing executable | A | A | No complete current pair |
| B missing manifest | A | A | No complete current pair |
| B with A's executable | A | A | Mixed generation |
| B with A's manifest | A | A | Mixed generation |
| B with changed linker pin and identical executable | A | A | The stored manifest digest also matters |
| B with wrong target or triple | A | A | Selection belongs to another slot |
| B with a directory component in its generation field | A | A | Reject the malformed record before walking it |
| damaged record | A with modified bytes | none | Previous must also verify |
| B with inaccessible file | A | error | An I/O refusal cannot elect another pair |
| B with a link or aliased name | A | error | Confinement failure |

For every damaged selection restore just the original record or file
and reopen successfully. For the linker mutation use a valid manifest
with a different pin and leave the selection's raw digest untouched.

## Coordination and failed operations

- Stop the writer at `retired.reopened` with B current and A previous.
  Leave the two matching records for A intact. In separate runs corrupt
  its manifest, corrupt its executable and remove just its executable.
  Expect B to remain readable. Publish twice. The redundant retirement
  record must disappear and the remaining files of A must be unchanged.
  A missing executable here cannot be the first step of a removal
  because previous still names A when cleanup starts.

- Use [C](../../../../../crates/vibra-conformance/tests/fixtures/build/third.vibon)
  with fresh copies of A's files. Start two readers of A. Drop their
  shared slot locks but keep their manifest locks. Publish B then C.
  Reject a fresh request for A while both readers still read it.
  Release one, verify A by the other, release the second and require
  only C and B. Repeat killing the last reader and let the next writer
  run cleanup. Interrupt with A still previous, after moving previous,
  and after each unlink or directory flush. Restore only verified
  selections. A's retirement record never supplies a fallback.

- Hold a reader through verification. A contending writer either acquires
  after release or reports a bounded file failure. After slot release
  keep the generation hold, publish B and compare A through both the
  handles and the path returned earlier.
- Start two writers on different generations of one slot. Hold the first
  at its final reopen. The second cannot install a selection until the
  first releases. Verify both paths and both selection records afterward.
- Force an occupied generation name, a substituted slot parent and a
  substituted coordination file separately. No arrival may be deleted or
  mistaken for the writer's own staged file. Verify a sentinel outside the
  project and repeat after removing the fault.
- Fail each underlying write, flush, rename and reopen with the process
  still alive. Record whether the current rename completed independently
  of the writer's result. A post-rename reopen failure cannot return A
  as the output of the attempt. A later clean reader still selects B if
  it verifies.
- Record unsupported filesystem assumptions and skipped injections by
  host. A Windows directory flush returning success in the adapter is
  a no-op. The process tests make no assertion about power loss.

## Hosted observations

### First Linux run

The [Ubuntu 26.04 job](https://github.com/nahharris/vibra/actions/runs/52124468739/job/161176788845)
tested `4ebcbb259` on image `20261214.36.1`. All 66 tests in the seven
publication groups passed. The log lists seven contention tests, four
writer interruption sweeps, six failure tests, four boundary checks,
14 reader tests, ten retirement tests and 21 writer tests. This run
predates the explicit sweep counts and substitution reporting.

All five focused filesystem tests passed. The case-sensitive volume
could not exercise two case aliases, one each in `remove_empty` and
`remove_held`. Both focused pair tests passed. The program ran with a
reader hold and exited 7. Rejecting the next response budget preserved
the selected path. The relocated staging executable also exited 7 with
empty standard streams. These are driver observations, with no public
CLI or parity credit.

```text
verified system pair x86_64-unknown-linux-gnu Versions { sdk: "glibc 2.43", compiler: "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0", linker: "GNU ld (GNU Binutils for Ubuntu) 2.46" } archive sha256:6fabf11d798fe34142704d4142989060b441e22d8f201691dc17cafcf28c873a
object sha256:e21054d4dbf256d37a8ebdb2d6451f74bf36110ad4145161521b996a0bf5b4d5 executable sha256:8d2d9c3d93f53df62e83fabe3d5e88e663ce6505c46326d80596833709d76818
manifest sha256:20dbe294a05e10d4a4e5c2749908c96fa0fba48f71823fcc0699e76cfb3dfe1b exit 7
```

### Hosted commands on `f7e0c2258`

The [workflow at the tested commit](https://github.com/nahharris/vibra/blob/f7e0c22580844957086ed3858667f03ba6a392ed/.github/workflows/ci.yml)
fetches the locked dependencies first. The Linux and Windows host jobs
ran the following commands with exit 0. The workspace selection includes
both `vibra-build` and `vibra-fs-scope`. The three focused repetitions
expose the filesystem probes and output digests. They do not add to
the publication counts.

```sh
cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system
cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness
cargo test --locked --offline --workspace --all-targets --all-features --exclude vibra-cli --exclude vibra-workspace --exclude vibra-conformance --exclude vibra-types
cargo test --locked --offline -p vibra-build --all-features --lib -- writer::a_substituted_ guards::acquiring_the_manifest_hold --show-output
cargo test --locked --offline -p vibra-fs-scope --all-features --test it -- retire:: --show-output
cargo test --locked --offline -p vibra-build --all-features --test it -- pair:: --show-output
```

The macOS job includes conformance in its workspace selection, replacing
`--exclude vibra-conformance` with `--no-fail-fast`. Windows and macOS
also ran the following command with exit 0. Each passed three unit and
24 integration tests without a failure or ignored test.

```sh
cargo test --locked --offline -p vibra-workspace --all-features --lib --test it -- build_identity:: build_evidence:: identity::evidence::
```

### Publication results on `f7e0c2258`

| Host | Contention | Crash | Faults | Guards | Reader | Retirement | Writer | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux | 7 | 4 | 6 | 4 | 14 | 10 | 21 | 66 |
| Windows | 7 | 4 | 6 | 4 | 12 | 10 | 18 | 61 |
| macOS | 7 | 4 | 6 | 4 | 14 | 10 | 21 | 66 |

The [Ubuntu job](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858169)
on image `20261214.36.1` again passed all 66 publication tests. All
four interruption sweeps and four writer failure sweeps passed the
per-path assertions above, covering 109 process stops and 107 failures.
The three substitution probes moved the executable, output root and
coordination file successfully. The five filesystem tests passed with
the same two case-alias exclusions. Both pair tests passed. The four
digests and exit 7 matched the first Linux run. These runs do not
establish the [clean checkout comparison](../steps/05.md).

The [Windows job](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858213)
on image `win25-vs2026 20261213.340.1` passed 61 publication tests.
It covered all 109 writer interruptions and 107 injected failures.
The Unix-only tests account for the difference from Linux, with two
owner execute checks and three link or root alias checks. The volume
allowed substitution of the verified executable and coordination file.
It prevented output root substitution, so that injection did not run.
All five filesystem tests passed, including both case alias checks.
Both pair tests passed and the program exited 7.

```text
verified system pair x86_64-pc-windows-msvc Versions { sdk: "10.0.26100.0", compiler: "14.52.37025", linker: "14.52.37025" } archive sha256:5ec1780b96546fd787e3f605499a8f4055ea5b087311f026968d0be91d70c108
object sha256:16ff40493704e7017fd7d65d14eebfb6ccb44c8f3d04c5698f0bd90e8b9937bb executable sha256:254531d1045a0b9826f0d6db93b9226c74f28f2eb75c68bf541dd67bf6d6e339
manifest sha256:e7f918ceeb3419fe6644c409e7012aa86d3531298b1f6184883f590b74e184d2 exit 7
```

GitHub cancelled the [first macOS attempt](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858209)
before assigning an ARM64 runner. The job produced no test observations.

The [macOS retry](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161190075954)
on image `macos26 20261215.0569.1` passed 66 publication tests,
including all 109 writer interruptions and 107 injected failures.
The executable, output root and coordination file substitutions ran.
The five filesystem tests passed, including both case alias checks.
Both pair tests passed and the program exited 7.

```text
verified system pair aarch64-apple-darwin Versions { sdk: "26.5", compiler: "Apple clang version 21.0.0 (clang-2100.1.1.101)", linker: "@(#)PROGRAM:ld PROJECT:ld-1267" } archive sha256:c56d8259ffbf8d0e1e2a392d7f442344adcfd12121e1b2dd342b86eb6099ca39
object sha256:961fbd6e2988981d7657d0bec33672a2e52b19d67a0760f3d2f20f2ca78bb187 executable sha256:83bb32682e2e7d11f5d2a0f7fe050ca6dbb2acaf0bed96b9e4b790266fee17ac
manifest sha256:d239cc008042e01128599056888f7967675cb2fea390499ede2ba8a5529ef25a exit 7
```

### Regression checks

The [run on `f7e0c2258`](https://github.com/nahharris/vibra/actions/runs/52126365279)
includes the per-path count assertions and reports blocked substitutions.
The [Ubuntu lint job](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182857933)
checked 114 briefs and their prerequisites, formatting, Clippy and
documentation. [Windows Clippy](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858231)
passed as well.

The [Ubuntu workspace suite](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858332)
reported 621 integration tests passed and zero failed. Its four ignored
tests were the recursion and stack measurement probes and their two
child entry points.

The conformance integration suites reported
[371 passes on Linux](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858268),
[371 on macOS](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161190075954)
and [370 on Windows](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858482)
with zero failures. On each host the [timing measurement](../../../../../crates/vibra-conformance/tests/it/facts_cost.rs)
was ignored because it requires an isolated run. All six `driver::`
tests passed, including the eight controlled refusals and their repaired
links. These harness checks are separate from the system pair tests.

The [Ubuntu CLI suite](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858201)
reported 418 integration tests passed, zero failed and zero ignored.
The [case for a host without a directory driver](https://github.com/nahharris/vibra/blob/f7e0c22580844957086ed3858667f03ba6a392ed/crates/vibra-cli/tests/it/run_command.rs#L582)
reported `NOT RUN` within its test because Ubuntu supplies that driver.
The [unavailable command test](https://github.com/nahharris/vibra/blob/f7e0c22580844957086ed3858667f03ba6a392ed/crates/vibra-cli/tests/it/unavailable.rs#L9)
still observes exit 4,
`@command.unavailable` and an empty payload for `vibra build`. This
step changes neither corpus cases nor the parity and gap inventories.
The [parity table](../../../../../conformance/native-parity.tsv) still
has 527 rows marked matched in all four columns. Of the 411 rows in
the [capability inventory](../../../../../conformance/native-gaps.tsv),
410 are supported on all three hosts. The remaining row is `command build`,
owned by M3. These counts describe the tables at this commit.

### Hosted corpus

The [Windows](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858336),
[Linux](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161182858404)
and [macOS](https://github.com/nahharris/vibra/actions/runs/52126365279/job/161190075954) runs
on `f7e0c2258` each passed 1,929 cases, with zero failed, unknown or
unavailable. The profile counts were 181 reader, 873 static, 566
interpreter and 309 tooling cases. The interpreter, stepper and native
executor each matched 527 cases, with zero pending, unavailable or
failed. The stepper and native executor agreed across quotas, each
yielding at quota one in 472 cases. All three native baseline checks passed.
The Linux fuzz smoke run reported zero findings in 6,500 iterations
across four targets at depth limit 256.
