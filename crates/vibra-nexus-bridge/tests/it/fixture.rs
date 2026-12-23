//! Descriptors built in Rust, and the step functions of the foundation's proof
//! cases written by hand against the routines, the way generated code will.
//!
//! Every program here, generated or stepped, is entered by
//! `vibra_nexus::entry::Run`, through [`run_entry`]: no test pushes the frame of
//! an entry itself.

use std::cell::{Cell as Counter, RefCell};

use vibra_diagnostics::ByteSpan;
use vibra_host::launch_data::{self, LaunchRecord, RecordedLeaf};
use vibra_host::recipe::{self, LeafName, Limits, Provider, Resource};
use vibra_host::trace::{StdlibIdentity, declaration_identity};
use vibra_ir::authority::{
    Entered, GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::{HOST_REGISTRY_MAJOR, HostInterface, TestWorldOp};
use vibra_ir::{EntityRef, Row, SourceOrigin, Trap, Value};
use vibra_nexus::entry::{EntryParam, Run};
use vibra_nexus::{Cell, Code, Context, Halt, Invocation, Outcome, Stats, Step};
use vibra_nexus_bridge as bridge;
use vibra_nexus_bridge::{
    CLASS_I64, CONSTANT_STR, Generated, KIND_LIST, KIND_TUPLE, KIND_VARIANT,
    KIND_WRAPPER, OP_I64_ADD, OP_I64_EQ, OP_I64_SUB, VibraConstant, VibraFunction,
    VibraImplementation, VibraParam, VibraProgram, VibraStep, VibraTable, VibraType,
    admit,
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
    pub registry_major: u32,
    pub registry_minor: u32,
    pub entry: u32,
    /// The function count the descriptor states, `None` for the true one.
    pub function_count: Option<u64>,
    /// The block count the descriptor states, `None` for the true one.
    pub block_count: Option<u64>,
    pub functions: Vec<VibraFunction>,
    pub globals: Vec<u32>,
    pub constants: Vec<VibraConstant>,
    pub symbols: Vec<VibraTable<u8>>,
    pub triple: String,
    pub baseline: String,
    pub origins_digest: String,
    pub origins: Vec<u8>,
    pub launch_record: Vec<u8>,
    pub params: Vec<VibraParam>,
    /// The type table, and the component lists of its nodes end to end.
    pub types: Vec<VibraType>,
    pub type_components: Vec<u32>,
    /// The implementation table, and the words of its rows end to end.
    pub implementations: Vec<VibraImplementation>,
    pub implementation_words: Vec<u32>,
    /// The entry's parameters as they were given: `params` addresses their
    /// names.
    leaves: Vec<EntryParam>,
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

/// A node of a type table.
pub const fn node(form: u32, head: u32, first: u32, count: u32) -> VibraType {
    VibraType {
        form,
        head,
        first,
        count,
    }
}

pub fn text(kind: u32, text: &'static str) -> VibraConstant {
    VibraConstant {
        kind,
        reserved: 0,
        data: VibraTable::new(text.as_bytes()),
    }
}

pub fn origin(source: &str, start: usize, end: usize) -> SourceOrigin {
    SourceOrigin::new(source, ByteSpan::new(start, end))
}

/// A leaf of a launch record whose recipe is the process arguments.
pub fn recorded_leaf(name: &str, optional: bool) -> RecordedLeaf {
    let recipe = recipe::recipe_bytes(
        Provider::EnvArgs,
        &Resource::ProcessArguments,
        None,
        &Limits::default(),
        &[],
    );
    RecordedLeaf {
        name: LeafName::new(name),
        interface: HostInterface::EnvReadArgs,
        optional,
        recipe_identity: recipe::identity_of_bytes(recipe.as_bytes()),
        recipe,
    }
}

/// The root of a row that stands for `interface` of the library.
pub fn root(interface: HostInterface) -> EntityRef {
    let owner = interface.owner();
    let seed = declaration_identity(
        "std",
        "0.0.2",
        owner.module,
        "",
        "@interface",
        owner.name,
    );
    EntityRef::new(owner.path().trim_start_matches('@'), seed).unwrap()
}

/// The launch record of a target `@app` whose entry has `leaves`, under a
/// ceiling of every interface of the registry.
pub fn record(leaves: Vec<RecordedLeaf>) -> LaunchRecord {
    LaunchRecord {
        target: "@app".to_owned(),
        target_origin: origin("project.vibon", 80, 84),
        revision: format!("sha256:{}", "0".repeat(64)),
        library: StdlibIdentity {
            package: "std".to_owned(),
            version: "0.0.2".to_owned(),
        },
        row: Row::new([]).unwrap(),
        ceiling: Row::new(HostInterface::ALL.map(root)).unwrap(),
        leaves,
    }
}

impl Fixture {
    /// A program of `functions` whose entry, function 0, has no parameter.
    pub fn new(functions: Vec<VibraFunction>) -> Self {
        Self {
            abi: bridge::ABI_VERSION,
            registry_major: HOST_REGISTRY_MAJOR,
            registry_minor: 0,
            entry: 0,
            function_count: None,
            block_count: None,
            functions,
            globals: Vec::new(),
            constants: Vec::new(),
            symbols: Vec::new(),
            triple: bridge::ARCHIVE_TRIPLE.to_owned(),
            baseline: bridge::ARCHIVE_BASELINE.to_owned(),
            origins_digest: String::new(),
            origins: Vec::new(),
            launch_record: launch_data::encode(&record(Vec::new())).into_bytes(),
            params: Vec::new(),
            types: Vec::new(),
            type_components: Vec::new(),
            implementations: Vec::new(),
            implementation_words: Vec::new(),
            leaves: Vec::new(),
        }
        .origins(&[])
    }

    pub fn symbols(mut self, symbols: &[&'static str]) -> Self {
        self.symbols = symbols
            .iter()
            .map(|symbol| VibraTable::new(symbol.as_bytes()))
            .collect();
        self
    }

    /// The origin table `origins`, with its digest.
    pub fn origins(mut self, origins: &[SourceOrigin]) -> Self {
        self.origins = launch_data::encode_origins(origins).into_bytes();
        self.origins_digest = launch_data::origins_digest(&self.origins);
        self
    }

    /// The parameter table `leaves`, as the generator writes it.
    pub fn params(mut self, leaves: &[EntryParam]) -> Self {
        self.leaves = leaves.to_vec();
        self.params = self
            .leaves
            .iter()
            .map(|param| {
                let (some, none) = param.optional.unwrap_or_default();
                VibraParam {
                    leaf: VibraTable::new(param.leaf.as_bytes()),
                    optional: u32::from(param.optional.is_some()),
                    some,
                    none,
                    reserved: 0,
                }
            })
            .collect();
        self
    }

    /// An entry of `leaves`: the parameter table and the launch record. The
    /// entry's row declares its count itself.
    pub fn leaves(mut self, leaves: &[EntryParam]) -> Self {
        let recorded = leaves
            .iter()
            .map(|param| recorded_leaf(&param.leaf, param.optional.is_some()))
            .collect();
        self.launch_record = launch_data::encode(&record(recorded)).into_bytes();
        self.params(leaves)
    }

    /// The descriptor, borrowing the fixture's tables.
    pub fn descriptor(&self) -> VibraProgram {
        let blocks = self
            .functions
            .iter()
            .map(|function| u64::from(function.blocks))
            .sum();
        VibraProgram {
            abi: self.abi,
            registry_major: self.registry_major,
            registry_minor: self.registry_minor,
            entry: self.entry,
            function_count: self.function_count.unwrap_or(self.functions.len() as u64),
            block_count: self.block_count.unwrap_or(blocks),
            functions: VibraTable::new(&self.functions),
            globals: VibraTable::new(&self.globals),
            constants: VibraTable::new(&self.constants),
            symbols: VibraTable::new(&self.symbols),
            triple: VibraTable::new(self.triple.as_bytes()),
            baseline: VibraTable::new(self.baseline.as_bytes()),
            origins_digest: VibraTable::new(self.origins_digest.as_bytes()),
            origins: VibraTable::new(&self.origins),
            launch_record: VibraTable::new(&self.launch_record),
            params: VibraTable::new(&self.params),
            types: VibraTable::new(&self.types),
            type_components: VibraTable::new(&self.type_components),
            implementations: VibraTable::new(&self.implementations),
            implementation_words: VibraTable::new(&self.implementation_words),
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
    /// The most bytes the context held at once: the frames it pushed, each of
    /// the size the executor stated, and the objects.
    pub peak: u64,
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
    let (entered, token, outcome, result, stats, peak, live) = {
        let mut ctx = Context::new(run.limit, globals, &mut host);
        let entered = run.enter_in(&mut ctx, bindings);
        let outcome = outcome(&entered, &ctx);
        let (result, stats) = (ctx.result(), ctx.stats());
        let (peak, live) = (ctx.peak_size(), ctx.live_size());
        // Read last: a result that is no grant records the trap of the read.
        let token = ctx.token_of(result);
        (entered, token, outcome, result, stats, peak, live)
    };
    Left {
        entered,
        token,
        ran: Ran {
            outcome,
            requests: host.requests,
            result,
            stats,
            peak,
            live,
        },
    }
}

/// Admits the fixture and enters it through `Run`, as [`run_entry`] does: the
/// entry's parameters and the origin table are those the descriptor carried.
pub fn enter_bridge(
    fixture: &Fixture,
    bindings: &[Binding],
    limit: u64,
    quota: u64,
) -> Left {
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses, and it
    // outlives the call and is not mutated.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    let run = code.entry(quota, limit);
    run_entry(&run, code.globals(), bindings)
}

/// Runs the fixture, whose entry has no parameter, through admission and
/// `Run`, continuing after every yield.
pub fn run_bridge(fixture: &Fixture, limit: u64, quota: u64) -> Ran {
    enter_bridge(fixture, &[], limit, quota).ran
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
    Fixture::new(vec![
        function(demo_main, 4, 0, false),
        function(even, 7, 1, true),
        function(odd, 7, 1, true),
    ])
    .origins(&[
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ])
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

// -- a held callee -------------------------------------------------------------

extern "C" fn held_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        if resume == 0 {
            ok(sys::function(ctx, 0, 1, &[]))?;
            ok(sys::scalar(ctx, 1, CLASS_I64, 5))?;
            return Ok(sys::call(ctx, 2, &[], 2, 1));
        }
        ok(sys::drop_slot(ctx, 2))?;
        Ok(sys::tail_call_value(ctx, 0, &[1]))
    };
    status(body())
}

extern "C" fn held_body(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::ret(ctx, 0)
}

extern "C" fn held_pause(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    let body = || -> Result<u32, u32> {
        ok(sys::scalar(ctx, 0, CLASS_I64, 0))?;
        Ok(sys::ret(ctx, 0))
    };
    status(body())
}

/// The step functions of `stepper::held_callee`: `main` builds a function
/// value of `body` and an operand, ends a step at a call of `pause`, then
/// tail-calls the value.
pub fn held_callee() -> Fixture {
    Fixture::new(vec![
        function(held_main, 4, 0, false),
        function(held_body, 3, 1, true),
        function(held_pause, 1, 0, false),
        function(held_body, 3, 1, false),
    ])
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

thread_local! {
    /// The code the entry of `entry_code` returns.
    pub static CODE: Counter<u32> = const { Counter::new(0) };
}

extern "C" fn returns_code(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        let code = u64::from(CODE.with(Counter::get));
        ok(sys::scalar(ctx, 0, bridge::CLASS_I32, code))?;
        ok(sys::build(ctx, 1, KIND_WRAPPER, 0, &[0]))?;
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

/// An entry that returns the `ExitCode` `code`.
pub fn entry_code(code: u8) -> Fixture {
    CODE.with(|cell| cell.set(u32::from(code)));
    Fixture::new(vec![function(returns_code, 2, 0, false)])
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

/// An entry that returns a payload-free enum of `variant` (a `Bool`-shaped
/// value for variant 1), which is no `ExitCode`.
pub fn entry_enum(variant: u32) -> Fixture {
    VARIANT.with(|cell| cell.set(variant));
    Fixture::new(vec![function(returns_enum, 1, 0, false)])
}

/// An entry that ends in `trap` at origin 1.
pub fn entry_trap(trap: Trap) -> Fixture {
    ENTRY_TRAP.with(|cell| cell.set(trap));
    ENTRY_ORIGIN.with(|cell| cell.set(1));
    Fixture::new(vec![function(traps, 1, 0, false)]).origins(&[origin(
        "app/main.vib",
        3,
        9,
    )])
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
    Fixture::new(vec![
        function(ending_main, 1, 0, false),
        function(ending_end, 3, 0, false),
    ])
    .origins(&[
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ])
}

/// A required leaf of an entry.
pub fn required(leaf: &str) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: None,
    }
}

/// An optional leaf of an entry, with the variant indices of its `Option`.
pub fn optional(leaf: &str, some: u32, none: u32) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: Some((some, none)),
    }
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
    Fixture::new(vec![function(chooses_main, 4, 1, false)])
        .leaves(&[optional("@log", some, none)])
}

extern "C" fn payload_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::cell(ctx, 1, 0, 0))?;
        Ok(sys::ret(ctx, 1))
    })())
}

