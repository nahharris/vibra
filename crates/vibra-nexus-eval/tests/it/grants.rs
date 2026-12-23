//! The entry's parameters and the sealed grant, on the reference stepper.
//!
//! A program whose entry has parameters is run by `vibra_nexus::entry::Run`,
//! which fills each parameter with the grant startup bound to its leaf. A
//! grant is a sealed object: a program moves it, copies it, passes it, returns
//! it, and releases it, and can neither build one nor read one.
//!
//! The entry returns `ExitCode`, a wrapper over `U8`, as any function does: a
//! wrapper object whose one cell is the code. `Run` reads the code and
//! releases the wrapper, so a completed run leaves nothing live.
//!
//! The positions of an entry's parameters that are a rejection of the verifier
//! (a count that differs, a scalar-class slot) are rows of `vibra-exec`; the
//! stepper refuses such a program before it runs, which
//! `a_program_the_verifier_rejects_is_never_entered` holds.

use std::cell::Cell as Shared;

use vibra_exec::{
    Block, BlockId, Callee, EntryParam, FuncId, Inst, ObjectKind, OriginId, Program,
    ScalarClass, Slot, Terminator, VerifyErrorKind,
};
use vibra_ir::SourceOrigin;
use vibra_ir::arena::{class, kind};
use vibra_ir::authority::{Entered, Entry, GrantToken};
use vibra_nexus::entry::{EntryParam as Leaf, Run};
use vibra_nexus::{Code, Context, Halt, Step, UNBOUNDED};
use vibra_nexus_eval::{EvalError, Evaluator};

use super::{LIMIT, Refusing, block, deep, drop, function, origin, ret};

/// The two quotas every case runs at: a yield at every checkpoint, and none.
const QUOTAS: [u64; 2] = [1, UNBOUNDED];

const DIR: GrantToken = GrantToken::new(41, 3, 1);
const LOG: GrantToken = GrantToken::new(41, 8, 5);

type Binding = (String, Option<GrantToken>);

fn bound(leaf: &str, token: GrantToken) -> Binding {
    (leaf.to_owned(), Some(token))
}

fn absent(leaf: &str) -> Binding {
    (leaf.to_owned(), None)
}

fn required(leaf: &str) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: None,
    }
}

fn optional(leaf: &str, some: u32, none: u32) -> EntryParam {
    EntryParam {
        leaf: leaf.to_owned(),
        optional: Some((some, none)),
    }
}

/// An `I32` scalar, the class of a `U8`.
fn code(dst: u32, bits: u64) -> Inst {
    Inst::Scalar {
        dst: Slot(dst),
        class: ScalarClass::I32,
        bits,
    }
}

fn call(function: u32, args: &[u32], dst: u32, resume: u32) -> Terminator {
    Terminator::Call {
        callee: Callee::Direct(FuncId(function)),
        args: args.iter().map(|slot| Slot(*slot)).collect(),
        dst: Slot(dst),
        resume: BlockId(resume),
    }
}

fn tail_call(function: u32, args: &[u32]) -> Terminator {
    Terminator::TailCall {
        callee: Callee::Direct(FuncId(function)),
        args: args.iter().map(|slot| Slot(*slot)).collect(),
    }
}

/// An `ExitCode` in `dst`: the wrapper of the code in `src`, which it consumes.
fn wrap(dst: u32, src: u32) -> Inst {
    Inst::Build {
        dst: Slot(dst),
        kind: ObjectKind::Wrapper,
        variant: 0,
        cells: vec![Slot(src)],
    }
}

/// The defect of a toolchain, with no origin: `@runtime.invalidCheckedProgram`.
const DEFECT: (vibra_ir::Trap, Option<SourceOrigin>) =
    (vibra_ir::Trap::InvalidCheckedProgram, None);

/// A value at the host boundary that is no grant, with no origin:
/// `@runtime.invalidHostValue`.
const NO_GRANT: (vibra_ir::Trap, Option<SourceOrigin>) =
    (vibra_ir::Trap::InvalidHostValue, None);

/// The code an entry returned, or the trap and the origin it stopped with.
type Ending = Result<u8, (vibra_ir::Trap, Option<SourceOrigin>)>;

