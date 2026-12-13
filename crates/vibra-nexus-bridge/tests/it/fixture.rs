//! Descriptors built in Rust, and the step functions of the foundation's proof
//! cases written by hand against the routines, the way generated code will.
//!
//! Every program here, generated or stepped, is entered by
//! `vibra_nexus::entry::Run`, through [`run_entry`]: no test pushes the frame of
//! an entry itself.

use std::cell::Cell as Counter;

use vibra_ir::authority::{
    Entered, GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{SourceOrigin, Trap, Value};
use vibra_nexus::entry::{EntryParam, Run};
use vibra_nexus::{Cell, Context, Halt, Outcome, Stats};
use vibra_nexus_bridge as bridge;
use vibra_nexus_bridge::{
    CLASS_I64, CONSTANT_STR, Generated, KIND_LIST, KIND_TUPLE, KIND_VARIANT,
    KIND_WRAPPER, OP_I64_ADD, OP_I64_EQ, OP_I64_SUB, VibraConstant, VibraFunction,
    VibraOrigin, VibraProgram, VibraStep, VibraTable, admit,
};

use crate::sys::{self, Ctx, block, ok, status};

pub const MIB: u64 = 1024 * 1024;
pub const LIMIT: u64 = 64 * MIB;

thread_local! {
    /// How many rounds the next `main` step of the demo starts with.
    pub static ROUNDS: Counter<u64> = const { Counter::new(0) };
    /// Whether the demo ends in its trap.
    pub static TRAPS: Counter<bool> = const { Counter::new(false) };
    /// The trap the entry of `entry_trap` ends in.
    pub static ENTRY_TRAP: Counter<Trap> =
        const { Counter::new(Trap::InvalidCheckedProgram) };
    /// The origin ordinal that entry gives its trap.
    pub static ENTRY_ORIGIN: Counter<u32> = const { Counter::new(0) };
    /// The variant the entry of `entry_enum` returns.
    pub static VARIANT: Counter<u32> = const { Counter::new(0) };
    /// How many step functions were called.
    pub static STEPS: Counter<u64> = const { Counter::new(0) };
}

/// Counts a step in `STEPS`.
pub fn counted() {
    STEPS.with(|steps| steps.set(steps.get() + 1));
}

pub fn steps() -> u64 {
    STEPS.with(Counter::get)
}

/// A descriptor and the memory it points to.
pub struct Fixture {
    pub abi: u32,
    pub registry_minor: u32,
    pub entry: u32,
    pub entry_outcome: u32,
    pub functions: Vec<VibraFunction>,
    pub globals: Vec<u32>,
    pub constants: Vec<VibraConstant>,
    pub symbols: Vec<VibraTable<u8>>,
    pub origins: Vec<VibraOrigin>,
}

pub fn function(step: VibraStep, slots: u32, params: u32, env: bool) -> VibraFunction {
    VibraFunction {
        step: Some(step),
        slots,
        params,
        env: u32::from(env),
        blocks: 8,
    }
}

pub fn text(kind: u32, text: &'static str) -> VibraConstant {
    VibraConstant {
        kind,
        reserved: 0,
        data: VibraTable::new(text.as_bytes()),
    }
}

pub fn origin(source: &'static str, start: u32, end: u32) -> VibraOrigin {
    VibraOrigin {
        source: VibraTable::new(source.as_bytes()),
        start,
        end,
    }
}

impl Fixture {
    pub fn new(functions: Vec<VibraFunction>) -> Self {
        Self {
            abi: bridge::ABI_VERSION,
            registry_minor: 0,
            entry: 0,
            entry_outcome: 0,
            functions,
            globals: Vec::new(),
            constants: Vec::new(),
            symbols: Vec::new(),
            origins: Vec::new(),
        }
    }

    pub fn symbols(mut self, symbols: &[&'static str]) -> Self {
        self.symbols = symbols
            .iter()
            .map(|symbol| VibraTable::new(symbol.as_bytes()))
            .collect();
        self
    }

    /// The descriptor, borrowing the fixture's tables.
    pub fn descriptor(&self) -> VibraProgram {
        VibraProgram {
            abi: self.abi,
            registry_minor: self.registry_minor,
            entry: self.entry,
            entry_outcome: self.entry_outcome,
            functions: VibraTable::new(&self.functions),
            globals: VibraTable::new(&self.globals),
            constants: VibraTable::new(&self.constants),
            symbols: VibraTable::new(&self.symbols),
            origins: VibraTable::new(&self.origins),
        }
    }
}

/// A host that grants nothing: it counts each request and answers it with a
/// fault.
#[derive(Debug, Default)]
pub struct Refusing {
    pub requests: u32,
}

impl Refusing {
    fn fault<T>(&mut self) -> Result<T, HostFault> {
        self.requests += 1;
        Err(HostFault::InvalidHostValue(
            "the bridge's tests have no host".to_owned(),
        ))
    }
}

impl HostContext for Refusing {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        self.fault()
    }

    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        self.fault()
    }

    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        self.fault()
    }

    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        self.fault()
    }
}

