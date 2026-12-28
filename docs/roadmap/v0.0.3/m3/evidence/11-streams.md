# Linux random source and closed streams

The [M2 driver audit](../../m2/driver-audit.md#the-random-source) identified
a possible collision between a persistent fallback descriptor and a missing
standard stream. This is a host startup control for [step 11](../steps/11.md).
It adds no executable parity row.

## Expected observations

Use the Linux x86-64 system archive, one required `@entropy` leaf and a
second leaf `@first` for stdin, stdout or stderr. Both are ready at startup,
so [the byte ordering rule](../../../../spec/04-programs-and-packages.md#startup-order)
selects the random source first. Run the linked program in a new process
for every trial. The entry requires a successful one-byte draw before
reporting whether the stream is present.

| Input | Expected observation |
| --- | --- |
| All three streams present | Exit 0, empty streams |
| Selected stream closed, optional | Exit 5, empty streams |
| Selected stream closed, required | Failed startup with `@grant.requiredUnavailable` on `@first`. If stderr itself is closed, require the same status without a diagnostic. |

Run the control with the normal system call and with the Linux runner's
`strace` returning `ENOSYS` and `EPERM` separately for `getrandom` in
the child. Inspect only calls after the executable replaces the shell.
Require the pinned library's zero-length probe to fail, followed by the
readiness open and close of `/dev/random` and a successful open of
`/dev/urandom` that stays open. Check the descriptor returned to
the child. It must exceed 2, including when the stream is closed.
An unavailable random source, a missing tracer or a failure to trace
does not establish this result. Leave the host policy unchanged.

Separately exercise the reservation helper with scripted descriptor numbers
for all eight combinations of missing streams. Require release on an open
error. If the process has no free descriptor (`EMFILE`), keep any numbers
already held until the probe returns. A system call can still provide
randomness without opening a file. These are scripted inputs, not a test
of kernel behavior under descriptor exhaustion.

Run `bash .github/scripts/check-random.sh` on the Linux host job after
building both runtime archives. Require all twelve ordinary launches and
24 forced trials in `a_random_source_never_supplies_a_missing_stream`.
The script checks the distinct combinations of provider, availability,
optionality and error. The missing required stream has Linux status 103.
Require three named reservation tests as well. A zero-test selection
cannot satisfy either check.

Capture the kernel, runner image, tracer and dependency versions, the
original failure and the clean retry. Keep the control separate from
the [existing directory test](../../../../../crates/vibra-build/tests/it/authority_startup.rs).
This measures startup and the length of a draw. The quality of the
operating system's randomness remains a trusted assumption.

## First trial and revised control

The [first Linux job](https://github.com/nahharris/vibra/actions/runs/52196044092/job/161406735709)
used Ubuntu image `20261214.36.1`, kernel `7.0.0-1024-azure`, strace
6.19 and getrandom 0.3.4. After exec the trace showed several refused
nonempty calls and an open of `/dev/urandom` on descriptor 3. There was
no zero-length syscall and no `/dev/random` readiness check. The observation
cannot establish that the provider used the file fallback. A libc call
need not cross the syscall boundary, and other startup code can open
the same file.

Keep all twelve ordinary launches with the system archive. For a
separate control, build the same sources into `target/random-fallback`
with the dependency's `getrandom_test_linux_fallback` configuration.
Never stage that archive in a package. Trace twelve file-backed launches
without injection and another twelve per syscall error. Require the
readiness open, close and retained source in order after exec. Require
an actual injected failure for each error trial. These trials measure
behavior with the fallback selected. They cannot establish that a
particular libc response will select it in a production build.

## Reproduction on the file backend

At `56a3a8661` the [Linux control](https://github.com/nahharris/vibra/actions/runs/52197885230/job/161412655259)
used Ubuntu image `20261214.36.1`, kernel `7.0.0-1021-aws`, strace 6.19
and getrandom 0.3.4. With stdin open, the three trials returned 0 and
the source had descriptors 3, 4 and 4. With required stdin closed, the
ordinary build refused startup as expected. The file backend without
syscall injection opened and closed `/dev/random` at 0, then retained
`/dev/urandom` at 0. The program returned 0 instead of 103. The test
stopped on this first mismatch. The remaining combinations were unmeasured.

| Archive | SHA-256 |
| --- | --- |
| Ordinary system | `0666b358d1555dc139682c03d13b0583f94c59249921371d09a1ea02a947e723` |
| File backend | `be142c52f40d99c1ac07ab5d03e6a83832db58b224a4881ad80e595fad0b0a6e` |

## Where a descriptor can be retained

Admission checks both the [type table](../../../../../crates/vibra-nexus/src/types.rs)
and the [implementation rows](../../../../../crates/vibra-nexus/src/select.rs)
before acquiring any stream. The earlier trace showed a refused 16-byte
request followed by an open of `/dev/urandom` without a matching close.
Seeding Rust hash tables can require such a read. The trace alone does
not identify the caller. Ordered maps and sets now perform those checks
without a seed. Require **every** successful open of `/dev/urandom` after
exec to return a number above 2, even before the provider's readiness check.

The [Linux adapter](../../../../../crates/vibra-host/src/system/random.rs)
holds vacant stream numbers during the first one-byte draw. Linux assigns
the lowest free number to an open. Stop at descriptor 2 or drop the first
file above it. Drop all reservations before the broker acquires another
leaf. An open error other than descriptor exhaustion fails acquisition.
This relies on single-threaded startup and an accessible `/dev/null`
when a vacancy must be reserved. No new device is required on Windows
or macOS.

## Observations after the fix

The [Linux host job](https://github.com/nahharris/vibra/actions/runs/52203694638/job/161431186364)
at `7a49c5b58` used Ubuntu image `20261214.36.1`, kernel
`7.0.0-1024-azure`, strace 6.19 and getrandom 0.3.4. The twelve ordinary
launches passed. All 36 file-backed launches retained descriptor 3.
The observer checked every open of the random source after exec.

| Input across stdin, stdout and stderr | Ordinary | File backend | File backend with ENOSYS | File backend with EPERM | Linux status |
| --- | ---: | ---: | ---: | ---: | ---: |
| Present, required or optional | 6 | 6 | 6 | 6 | 0 |
| Absent, optional | 3 | 3 | 3 | 3 | 5 |
| Absent, required | 3 | 3 | 3 | 3 | 103 |

The required refusal identified `@first` when stderr was open. With stderr
closed there was no diagnostic output. The three scripted reservation
tests passed, covering all eight vacancy masks, release on failure and
retention of prior reservations at the descriptor limit.

| Archive | SHA-256 |
| --- | --- |
| Ordinary system | `b45062dadae4e098e1d228f43ce8db67822dafaab70bc4d73e8edcf325f0177b` |
| File backend | `307f1a6708a38649be1633f59037521c93156b65dcc03d9125b447b6abff44ad` |