/// The ending of a run that did not reach its limit, and `None` for one that
/// did.
fn ended(entered: &Entered) -> Option<Ending> {
    match entered {
        Entered::Returned(code) => Some(Ok(*code)),
        Entered::Trap { trap, origin, .. } => Some(Err((*trap, origin.clone()))),
        Entered::MemoryExhausted => None,
    }
}

/// What a run of the entry left: its ending, what the context answers for the
/// entry's result read as a grant, and the bytes still live.
#[derive(Debug, PartialEq, Eq)]
struct Left {
    entered: Entered,
    token: Result<GrantToken, Halt>,
    live: u64,
}

impl Left {
    /// The trap and the origin of an ending that is a trap.
    fn trap(&self) -> Option<(vibra_ir::Trap, Option<SourceOrigin>)> {
        match &self.entered {
            Entered::Trap { trap, origin, .. } => Some((*trap, origin.clone())),
            _ => None,
        }
    }
}

/// Runs the entry of `program` in a context of its own, with `bindings`.
fn enter_with(program: &Program, bindings: &[Binding], quota: u64, limit: u64) -> Left {
    let code = Evaluator::new(program).expect("valid execution IR");
    let params = code.entry_params();
    let run = code.entry(&params, quota, limit);
    let mut host = Refusing::default();
    let left = {
        let mut ctx = Context::new(limit, code.globals(), &mut host);
        let entered = run.enter_in(&mut ctx, bindings);
        let result = ctx.result();
        let token = ctx.token_of(result);
        Left {
            entered,
            token,
            live: ctx.live_size(),
        }
    };
    assert_eq!(
        host.requests, 0,
        "entering a program asks nothing of the host"
    );
    left
}

/// Runs the entry through `Entry::enter`, as a launch does.
fn enter(program: &Program, bindings: &[Binding], quota: u64, limit: u64) -> Entered {
    let code = Evaluator::new(program).expect("valid execution IR");
    let params = code.entry_params();
    let mut run = code.entry(&params, quota, limit);
    let mut host = Refusing::default();
    let entered = match run.enter(bindings, 1, &mut host) {
        Ok(entered) => entered,
        Err(never) => match never {},
    };
    assert_eq!(
        host.requests, 0,
        "entering a program asks nothing of the host"
    );
    entered
}

/// An entry with no parameter that calls `end` and returns what it answers.
fn ending(insts: Vec<Inst>, term: Terminator) -> Program {
    let main = function(
        "main",
        0,
        false,
        1,
        vec![
            block(Vec::new(), call(1, &[], 0, 1)),
            block(Vec::new(), ret(0)),
        ],
    );
    let end = function("end", 0, false, 3, vec![block(insts, term)]);
    Program::new(vec![main, end], FuncId(0)).with_origins(vec![origin(10), origin(20)])
}

/// An entry that returns a bare scalar, with no wrapper.
fn returns(class: ScalarClass, bits: u64) -> Program {
    let value = Inst::Scalar {
        dst: Slot(0),
        class,
        bits,
    };
    ending(vec![value], ret(0))
}

/// An entry that returns the wrapper of a scalar: an `ExitCode` when the
/// scalar is a `U8`.
fn wraps(class: ScalarClass, bits: u64) -> Program {
    let value = Inst::Scalar {
        dst: Slot(0),
        class,
        bits,
    };
    ending(vec![value, wrap(1, 0)], ret(1))
}

/// An entry that returns the wrapper of a reference: of a tuple of 7.
fn wraps_a_reference() -> Program {
    let tuple = Inst::Build {
        dst: Slot(1),
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: vec![Slot(0)],
    };
    ending(vec![code(0, 7), tuple, wrap(2, 1)], ret(2))
}

fn builds(kind: ObjectKind) -> Program {
    let object = Inst::Build {
        dst: Slot(1),
        kind,
        variant: 0,
        cells: vec![Slot(0)],
    };
    ending(vec![code(0, 7), object], ret(1))
}

fn traps(trap: vibra_ir::Trap, origin: u32) -> Program {
    let end = Terminator::Trap {
        trap,
        origin: OriginId(origin),
    };
    ending(Vec::new(), end)
}