/// An entry of one optional leaf that returns the payload of its parameter.
pub fn payload(some: u32, none: u32) -> Fixture {
    Fixture::new(vec![function(payload_main, 2, 1, false)])
        .leaves(&[optional("@log", some, none)])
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
    let mut functions = vec![function(holds_main, slots, 1, false)];
    if hold == Hold::CalledThenTailCalled {
        functions.push(function(hands_on, 1, 1, false));
    }
    if matches!(
        hold,
        Hold::Called | Hold::TailCalled | Hold::CalledThenTailCalled
    ) {
        functions.push(function(pass, 1, 1, false));
    }
    Fixture::new(functions)
        .leaves(&[required("@dir")])
        .origins(&[origin("app/main.vib", 10, 11)])
}

extern "C" fn two_main(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    let kept = KEPT.with(Counter::get);
    status((|| {
        ok(sys::drop_slot(ctx, 1 - kept))?;
        Ok(sys::ret(ctx, kept))
    })())
}

/// An entry of two leaves, the second optional, that returns the parameter
/// `kept`, 0 or 1, and releases the other.
pub fn two(kept: u32) -> Fixture {
    KEPT.with(|cell| cell.set(kept));
    Fixture::new(vec![function(two_main, 2, 2, false)])
        .leaves(&[required("@dir"), optional("@log", 1, 0)])
}