/// What a run observed.
#[derive(Debug, PartialEq)]
pub struct Ran {
    pub outcome: Outcome,
    /// How many requests the run made of its host.
    pub requests: u32,
    pub result: Cell,
    pub stats: Stats,
    pub live: u64,
}

/// A leaf of the launch plan and what startup bound it to.
pub type Binding = (String, Option<GrantToken>);

/// What the run of an entry left.
#[derive(Debug, PartialEq)]
pub struct Left {
    /// What `Run` answered.
    pub entered: Entered,
    /// What the context answers for the entry's result read as a grant.
    pub token: Result<GrantToken, Halt>,
    /// What the context observed.
    pub ran: Ran,
}

impl Left {
    /// The trap and the origin of an ending that is a trap.
    pub fn trap(&self) -> Option<(Trap, Option<SourceOrigin>)> {
        match &self.entered {
            Entered::Trap { trap, origin, .. } => Some((*trap, origin.clone())),
            _ => None,
        }
    }
}

/// How the dispatcher ended the run that answered `entered` and left `ctx`.
/// An entry that returned a value that is no `ExitCode` completed: `Run`
/// answers it as a defect, with no trap recorded and no frame left.
pub fn outcome(entered: &Entered, ctx: &Context<'_>) -> Outcome {
    match entered {
        Entered::Returned(_) => Outcome::Completed,
        Entered::MemoryExhausted => Outcome::MemoryExhausted,
        Entered::Trap { trap, .. } => match ctx.trap_record() {
            Some(recorded) => Outcome::Trapped(recorded),
            None if ctx.depth() == 0 => Outcome::Completed,
            None => Outcome::Trapped(vibra_nexus::Trap {
                trap: *trap,
                origin: 0,
            }),
        },
    }
}

/// Enters `run` with `bindings`, in a context of its own that has `globals`
/// module values, and answers what it left. This is the one way a test of the
/// bridge runs a program, generated or stepped: `Run` pushes the entry's
/// frame.
pub fn run_entry(run: &Run<'_>, globals: usize, bindings: &[Binding]) -> Left {
    let mut host = Refusing::default();
    let (entered, token, outcome, result, stats, live) = {
        let mut ctx = Context::new(run.limit, globals, &mut host);
        let entered = run.enter_in(&mut ctx, bindings);
        let outcome = outcome(&entered, &ctx);
        let (result, stats, live) = (ctx.result(), ctx.stats(), ctx.live_size());
        // Read last: a result that is no grant records the trap of the read.
        let token = ctx.token_of(result);
        (entered, token, outcome, result, stats, live)
    };
    Left {
        entered,
        token,
        ran: Ran {
            outcome,
            requests: host.requests,
            result,
            stats,
            live,
        },
    }
}

/// Admits the fixture and enters it through `Run`, as [`run_entry`] does. The
/// descriptor carries no shape of its entry, so `params` and `origins` are
/// given beside it.
pub fn enter_bridge(
    fixture: &Fixture,
    params: &[EntryParam],
    origins: &[SourceOrigin],
    bindings: &[Binding],
    limit: u64,
    quota: u64,
) -> Left {
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses, and it
    // outlives the call and is not mutated.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let run = code.entry(params, origins, quota, limit);
    run_entry(&run, code.globals(), bindings)
}

/// Runs the fixture, whose entry has no parameter, through admission and
/// `Run`, continuing after every yield.
pub fn run_bridge(fixture: &Fixture, limit: u64, quota: u64) -> Ran {
    enter_bridge(fixture, &[], &[], &[], limit, quota).ran
}

// -- the demo ------------------------------------------------------------------