/// Every ending of a run, at a quota of one and unbounded: the two are equal,
/// and a run that returned a code left nothing live.
#[test]
fn a_run_ends_as_the_entry_did_at_a_quota_of_one_and_unbounded() {
    let host_value = vibra_ir::Trap::InvalidHostValue;
    let checked = vibra_ir::Trap::InvalidCheckedProgram;
    let cases: Vec<(&str, Program, Ending)> = vec![
        // The entry returns an `ExitCode`: the wrapper of a `U8`.
        ("the code 0", wraps(ScalarClass::I32, 0), Ok(0)),
        ("the code 7", wraps(ScalarClass::I32, 7), Ok(7)),
        (
            "the code 7, built as a wrapper",
            builds(ObjectKind::Wrapper),
            Ok(7),
        ),
        ("the code 255", wraps(ScalarClass::I32, 255), Ok(255)),
        // The entry returns a value that is no `ExitCode`.
        ("a bare 7", returns(ScalarClass::I32, 7), Err(DEFECT)),
        ("a bare 0", returns(ScalarClass::I32, 0), Err(DEFECT)),
        (
            "a wrapper of 256",
            wraps(ScalarClass::I32, 256),
            Err(DEFECT),
        ),
        (
            "a wrapper of the greatest 32-bit scalar",
            wraps(ScalarClass::I32, u64::from(u32::MAX)),
            Err(DEFECT),
        ),
        (
            "a wrapper of a 64-bit 7",
            wraps(ScalarClass::I64, 7),
            Err(DEFECT),
        ),
        (
            "a wrapper of a float",
            wraps(ScalarClass::F64, 0),
            Err(DEFECT),
        ),
        ("a wrapper of a reference", wraps_a_reference(), Err(DEFECT)),
        ("a tuple of 7", builds(ObjectKind::Tuple), Err(DEFECT)),
        // The entry traps: the trap's code and the origin its ordinal names.
        (
            "a trap at the second origin",
            traps(host_value, 2),
            Err((host_value, Some(origin(20)))),
        ),
        (
            "a trap at the first origin",
            traps(checked, 1),
            Err((checked, Some(origin(10)))),
        ),
        (
            "a trap with no origin",
            traps(host_value, 0),
            Err((host_value, None)),
        ),
    ];
    for (name, program, expected) in cases {
        let [sliced, whole] =
            QUOTAS.map(|quota| enter_with(&program, &[], quota, LIMIT));
        assert_eq!(sliced, whole, "{name}: the quota changed the ending");
        if expected.is_ok() {
            assert_eq!(whole.live, 0, "{name}: the run released the wrapper");
        }
        assert_eq!(ended(&whole.entered), Some(expected), "{name}");
        // The launch's path answers the same ending.
        assert_eq!(
            enter(&program, &[], UNBOUNDED, LIMIT),
            whole.entered,
            "{name}"
        );
    }
    // The entry exhausts the limit: the host event, at both quotas.
    for quota in QUOTAS {
        assert_eq!(
            enter(&deep(100_000), &[], quota, 64 * 1024),
            Entered::MemoryExhausted,
            "quota {quota}"
        );
    }
}

/// An entry of one optional leaf that answers `1` in the branch of `some`, `2`
/// in the branch of `none`, and `3` for any other variant.
fn chooses(some: u32, none: u32) -> Program {
    let targets = (0..=some.max(none))
        .map(|variant| {
            BlockId(if variant == some {
                1
            } else if variant == none {
                2
            } else {
                3
            })
        })
        .collect();
    let answer = |bits: u64| block(vec![code(2, bits), wrap(3, 2)], ret(3));
    let main = function(
        "main",
        1,
        false,
        4,
        vec![
            block(
                vec![Inst::Variant {
                    dst: Slot(1),
                    object: Slot(0),
                }],
                Terminator::Switch {
                    value: Slot(1),
                    targets,
                    default: BlockId(3),
                },
            ),
            answer(1),
            answer(2),
            answer(3),
        ],
    );
    Program::new(vec![main], FuncId(0))
        .with_entry_params(vec![optional("@log", some, none)])
}

/// An entry of one optional leaf that returns the payload of its parameter.
fn payload(some: u32, none: u32) -> Program {
    let main = function(
        "main",
        1,
        false,
        2,
        vec![block(
            vec![Inst::Cell {
                dst: Slot(1),
                object: Slot(0),
                index: 0,
            }],
            ret(1),
        )],
    );
    Program::new(vec![main], FuncId(0))
        .with_entry_params(vec![optional("@log", some, none)])
}