extern "C" fn returns_first(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::ret(ctx, 0)
}

/// An entry whose descriptor row declares one parameter, in a descriptor that
/// carries no leaf for it.
pub fn entry_declaring_a_parameter() -> Fixture {
    Fixture::new(vec![function(returns_first, 1, 1, false)])
}

// -- plans ---------------------------------------------------------------------

/// The top frame a step was about to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub function: u32,
    pub resume: u32,
    pub invocation: Invocation,
    pub depth: usize,
}

/// A code that records the frame each of its steps runs.
struct Watched<'c> {
    code: &'c dyn Code,
    visits: RefCell<Vec<Visit>>,
}

impl Code for Watched<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        self.visits.borrow_mut().push(Visit {
            function: ctx.function().expect("a frame"),
            resume: ctx.resume().expect("a frame"),
            invocation: ctx.invocation().expect("a frame"),
            depth: ctx.depth(),
        });
        self.code.step(ctx)
    }
}

/// [`run_entry`] with no binding, and the frame of each step it took.
pub fn watch_entry(run: &Run<'_>, globals: usize) -> (Left, Vec<Visit>) {
    let watched = Watched {
        code: run.code,
        visits: RefCell::default(),
    };
    let run = Run {
        code: &watched,
        ..*run
    };
    let left = run_entry(&run, globals, &[]);
    (left, watched.visits.into_inner())
}

