# M3 step 13 · Publication and recovery

**Expected observations only.** [Step 13](../steps/13.md) depends on the
merged [build contract](01-build-contract.md). These are hand-derived
cases for the private process tests. No step 13 result or CLI support is
claimed here.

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
| Lock released | B | B | B |
| Cleanup finished | B | B | B |

The table assumes undamaged new bytes. On the last five rows, repeat
with a corrupted B manifest before opening the reader. Expect `none`, A
and A respectively. When a first build leaves a complete, unselected B,
retry with the same bytes and require a fresh path. When previous is the
only usable selection, a writer must never copy damaged current onto it.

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