/// An optional leaf is `some` of its grant when it is bound and `none` when it
/// is absent, through the variant indices the program records, in either
/// order.
#[test]
fn an_optional_leaf_is_some_of_its_grant_or_none() {
    for (some, none) in [(1, 0), (0, 1)] {
        for quota in QUOTAS {
            let at = format!("some {some}, none {none}, quota {quota}");
            let program = chooses(some, none);
            assert_eq!(
                enter(&program, &[bound("@log", LOG)], quota, LIMIT),
                Entered::Returned(1),
                "a bound leaf takes the branch of `some`: {at}"
            );
            assert_eq!(
                enter(&program, &[absent("@log")], quota, LIMIT),
                Entered::Returned(2),
                "an absent leaf takes the branch of `none`: {at}"
            );
            // The payload of `some` is the grant startup bound.
            let left =
                enter_with(&payload(some, none), &[bound("@log", LOG)], quota, LIMIT);
            assert_eq!(left.token, Ok(LOG), "{at}");
            // `none` has no payload to read.
            let left =
                enter_with(&payload(some, none), &[absent("@log")], quota, LIMIT);
            assert_eq!(left.trap(), Some(DEFECT), "{at}");
            assert_eq!(left.token, Err(Halt::Trap), "{at}");
        }
    }
}

/// An entry of one required leaf whose first block is `insts` and `term`,
/// followed by `more` blocks and `functions`.
fn holds(
    slots: u32,
    insts: Vec<Inst>,
    term: Terminator,
    more: Vec<Block>,
    functions: Vec<vibra_exec::Function>,
) -> Program {
    let mut blocks = vec![block(insts, term)];
    blocks.extend(more);
    let mut all = vec![function("main", 1, false, slots, blocks)];
    all.extend(functions);
    Program::new(all, FuncId(0)).with_entry_params(vec![required("@dir")])
}

/// A function that returns its one parameter.
fn pass(name: &str) -> vibra_exec::Function {
    function(name, 1, false, 1, vec![block(Vec::new(), ret(0))])
}

/// A grant that a program moves, copies, passes to a call and to a tail call,
/// returns, and holds in an object is the grant it was given: the entry
/// returns it, which is no `ExitCode`, and the context answers the installed
/// token for the result.
#[test]
fn a_grant_survives_every_transfer() {
    let moved = Inst::Move {
        dst: Slot(1),
        src: Slot(0),
    };
    let copied = Inst::Copy {
        dst: Slot(1),
        src: Slot(0),
    };
    let tuple = Inst::Build {
        dst: Slot(1),
        kind: ObjectKind::Tuple,
        variant: 0,
        cells: vec![Slot(0)],
    };
    let read = Inst::Cell {
        dst: Slot(2),
        object: Slot(1),
        index: 0,
    };
    let after = || vec![block(Vec::new(), ret(1))];
    let hands_on = function(
        "handsOn",
        1,
        false,
        1,
        vec![block(Vec::new(), tail_call(2, &[0]))],
    );
    let cases = [
        (
            "returned",
            holds(1, Vec::new(), ret(0), Vec::new(), Vec::new()),
        ),
        (
            "moved",
            holds(2, vec![moved], ret(1), Vec::new(), Vec::new()),
        ),
        (
            "copied, the first reference released",
            holds(2, vec![copied, drop(0)], ret(1), Vec::new(), Vec::new()),
        ),
        (
            "passed to a call and returned",
            holds(
                2,
                Vec::new(),
                call(1, &[0], 1, 1),
                after(),
                vec![pass("pass")],
            ),
        ),
        (
            "passed to a tail call",
            holds(
                1,
                Vec::new(),
                tail_call(1, &[0]),
                Vec::new(),
                vec![pass("pass")],
            ),
        ),
        (
            "passed to a call, to a tail call, and returned",
            holds(
                2,
                Vec::new(),
                call(1, &[0], 1, 1),
                after(),
                vec![hands_on, pass("pass")],
            ),
        ),
        (
            "held in a tuple and read back",
            holds(
                3,
                vec![tuple, read, drop(1)],
                ret(2),
                Vec::new(),
                Vec::new(),
            ),
        ),
    ];
    for (name, program) in cases {
        let [sliced, whole] = QUOTAS
            .map(|quota| enter_with(&program, &[bound("@dir", DIR)], quota, LIMIT));
        assert_eq!(sliced, whole, "{name}: the quota changed what the run left");
        assert_eq!(
            whole.trap(),
            Some(DEFECT),
            "{name}: a grant is no `ExitCode`"
        );
        assert_eq!(whole.token, Ok(DIR), "{name}");
    }
}