/// [`watch_entry`] of the fixture, through admission.
pub fn watch_bridge(fixture: &Fixture, limit: u64, quota: u64) -> (Left, Vec<Visit>) {
    let descriptor = fixture.descriptor();
    // SAFETY: the fixture owns every table the descriptor addresses, and it
    // outlives the call and is not mutated.
    let admitted = unsafe { admit(&descriptor) }.expect("an admissible program");
    let code = Generated::new(admitted);
    watch_entry(&code.entry(quota, limit), code.globals())
}

/// What the entry of a [`plans`] fixture does. Each returns the `ExitCode` 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Planned {
    /// Builds a plan of no capture and one of two, over functions that would
    /// trap, and releases both without an `await`.
    Dropped,
    /// Tail-calls a function that calls itself so [`REBUILT`] times, with a
    /// plan built and left in its frame each time.
    Rebuilt,
    /// Awaits a plan of no capture.
    Empty,
    /// Awaits a plan of two captures.
    Once,
    /// Awaits it twice in sequence.
    Twice,
    /// Awaits it in tail position.
    Tail,
    /// Awaits a plan whose function awaits the plan it captured.
    Nested,
    /// As `Nested`, with the inner `await` in tail position.
    NestedTail,
    /// Calls a function between two awaits of one plan.
    Between,
}