/// `main`: builds the function value of `even`, calls it with the rounds, then
/// drops the function value and traps or returns the loop's result.
extern "C" fn demo_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        if resume == 0 {
            ok(sys::function(ctx, 0, 1, &[]))?;
            ok(sys::scalar(ctx, 1, CLASS_I64, ROUNDS.with(Counter::get)))?;
            return Ok(sys::call_value(ctx, 0, &[1], 2, 1));
        }
        ok(sys::drop_slot(ctx, 0))?;
        if TRAPS.with(Counter::get) {
            let number = bridge::trap_number(Trap::InvalidHostValue);
            return Ok(sys::trap(ctx, number, 2));
        }
        Ok(sys::ret(ctx, 2))
    };
    status(body())
}

/// One half of the mutual recursion: with `n` zero returns `n`, otherwise builds
/// a function value of `other` and tail-calls it with `n - 1`.
fn hop(ctx: Ctx, resume: u32, other: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        let mut at = resume;
        loop {
            match at {
                0 => {
                    ok(sys::scalar(ctx, 2, CLASS_I64, 0))?;
                    ok(sys::op(ctx, 3, OP_I64_EQ, 0, 2))?;
                    at = block(sys::branch(ctx, 3, 1, 2))?;
                }
                1 => return Ok(sys::ret(ctx, 0)),
                _ => {
                    ok(sys::scalar(ctx, 4, CLASS_I64, 1))?;
                    ok(sys::op(ctx, 5, OP_I64_SUB, 0, 4))?;
                    ok(sys::function(ctx, 6, other, &[]))?;
                    return Ok(sys::tail_call_value(ctx, 6, &[5]));
                }
            }
        }
    };
    status(body())
}

extern "C" fn even(ctx: Ctx, resume: u32) -> u32 {
    hop(ctx, resume, 2)
}

extern "C" fn odd(ctx: Ctx, resume: u32) -> u32 {
    hop(ctx, resume, 1)
}

/// The M1 demo: `rounds` indirect tail transfers between two functions, then
/// the trap of an invalid host value with origin ordinal 2, or a return.
pub fn demo(rounds: u64, trap: bool) -> Fixture {
    ROUNDS.with(|cell| cell.set(rounds));
    TRAPS.with(|cell| cell.set(trap));
    let mut fixture = Fixture::new(vec![
        function(demo_main, 4, 0, false),
        function(even, 7, 1, true),
        function(odd, 7, 1, true),
    ]);
    fixture.origins = vec![
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ];
    fixture
}

/// The demo with `even` taking two operands while `main` passes one.
pub fn demo_with_arity_defect() -> Fixture {
    extern "C" fn returns_first(ctx: Ctx, _resume: u32) -> u32 {
        counted();
        sys::ret(ctx, 0)
    }
    let mut fixture = demo(1, false);
    fixture.functions.truncate(2);
    fixture.functions[1] = function(returns_first, 8, 2, true);
    fixture
}

// -- non-tail recursion --------------------------------------------------------

extern "C" fn deep_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        if resume == 0 {
            ok(sys::scalar(ctx, 0, CLASS_I64, ROUNDS.with(Counter::get)))?;
            return Ok(sys::call(ctx, 1, &[0], 1, 1));
        }
        Ok(sys::ret(ctx, 1))
    };
    status(body())
}

extern "C" fn deep_count(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        let mut at = resume;
        loop {
            match at {
                0 => {
                    ok(sys::scalar(ctx, 1, CLASS_I64, 0))?;
                    ok(sys::op(ctx, 2, OP_I64_EQ, 0, 1))?;
                    at = block(sys::branch(ctx, 2, 1, 2))?;
                }
                1 => return Ok(sys::ret(ctx, 1)),
                2 => {
                    ok(sys::scalar(ctx, 3, CLASS_I64, 1))?;
                    ok(sys::op(ctx, 4, OP_I64_SUB, 0, 3))?;
                    return Ok(sys::call(ctx, 1, &[4], 4, 3));
                }
                _ => {
                    ok(sys::op(ctx, 5, OP_I64_ADD, 4, 3))?;
                    return Ok(sys::ret(ctx, 5));
                }
            }
        }
    };
    status(body())
}

/// `count(n)` is `0` for zero and `count(n - 1) + 1` otherwise, with no tail
/// position.
pub fn deep(n: u64) -> Fixture {
    ROUNDS.with(|cell| cell.set(n));
    Fixture::new(vec![
        function(deep_main, 2, 0, false),
        function(deep_count, 6, 1, false),
    ])
}