/// A released grant leaves nothing live, and the run goes on.
#[test]
fn a_released_grant_leaves_nothing_live() {
    let program = holds(
        3,
        vec![drop(0), code(1, 4), wrap(2, 1)],
        ret(2),
        Vec::new(),
        Vec::new(),
    );
    for quota in QUOTAS {
        let left = enter_with(&program, &[bound("@dir", DIR)], quota, LIMIT);
        assert_eq!(left.entered, Entered::Returned(4), "quota {quota}");
        assert_eq!(left.live, 0, "quota {quota}");
    }
}

/// The entry's parameters at each count: none, one, and two, each parameter
/// the grant of its own leaf whatever the order of the bindings.
#[test]
fn each_parameter_is_the_grant_of_its_own_leaf() {
    // No parameter: bindings name no leaf of the program and are not read.
    let none = wraps(ScalarClass::I32, 5);
    for bindings in [Vec::new(), vec![bound("@dir", DIR)]] {
        assert_eq!(
            enter(&none, &bindings, UNBOUNDED, LIMIT),
            Entered::Returned(5)
        );
    }
    // Two parameters: the program returns one and releases the other.
    let two = |kept: u32| {
        let main = function(
            "main",
            2,
            false,
            2,
            vec![block(vec![drop(1 - kept)], ret(kept))],
        );
        Program::new(vec![main], FuncId(0))
            .with_entry_params(vec![required("@dir"), optional("@log", 1, 0)])
    };
    let orders = [
        [bound("@dir", DIR), bound("@log", LOG)],
        [bound("@log", LOG), bound("@dir", DIR)],
    ];
    for bindings in orders {
        for quota in QUOTAS {
            let first = enter_with(&two(0), &bindings, quota, LIMIT);
            assert_eq!(first.token, Ok(DIR), "the first parameter is `@dir`");
            // The second is `some` of the grant of `@log`: an object, no grant.
            let second = enter_with(&two(1), &bindings, quota, LIMIT);
            assert_eq!(second.trap(), Some(DEFECT));
            assert_eq!(second.token, Err(Halt::Trap), "an `Option` is no grant");
        }
    }
    // One required and one optional leaf, the optional absent.
    let both = [bound("@dir", DIR), absent("@log")];
    assert_eq!(enter_with(&two(0), &both, UNBOUNDED, LIMIT).token, Ok(DIR));
}

/// A required leaf with no binding is the trap `@runtime.invalidHostValue`
/// with no origin, and nothing of the program runs: the entry here would trap
/// with another code and an origin at its first step.
#[test]
fn a_required_leaf_with_no_binding_is_a_defect_before_any_step() {
    let program = holds(
        1,
        Vec::new(),
        Terminator::Trap {
            trap: vibra_ir::Trap::InvalidCheckedProgram,
            origin: OriginId(1),
        },
        Vec::new(),
        Vec::new(),
    )
    .with_origins(vec![origin(10)]);
    let unbound = Some((vibra_ir::Trap::InvalidHostValue, None));
    let stepped = Some((vibra_ir::Trap::InvalidCheckedProgram, Some(origin(10))));
    for quota in QUOTAS {
        let run = |bindings: &[Binding]| enter_with(&program, bindings, quota, LIMIT);
        assert_eq!(run(&[]).trap(), unbound, "no binding");
        assert_eq!(run(&[absent("@dir")]).trap(), unbound, "bound to absence");
        assert_eq!(
            run(&[bound("@log", LOG)]).trap(),
            unbound,
            "only another leaf is bound"
        );
        assert_eq!(run(&[bound("@dir", DIR)]).trap(), stepped, "bound");
    }
}