pub const PLANNED: [Planned; 9] = [
    Planned::Dropped,
    Planned::Rebuilt,
    Planned::Empty,
    Planned::Once,
    Planned::Twice,
    Planned::Tail,
    Planned::Nested,
    Planned::NestedTail,
    Planned::Between,
];

/// How many times the function of [`Planned::Rebuilt`] calls itself.
pub const REBUILT: u64 = 10_000;

/// The functions of a [`plans`] fixture.
pub const LEAF: u32 = 1;
pub const OUTER: u32 = 2;
pub const PASS: u32 = 3;
pub const EMPTY_LEAF: u32 = 4;
pub const TRAPS_0: u32 = 5;
pub const TRAPS_2: u32 = 6;
pub const REPEAT: u32 = 7;

thread_local! {
    /// What the entry of the next [`plans`] fixture does.
    pub static PLAN: Counter<Planned> = const { Counter::new(Planned::Once) };
}

/// Puts the `ExitCode` 7 in `dst`, through the slot `through`.
fn seven(ctx: Ctx, through: u32, dst: u32) -> Result<(), u32> {
    ok(sys::scalar(ctx, through, bridge::CLASS_I32, 7))?;
    ok(sys::build(ctx, dst, KIND_WRAPPER, 0, &[through]))
}

extern "C" fn plans_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    status((|| match (PLAN.with(Counter::get), resume) {
        (Planned::Dropped, _) => {
            ok(sys::plan(ctx, 0, TRAPS_0, &[]))?;
            ok(sys::drop_slot(ctx, 0))?;
            ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 9))?;
            ok(sys::constant(ctx, 1, 0))?;
            ok(sys::plan(ctx, 2, TRAPS_2, &[0, 1]))?;
            ok(sys::drop_slot(ctx, 2))?;
            seven(ctx, 0, 1)?;
            Ok(sys::ret(ctx, 1))
        }
        (Planned::Rebuilt, _) => {
            ok(sys::scalar(ctx, 0, CLASS_I64, REBUILT))?;
            Ok(sys::tail_call(ctx, REPEAT, &[0]))
        }
        (Planned::Empty, 0) => {
            ok(sys::plan(ctx, 2, EMPTY_LEAF, &[]))?;
            Ok(sys::await_plan(ctx, 2, 1, 0, 1))
        }
        (planned, 0) => {
            ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 7))?;
            ok(sys::constant(ctx, 1, 0))?;
            ok(sys::plan(ctx, 2, LEAF, &[0, 1]))?;
            match planned {
                Planned::Tail => Ok(sys::tail_await(ctx, 2, 1)),
                Planned::Nested | Planned::NestedTail => {
                    ok(sys::plan(ctx, 3, OUTER, &[2]))?;
                    Ok(sys::await_plan(ctx, 3, 1, 0, 1))
                }
                _ => Ok(sys::await_plan(ctx, 2, 1, 0, 1)),
            }
        }
        (Planned::Between, 1) => Ok(sys::call(ctx, PASS, &[0], 0, 2)),
        (Planned::Twice, 1) | (Planned::Between, 2) => {
            ok(sys::drop_slot(ctx, 0))?;
            Ok(sys::await_plan(ctx, 2, 2, 0, resume + 1))
        }
        _ => Ok(sys::ret(ctx, 0)),
    })())
}

extern "C" fn plans_leaf(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::build(ctx, 2, KIND_WRAPPER, 0, &[0]))?;
        Ok(sys::ret(ctx, 2))
    })())
}

extern "C" fn plans_outer(ctx: Ctx, resume: u32) -> u32 {
    counted();
    match (PLAN.with(Counter::get), resume) {
        (Planned::NestedTail, _) => sys::tail_await(ctx, 0, 2),
        (_, 0) => sys::await_plan(ctx, 0, 2, 1, 1),
        _ => sys::ret(ctx, 1),
    }
}