// -- a module value ------------------------------------------------------------

extern "C" fn module_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        let mut at = resume;
        loop {
            match at {
                0 => {
                    if sys::global(ctx, 0, 0, 1) == bridge::STATUS_PROCEED {
                        at = 1;
                    } else {
                        return Ok(bridge::STATUS_CONTINUE);
                    }
                }
                1 => {
                    let status = sys::global(ctx, 0, 1, 2);
                    if status == bridge::STATUS_PROCEED {
                        at = 2;
                    } else {
                        return Ok(status);
                    }
                }
                _ => {
                    ok(sys::build(ctx, 2, KIND_TUPLE, 0, &[0, 1]))?;
                    ok(sys::scalar(ctx, 3, CLASS_I64, 7))?;
                    return Ok(sys::ret(ctx, 3));
                }
            }
        }
    };
    status(body())
}

extern "C" fn module_initializer(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::constant(ctx, 0, 0))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// A module value whose initializer builds a `str`, read twice.
pub fn module_value() -> Fixture {
    let mut fixture = Fixture::new(vec![
        function(module_main, 4, 0, false),
        function(module_initializer, 2, 0, false),
    ]);
    fixture.globals = vec![1];
    fixture.constants = vec![text(CONSTANT_STR, "init\n")];
    fixture
}

// -- entries for the exit codes ------------------------------------------------

extern "C" fn returns_ok(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::build(ctx, 0, KIND_VARIANT, 0, &[]))?;
        Ok(sys::ret(ctx, 0))
    })())
}

extern "C" fn returns_err(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 0))?;
        ok(sys::build(ctx, 1, KIND_VARIANT, 1, &[0]))?;
        Ok(sys::ret(ctx, 1))
    })())
}

extern "C" fn traps(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::trap(
        ctx,
        bridge::trap_number(ENTRY_TRAP.with(Counter::get)),
        ENTRY_ORIGIN.with(Counter::get),
    )
}

/// An entry that returns `ok` of a `result` whose `err` is variant 1.
pub fn entry_ok() -> Fixture {
    let mut fixture = Fixture::new(vec![function(returns_ok, 2, 0, false)]);
    fixture.entry_outcome = 2;
    fixture
}

/// An entry that returns `err` of a `result` whose `err` is variant 1.
pub fn entry_err() -> Fixture {
    let mut fixture = Fixture::new(vec![function(returns_err, 2, 0, false)]);
    fixture.entry_outcome = 2;
    fixture
}

extern "C" fn returns_enum(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::build(
            ctx,
            0,
            KIND_VARIANT,
            VARIANT.with(Counter::get),
            &[],
        ))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// An entry that returns a payload-free enum of `variant` (a `bool`-shaped
/// value for variant 1), whose `entry_outcome` the program declares.
pub fn entry_enum(variant: u32, entry_outcome: u32) -> Fixture {
    VARIANT.with(|cell| cell.set(variant));
    let mut fixture = Fixture::new(vec![function(returns_enum, 1, 0, false)]);
    fixture.entry_outcome = entry_outcome;
    fixture
}

/// An entry that ends in `trap` at origin 1.
pub fn entry_trap(trap: Trap) -> Fixture {
    ENTRY_TRAP.with(|cell| cell.set(trap));
    ENTRY_ORIGIN.with(|cell| cell.set(1));
    let mut fixture = Fixture::new(vec![function(traps, 1, 0, false)]);
    fixture.origins = vec![origin("app/main.vib", 3, 9)];
    fixture
}

/// An entry that ends in `trap` and gives it no origin.
pub fn entry_trap_without_origin(trap: Trap) -> Fixture {
    let fixture = entry_trap(trap);
    ENTRY_ORIGIN.with(|cell| cell.set(0));
    fixture
}

// -- the compiler rows ---------------------------------------------------------

thread_local! {
    /// How many names the next step of a `fs.validNames` fixture asks about:
    /// the constants of the fixture, in order.
    pub static NAMES: Counter<u32> = const { Counter::new(0) };
    /// The two cells the next step of `u8_equal` compares.
    pub static BYTES: Counter<(u64, u64)> = const { Counter::new((0, 0)) };
}