/// The stepper holds only a verified program: a count of entry parameters
/// that differs, a parameter used as a scalar, and a build of the sealed kind
/// are refused before anything runs.
#[test]
fn a_program_the_verifier_rejects_is_never_entered() {
    let refused = |program: &Program| match Evaluator::new(program) {
        Err(EvalError::Invalid(error)) => Some(error.kind),
        _ => None,
    };
    let uncounted = Program::new(vec![pass("main")], FuncId(0));
    assert_eq!(
        refused(&uncounted),
        Some(VerifyErrorKind::EntryParamCount {
            expected: 1,
            found: 0
        })
    );
    let branches = holds(
        1,
        Vec::new(),
        Terminator::Branch {
            cond: Slot(0),
            then_block: BlockId(1),
            else_block: BlockId(1),
        },
        vec![block(Vec::new(), ret(0))],
        Vec::new(),
    );
    assert!(matches!(
        refused(&branches),
        Some(VerifyErrorKind::ClassMismatch { .. })
    ));
    let forges = ending(
        vec![
            Inst::Scalar {
                dst: Slot(0),
                class: ScalarClass::I64,
                bits: 0,
            },
            Inst::Build {
                dst: Slot(1),
                kind: ObjectKind::Grant,
                variant: 0,
                cells: vec![Slot(0)],
            },
        ],
        ret(1),
    );
    assert_eq!(
        refused(&forges),
        Some(VerifyErrorKind::SealedKindBuilt(ObjectKind::Grant))
    );
}

/// What a hand-written program does with the frame of an entry whose slot 0
/// holds the grant of the one leaf, entry 0 of the context's tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Forgery {
    /// Builds an object of an arena kind over the index of the grant, and
    /// reads it as a grant.
    Build(u8),
    /// Builds an object of the sealed kind with no cell, and reads it.
    BuildEmpty,
    /// Reads the index of the grant, a scalar, as a grant.
    Index,
    /// Reads a cell of the grant, as of a tuple, and reads that as a grant.
    ReadCell,
    /// No forgery: reads a copy of the grant.
    Honest,
}

/// How far a forgery got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reached {
    /// Nothing was made.
    Nothing,
    /// The value the program reads as a grant was made.
    Made,
}

/// A program that is no execution IR and passed no verifier: it is stepped
/// directly, through the methods of the context the stepper calls.
struct Forger {
    forgery: Forgery,
    reached: Shared<Reached>,
    answered: Shared<Option<GrantToken>>,
}

impl Forger {
    fn forge(&self, ctx: &mut Context<'_>) -> Result<bool, Halt> {
        ctx.scalar(1, class::I64, 0)?;
        match self.forgery {
            Forgery::Build(arena_kind) => ctx.build(2, arena_kind, 0, &[1])?,
            Forgery::BuildEmpty => ctx.build(2, kind::GRANT, 0, &[])?,
            Forgery::Index => ctx.move_slot(2, 1)?,
            Forgery::ReadCell => ctx.cell(2, 0, 0)?,
            Forgery::Honest => ctx.copy(2, 0)?,
        }
        self.reached.set(Reached::Made);
        let forged = ctx.slot(2)?;
        let token = ctx.token_of(forged)?;
        self.answered.set(Some(token));
        ctx.scalar(3, class::I32, 0)?;
        ctx.build(3, kind::WRAPPER, 0, &[3])?;
        ctx.ret(3)
    }
}

impl Code for Forger {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        match self.forge(ctx) {
            Ok(true) => Step::Done,
            Ok(false) => Step::Continue,
            Err(Halt::Trap) => Step::Trap,
            Err(Halt::Exhausted) => Step::Exhausted,
            Err(Halt::Reductions) => Step::Reductions,
            Err(Halt::Failed) => Step::Failed,
        }
    }
}

