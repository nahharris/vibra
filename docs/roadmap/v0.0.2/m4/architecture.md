# v0.0.2 M4: architecture

M4 runs one slice of the checked language on three executors: the reference
interpreter, the execution-IR stepper, and a linked Windows executable. This
document says what each native crate is and becomes, where each mechanism
lives, why the three executors agree, how one case reaches the three, what
the earlier milestones left to this one, and what can go wrong. It is
written against the rulings of the [questions](spec-questions.md), and a
row that depends on one names it.

Three decisions shape everything below.

1. **One authority.** Every host operation of every executor passes the one
   broker of `vibra-host` through the trait `HostContext` of
   `vibra-ir::authority`. Native code adds no policy, no counter, no trace
   writer, and no startup order of its own.
2. **One launch sequence and one observation writer.** Admission, startup,
   the run of the entry, release, and the `@targetRun.v2` document are one
   function of `vibra-host`, parameterised by the executor. `vibra run`, the
   stepper, and the launcher of an executable call it.
3. **One difference between the stepper and generated code.** Both run on
   the Nexus context through the same transfers; they differ only in what
   implements a step.

## 1. The native crates

Every native crate compiles against `vibra-ir`, `vibra-native`,
`vibra-host`, and `vibra-diagnostics`, with the dependency graph of
section 2. No form of `vibra-ir` lowers yet, and no command runs a native
executor until the lowering, instruction, and launcher steps land.