/// The number `nexus_intrinsic` takes for the row whose wire symbol is
/// `symbol`: its position in the list of the rows the bridge runs.
pub fn row(symbol: &str) -> u32 {
    let position = bridge::INTRINSICS
        .iter()
        .position(|row| row.symbol() == symbol)
        .expect("a row the bridge runs");
    u32::try_from(position).unwrap()
}

/// Builds the `List(Str)` of the fixture's names in slot `NAMES`, through one
/// slot for each name, and asks `fs.validNames` of it into the slot after,
/// which it answers.
fn ask_valid_names(ctx: Ctx) -> Result<u32, u32> {
    let names = NAMES.with(Counter::get);
    let cells = (0..names).collect::<Vec<u32>>();
    for slot in &cells {
        ok(sys::constant(ctx, *slot, *slot))?;
    }
    ok(sys::build(ctx, names, KIND_LIST, 0, &cells))?;
    ok(sys::intrinsic(
        ctx,
        row("fs.validNames"),
        &[names],
        names + 1,
    ))?;
    Ok(names + 1)
}

extern "C" fn valid_names_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        let answer = ask_valid_names(ctx)?;
        Ok(sys::ret(ctx, answer))
    })())
}

fn names_fixture(names: &[&'static str], functions: Vec<VibraFunction>) -> Fixture {
    NAMES.with(|cell| cell.set(u32::try_from(names.len()).unwrap()));
    let mut fixture = Fixture::new(functions);
    fixture.constants = names.iter().map(|name| text(CONSTANT_STR, name)).collect();
    fixture
}

/// An entry that returns the answer of `fs.validNames` over `names`.
pub fn valid_names(names: &[&'static str]) -> Fixture {
    let slots = u32::try_from(names.len()).unwrap() + 2;
    names_fixture(names, vec![function(valid_names_main, slots, 0, false)])
}

extern "C" fn valid_names_then_call_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let names = NAMES.with(Counter::get);
    status((|| {
        if resume == 0 {
            ask_valid_names(ctx)?;
            return Ok(sys::call(ctx, 1, &[], names + 2, 1));
        }
        Ok(sys::ret(ctx, names + 1))
    })())
}

extern "C" fn unit(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::scalar(ctx, 0, CLASS_I64, 0))?;
        Ok(sys::ret(ctx, 0))
    })())
}

/// An entry that asks `fs.validNames` of `names`, calls a function that
/// returns at once, and returns the answer: two checkpoints before the last
/// step, the first of them after the row.
pub fn valid_names_before_a_call(names: &[&'static str]) -> Fixture {
    let slots = u32::try_from(names.len()).unwrap() + 3;
    names_fixture(
        names,
        vec![
            function(valid_names_then_call_main, slots, 0, false),
            function(unit, 1, 0, false),
        ],
    )
}

extern "C" fn u8_equal_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    let (left, right) = BYTES.with(Counter::get);
    status((|| {
        ok(sys::scalar(ctx, 0, bridge::CLASS_I32, left))?;
        ok(sys::scalar(ctx, 1, bridge::CLASS_I32, right))?;
        ok(sys::intrinsic(ctx, row("u8.equal"), &[0, 1], 2))?;
        Ok(sys::ret(ctx, 2))
    })())
}

/// An entry that returns the answer of `u8.equal` over two 32-bit cells.
pub fn u8_equal(left: u64, right: u64) -> Fixture {
    BYTES.with(|cell| cell.set((left, right)));
    Fixture::new(vec![function(u8_equal_main, 3, 0, false)])
}

// -- the entry through `Run` ---------------------------------------------------

/// What the function `end` of an [`ending`] fixture does. A class and a kind
/// are the codes the routines take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Returns a bare scalar of a class.
    Returns(u32, u64),
    /// Returns the wrapper of a scalar of a class: an `ExitCode` when the
    /// scalar is a `U8`.
    Wraps(u32, u64),
    /// Returns the wrapper of a reference: of a tuple of 7.
    WrapsReference,
    /// Returns an object of a kind whose one cell is the code 7.
    Builds(u32),
    /// Stops with a trap at an origin ordinal.
    Traps(Trap, u32),
}