/// `ATK-native-grant-forged`: an unverified program, stepped directly, that
/// builds the sealed kind, and one that reads another value as a grant. The
/// build is `@runtime.invalidCheckedProgram` at the build, the read is
/// `@runtime.invalidHostValue` at `token_of`, and no token is answered.
#[test]
fn atk_native_grant_forged() {
    let leaf = [Leaf {
        leaf: "@dir".to_owned(),
        optional: None,
    }];
    let attempt = |forgery: Forgery, quota: u64| {
        let forger = Forger {
            forgery,
            reached: Shared::new(Reached::Nothing),
            answered: Shared::new(None),
        };
        let mut run = Run {
            code: &forger,
            entry: 0,
            slots: 4,
            quota,
            limit: LIMIT,
            globals: 0,
            params: &leaf,
            origins: &[],
            types: vibra_nexus::TypeTable::empty(),
            implementations: vibra_nexus::Implementations::empty(),
        };
        let mut host = Refusing::default();
        let entered = match run.enter(&[bound("@dir", DIR)], 1, &mut host) {
            Ok(entered) => entered,
            Err(never) => match never {},
        };
        assert_eq!(host.requests, 0);
        (ended(&entered), forger.reached.get(), forger.answered.get())
    };
    let other_kinds = [
        kind::TUPLE,
        kind::LIST,
        kind::DICT,
        kind::RECORD,
        kind::VARIANT,
        kind::WRAPPER,
        kind::FUNCTION,
    ];
    for quota in QUOTAS {
        // A build of the sealed kind traps at the build: nothing is made.
        for forgery in [Forgery::Build(kind::GRANT), Forgery::BuildEmpty] {
            assert_eq!(
                attempt(forgery, quota),
                (Some(Err(DEFECT)), Reached::Nothing, None),
                "{forgery:?}, quota {quota}"
            );
        }
        // An object of any other kind that holds the index of a grant is
        // built, and reading it as a grant traps at `token_of`: it is an
        // invalid value at the host boundary.
        for arena_kind in other_kinds {
            assert_eq!(
                attempt(Forgery::Build(arena_kind), quota),
                (Some(Err(NO_GRANT)), Reached::Made, None),
                "an object of kind {arena_kind}, quota {quota}"
            );
        }
        // The index itself is no grant.
        assert_eq!(
            attempt(Forgery::Index, quota),
            (Some(Err(NO_GRANT)), Reached::Made, None),
            "quota {quota}"
        );
        // A grant is not read as a tuple: the read traps and gives no cell.
        assert_eq!(
            attempt(Forgery::ReadCell, quota),
            (Some(Err(DEFECT)), Reached::Nothing, None),
            "quota {quota}"
        );
        // The grant itself answers its token: the program above is one that
        // would have answered a token had a forgery passed.
        assert_eq!(
            attempt(Forgery::Honest, quota),
            (Some(Ok(0)), Reached::Made, Some(DIR)),
            "quota {quota}"
        );
    }
}

/// A verified program that reads a cell of its grant, as of a tuple, stops
/// with `@runtime.invalidCheckedProgram`.
#[test]
fn a_grant_read_as_a_tuple_is_a_defect() {
    let read = Inst::Cell {
        dst: Slot(1),
        object: Slot(0),
        index: 0,
    };
    let program = holds(2, vec![read], ret(1), Vec::new(), Vec::new());
    for quota in QUOTAS {
        let left = enter_with(&program, &[bound("@dir", DIR)], quota, LIMIT);
        assert_eq!(left.trap(), Some(DEFECT), "quota {quota}");
        assert_eq!(left.token, Err(Halt::Trap), "quota {quota}");
    }
}

/// The function step 58 adds before an entry with a record parameter: it
/// takes the leaves `@files.dir` (required) and `@files.log` (optional),
/// builds the record `{dir log}` from them, and calls `main` in tail
/// position. `main` reads the cell `index` of the record, releases the
/// record, and returns the cell.
fn record_entry(index: u32) -> Program {
    let start = function(
        "main (grant leaves)",
        2,
        false,
        3,
        vec![block(
            vec![Inst::Build {
                dst: Slot(2),
                kind: ObjectKind::Record,
                variant: 0,
                cells: vec![Slot(0), Slot(1)],
            }],
            tail_call(1, &[2]),
        )],
    );
    let main = function(
        "main",
        1,
        false,
        2,
        vec![block(
            vec![
                Inst::Cell {
                    dst: Slot(1),
                    object: Slot(0),
                    index,
                },
                drop(0),
            ],
            ret(1),
        )],
    );
    Program::new(vec![start, main], FuncId(0))
        .with_entry_params(vec![required("@files.dir"), optional("@files.log", 1, 0)])
}

