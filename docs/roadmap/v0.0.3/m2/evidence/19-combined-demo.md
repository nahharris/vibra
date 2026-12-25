# Step 19. Combined demo

[Guide](../steps/19.md) ·
[Driver faults](../../../../spec/06-runtime.md#host-calls) ·
[Traps](../../../../spec/06-runtime.md#traps) ·
[The control `driver`](07-startup-broker.md#the-control-driver)

## The trap variant

`a_wrong_reply_in_the_demo_is_the_same_trap_on_every_executor`, in
`crates/vibra-conformance/tests/it/differential/demo.rs`. The program and the
world are those of `V2-RUNTIME-demo-optional-granted`, unchanged. One call of the
driver is answered with a value of another type after its action ran. It is an
injected defect that no source can cause, and no corpus case.

The interpreter and the stepper run under a driver of the test, `Faulty`. The
linked process of the host's target runs under `driver=wrongReply:<operation>:<n>`
of the harness. The stepper and the process run at both quotas, so each row below
is five runs, all held to one expectation.

| Fault | The `await`, in `src/app/main.vib` | Bytes | Invocation | Entry events before it |
| --- | --- | --- | --- | --- |
| `fs.readText` 2 | the read of `append`, second `await` of the stored plan | 946..979 | 10 | 7, 8 |
| `fs.writeText` 2 | the write of `append`, the same invocation of the plan | 1093..1135 | 11 | 7, 8, 10 |
| `fs.readText` 3 | the last read of `main` | 1898..1931 | 12 | 7, 8, 10, 11 |
| `fs.writeText` 3 | the write of the mirror in `main` | 2155..2201 | 13 | 7, 8, 10, 11, 12 |

The expectation was written from the specification and the source, and committed
in `56d99371e` before the first run. No expected value changed after it. It holds:

- the result `@command.trap`, the code `@runtime.invalidHostValue`, the module and
  the span, and no application code;
- the whole `@targetRun.v2` document otherwise: the seven events of startup and
  the entry events before the fault are the committed ones of the demo, and the
  faulty call has none;
- one dispatch for each call up to the faulty one, that one included;
- the driver's log: four acquisitions, each call once, and `release 4`, `release 3`,
  `release 2`, `release 1`;
- for a process, the status of a defect trap, 1001 on Windows and 101 on Linux and
  macOS, one diagnostic with the code, and yields at a quota of one alone.

Under the same driver without a fault all five runs give the committed expectation
of the demo, six dispatches and the status 0.

The guide says "one `await` of its second module". The module `ticks` has no
`await`: every one is in `main`, so the origins are there.

## The demo itself

`the_demo_matches_in_both_worlds_on_every_executor` has it at both quotas on the
harness, and `executable.rs::the_demo_leaves_its_final_bytes_on_the_system` on the
system archive with real directories. Neither changed.

## Red checks

The fault given to the process alone was altered, and the test failed each time at
the first process. The unaltered build of the same source passed.

| The process gets | Failure |
| --- | --- |
| the fault at the other operation | the origin 1093..1135 for 946..979 |
| the fault one call earlier | the documents differ: the origin is the same `await`, and events 7 and 8 are missing |
| no fault | no diagnostic for `@runtime.invalidHostValue` |

## What was measured

Windows x86_64-pc-windows-msvc. The tests follow the host: `native_target` decides
whether the process runs, and a host without one prints NOT RUN. Linux and macOS
are measured by the CI of the pull request, not here. No inventory cell moved.