/// What the entry of a [`holds`] fixture does with the grant of its one
/// required leaf, which `Run` put in slot 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Returns it.
    Returned,
    /// Moves it to another slot and returns that.
    Moved,
    /// Copies it, releases the first reference, and returns the copy.
    Copied,
    /// Passes it to a call that returns it, and returns that.
    Called,
    /// Passes it to a tail call that returns it.
    TailCalled,
    /// Passes it to a call that passes it to a tail call that returns it.
    CalledThenTailCalled,
    /// Holds it in a tuple, reads it back, and returns that.
    InTuple,
    /// Releases it and returns the `ExitCode` 4.
    Released,
    /// Reads a cell of it, as of a tuple.
    ReadAsTuple,
    /// Stops with the trap of an invalid checked program at origin 1.
    Trapped,
}

thread_local! {
    /// What `end` of the next [`ending`] fixture does.
    pub static END: Counter<End> = const { Counter::new(End::Returns(0, 0)) };
    /// The variant indices of `some` and `none` in the `Option` the next
    /// entry of one optional leaf holds.
    pub static OPTION: Counter<(u32, u32)> = const { Counter::new((0, 0)) };
    /// What the next [`holds`] entry does with its grant.
    pub static HOLD: Counter<Hold> = const { Counter::new(Hold::Returned) };
    /// The parameter the next [`two`] entry returns.
    pub static KEPT: Counter<u32> = const { Counter::new(0) };
}

/// The entry of an [`ending`] fixture: calls `end` and returns what it
/// answers.
extern "C" fn ending_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    if resume == 0 {
        sys::call(ctx, 1, &[], 0, 1)
    } else {
        sys::ret(ctx, 0)
    }
}

extern "C" fn ending_end(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| match END.with(Counter::get) {
        End::Returns(class, bits) => {
            ok(sys::scalar(ctx, 0, class, bits))?;
            Ok(sys::ret(ctx, 0))
        }
        End::Wraps(class, bits) => {
            ok(sys::scalar(ctx, 0, class, bits))?;
            ok(sys::build(ctx, 1, KIND_WRAPPER, 0, &[0]))?;
            Ok(sys::ret(ctx, 1))
        }
        End::WrapsReference => {
            ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 7))?;
            ok(sys::build(ctx, 1, KIND_TUPLE, 0, &[0]))?;
            ok(sys::build(ctx, 2, KIND_WRAPPER, 0, &[1]))?;
            Ok(sys::ret(ctx, 2))
        }
        End::Builds(kind) => {
            ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 7))?;
            ok(sys::build(ctx, 1, kind, 0, &[0]))?;
            Ok(sys::ret(ctx, 1))
        }
        End::Traps(trap, origin) => {
            Ok(sys::trap(ctx, bridge::trap_number(trap), origin))
        }
    })())
}

/// An entry with no parameter that calls a function and returns what it
/// answers; `end` says what that function does. Its origin table has two
/// records.
pub fn ending(end: End) -> Fixture {
    END.with(|cell| cell.set(end));
    let mut fixture = Fixture::new(vec![
        function(ending_main, 1, 0, false),
        function(ending_end, 3, 0, false),
    ]);
    fixture.origins = vec![
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ];
    fixture
}

/// The descriptor row of an entry that `Run` gives parameters. Admission
/// admits no entry that declares operands, and the descriptor has no shape of
/// the entry to say they are leaves, so the row declares none: the parameters
/// are the first slots of the frame `Run` pushes.
fn entry_with_leaves(step: VibraStep, slots: u32) -> VibraFunction {
    function(step, slots, 0, false)
}

extern "C" fn chooses_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    let (some, none) = OPTION.with(Counter::get);
    let targets = (0..=some.max(none))
        .map(|variant| {
            if variant == some {
                1
            } else if variant == none {
                2
            } else {
                3
            }
        })
        .collect::<Vec<u32>>();
    status((|| {
        ok(sys::variant(ctx, 1, 0))?;
        let answer = block(sys::switch(ctx, 1, &targets, 3))?;
        ok(sys::scalar(ctx, 2, bridge::CLASS_I32, u64::from(answer)))?;
        ok(sys::build(ctx, 3, KIND_WRAPPER, 0, &[2]))?;
        Ok(sys::ret(ctx, 3))
    })())
}

/// An entry of one optional leaf that returns the `ExitCode` 1 in the branch
/// of `some`, 2 in the branch of `none`, and 3 for any other variant.
pub fn chooses(some: u32, none: u32) -> Fixture {
    OPTION.with(|cell| cell.set((some, none)));
    Fixture::new(vec![entry_with_leaves(chooses_main, 4)])
}