| Crate | Status | What it does today | What the slice needs |
| --- | --- | --- | --- |
| `vibra-lower` | changed, body rewritten | `lower(&vibra_ir::CheckedProgram)` walks reachable bodies with work lists and refuses every form by name (`form::ALL`), distinguishing one-arm irrefutable `match` from multi-arm `match` | `lower_with_leaves(&vibra_ir::CheckedProgram, leaves)`, and `lower` for an entry without parameters: the slice's forms of section 2, every other form of the checked IR refused by name before any instruction exists, the closed list bound to the IR's own variants; work lists, no recursion on nesting |
| `vibra-exec` | changed | The execution IR (functions, blocks, slots, eleven instructions, eight terminators), its print-only text form, `InstKind`/`RULES`, and the verifier checking arities, cell classes, and ownership over `vibra-ir` origins, traps, and intrinsics (`List`, no `Union`, no `Host`) | The plan instruction and a callee that is a plan; an entry with parameters and the grant class; the grant and the reply shape on `Host`; verified intrinsic rules |
| `vibra-nexus` | changed | The context (frames on a cell stack, the transfers, module values, `&mut dyn HostContext`), the store on `vibra-native`'s arena, integer arithmetic, the dispatcher and its quota, admission of the ABI and registry major 2, the two defect traps | The host transfer in the order host, accept, advance, commit; grants as sealed objects; plans and invocation ordinals in frames; the entry run as an `Entry` |
| `vibra-nexus-eval` | kept, extended | The stepper: `Evaluator` holding `Verified`, implementing `Code`; rejects any kind outside `STEPPED` by name and maps every other instruction to a context method | An arm for each new instruction, in the step that defines it |
| `vibra-codegen` | changed | Cranelift for x86-64: one native function per IR function with the step signature, every instruction one call of a bridge routine, the descriptor as read-only data. Deterministic. Rejects any kind outside `GENERATED` by name | An arm for each new instruction; the descriptor with the launch record, the entry shape, the origin table's digest, and the target constants, without the error-variant flag |
| `vibra-nexus-bridge` | changed | The C ABI (`ROUTINES`), the descriptor type, admission of a descriptor, the launcher taking `&mut dyn HostContext` from callers, the static archive | A routine for each new instruction; admission of every fact of [Q8](spec-questions.md#q8-what-admission-checks-and-where-the-facts-are-carried); the launcher on the launch sequence of `vibra-host`, with the statuses of [Q9](spec-questions.md#q9-the-exit-status-of-each-ending); the harness writing `@targetRun.v2` |
| `vibra-build` | changed | Discovers the MSVC linker and the Windows SDK without `PATH`, writes the object, runs the link command. `build_executable` takes `&vibra_ir::CheckedProgram`. No test links | `build_target` from a prepared target of a closed snapshot; the four refusals as diagnostics; a test that links and runs |
| `vibra-native` | kept | The shared native algorithms over the arena layout of `vibra-ir` (arena, numbers, UTF-8). Backs `vibra-nexus::store` | The slice's intrinsic rows call it |
| `vibra-actors` | kept, untouched | The actor kernel, with no dependency | Nothing: actors are the concurrency release's |

A construct the old lowering admitted and the slice does not is named in
the gap inventory, never dropped: indirect calls and closures,
the unchecked integer operations, `if`, and every form of the old
`form::ALL` that the new IR still has. The old suite's tests listed in the
[remainder](../../nexus/x2-01-remainder.md) have no home in the tree; each
row of that list that names a behaviour of the slice is a row of a step
below, and each other row is a row of the gap inventory with its owner.

## 2. Where each mechanism lives

### The slice

The slice is the set of checked-IR forms the fixture of
[Q10](spec-questions.md#q10-the-fixture-and-its-file-operation) needs. It is
closed: the lowering holds it as one list, and every `Expr` variant, call
target, construction, and body kind outside it has a name in the refusal
list.

| Checked form | Lowered as |
| --- | --- |
| a checked literal of `Bool`, `U8`, `Str`, `Void` | a scalar or a constant reference |
| a read of a module value, including the prelude's `true` and `false` | a Global transfer runs the initializer function once on the first read |
| a variable, `let`, a sequence, `return` | slots, moves, and a Return transfer |
| `let … else` and a pattern of one case or one wrapper | a variant test, a branch, cell reads |
| a one-arm `match` whose pattern cannot fail (such as an irrefutable destructuring `let` over one wrapper or one case); a `match` of two or more arms stays refused under its own name | cell reads and slot bindings |
| construction of a wrapper, a case, a list | a build instruction; a wrapper whose type has an invariant with a consequence builds its `Result` after the predicate |
| a direct call of a `fn` | a Call or TailCall transfer |
| a contract call whose implementation is known statically | a direct call of that member: a source body, an intrinsic body, or a host body |
| an intrinsic of the slice's rows (`fs.validNames`, `u8.equal`) | the intrinsic instruction |
| a call whose callee is a `proc` | the plan instruction: nothing runs |
| `await` | a Call transfer whose callee is a plan; in tail position a TailCall transfer |
| a host-bound member | a function whose body is one Host transfer |
| an entry guard and an exit guard with a consequence | blocks: predicate, branch, consequence, Return ([Q13](spec-questions.md#q13-the-lowered-form-of-a-guard-and-what-no-code-shows)) |
| a discharged bare guard | nothing: the checked IR has no node for a bare guard |
| the entry with grant leaves and optional leaves | a function with parameters of the grant class, filled by the launcher |

### Mechanisms

| Mechanism | Crate and module | Notes |
| --- | --- | --- |
| lowering | `vibra-lower` (`lib.rs`, and one module per family) | reads `CheckedProgram::for_entry`; a pre-pass over the reachable functions refuses the first form outside the slice; variant indices come from the checked types |
| execution IR and verifier | `vibra-exec` (`lib.rs`, `verify.rs`, `text.rs`) | every new instruction has a verification rule with accepted and rejected tests |
| stepper | `vibra-nexus-eval` | `Evaluator` implements `Code` |
| code generation | `vibra-codegen` (`function.rs`, `services.rs`, `descriptor.rs`) | the only crate that depends on Cranelift |
| runtime | `vibra-nexus` (`context.rs`, `store.rs`, and new `reply.rs`, `entry.rs`) | no dependency on `vibra-host`, `vibra-fs-scope`, or a compiler crate |
| bridge | `vibra-nexus-bridge` (`routines.rs`, `abi.rs`, `admission.rs`) | the foreign ABI; each routine is one context method |
| scheduler and quota | `vibra-nexus::run` | one step per unit of quota ([Q11](spec-questions.md#q11-a-step-a-quota-of-one-and-where-a-boundary-falls)); the entry loop re-enters until the run ends |
| guards | `vibra-lower` only | no instruction, no runtime support |
| plans | `vibra-exec` (the plan instruction, `Callee::Plan`), `vibra-nexus` (the intent kind, ordinals in frames) | a plan is immutable; an `await` allocates the next ordinal |
| grants | `vibra-nexus` (a sealed object naming an entry of the context's token table) | no instruction builds one; the launcher installs them |
| host calls | `vibra-nexus::Context::host` over `HostContext` | arguments are read from the arena into `HostArgument`; the reply is written through the terminator's reply shape |
| launch sequence | `vibra-host::launch` (new) | admit, start, enter, release; the one writer of `@targetRun.v2`, with the result and trap types it writes, and its one reader; the wrapper that records dispatches |
| launch record | `vibra-host::launch_data` (new), `vibra-host::recipe` | the canonical bytes an executable embeds, with their decoder |
| launcher and profiles | `vibra-nexus-bridge` (`launcher.rs`, `harness.rs`, `entry.rs`) | `system` on the system driver; `harness` on the world driver |
| audit trace | `vibra-host::trace`, unchanged | written by the broker from requests and replies, never from an executor's values |
| entry and exit status | `vibra-nexus::entry` (the run of the entry), `vibra-nexus-bridge::launcher` (the status) | the status is a function of the ending's category, by one table for both profiles ([Q9](spec-questions.md#q9-the-exit-status-of-each-ending)) |
| build and link | `vibra-build` (`pipeline.rs`, `toolchain.rs`, `link.rs`) | from a prepared target; MSVC discovered, never from `PATH` |
| portable semantic inputs | `vibra-workspace::identity::build` (new) | the `@buildIdentity.v2` record and its hash from a closed snapshot ([Q3](spec-questions.md#q3-the-portable-semantic-inputs)) |
| differential harness | `vibra-conformance::differential`, `vibra-conformance::parity` (new) | drives the three executors from one case |

### Data that crosses a crate boundary

In `vibra-ir::authority`, beside `HostContext`:

```rust
/// How the run of an entry ended: the three endings chapter 06 gives a
/// program that was entered.
pub enum Entered {
    /// The entry returned this `ExitCode`.
    Returned(u8),
    /// A defect trap, with the origin of the failing operation when known.
    Trap { trap: Trap, origin: Option<SourceOrigin>, message: String },
    /// Memory exhaustion: a host event.
    MemoryExhausted,
}

/// An executor of a checked entry: the one thing that differs among the
/// interpreter, the stepper, and generated code.
pub trait Entry {
    /// An ending only this executor has. `Infallible` for one with none.
    type Other;
    /// Runs the entry with each leaf bound to its grant or to absence, its
    /// own invocation being `first_invocation`.
    fn enter(
        &mut self,
        bindings: &[(String, Option<GrantToken>)],
        first_invocation: u64,
        host: &mut dyn HostContext,
    ) -> Result<Entered, Self::Other>;
}
```

`Run`, the entry of the stepper and of generated code, has `Other =
Infallible`: by its type a linked executable has the three endings and no
fourth. The entry returns `ExitCode` as any function does: a wrapper object
whose one cell is a `U8`. A run that completes with any other value is the
trap `@runtime.invalidCheckedProgram` with no origin, on `Run` as on the
interpreter's entry: the checker gave the entry its result type, so such a
value is a defect of the toolchain. The interpreter's entry has two endings
of its own, which stay in
`vibra-workspace`: the program is unavailable on it, and a tool limit
stopped it (its reduction budget, or a value it cannot carry). They are the
two cases of `vibra_workspace::run::ToolEnding`, as which `run_with` takes
the own ending of any executor.

In `vibra-host::launch`:

```rust
pub struct LaunchInputs<'p> {
    pub plan: &'p BindingPlan,
    pub shape: &'p EntryShape,
    pub ceiling: &'p Row,
    pub header: TraceHeader,
}
pub enum Ending<O> {
    Refused(AdmissionRefusal),
    StartupFault(HostFault),
    StartupFailed,
    Entered(Entered),
    Other(O),
}
pub struct Launched<O> {
    pub ending: Ending<O>,
    pub record: StartupRecord,
    pub trace: AuditTrace,
    pub log: Vec<String>,
}
pub fn launch<D: Driver, E: Entry>(
    inputs: &LaunchInputs<'_>,
    driver: &mut D,
    entry: &mut E,
) -> Launched<E::Other>;

/// The `result` of an observation; its atoms are those of chapter 05.
pub enum CommandResult { /* the seven variants `vibra-workspace` has */ }
/// The `trap` of an observation.
pub struct TrapRecord { pub trap: Trap, pub origin: Option<SourceOrigin> }
/// The parts of one `@targetRun.v2` document.
pub struct Observation<'a> {
    pub result: CommandResult,
    pub application_code: Option<u8>,
    pub stdout: &'a [u8],
    pub stderr: &'a [u8],
    pub startup: &'a StartupRecord,
    pub trap: Option<&'a TrapRecord>,
    pub trace: &'a AuditTrace,
}
/// The one writer of `@targetRun.v2`.
pub fn document(observation: &Observation<'_>) -> String;
/// The one reader of `@targetRun.v2`: its fields under their closed schema,
/// its trace by `trace::decode`.
pub fn decode_target_run(source_id: Option<&str>, bytes: &[u8])
    -> Result<DecodedTargetRun, String>;
/// The result, code, and trap record of a shared ending.
pub fn observed(ending: &Ending<Infallible>)
    -> (CommandResult, Option<u8>, Option<TrapRecord>);
/// The diagnostic of a shared ending: its code, its location, its message.
pub fn diagnostic(
    ending: &Ending<Infallible>,
    startup: &StartupRecord,
    target: &SourceOrigin,
) -> Option<Diagnostic>;

/// One call of `HostContext::host` by an entry.
pub struct Dispatch { pub op: HostOp, pub invocation: u64, pub room: u64 }
/// An `Entry` that runs another and records every dispatch it makes.
pub struct Watched<'e, E> {
    pub entry: &'e mut E,
    pub dispatches: Vec<Dispatch>,
}
impl<E: Entry> Entry for Watched<'_, E> { type Other = E::Other; /* … */ }
```

The writer takes the parts of a document and not a launch, so that every
ending `vibra run` writes today is written by it: the four shared endings,
through `observed`; the interpreter's two own endings; and the endings that
never reach a launch (no target or an ambiguous one, a check that did not
accept, a defect found before startup), which `vibra-workspace` gives the
empty startup record and the empty trace it gives them today. `RunOutcome`
keeps its fields and `RunOutcome::document` is one call of `document`.
`CommandResult` and `TrapRecord` live beside the writer because the writer
names them: `vibra-host` already depends on `vibra-ir`, `vibra-syntax`, and
`vibra-diagnostics`, which is all the two types and the span record need,
and `vibra-workspace`, which already depends on `vibra-host`, re-exports
them from `run`, so no crate that names them today changes an import.

`diagnostic` is the one place that decides the code and the location of a
shared ending: `@tool.unavailable` or the refusal's code at the target's
name in the project file; `@grant.requiredUnavailable` or
`@grant.acquisitionFailed` at the recipe of the leaf that stopped startup;
`@runtime.memoryExhausted`, and `@runtime.invalidHostValue` for another
fault of startup, at `0..0` with no source; a trap's code at its origin. A
return has none. `PreparedTarget` calls it for `vibra run`, and the
launcher calls it for the diagnostic of an exit, so the two cannot differ.

`Watched` hands the entry it wraps a `HostContext` that records one
`Dispatch` and forwards every member to the broker's. It holds no
authority and decides nothing; it is the one place a submission is counted
([Q12](spec-questions.md#q12-the-identity-of-a-submission)), in the test's
process for the interpreter and the stepper and inside the harness archive
for generated code. The `system` profile never names it. Its list holds
the entry's dispatches, from the entry's ordinal on: a startup read is the
launch sequence's and passes through no entry. Across executors two lists
are compared as pairs of `op` and `invocation`; `room` is an executor's own
measure and is read within one run only.

In `vibra-nexus-bridge::launcher`:

```rust
/// How a process of either profile ended: every ending an executable has.
pub enum Exit {
    /// Admission refused the descriptor: one of `ADMISSION_FACTS`.
    Refused(Refusal),
    /// The launch sequence ran and ended.
    Launched(Ending<Infallible>),
}
/// The status of each ending: the table of Q9.
pub const fn exit_status(exit: &Exit) -> u32;
```

`exit_status` is a `match` with no wildcard, so the 1004 of a refused
descriptor is a row of the one table and no constant beside it.

In `vibra-host::launch_data`:

```rust
/// What an executable embeds to start: section 2, "launch record".
pub struct LaunchRecord {
    pub target: String,
    /// Where the project file names the target: the location chapter 07
    /// gives a diagnostic of the target, carried as an origin is.
    pub target_origin: SourceOrigin,
    pub revision: String,
    pub library: StdlibIdentity,
    pub row: Row,
    pub ceiling: Row,
    pub leaves: Vec<RecordedLeaf>,
}
pub struct RecordedLeaf {
    pub name: LeafName,
    pub interface: HostInterface,
    pub optional: bool,
    pub recipe: String,
    pub recipe_identity: String,
}
pub fn encode(record: &LaunchRecord) -> String;
pub fn decode(bytes: &[u8]) -> Result<(LaunchRecord, BindingPlan, EntryShape), RecordError>;
```

In `vibra-exec`:

```rust
pub enum Inst {
    // … the instructions that exist, and:
    Plan { dst: Slot, function: FuncId, captures: Vec<Slot> },
}
pub enum Callee {
    Direct(FuncId),
    Indirect(Slot),
    /// An `await`: the plan's slot and the origin of the `await`.
    Plan { plan: Slot, origin: OriginId },
}
pub struct ReplyShape { pub ok: u32, pub err: u32, pub cases: Vec<(&'static str, u32)> }
pub enum Terminator {
    // … the transfers that exist, and, in its new form:
    Host { op: HostOp, grant: Slot, args: Vec<Slot>, shape: ReplyShape,
           dst: Slot, resume: BlockId },
}
pub struct EntryParam { pub leaf: String, pub optional: Option<(u32, u32)> }
```

`Program` gains `entry_params: Vec<EntryParam>`: for each parameter of the
entry its leaf and, for an optional leaf, the variant indices of `some` and
`none` in the checked `Option`. A frame of `vibra-nexus` gains the
invocation ordinal, the parent's ordinal, and the origin of the `await`
that started it; the Host transfer reads the three from its frame.

In `vibra-nexus::entry`:

```rust
/// The runtime's form of `vibra_exec::EntryParam`, with the same two fields:
/// `vibra-nexus` does not depend on the execution IR, and the evaluator and
/// the bridge convert.
pub struct EntryParam { pub leaf: String, pub optional: Option<(u32, u32)> }
/// The run of a verified program's entry: an `Entry` for any `Code`.
pub struct Run<'c> {
    pub code: &'c dyn Code,
    /// The entry function, and the slots of its frame.
    pub entry: u32,
    pub slots: u32,
    pub quota: u64,
    pub limit: u64,
    pub globals: u32,
    pub params: &'c [EntryParam],
    pub origins: &'c [SourceOrigin],
}
impl Run<'_> {
    /// The run in a context the caller made, which then holds what the run
    /// left: its trap record, its counters, and a result that is no
    /// `ExitCode`.
    pub fn enter_in(
        &self,
        ctx: &mut Context<'_>,
        bindings: &[(String, Option<GrantToken>)],
    ) -> Entered;
}
impl Entry for Run<'_> { /* … */ }
```

`Run` builds the context on the given `HostContext`, installs each bound
grant as a sealed object, builds `Option` values through the recorded
indices, enters the entry's frame with the given ordinal, calls
`vibra_nexus::run` with the quota until the run no longer yields, and maps
the outcome: a completed run to `Entered::Returned` of the `U8` in the
`ExitCode` wrapper the entry returned, which `Run` releases, a
trap to its code and the span record of its origin ordinal, exhaustion to
`MemoryExhausted`. The stepper passes an `Evaluator` as the code; the
launcher passes the generated functions.

In `vibra-workspace::run`, `prepare` becomes public as `prepare_target`,
answering a `PreparedTarget` with the checked program, the binding plan, the
entry shape, the ceiling, the header, and `run_with(driver, entry, output)`,
which every caller of the launch sequence uses. The interpreter's `Entry`
lives there: it builds the entry's arguments from the signature and calls
`vibra_interp::run_entry`. It answers a trap for arguments it cannot build
(`@runtime.invalidHostValue`, no origin), for a result that is no
`ExitCode` (`@runtime.invalidCheckedProgram`, no origin), and for a
conflicting fixture (`@runtime.invalidHostValue`, with its origin), each as
`vibra run` reports it today; the diagnostics of an ending, the program's
result, and the limits reached stay fields of `RunOutcome`, filled there,
the diagnostic of a shared ending from `vibra_host::launch::diagnostic`.
Where the interpreter knows more than a shared ending holds (the budget
that was exhausted, the fixture that conflicts), it leaves its exact
diagnostic with the `PreparedTarget`, and `run_with` reports that one in
the place of the seam's, for the interpreter run plain or watched alike.

### How an instruction lands

An instruction, or a property of a program an executor must support,
lands in two steps: first its definition, its verification rule with
accepted and rejected programs, its context method, and its stepper arm;
then its generated code and its bridge routine
([Q21](spec-questions.md#q21-when-a-new-instruction-arrives)).
The tree compiles and passes between the two because of five things that
step 02 puts in place:

- `Inst`, `Terminator`, `Callee`, `ObjectKind`, and `InstKind` are
  `#[non_exhaustive]`, and `Program` and `Function` are built through
  constructors, so a variant or a field added in `vibra-exec` breaks no
  other crate's build;
- `vibra_exec::InstKind::example` answers one small verified program per
  kind. It is a total `match` inside `vibra-exec`, so the runtime half
  that adds a kind adds its example or does not build, and a test of
  another crate that iterates the kinds, the generator's first, covers a
  new kind with no change of its source;
- a runtime half changes the signature of no public item of `vibra-nexus`
  or `vibra-exec` that `vibra-codegen` or `vibra-nexus-bridge` names: it
  adds items, variants of those enums, and fields behind those
  constructors, and nothing else, so the generator's crates build
  unchanged while their own steps run beside it;
- `vibra_exec::InstKind::ALL` lists every kind, `vibra_nexus_eval::STEPPED`
  the kinds the stepper runs, and `vibra_codegen::GENERATED` the kinds the
  generator emits; each executor has one arm that rejects, by name, a
  program holding a kind outside its list, before it runs or emits
  anything;
- the lowering emits only kinds of `GENERATED`.

Between the halves `GENERATED` is a proper subset of `STEPPED`; at the
semantics gate the three lists are equal, and row I4 is the test of that
equality. The Host transfer of the old execution IR carried no grant; it
leaves the execution IR in step 02, with the old dispatch in step 05, and
returns whole in steps 21 and 22.

### Changes in existing crates

| Crate | Change | Kind |
| --- | --- | --- |
| `vibra-ir` | `authority::{Entry, Entered}`; the arena kind codes of a grant and of a plan | additive |
| `vibra-host` | `launch`, `launch_data`, `recipe::decode`; the sequence, the document writer, `CommandResult`, and `TrapRecord` move in from `vibra-workspace::run`, which re-exports the two types | additive, and one move with no change of behaviour |
| `vibra-workspace` | `run.rs` calls `vibra_host::launch`; `prepare_target` and `PreparedTarget` are public; `identity::build` | a move, an exposure, an addition |
| `vibra-conformance` | `differential`, `parity`, the M4 data table of the audit engine, the architecture table | additive |

M4 does not restructure `vibra-interp`, `vibra-types`, `vibra-resolve`,
`vibra-syntax`, `vibra-fmt`, `vibra-schema`, `vibra-cli`, `vibra-fs-scope`,
or the broker, the drivers, the policies, the trace, and the startup of
`vibra-host`. A defect found in one of them is reported and fixed by its
owner's rules, not reshaped to fit the native path.

### The dependency graph

Steps 02 and 05 set the edges their retyping needs, each in a manifest it
owns: the native crates' edges to `vibra-ir` and `vibra-native`, and in
step 02 the test edge of the bridge to `vibra-ir`, an edge of the graph
below. Step 07 sets every other edge but two of `vibra-build`, which step
26 sets with what they are for: `vibra-diagnostics`, and the bridge for its
tests. No other step edits a manifest, the lock file, or the architecture
table:

```text
vibra-exec          -> vibra-ir
vibra-lower         -> vibra-exec, vibra-ir
vibra-nexus         -> vibra-ir, vibra-native
vibra-nexus-eval    -> vibra-exec, vibra-ir, vibra-nexus
vibra-nexus-bridge  -> vibra-nexus, vibra-ir, vibra-host
vibra-codegen       -> vibra-exec, vibra-ir, vibra-nexus-bridge
vibra-build         -> vibra-codegen, vibra-exec, vibra-lower, vibra-ir,
                       vibra-host, vibra-workspace, vibra-diagnostics
vibra-conformance   -> (its M3 edges), vibra-build, vibra-lower,
                       vibra-exec, vibra-nexus, vibra-nexus-eval, vibra-host
```

Test-only edges: the tests of `vibra-build` name the bridge, to admit the
descriptor of an object; the tests of `vibra-lower` name
`vibra-workspace`, `vibra-nexus`, `vibra-nexus-eval`, and `vibra-host`, so
that a lowered program is stepped and compared with the interpreter in the
crate that lowered it; the tests of `vibra-nexus-eval` name `vibra-host`,
so that the Host transfer is tested on the real broker; the tests of
`vibra-codegen` name `vibra-nexus-eval`, so that the routine table reads
the stepper's side; the tests of the bridge name `vibra-exec` and
`vibra-nexus-eval`, to compare its routines with the stepper. The tests of
every one of these crates but `vibra-build` and `vibra-nexus` also name
`vibra-diagnostics`, for spans and codes. The architecture test holds each of
these edges to the `dev-dependencies` section.

The graph has no cycle: `vibra-workspace` depends on no native crate, and
`vibra-nexus` depends on neither `vibra-host` nor a compiler crate, in any
section of its manifest.

## 3. Why the three executors agree

The reference is the interpreter over the checked IR. The stepper is a
second machine over the execution IR that lowering produces; generated code
is the stepper's machine with its step function compiled. The argument has
four parts, each resting on a theory that says what a test can and cannot
show.

- **Lowering preserves meaning** on the slice (a forward simulation from the
  checked program's reduction to the execution IR's transitions: every
  labelled transition of one is matched by the other, where the labels are
  the host dispatches and the ending). This is held by differential
  testing over the slice's cases at every position, not by a proof and not
  by translation validation; the verifier establishes well-formedness of
  the lowered program (references, classes, ownership), which is type
  safety of the target and no statement about the source.
- **The stepper and generated code are one machine** (the same transfer
  functions over the same context: generated code is a specialisation of
  the stepper's interpreter loop, the first Futamura projection done by
  hand). Their agreement reduces to each instruction calling its routine
  with its operands, which a table bound to the instruction list holds.
- **The schedule is not observable** (small-step semantics with a
  stuttering scheduler: the quota adds silent steps between labelled
  transitions and reorders none). It is held by running every case at a
  quota of one and unbounded on the two executors that have a scheduler.
- **Each host operation is dispatched once** (exactly-once as at-most-once
  dispatch with an atomically advancing continuation; no operation is
  assumed idempotent, every one being `@once`). It is held by the step
  protocol, by the broker's pending receipt, by a record of every dispatch
  at the boundary, and by a bounded invocation limit that makes a
  duplicate observable where no record can be read.

Authority is not part of the comparison's argument: it is shared code
(complete mediation by one reference monitor), so a row shows that no
second path exists rather than that two paths agree.

In the table, `ATK-` names a host test and `V2-` a corpus case; the number
in brackets is the step whose guide holds the row.

| # | Invariant | Enforced by | Re-validated by | Rows | It fails only if |
| --- | --- | --- | --- | --- | --- |
| I1 | The stepper and generated code perform each instruction through one context method | the bridge routines and the stepper's arms call the same methods of `Context` | a table over the instruction list naming the method of each | `ATK-native-routine-table` [14] | a routine and the stepper's arm call different methods and the table's test is wrong |
| I2 | Only a verified program is stepped or emitted | the type `Verified` is the only input of `emit` and `Evaluator::from_verified`, and the field `Evaluator` holds (`Evaluator::new` verifies through `verified` before constructing one) | accepted and rejected programs for every new rule, and for a parameter's class through each way its value moves: a join, a loop, a call, an `await`, and a tail call | `ATK-native-verify-intrinsic` [12], `ATK-native-verify-grant` [15], `ATK-native-verify-plan` [17], `ATK-native-verify-host` [21], and of `vibra-exec`: `every_parameter_that_reaches_a_join_is_held_to_its_use`, `an_answered_parameter_has_the_class_of_its_argument`, `a_tail_call_answers_what_its_callee_returns`, `a_plan_keeps_the_class_of_its_answer_on_its_way_to_the_await`, `a_plan_has_no_parts_to_read`, `an_option_of_the_entry_has_the_two_indices_of_an_option` | the verifier accepts an ill-formed program of a shape no rejected test has |
| I3 | A program outside the slice is refused whole, by name, before any instruction exists | the lowering's pre-pass over the reachable functions | the closed list is compared with the checked IR's own variants | `ATK-native-form-list-closed` [11], `ATK-native-refused-before-lowering` [11] | a new IR variant is added with a wildcard arm in both the lowering and the list's test |
| I4 | At the first gate after the step that makes a kind emittable (and at every gate thereafter), that kind has a verification rule, a stepper arm, and generated code | each half-step's tests; before a kind becomes emittable, every executor rejects it by name | one test reads the instruction list and finds each part | `ATK-native-instruction-parts` [22] | an instruction is emitted through an arm the test does not reach |
| I5 | No stage uses host stack in proportion to the program | work lists in the lowering, the verifier, and the generator; frames in the context | a body at the source nesting limit and a sequence of 100,000 statements, on a thread with a 256 KiB stack | `ATK-native-lower-iterative` [11] | a recursion is introduced on a path the two inputs do not take |
| I6 | A `requires C else V` evaluates `C` once, on false evaluates `V` once, skips the body and the `ensures`, and never traps | the lowering's entry-guard blocks | the three executors on a false guard; the lowered function read for a trap terminator | `V2-RUNTIME-slice-guard-refuses` [06], `ATK-native-guard-no-trap` [19] | the lowering and the interpreter both evaluate the consequence wrongly in the same way |
| I7 | A bare guard leaves no code: the checked IR has no node for one, and the checker accepts none that is unproved | the type of a checked function, which holds only guards with a consequence; the checker's `@contract.unproved`; the lowering reads a checked function by naming every field | the whole lowered program, caller included, of a source whose bare guard is discharged equals that of the guard-free source; the corpus case of an unproved bare `requires`; a field added to the checked function stops the lowering's build | `ATK-native-bare-guard-no-code` [19], `V2-CONTRACT-bare-requires-unproved` (M2) | the checked IR records a bare guard somewhere other than a field of the function |
| I8 | An `ensures C else V` binds the candidate, evaluates `C` once, on false returns `V` once and is not entered again | the lowering's exit block | the three executors where the consequence differs from the candidate | `V2-RUNTIME-slice-exit-guard-replaces` [06], `ATK-native-exit-guard-once` [19] | a second exit path bypasses the exit block and no case returns through it |
| I9 | Building a plan runs nothing; each `await` is a new invocation; a plan is never changed | the plan instruction allocates and does nothing else; an `await` is a Call transfer | two awaits of one plan give two events; the plan's bytes are equal before and after | `V2-RUNTIME-slice-reads-twice` [06], `ATK-native-plan-build-inert` [17], `ATK-native-plan-immutable` [17] | the context mutates a plan through a path the byte comparison does not cover |
| I10 | Ordinals and parents are those of the interpreter, a tail `await` included, from the first ordinal the launch sequence gives the entry | the Call and TailCall transfers allocate the ordinal and read the parent before the frame changes; `Run` numbers from the ordinal it is given | the trace of the three executors, whose entry is invocation 2 after a startup read; a tail `await` of a host member inside an awaited procedure (`readDirect` awaited by `readOnce`) so the host event's `parent` directly observes the tail-awaiting body's ordinal beside a plain `await`; `Run` started at 1 and at 5 | `ATK-native-tail-await-parent` [17], `ATK-native-entry-ordinal-given` [17], `V2-RUNTIME-slice-tail-await` [06], `V2-RUNTIME-slice-reads-twice` [06] | evaluation order differs on a form outside the slice's cases |
| I11 | Every host operation of native code passes the one broker | `vibra-nexus` holds `&mut dyn HostContext` and depends on no host crate; the bridge reaches the system only through `vibra-host` | the architecture table; a scan of the bridge's source for ambient reads | `ATK-native-authority-single-path` [07], `ATK-native-bridge-no-ambient` [23] | a new dependency edge is added together with its row of the architecture table |
| I12 | A host call is dispatched, its reply accepted, its continuation advanced, and only then committed; a failure before the commit appends no event | `Context::host` | a reply too large for the room; a trap after the commit keeps the event | `ATK-native-commit-after-advance` [21], `ATK-native-reply-too-large-no-event` [21] | the order is changed in the context and in both tests' expectations |
| I13 | At most one dispatch carries an invocation ordinal, at any quota | a step is entered at a block's start and the Host transfer ends its block; a run starts at ordinal 1, with its first startup read or its entry, and takes one more for each `await`, so it cannot reach the largest `U64`, where the count would stop | `Watched` records every dispatch of the entry on the three executors, the generated code's inside the harness executable, and the lists are compared as pairs of operation and ordinal; a limit of exactly the program's host awaits, on the system executable too | `ATK-native-submit-once-quota-one` [32], `V2-RUNTIME-slice-limit-exact` [06], `ATK-native-yield-every-checkpoint` [32] | a second dispatch bypasses the `HostContext` the entry was given, which I11 forbids |
| I14 | A grant in native memory cannot be made from other values, and a stale one is a defect trap | the verifier's class rule; the sealed kind, which no instruction builds | a program that builds the kind is rejected; a released token traps | `ATK-native-grant-forged` [15], `ATK-native-grant-stale` [21] | the verifier and the store both treat the sealed kind as an ordinary object |
| I15 | The launch record decodes to the plan it was encoded from, and a record that is corrupt or edited in part is refused; the check is of integrity, not of approval | `launch_data::decode` recomputes every recipe identity | encode then decode over every provider and policy shape; one changed byte | `ATK-native-recipe-roundtrip` [13], `ATK-native-launch-record-tampered` [13] | the encoder and the decoder share a mistake that preserves the identity's bytes |
| I16 | Startup order, statuses, and reverse release on every ending are those of `vibra run` | `vibra_host::launch`, the one sequence; `start`, `release`, and `Started` are private to `vibra-host` outside its `testing` feature | the M2 run cases through the moved sequence; a scan of the source of every other crate for the three names, as paths, as imported names, and behind an alias of the module; a refused required leaf and an absent optional one on the three executors; release on a trap and on exhaustion in the launcher | `ATK-launch-sequence-single` [03], `V2-RUNTIME-slice-required-refused` [06], `V2-RUNTIME-slice-optional-absent` [06], `ATK-native-release-every-ending` [23] | a crate enables the `testing` feature of `vibra-host` and starts or releases under a spelling the scan does not read |
| I17 | Admission decides before any startup event, acquisition, or step, and names the first mismatch in one order: the eight facts of `ADMISSION_FACTS`, before any driver is built, then the driver requirements, which the launch sequence's admission decides for every executor | `admission::admit` iterates the list; `vibra_host::launch::launch` admits the plan | one row per element of the list; two facts changed at once name the earlier; a refused descriptor leaves the driver unbuilt; a provider with no driver is `@tool.unavailable` on the executable as on the interpreter | `ATK-native-admission-table` [18], `ATK-native-admission-before-startup` [23] | a fact is added to the descriptor and not to the list |
| I18 | A system executable takes no recipe, world, quota, or limit from its environment | the system archive holds no harness code and reads arguments only for an arguments leaf | the linked executable run with the harness's arguments, input, and variables | `ATK-native-system-ignores-environment` [27], `ATK-native-profile-separate` [23] | a read of the environment is added outside the launcher's one module |
| I19 | Every `@targetRun.v2` document, of any executor and of an ending that never reached a launch, is written by one writer and read by one reader | `vibra_host::launch::document` and, beside it, `vibra_host::launch::decode_target_run`; the format atom is a constant private to their module | every M2 run case through the moved writer, the two that end before a launch included; a scan of every crate's source, outside comments and unit tests, for the atom and for the constant's name, which finds the definition, the writer, and the reader's schema; the differential comparison | `ATK-observation-single-writer` [03], `ATK-differential-first-difference` [04] | a second writer builds the atom from parts, so that no line of code holds it whole |
| I20 | No expectation is produced from an executor's output: a field is derived by hand from a chapter sentence or computed by a named function over the case's inputs | the differential driver has no write path to a case | a scan of its source and a run over a read-only copy of the corpus; the computed fields of the slice recomputed | `ATK-differential-no-regeneration` [04], `ATK-slice-computed-fields` [06] | a hand-derived field is edited to match an executor and the gate's reader accepts its sentence |
| I21 | An observation is the same at a quota of one and unbounded | the dispatcher | each slice case at both quotas on the stepper and on the executable | `ATK-stepper-quota-invariance` [30], `ATK-native-quota-invariance` [31] | a boundary changes an observation only on a path no slice case takes |
| I22 | An origin leaves the process only as a span record | `Run` maps an ordinal through the origin table | a trap with an origin on the three executors; a scan of the document for a bare ordinal | `ATK-native-trap-origin` [30], `ATK-native-origin-record` [23] | the table is built in a different order from the ordinals |
| I23 | The exit status of an executable, of either profile, is a function of the category of its ending | one table in the launcher, a `match` with no wildcard over `Exit`, which holds the refusal of a descriptor beside `Ending<Infallible>` | the table's test; a linked executable of each archive at each reachable ending, a trap included | `ATK-native-exit-status-table` [23], `ATK-native-exit-status-linked` [27] | a profile maps an ending outside the table |
| I24 | Native code has the two defect traps and no other | the trap type of `vibra-ir` | the runtime's trap atoms are compared with the registry | `ATK-native-trap-codes-closed` [05] | a trap is reported as a string outside the type |
| I25 | The build identity is a function of the closed snapshot and the target's name | `identity::build` reads the snapshot only | the same snapshot under two paths; a fixed digest equal on the three platforms; a changed source moves it and a changed triple does not | `ATK-build-identity-path-independent` [08], `ATK-build-identity-platform-independent` [08], `ATK-build-identity-moves-with-source` [08] | an input outside the snapshot is read through a helper the rows do not exercise |
| I26 | The object of a build is byte-identical for identical inputs | the generator's determinism | two builds in two work directories | `ATK-native-object-deterministic` [26] | a map's iteration order reaches the object on a program larger than the fixture |
| I27 | The symbols of the build identity and of the descriptor are one set: those of the lowered program together with the host operations the startup plan performs ([Q25](spec-questions.md#q25-whether-a-startup-read-is-a-symbol-of-the-build)) | the pipeline compares the three; what an entry reaches is one function, `CheckedProgram::reachable` of `vibra-ir`, which the lowering and the build identity both call; what startup performs is one function, `BindingPlan::startup_operations` of `vibra-host`, over the table startup itself reads; the generator refuses a list that lacks an operation of a body, admission one that lacks an operation of the decoded plan's startup or has one outside the record's ceiling, and `nexus_host` an operation the list lacks, each before any driver call | a program whose ceiling names an operation no path performs; a program whose startup performs an operation no body reaches; for each of the three refusals, a list with one operation removed, and one that holds more | `ATK-native-symbols-equal` [26], `a_list_that_lacks_an_operation_of_a_body_is_refused`, `ATK-native-admission-table` [18], `a_list_that_lacks_the_startup_operation_is_refused`, `an_operation_the_list_lacks_is_a_defect_that_reaches_no_driver` | the lowering lists an operation of a body the one function did not give it, or drops one, on a program the comparison never sees |
| I28 | Each inventory is exactly the code's enumeration | the tests that read both | a case added without a row; a list element without a row; a `matched` cell that does not match | `ATK-parity-inventory-complete` [04], `ATK-parity-matched-must-match` [31], `ATK-native-gaps-complete` [33] | an enumeration is copied into the test instead of read from the code |
| I29 | A row that needs Windows fails on Windows without its tool and prints its reason elsewhere | the capability function of the link test | the function with the tool hidden | `ATK-native-not-run-reason` [27] | a test decides its platform by a condition of its own |
| I30 | Generated code names only the routines of the bridge's list | the generator imports from `ROUTINES` | the object's undefined symbols are read and compared | `ATK-native-imports-closed` [14] | the object parser misses a relocation kind |
| I31 | Memory exhaustion is a host event with no event appended, on every executor | `Context::host` and the store's limit; the launcher's status | a read whose reservation exceeds the room at a stated limit: the document equals a hand-written expectation, and the recorded dispatches are one request whose room is below the file's size | `ATK-native-exhaustion-kind` [32] | the broker refuses the read for a reason other than room and reports exhaustion |

### What the argument does not cover

- Semantic preservation outside the slice's cases: the differential
  evidence is over a finite corpus.
- The soundness of the verifier with respect to memory safety of generated
  code: v0.0.3 M1 owes the written audit of what the verifier guarantees to
  the generator.
- The reviewed soundness of each `unsafe` block of the bridge: reviewed at
  the breadth gate for the blocks the slice touches, audited whole in
  v0.0.3 M1.
- A real filesystem on native code beyond one read: the system executable
  is run on one real directory; every other filesystem rule is the
  adapter's own evidence.
- Linux and macOS processes, and reproducible executables.

## 4. The comparison harness and the corpus

**Profile and operation.** The slice's cases are `workspaceRun` cases of the
profile `interpreterV2`: a tree, a project, a host world, and one
`@targetRun.v2` expectation written by hand from the chapters. They pass on
the interpreter, through the existing handler, before any native step uses
them. No manifest names an executor
([Q20](spec-questions.md#q20-how-a-case-reaches-three-executors)).

| Kind of case | Prefix | What it states |
| --- | --- | --- |
| a run of the slice at one position | `V2-RUNTIME-slice-` | the whole observation: result, code, streams, startup, trap, trace |
| a host test of a layer | `ATK-native-`, `ATK-differential-`, `ATK-parity-`, `ATK-launch-`, `ATK-observation-`, `ATK-build-`, `ATK-stepper-` | one invariant, with its protection removed shown to fail |

**How one case reaches three executors.** `vibra_conformance::differential`
holds `Executor::ALL` (the interpreter, the stepper, native) and
`Quota::ALL` (unbounded, one); `Executor::quotas` answers the quotas an
executor is run at, one for the interpreter, which has no scheduler, and
both for the other two. For a case and an executor it answers the document
or the reason it has none:

| Executor | How the document is produced |
| --- | --- |
| interpreter | `run_target` under the case's world, once |
| stepper | `prepare_target`, `lower`, `verified`, an `Evaluator`, `PreparedTarget::run_with` on a world driver with `vibra_nexus::entry::Run` at the quota |
| native | `vibra_build::build_target` against the harness archive, the executable run with the world on standard input and the quota as its argument, its standard output read |

Each document is compared with the case's expectation by the runner's own
comparison of a `targetRun`: equality of the decoded values with the
`message` of each `failure` projected away
([Q1](spec-questions.md#q1-what-agree-compares)). The runner and the
harness call one function. A difference is reported with the executor, the
quota, and the first differing field. Nine cases give 45 comparisons: nine
on the interpreter and eighteen on each of the other two. The tables the
harness iterates (`Executor::ALL`,
`Quota::ALL`, the launcher's list of endings, the lowering's refusal list)
are the code's own lists; no test restates one.

**The inventories.** `conformance/native-parity.tsv` and
`conformance/native-gaps.tsv`, as
[Q5](spec-questions.md#q5-the-parity-inventory-and-the-gap-inventory)
states. The runner prints one line per executor.

**Platforms.**

| Evidence | Windows | Linux | macOS |
| --- | --- | --- | --- |
| lowering, verifier, stepper, runtime, launch sequence, identity, inventories | run | run | run |
| object emission (COFF for x86-64) | run | run | run |
| linking and the executable | run | `NOT RUN: no native target on this platform` | `NOT RUN: no native target on this platform` |
| the system executable on a real directory | run | not run, the same reason | not run, the same reason |

A row that does not run prints its reason; on Windows nothing prints one.
The capability is one function of `vibra-build`, and no test decides a
platform by a condition of its own.

**One cargo at a time.** The machine runs one `cargo` at a time, and no
guide names the whole-workspace test suite; each names the packages it
changed. Each archive is built by its own command into its own target
directory (`target/nexus-system`, and `target/nexus-harness` with the
`harness` feature), before the tests that link; a test never starts a
`cargo` of its own.

## 5. What M1, M2, and M3 left to this milestone

| Source | Item | Where it is met |
| --- | --- | --- |
| [owner table](../m0/owners.md), "Native execution slice" | the slice | steps 02 to 38; the table's row names the cases |
| owner table, `@tool.unsupportedTarget`, `@tool.missingLinkTool`, `@tool.linkFailed`, `@tool.buildFileFailed` | the build pipeline's refusals | step 26, host-only ([Q18](spec-questions.md#q18-the-build-diagnostics-without-a-build-command)) |
| owner table, `@tool.incompatibleArtifact` | admission | steps 18 and 23 |
| [M1 architecture](../m1/architecture.md), decision 5 | the five `-v1` crates and the native track's move | steps 02, 05, 07 |
| [M0 native contract](../m0/native-contract.md), section 4 | `Array` to `List`, `Union` removed, the two traps, the plan kind, the grant operand, the entry with parameters, the entry contract in place of the error-variant flag, the launcher's statuses, startup before the entry, the harness observation | steps 02, 05, 15, 17, 18, 21, 23 |
| [M3 exit](../m3/exit.md), "What stays unavailable": `build` | stays unavailable | not this milestone; step 38 restates it |
| M3 exit, open observations on the size of traces | does not touch the slice, whose traces hold a few events | none |
| M3 exit, the forms its open questions left | none is in the slice; each is a row of the gap inventory | step 33 |

The Nexus packages map onto the steps as follows, and the
[Nexus plan](../../nexus/plan-v0.0.2.md) says so:

| Package | Steps |
| --- | --- |
| X2-01, rebaseline | 02, 05, 07, and the gate 09, 10 |
| X2-02, guards and plans | 11, 12, 14, 17, 19, 20, 24 |
| X2-03, grants, startup, entry | 03, 13, 15, 16, 18, 21, 22, 23, 25 |
| X2-04, the slice's exit | 04, 06, 08, 26 to 38 |

## 6. Risks

Ranked by what they cost if they happen late.

| # | Risk | Mitigation | Measured by |
| --- | --- | --- | --- |
| 1 | The cut from the `-v1` crates is larger than three steps, because a vocabulary type is used more widely than read | steps 02 and 05 change types and delete what cannot compile, and add no behaviour; the lowering becomes a skeleton that refuses everything, so nothing must be ported to keep the tree green | step 02's report lists the count of changed lines per crate; a count above 3,000 splits the step before it merges |
| 2 | The archive, linking `vibra-host` and `vibra-fs-scope`, needs system libraries the link command does not name | step 23 links the first executable, from a hand-built program, before the lowering is complete, and binds the link command's list to the one `rustc` reports | `cargo rustc -p vibra-nexus-bridge --features harness -- --print native-static-libs`, Windows, dev profile |
| 3 | Generated code is not executed before something links, so a defect of the generator surfaces late | each routine is run by step functions written by hand in the calling shape of generated code, and compared with the stepper, in the step that adds it; the routine table (I1) and the closed imports (I30) tie the emitted calls to those routines; step 23 runs generated code of a hand-built program, and step 27 of the lowered fixture, before the comparison is built | the first-executable row of step 23; the linked rows of step 27 |
| 4 | Variant numbering differs between the lowering and what the runtime builds for a reply or an optional leaf | the indices travel in the program (`ReplyShape`, `EntryParam`); the verifier checks a shape against the operation's registered error type | rows of steps 15 and 21 |
| 5 | The executors agree with each other and not with the specification. The three share `vibra-host`: the broker, startup, the trace's encoding, the identities, and the writer. A defect there is common to all three, they agree on it, and only the expectations see it | expectations exist and pass on the interpreter in step 06, before lowering; the harness cannot write one; step 06 names the fields a tool computes and recomputes them from the case's inputs, and every other field is derived by hand from a chapter sentence, which the rebase gate checks one sentence per field and the semantics gate confirms | step 06 lands before step 11 starts; the gate's report lists a sentence for every hand-derived field |
| 6 | The differential test is slow or exhausts memory, because each case links | the object is built once per case and both quotas reuse the executable; the archive is built once | what the code decides is bounded: nine builds, eighteen runs of an executable, and the size of each document. Wall time and peak memory of step 31's command are recorded in the registration as information, with the profile and the conditions (Windows, dev profile, the nine slice cases); no bound follows a measurement of the machine |
| 7 | The moved launch sequence changes an M2 observation | the move is one step with no other change, and every M2 run case and the dual run are its regression | the corpus count before and after step 03 |
| 8 | A boundary between two steps hides a duplicate dispatch that the trace does not show | the invocation limit of the fixture is exact, and `Watched` records every dispatch at the boundary on the three executors | steps 06 and 32 |
| 9 | The Windows runner lacks a tool, and the row is skipped without notice | on Windows the row fails; the reason line exists only off Windows | step 27's row with the tool hidden |
| 10 | The plan's lanes collide in a shared file, or a runtime half breaks a crate the generator lane owns | steps 02 and 05 own the manifests they retype and step 07 sets every other edge; each lane owns its files, the bridge's `lib.rs` being the launcher's from step 14 on; a runtime half only adds; the plan check finds a shared file | the plan check of the README; the runtime halves' validation builds the generator's crates |
| 11 | The slice's predicate needs more of the language than the slice holds | the fixture's guards use a `Bool` parameter, `u8.equal`, direct calls of a source `fn` (`isCode`), guards on `fn`s (`passed`, `finished`), and one-arm irrefutable `match` for destructuring `let` (`let ExitCode(value) be code endlet`); every form is in the slice table above | step 06's report and step 11's closed form list |
