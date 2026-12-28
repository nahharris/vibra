# Procedures, effects and grants

Use a `proc` for code that can perform operations. Its `performs` section lists the nominal operation interfaces it may use. Applying a procedure creates a plan, typed `Intent(R {Operations})`. A procedure value has type `Proc({Parameters} R {Operations})`. A pure `fn` can construct and pass a plan. A `proc` or `test` can run it with `await`. Awaiting the same plan again runs it again. [Checked await examples](../../crates/vibra-cli/reference/examples/awaits.vib)

You can keep a plan in a record or tuple, return it from a helper, or capture it in a closure. Vibra evaluates the callee and arguments once when you build the plan. Each `await` starts a fresh invocation with those values. Dropping an unused plan skips the body entirely. See the [record](../../conformance/cases/RUNTIME/V2-RUNTIME-plan-stored-in-record/tree/tests/run.vib) and [closure](../../conformance/cases/RUNTIME/V2-RUNTIME-plan-returned-through-closure/tree/tests/run.vib) examples.

When composing procedures, the caller’s ceiling has to admit the effects of the plans it awaits. A callback’s effect row must fit the row promised by its parameter type. Use a narrow row to make a callback’s permitted operations clear at the call site.

## Pass authority explicitly

An operation needs both permission in the effect ceiling and a suitable grant value. A grant such as `DirReadText` is sealed and comes from the runtime or a test world. The procedure `joined` in the inventory example accepts a reader and two paths. It awaits `DirReadText.read(reader first)` and then the second read, using `try` to propagate a filesystem error. The same example’s `later` function returns the plan without executing it. [Inventory example](../../crates/vibra-cli/reference/examples/inventory.vib)

Pass only the authority a helper needs. The gate program passes a write-only logging callback to its tally code. Its metrics directory is an optional writer, so the reporting procedure handles `Option.none()` explicitly. The separate reader grant is limited to permitted text files. Requests outside policy and exhausted grant limits produce typed errors, which the program can handle as values. [Gate entry](../../examples/gate/src/gate/main.vib), [gate policies](../../examples/gate/project.vibon)

The same read operation can run immediately or be returned as a plan.
`joined` runs two reads and propagates the first error it encounters.
`later` leaves execution to the caller.

```vibra
use @std.fs.DirReadText enduse

use @std.fs.FsError enduse

use @std.fs.RelativePath enduse

proc joined
  takes {reader: DirReadText first: RelativePath second: RelativePath}
  returns text: Result(Str FsError)
  performs {DirReadText}
  visibility @public
  do
    let head be try await DirReadText.read(reader first) endlet
    let tail be try await DirReadText.read(reader second) endlet
    return Result.ok(value: Str.concat(head tail))
endproc

fn later
  takes {reader: DirReadText at: RelativePath}
  returns plan: Intent(Result(Str FsError) {DirReadText})
  visibility @public
  do
    return DirReadText.read(reader at)
endfn
```

## Bind an entry point

A binary target declares an entry, its admission ceiling, and grant recipes in `project.vibon`. The entry accepts bound authority and returns `ExitCode`. Recipes select resources through providers, declare acquisition dependencies in `after`, and can restrict filesystem names, depth, and actions with a policy. The runtime acquires required grants before calling the entry. Failure to acquire a required grant prevents startup. A refused optional grant reaches the entry as `Option.none()`. An entry parameter may also be a structural record of grants, and records nest: each field is its own leaf, keyed in `grants` by the parameter and the field names, such as `@logs.reader`. The entry receives the record with every leaf in place, and a native build does the same.

The interpreter and native programs use host adapters for console streams, environment, clocks, randomness and [scoped directories](../roadmap/v0.0.3/m2/evidence/06-directory-authority.md). Test worlds provide deterministic fixtures for the gate program. Read the scope of the operation and its error type before assuming that a particular adapter provides it in your environment. Grants limit operations through Vibra’s runtime. [Effects and policies](../spec/03-effects.md), [runtime](../spec/06-runtime.md), [M2 evidence](../roadmap/v0.0.2/m2/exit.md)

## Read clocks and request bytes

With the corresponding grants, await `WallClock.read(wall)` for signed
nanoseconds since the Unix epoch or `MonotonicClock.read(timer)` for
unsigned nanoseconds from the instance’s origin. Both return a `Result`.
In a test world the wall reading stays fixed. The monotonic reading
advances by the configured step and returns `unavailable` on overflow
and every later read.

Await `RandomBytes.generate(random count)` with a `U64` count. A zero
request returns empty bytes without advancing the test generator.
A request beyond the grant’s input budget returns `limitExceeded`.
## Narrowing directory grants

Use `sub` to work below a relative path and `restrict` to add a policy.
Both return a result. Creating a child with `sub` does not check whether
the directory exists. Use `limit` to cap invocations or bytes. Children
share their ancestors’ remaining budgets, so spending through one child
can leave a sibling with `limitExceeded`. The original grant keeps its
policy. `DirStat.stat` returns a kind and byte size on success and a typed
filesystem error for a missing entry. See the [shared budget case](../../conformance/cases/GRANT/V2-GRANT-limit-siblings-share)
and [metadata case](../../conformance/cases/GRANT/V2-GRANT-test-stat-file).