extern "C" fn payload_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::cell(ctx, 1, 0, 0))?;
        Ok(sys::ret(ctx, 1))
    })())
}

/// An entry of one optional leaf that returns the payload of its parameter.
pub fn payload() -> Fixture {
    Fixture::new(vec![entry_with_leaves(payload_main, 2)])
}

extern "C" fn holds_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    status((|| match (HOLD.with(Counter::get), resume) {
        (Hold::Returned, _) => Ok(sys::ret(ctx, 0)),
        (Hold::Moved, _) => {
            ok(sys::move_slot(ctx, 1, 0))?;
            Ok(sys::ret(ctx, 1))
        }
        (Hold::Copied, _) => {
            ok(sys::copy(ctx, 1, 0))?;
            ok(sys::drop_slot(ctx, 0))?;
            Ok(sys::ret(ctx, 1))
        }
        (Hold::Called | Hold::CalledThenTailCalled, 0) => {
            Ok(sys::call(ctx, 1, &[0], 1, 1))
        }
        (Hold::Called | Hold::CalledThenTailCalled, _) => Ok(sys::ret(ctx, 1)),
        (Hold::TailCalled, _) => Ok(sys::tail_call(ctx, 1, &[0])),
        (Hold::InTuple, _) => {
            ok(sys::build(ctx, 1, KIND_TUPLE, 0, &[0]))?;
            ok(sys::cell(ctx, 2, 1, 0))?;
            ok(sys::drop_slot(ctx, 1))?;
            Ok(sys::ret(ctx, 2))
        }
        (Hold::Released, _) => {
            ok(sys::drop_slot(ctx, 0))?;
            ok(sys::scalar(ctx, 1, bridge::CLASS_I32, 4))?;
            ok(sys::build(ctx, 2, KIND_WRAPPER, 0, &[1]))?;
            Ok(sys::ret(ctx, 2))
        }
        (Hold::ReadAsTuple, _) => {
            ok(sys::cell(ctx, 1, 0, 0))?;
            Ok(sys::ret(ctx, 1))
        }
        (Hold::Trapped, _) => {
            let number = bridge::trap_number(Trap::InvalidCheckedProgram);
            Ok(sys::trap(ctx, number, 1))
        }
    })())
}

/// A function that returns its one parameter.
extern "C" fn pass(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::ret(ctx, 0)
}

/// A function that passes its one parameter on to function 2, in a tail call.
extern "C" fn hands_on(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::tail_call(ctx, 2, &[0])
}

/// An entry of one required leaf; `hold` says what it does with the grant.
/// Its origin table has one record.
pub fn holds(hold: Hold) -> Fixture {
    HOLD.with(|cell| cell.set(hold));
    let slots = match hold {
        Hold::Returned | Hold::TailCalled | Hold::Trapped => 1,
        Hold::Moved
        | Hold::Copied
        | Hold::Called
        | Hold::CalledThenTailCalled
        | Hold::ReadAsTuple => 2,
        Hold::InTuple | Hold::Released => 3,
    };
    let mut functions = vec![entry_with_leaves(holds_main, slots)];
    if hold == Hold::CalledThenTailCalled {
        functions.push(function(hands_on, 1, 1, false));
    }
    if matches!(
        hold,
        Hold::Called | Hold::TailCalled | Hold::CalledThenTailCalled
    ) {
        functions.push(function(pass, 1, 1, false));
    }
    let mut fixture = Fixture::new(functions);
    fixture.origins = vec![origin("app/main.vib", 10, 11)];
    fixture
}

extern "C" fn two_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    let kept = KEPT.with(Counter::get);
    status((|| {
        ok(sys::drop_slot(ctx, 1 - kept))?;
        Ok(sys::ret(ctx, kept))
    })())
}

/// An entry of two leaves that returns the parameter `kept`, 0 or 1, and
/// releases the other.
pub fn two(kept: u32) -> Fixture {
    KEPT.with(|cell| cell.set(kept));
    Fixture::new(vec![entry_with_leaves(two_main, 2)])
}

extern "C" fn returns_first(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::ret(ctx, 0)
}

/// An entry whose descriptor row declares one parameter, as the generator
/// writes the row of an entry of one leaf.
pub fn entry_declaring_a_parameter() -> Fixture {
    Fixture::new(vec![function(returns_first, 1, 1, false)])
}