extern "C" fn plans_empty_leaf(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        seven(ctx, 0, 1)?;
        Ok(sys::ret(ctx, 1))
    })())
}

extern "C" fn plans_trap(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    sys::trap(ctx, bridge::trap_number(Trap::InvalidCheckedProgram), 0)
}

extern "C" fn plans_repeat(ctx: Ctx, _resume: u32) -> u32 {
    counted();
    status((|| {
        ok(sys::plan(ctx, 1, TRAPS_0, &[]))?;
        if block(sys::branch(ctx, 0, 1, 2))? == 1 {
            ok(sys::scalar(ctx, 2, CLASS_I64, 1))?;
            ok(sys::op(ctx, 3, OP_I64_SUB, 0, 2))?;
            return Ok(sys::tail_call(ctx, REPEAT, &[3]));
        }
        seven(ctx, 2, 3)?;
        Ok(sys::ret(ctx, 3))
    })())
}

fn two_origins() -> [SourceOrigin; 2] {
    [
        origin("app/main.vib", 10, 11),
        origin("app/main.vib", 20, 21),
    ]
}

/// An entry that does what `planned` says. Its origin table has two records:
/// the first `await` of a program is at ordinal 1 and the second at 2.
pub fn plans(planned: Planned) -> Fixture {
    PLAN.with(|cell| cell.set(planned));
    let mut fixture = Fixture::new(vec![
        function(plans_main, 4, 0, false),
        function(plans_leaf, 3, 2, false),
        function(plans_outer, 2, 1, false),
        function(pass, 1, 1, false),
        function(plans_empty_leaf, 2, 0, false),
        function(plans_trap, 0, 0, false),
        function(plans_trap, 2, 2, false),
        function(plans_repeat, 5, 1, false),
    ])
    .origins(&two_origins());
    fixture.constants = vec![text(CONSTANT_STR, "held")];
    fixture
}

thread_local! {
    /// The links of the next [`chain`], and whether each is in tail position.
    static CHAIN: Counter<(u64, bool)> = const { Counter::new((0, false)) };
    /// Whether the entry of the [`chain`] took its first step.
    static ENTERED: Counter<bool> = const { Counter::new(false) };
    /// The least and the greatest native stack address a marked step saw.
    static STACK: Counter<Option<(usize, usize)>> = const { Counter::new(None) };
}

/// Records the address of a local of the running step function.
fn mark_stack(local: &u8) {
    let here = std::ptr::from_ref(std::hint::black_box(local)).addr();
    STACK.with(|stack| {
        let (low, high) = stack.get().unwrap_or((here, here));
        stack.set(Some((low.min(here), high.max(here))));
    });
}

/// The bytes of native stack between the shallowest and the deepest marked step
/// since the fixture was built.
pub fn stack_spread() -> usize {
    let (low, high) = STACK.with(Counter::get).expect("a marked step");
    high - low
}

/// The step function of the entry and of every link of a [`chain`], one
/// function so that each step has one native frame layout. The entry's first
/// step is the first of the run; after an `await` both go on at block 1.
extern "C" fn chain_step(ctx: Ctx, resume: u32) -> u32 {
    let local = 0_u8;
    mark_stack(&local);
    counted();
    let (links, tail) = CHAIN.with(Counter::get);
    let await_link = || {
        if tail {
            sys::tail_await(ctx, 5, 1)
        } else {
            sys::await_plan(ctx, 5, 1, 6, 1)
        }
    };
    status((|| {
        if !ENTERED.with(|entered| entered.replace(true)) {
            ok(sys::scalar(ctx, 4, CLASS_I64, links - 1))?;
            ok(sys::plan(ctx, 5, 1, &[4]))?;
            return Ok(await_link());
        }
        if resume == 1 {
            return Ok(sys::ret(ctx, 6));
        }
        ok(sys::scalar(ctx, 1, CLASS_I64, 0))?;
        ok(sys::op(ctx, 2, OP_I64_EQ, 0, 1))?;
        if block(sys::branch(ctx, 2, 2, 3))? == 2 {
            seven(ctx, 6, 7)?;
            return Ok(sys::ret(ctx, 7));
        }
        ok(sys::scalar(ctx, 3, CLASS_I64, 1))?;
        ok(sys::op(ctx, 4, OP_I64_SUB, 0, 3))?;
        ok(sys::plan(ctx, 5, 1, &[4]))?;
        Ok(await_link())
    })())
}