/// A record built from the leaves holds the grant of each in its own cell:
/// the required leaf's grant, and `some` of the optional leaf's grant or
/// `none`. The entry reached through the tail call sees the record whole, at
/// both quotas, and a run that returns an `ExitCode` after releasing the
/// record leaves nothing live.
#[test]
fn a_record_of_leaves_holds_each_grant_in_its_cell() {
    let present = [bound("@files.dir", DIR), bound("@files.log", LOG)];
    let absent_log = [bound("@files.dir", DIR), absent("@files.log")];
    for quota in QUOTAS {
        for bindings in [&present[..], &absent_log[..]] {
            let left = enter_with(&record_entry(0), bindings, quota, LIMIT);
            assert_eq!(left.token, Ok(DIR), "quota {quota}");
        }
        // The optional cell is an `Option`, no grant.
        let left = enter_with(&record_entry(1), &present, quota, LIMIT);
        assert_eq!(left.token, Err(Halt::Trap), "quota {quota}");
        // Its variant is `some` when the leaf is bound and `none` when it is
        // absent: `main` answers 1 for `some` and 2 for `none`.
        let answer = |bits: u64| block(vec![code(3, bits), wrap(4, 3)], ret(4));
        let chooses = function(
            "main",
            1,
            false,
            5,
            vec![
                block(
                    vec![
                        Inst::Cell {
                            dst: Slot(1),
                            object: Slot(0),
                            index: 1,
                        },
                        drop(0),
                        Inst::Variant {
                            dst: Slot(2),
                            object: Slot(1),
                        },
                        drop(1),
                    ],
                    Terminator::Switch {
                        value: Slot(2),
                        targets: vec![BlockId(2), BlockId(1)],
                        default: BlockId(3),
                    },
                ),
                answer(1),
                answer(2),
                answer(3),
            ],
        );
        let mut program = record_entry(0);
        program.functions[1] = chooses;
        for (bindings, expected) in [(&present[..], 1), (&absent_log[..], 2)] {
            let left = enter_with(&program, bindings, quota, LIMIT);
            assert_eq!(left.entered, Entered::Returned(expected), "quota {quota}");
            assert_eq!(left.live, 0, "quota {quota}");
        }
        let released = function(
            "main",
            1,
            false,
            3,
            vec![block(vec![drop(0), code(1, 4), wrap(2, 1)], ret(2))],
        );
        let mut program = record_entry(0);
        program.functions[1] = released;
        for bindings in [&present[..], &absent_log[..]] {
            let left = enter_with(&program, bindings, quota, LIMIT);
            assert_eq!(left.entered, Entered::Returned(4), "quota {quota}");
            assert_eq!(left.live, 0, "quota {quota}");
        }
    }
}

/// An entry that tells with `sealed` which of the two the object in slot 0
/// is, after `before` ran, and returns `10` for an interface value, `11` for
/// a sealed grant and `12` for any other answer.
fn tells(params: u32, before: Vec<Inst>) -> Program {
    let answer = |bits: u64| block(vec![code(2, bits), wrap(3, 2)], ret(3));
    let mut insts = before;
    insts.push(Inst::Sealed {
        dst: Slot(1),
        object: Slot(0),
    });
    let main = function(
        "main",
        params,
        false,
        5,
        vec![
            block(
                insts,
                Terminator::Switch {
                    value: Slot(1),
                    targets: vec![BlockId(1), BlockId(2)],
                    default: BlockId(3),
                },
            ),
            answer(10),
            answer(11),
            answer(12),
        ],
    );
    Program::new(vec![main], FuncId(0))
}

/// `docs/roadmap/v0.0.3/m1/design/descriptors.md`, "Selection and dynamic
/// dispatch": the kind of the object tells a sealed grant from an interface
/// value, and an object of any other kind is a defect of the program.
#[test]
fn sealed_tells_a_grant_from_an_interface_value() {
    let grant = tells(1, Vec::new()).with_entry_params(vec![required("@dir")]);
    let held = |kind| {
        let node = vibra_exec::TypeNode {
            form: vibra_exec::TypeForm::U8,
            head: 0,
            components: Vec::new(),
        };
        tells(
            0,
            vec![
                code(2, 7),
                Inst::Type {
                    dst: Slot(3),
                    ty: vibra_exec::TypeRef(0),
                },
                Inst::Build {
                    dst: Slot(0),
                    kind,
                    variant: 0,
                    cells: vec![Slot(2), Slot(3)],
                },
            ],
        )
        .with_types(vec![node], Vec::new())
    };
    for quota in QUOTAS {
        let left = enter_with(&grant, &[bound("@dir", DIR)], quota, LIMIT);
        assert_eq!(ended(&left.entered), Some(Ok(11)), "quota {quota}");
        let left = enter_with(&held(ObjectKind::Interface), &[], quota, LIMIT);
        assert_eq!(ended(&left.entered), Some(Ok(10)), "quota {quota}");
        let left = enter_with(&held(ObjectKind::Tuple), &[], quota, LIMIT);
        assert_eq!(left.trap(), Some(DEFECT), "quota {quota}");
    }
}