/// An entry that awaits a plan whose function awaits another, and so on:
/// `links` awaits, each in tail position or none. The innermost returns the
/// `ExitCode` 7.
pub fn chain(links: u64, tail: bool) -> Fixture {
    CHAIN.with(|cell| cell.set((links, tail)));
    ENTERED.with(|cell| cell.set(false));
    STACK.with(|cell| cell.set(None));
    Fixture::new(vec![
        function(chain_step, 8, 0, false),
        function(chain_step, 8, 1, false),
    ])
    .origins(&two_origins())
}

/// A step that runs `resume` more of itself on the native stack, which a step
/// of generated code never does.
extern "C" fn native_step(ctx: Ctx, resume: u32) -> u32 {
    let local = 0_u8;
    mark_stack(&local);
    if resume > 0 {
        let deeper: extern "C" fn(Ctx, u32) -> u32 = std::hint::black_box(native_step);
        deeper(ctx, resume - 1);
    }
    // Read after the call, so that it is no tail call of the machine.
    u32::from(*std::hint::black_box(&local))
}

/// The spread [`stack_spread`] reports for `calls` nested native calls.
pub fn native_spread(calls: u32) -> usize {
    STACK.with(|cell| cell.set(None));
    native_step(std::ptr::null_mut(), calls);
    stack_spread()
}

thread_local! {
    /// Whether the next [`awaits_a_cell`] entry holds a plan, and whether its
    /// `await` is in tail position.
    static CELL: Counter<(bool, bool)> = const { Counter::new((false, false)) };
}

extern "C" fn awaits_a_cell_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    let (valid, tail) = CELL.with(Counter::get);
    status((|| {
        if resume == 1 {
            return Ok(sys::ret(ctx, 0));
        }
        if valid {
            ok(sys::plan(ctx, 0, 1, &[]))?;
        } else {
            ok(sys::build(ctx, 0, KIND_TUPLE, 0, &[]))?;
        }
        ok(sys::build(ctx, 1, KIND_WRAPPER, 0, &[0]))?;
        ok(sys::cell(ctx, 2, 1, 0))?;
        Ok(if tail {
            sys::tail_await(ctx, 2, 1)
        } else {
            sys::await_plan(ctx, 2, 1, 0, 1)
        })
    })())
}

/// An entry that awaits what it reads from a wrapper: a plan when `valid`, and
/// a tuple otherwise, which no verifier of cells can tell apart.
pub fn awaits_a_cell(valid: bool, tail: bool) -> Fixture {
    CELL.with(|cell| cell.set((valid, tail)));
    Fixture::new(vec![
        function(awaits_a_cell_main, 3, 0, false),
        function(plans_empty_leaf, 2, 0, false),
    ])
    .origins(&two_origins())
}

// -- the host transfer ---------------------------------------------------------

/// The reply shape of an operation on files, as `nexus_host` reads it:
/// `FsError` has 11 cases, whose indices here are the reverse of the registry's
/// order, `Result.ok` is 1, and `Result.err` is 0.
pub static FILE_SHAPE: [u32; 14] = [11, 1, 0, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];

/// The number `nexus_host` takes for the operation whose wire symbol is
/// `symbol`: its position in the list of the operations the bridge performs.
pub fn operation(symbol: &str) -> u32 {
    let position = bridge::HOST_OPERATIONS
        .iter()
        .position(|op| op.symbol() == symbol)
        .expect("an operation the bridge performs");
    u32::try_from(position).unwrap()
}

thread_local! {
    /// Whether the member of the next [`reads`] fixture traps after its read.
    static READ_TRAPS: Counter<bool> = const { Counter::new(false) };
}

/// Builds the path of the one name of the fixture in `dst`.
fn path(ctx: Ctx, dst: u32) -> Result<(), u32> {
    ok(sys::constant(ctx, dst, 0))?;
    ok(sys::build(ctx, dst, KIND_LIST, 0, &[dst]))?;
    ok(sys::build(ctx, dst, KIND_WRAPPER, 0, &[dst]))
}

extern "C" fn reads_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    status((|| {
        if resume == 0 {
            path(ctx, 1)?;
            ok(sys::plan(ctx, 2, 1, &[0, 1]))?;
            return Ok(sys::await_plan(ctx, 2, 1, 3, 1));
        }
        ok(sys::variant(ctx, 4, 3))?;
        if block(sys::branch(ctx, 4, 2, 3))? == 2 {
            ok(sys::scalar(ctx, 0, bridge::CLASS_I32, 0))?;
            ok(sys::build(ctx, 0, KIND_WRAPPER, 0, &[0]))?;
            return Ok(sys::ret(ctx, 0));
        }
        ok(sys::cell(ctx, 0, 3, 0))?;
        ok(sys::variant(ctx, 1, 0))?;
        ok(sys::build(ctx, 1, KIND_WRAPPER, 0, &[1]))?;
        Ok(sys::ret(ctx, 1))
    })())
}

/// A function of a grant and a path that reads the text file there and returns
/// the result.
extern "C" fn read_member(ctx: Ctx, resume: u32) -> u32 {
    counted();
    if resume == 0 {
        return sys::host(ctx, operation("fs.readText"), 0, &[1], &FILE_SHAPE, 2, 1);
    }
    if READ_TRAPS.with(Counter::get) {
        let number = bridge::trap_number(Trap::InvalidCheckedProgram);
        return sys::trap(ctx, number, 1);
    }
    sys::ret(ctx, 2)
}

/// The program of `crates/vibra-nexus-eval/tests/support/host.rs`: an entry of
/// the leaf `@notes` that awaits one read of `name` and returns 0 for a success
/// and the index of the error case for a failure. With `trap` the read's
/// function traps after the read.
pub fn reads(name: &'static str, trap: bool, at: &SourceOrigin) -> Fixture {
    READ_TRAPS.with(|cell| cell.set(trap));
    let mut fixture = Fixture::new(vec![
        function(reads_main, 5, 1, false),
        function(read_member, 3, 2, false),
    ])
    .leaves(&[required("@notes")])
    .symbols(&["fs.readText"])
    .origins(std::slice::from_ref(at));
    fixture.constants = vec![text(CONSTANT_STR, name)];
    fixture
}

extern "C" fn reading_demo_main(ctx: Ctx, resume: u32) -> u32 {
    counted();
    status((|| match resume {
        0 => {
            ok(sys::function(ctx, 1, 1, &[]))?;
            ok(sys::scalar(ctx, 2, CLASS_I64, ROUNDS.with(Counter::get)))?;
            Ok(sys::call_value(ctx, 1, &[2], 3, 1))
        }
        1 => {
            ok(sys::drop_slot(ctx, 1))?;
            ok(sys::drop_slot(ctx, 3))?;
            path(ctx, 4)?;
            ok(sys::plan(ctx, 5, 3, &[0, 4]))?;
            Ok(sys::await_plan(ctx, 5, 1, 6, 2))
        }
        _ => {
            if TRAPS.with(Counter::get) {
                let number = bridge::trap_number(Trap::InvalidHostValue);
                return Ok(sys::trap(ctx, number, 2));
            }
            ok(sys::variant(ctx, 7, 6))?;
            ok(sys::build(ctx, 7, KIND_WRAPPER, 0, &[7]))?;
            Ok(sys::ret(ctx, 7))
        }
    })())
}

/// The demo with its host transfer: the `rounds` tail transfers of [`demo`],
/// then one read of `a.txt` through the leaf `@notes`, then the trap of an
/// invalid host value with origin ordinal 2, or a return of the variant index
/// of the read's result.
pub fn reading_demo(rounds: u64, trap: bool) -> Fixture {
    READ_TRAPS.with(|cell| cell.set(false));
    let mut fixture = demo(rounds, trap);
    fixture.functions[0] = function(reading_demo_main, 8, 1, false);
    fixture.functions.push(function(read_member, 3, 2, false));
    fixture.constants = vec![text(CONSTANT_STR, "a.txt")];
    fixture
        .leaves(&[required("@notes")])
        .symbols(&["fs.readText"])
}
