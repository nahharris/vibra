//! Checked sources, a host that grants nothing, and the positions a plan
//! stands in, each stepped with a probe of every invocation. Shared with the
//! comparison with the interpreter in `vibra-conformance`.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;

use vibra_exec::{Program, verified};
use vibra_ir::authority::{
    GrantToken, HostCompletion, HostContext, HostFault, HostRequest, Issued,
    NarrowRequest, Narrowed, Receipt,
};
use vibra_ir::external::host::TestWorldOp;
use vibra_ir::{CheckedProgram, Value};
use vibra_lower::lower;
use vibra_nexus::{Cell, Code, Context, Invocation, Outcome, Step, run};
use vibra_nexus_eval::Evaluator;
use vibra_workspace::{
    Discovery, Expectations, RealTree, WorkspaceCapture, check_snapshot,
    edit::staged::StagedTree,
};

const PROJECT: &str = r#"{format = @project.v2 package = {name = "core" version = "0.1.0"}
targets = [{name = @app kind = @lib root = "src/app"}] dependencies = [=]}"#;
const TEST: &str = "use @std.assert
use @app.core
test \"sample\" do let _ be await (core.sample) endlet endtest";
pub(super) const LIMIT: u64 = 256 * 1024 * 1024;

fn captured(source: &str, test: Option<&str>) -> WorkspaceCapture {
    captured_with(&[("core", source)], test)
}

/// The project of the modules `app.<name>` of `modules`, and of the tests
/// `test` beside them.
fn captured_with(modules: &[(&str, &str)], test: Option<&str>) -> WorkspaceCapture {
    let root = &Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.write(root.join("project.vibon"), PROJECT.as_bytes().to_vec());
    for (name, source) in modules {
        let path = root.join(format!("src/app/{name}.vib"));
        staged.write(path, source.as_bytes().to_vec());
    }
    if let Some(test) = test {
        staged.write(root.join("tests/core.vib"), test.as_bytes().to_vec());
    }
    WorkspaceCapture::capture_in(&staged, root, Discovery::Exact)
}

/// The program whose entry is `sample` of the module `source`.
pub(super) fn checked(source: &str) -> (WorkspaceCapture, CheckedProgram) {
    checked_modules(&[("core", source)])
}

/// The program whose entry is `sample` of the module `app.core`, one of
/// `modules`, each `(name, source)` the module `app.<name>`.
pub(super) fn checked_modules(
    modules: &[(&str, &str)],
) -> (WorkspaceCapture, CheckedProgram) {
    let capture = captured_with(modules, None);
    let source = modules
        .iter()
        .map(|(_, source)| *source)
        .collect::<Vec<_>>()
        .join("\n");
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(!check.has_errors(), "{source}\n{:?}", check.diagnostics());
    let result = check.check().unwrap();
    let set = result.module_set().unwrap();
    let entry = result
        .functions()
        .iter()
        .find(|(name, _)| name == "app.core.sample")
        .unwrap()
        .1;
    let program = CheckedProgram::for_entry(set.clone(), entry).unwrap();
    (capture, program)
}

/// What the checker reports for the module `source`, which it refuses.
#[allow(dead_code)]
pub(super) fn refused_by_checker(source: &str) -> String {
    let capture = captured(source, None);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(check.has_errors(), "{source}");
    format!("{:?}", check.diagnostics())
}

/// The program whose entry is a test body that awaits the procedure `sample`
/// of the module `source`, which is public.
#[allow(dead_code)]
pub(super) fn checked_test(source: &str) -> CheckedProgram {
    checked_test_with(source, TEST)
}

/// The program whose entry is the body of the one test of `test`, beside the
/// module `source`.
#[allow(dead_code)]
pub(super) fn checked_test_with(source: &str, test: &str) -> CheckedProgram {
    let capture = captured(source, Some(test));
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(!check.has_errors(), "{source}\n{:?}", check.diagnostics());
    let result = check.check().unwrap();
    let [test] = result.tests() else {
        panic!("{source}")
    };
    let set = Arc::clone(result.test_set().unwrap());
    CheckedProgram::for_entry(set, test.function().unwrap()).unwrap()
}

pub(super) struct Refusing;
impl HostContext for Refusing {
    fn host(&mut self, _: HostRequest<'_>) -> Result<HostCompletion, HostFault> {
        panic!("unexpected submission")
    }
    fn commit(&mut self, _: Receipt) -> Result<(), HostFault> {
        panic!("unexpected commit")
    }
    fn narrow(&mut self, _: NarrowRequest<'_>) -> Result<Narrowed, HostFault> {
        panic!("unexpected narrowing")
    }
    fn test_world(
        &mut self,
        _: TestWorldOp,
        _: GrantToken,
        _: &[Value],
        _: u64,
    ) -> Result<Issued, HostFault> {
        panic!("unexpected test world")
    }
}

/// One entry of a function of the module `app.core`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Visit {
    pub(super) name: String,
    pub(super) ordinal: u64,
    pub(super) parent: Option<u64>,
}

/// What one run showed.
pub(super) struct Stepped {
    pub(super) visits: Vec<Visit>,
    /// The bytes of the result: of a `U8`, or of a `List(U8)`.
    pub(super) bytes: Vec<u8>,
    #[allow(dead_code)]
    pub(super) max_depth: usize,
    #[allow(dead_code)]
    pub(super) tail_transfers: u64,
}

struct Probe<'a> {
    program: &'a Program,
    code: Evaluator<'a>,
    visits: RefCell<Vec<Visit>>,
}

impl Code for Probe<'_> {
    fn step(&self, ctx: &mut Context<'_>) -> Step {
        if ctx.resume().unwrap() == 0 {
            let name = &self.program.functions[ctx.function().unwrap() as usize].name;
            if let Some(name) = name.strip_prefix("app.core.") {
                let Invocation {
                    ordinal, parent, ..
                } = ctx.invocation().unwrap();
                self.visits.borrow_mut().push(Visit {
                    name: name.to_owned(),
                    ordinal,
                    parent,
                });
            }
        }
        self.code.step(ctx)
    }
}

/// Runs the verified `program` to its end with `quota` steps a turn. Every
/// plan is released by then.
pub(super) fn stepped(program: &Program, quota: u64) -> Stepped {
    let probe = Probe {
        program,
        code: Evaluator::from_verified(verified(program).unwrap()).unwrap(),
        visits: RefCell::default(),
    };
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, probe.code.globals(), &mut host);
    probe.code.start(&mut ctx).unwrap();
    loop {
        match run(&mut ctx, &probe, quota) {
            Outcome::Completed => break,
            Outcome::Yielded => {}
            other => panic!("{other:?}\n{program}"),
        }
    }
    let byte = |cell: Cell| u8::try_from(cell.bits).unwrap();
    let result = ctx.result();
    let bytes = match result.as_ref() {
        Some(list) => {
            let store = ctx.store();
            assert_eq!(store.kind(list).unwrap(), vibra_ir::arena::kind::LIST);
            (0..store.len(list).unwrap())
                .map(|index| byte(store.cell(list, index).unwrap()))
                .collect()
        }
        None => vec![byte(result)],
    };
    ctx.store().drop_cell(result).unwrap();
    // A module value lives as long as the context.
    if program.globals.is_empty() {
        assert_eq!(ctx.live_size(), 0, "{program}");
    }
    let stats = ctx.stats();
    Stepped {
        visits: probe.visits.into_inner(),
        bytes,
        max_depth: stats.max_depth,
        tail_transfers: stats.tail_transfers,
    }
}

/// A place a plan is built and awaited in. A body that runs enters `probe`
/// first, in its own invocation.
pub(super) struct Position {
    pub(super) name: &'static str,
    /// The declarations beside [`COMMON`].
    pub(super) declarations: &'static str,
    /// The statements of `sample`, whose result is a `List(U8)`.
    pub(super) body: &'static str,
    pub(super) result: &'static [u8],
    /// The ordinal and the parent of each body that runs after the entry's,
    /// which is invocation 1.
    pub(super) invocations: &'static [(u64, u64)],
}

impl Position {
    pub(super) fn source(&self) -> String {
        format!(
            "{COMMON}\n{}
            proc sample returns r: (List U8) visibility @public
              do let _ be (probe) endlet {} endproc",
            self.declarations, self.body
        )
    }
}

pub(super) const COMMON: &str = "
fn probe returns r: Void do return void endfn
fn isOne takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
proc leaf takes {n: U8} returns r: U8 do let _ be (probe) endlet return n endproc";

/// The numbers are those of `docs/spec/06-runtime.md`, "Audit trace",
/// "Invocations", counted by hand.
pub(super) const POSITIONS: [Position; 20] = [
    Position {
        name: "awaited once",
        declarations: "",
        body: "let plan be leaf(3u8) endlet let got be await plan endlet return [got]",
        result: &[3],
        invocations: &[(2, 1)],
    },
    Position {
        name: "awaited twice",
        declarations: "",
        body: "let plan be leaf(3u8) endlet
            let first be await plan endlet
            let second be await plan endlet
            return [first second]",
        result: &[3, 3],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "awaited where it is built",
        declarations: "",
        body: "return [await leaf(3u8) await leaf(4u8)]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "never awaited",
        declarations: "",
        body: "let plan be leaf(3u8) endlet let _ be leaf(4u8) endlet return [5u8]",
        result: &[5],
        invocations: &[],
    },
    Position {
        name: "awaited in another procedure",
        declarations: "proc outer takes {plan: (Intent U8)} returns r: U8
            do let _ be (probe) endlet let got be await plan endlet return got endproc",
        body: "let plan be leaf(3u8) endlet
            let first be await outer(plan) endlet
            let second be await plan endlet
            return [first second]",
        result: &[3, 3],
        invocations: &[(2, 1), (3, 2), (4, 1)],
    },
    Position {
        name: "built in a function",
        declarations: "fn make takes {n: U8} returns plan: (Intent U8)
            do return (leaf n) endfn",
        body: "let plan be make(3u8) endlet return [await plan await plan]",
        result: &[3, 3],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "held by a module value",
        declarations: "let shared: (Intent U8) be (leaf 3u8) endlet",
        body: "return [await shared await shared]",
        result: &[3, 3],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "awaited in tail position",
        declarations: "proc outer takes {n: U8} returns r: U8 do
              let _ be (probe) endlet
              let plan be (leaf n) endlet
              return await plan
            endproc",
        body: "let first be await outer(3u8) endlet return [first await leaf(4u8)]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 2), (4, 1)],
    },
    Position {
        name: "awaited at the end of a returned block",
        declarations: "type Box of U8 endtype
            proc outer takes {n: U8} returns r: U8 do
              let _ be (probe) endlet
              return block
                let (Box m) be (Box n) endlet
                let plan be (leaf m) endlet
                await plan
              endblock
            endproc",
        body: "return [await outer(3u8) await leaf(4u8)]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 2), (4, 1)],
    },
    Position {
        name: "awaited in the tail of a fallback",
        declarations: "fn absent returns r: (Option U8) do return (Option.none) endfn
            proc outer returns r: U8 do
              let _ be (probe) endlet
              let (Option.some value = n) be (absent) else return await (leaf 3u8) endlet
              return n
            endproc",
        body: "return [await outer() await leaf(4u8)]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 2), (4, 1)],
    },
    Position {
        name: "awaited before a use of the value",
        declarations: "proc outer takes {n: U8} returns r: (List U8) do
              let _ be (probe) endlet
              return [await (leaf n)]
            endproc",
        body: "return await outer(3u8)",
        result: &[3],
        invocations: &[(2, 1), (3, 2)],
    },
    Position {
        name: "awaited under a pending exit guard",
        declarations: "proc outer takes {n: U8} returns r: U8
            ensures (isOne r) else 9u8
            do let _ be (probe) endlet return await (leaf n) endproc",
        body: "return [await outer(1u8) await outer(3u8)]",
        result: &[1, 9],
        invocations: &[(2, 1), (3, 2), (4, 1), (5, 4)],
    },
    Position {
        name: "guarded at each await",
        declarations: "proc guarded takes {n: U8} returns r: U8
            requires (isOne n) else 7u8
            do return await (leaf n) endproc",
        body: "let refused be guarded(0u8) endlet
            let allowed be guarded(1u8) endlet
            let first be await refused endlet
            let second be await allowed endlet
            return [first second]",
        result: &[7, 1],
        // The refused invocation, 2, runs no body, and 3 is the allowed one.
        invocations: &[(4, 3)],
    },
    Position {
        name: "awaited as the subject of a pattern",
        declarations: "proc maybe takes {n: U8} returns r: (Option U8)
            do let _ be (probe) endlet return (Option.some value = n) endproc",
        body: "let plan be maybe(3u8) endlet
            let Option.some(value: first) be await plan else return [] endlet
            let Option.some(value: second) be await maybe(4u8) else return [] endlet
            return [first second]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "built over labelled arguments",
        declarations: "proc pick takes {n: U8} labelled {z: U8 be 0u8 a: U8 be 0u8}
            returns r: (List U8)
            do let _ be (probe) endlet return [n z a] endproc",
        body: "return await pick(3u8 z: 4u8 a: 5u8)",
        result: &[3, 4, 5],
        invocations: &[(2, 1)],
    },
    Position {
        name: "built over omitted labelled defaults",
        declarations: "proc pick takes {n: U8} labelled {z: U8 be 9u8 a: U8 be 8u8}
            returns r: (List U8)
            do let _ be (probe) endlet return [n z a] endproc",
        body: "return await pick(3u8)",
        result: &[3, 9, 8],
        invocations: &[(2, 1)],
    },
    Position {
        name: "held in a case",
        declarations: "",
        body: "let held be Option.some(value: leaf(3u8)) endlet
            let Option.some(value: plan) be held else return [] endlet
            return [await plan await plan]",
        result: &[3, 3],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "held in a wrapper",
        declarations: "type Later of (Intent U8) endtype",
        body: "let Later(plan) be Later(leaf(3u8)) endlet
            return [await plan await leaf(4u8)]",
        result: &[3, 4],
        invocations: &[(2, 1), (3, 1)],
    },
    Position {
        name: "held in a list and never awaited",
        declarations: "",
        body: "let plan be leaf(3u8) endlet
            let _ be [plan leaf(4u8)] endlet
            return [await plan]",
        result: &[3],
        invocations: &[(2, 1)],
    },
    Position {
        name: "a plan of a plan",
        declarations: "proc outer takes {n: U8} returns r: (Intent U8)
            do let _ be (probe) endlet return (leaf n) endproc",
        body: "return [await await outer(3u8)]",
        result: &[3],
        invocations: &[(2, 1), (3, 1)],
    },
];

/// How many awaits the program of [`deep`] makes.
pub(super) const DEEP: u64 = 100_000;

/// `sample` awaits `spin` in tail position, which counts a number of 17 bits
/// down from 99,999 and awaits itself in tail position at each one but 0.
pub(super) fn deep() -> String {
    const BITS: usize = 17;
    let spin = |bit: &dyn Fn(usize) -> String| {
        let bits = (0..BITS).rev().map(bit).collect::<Vec<_>>();
        format!("return await spin({})", bits.join(" "))
    };
    // The lowest bit that is one becomes zero, and every bit below it one.
    let body = (0..BITS)
        .rev()
        .fold("return 5u8".to_owned(), |above, lowest| {
            let next = spin(&|bit| match bit.cmp(&lowest) {
                std::cmp::Ordering::Less => "Bit.one()".to_owned(),
                std::cmp::Ordering::Equal => "Bit.zero()".to_owned(),
                std::cmp::Ordering::Greater => format!("b{bit}"),
            });
            format!("let Bit.one() be b{lowest} else {above} endlet {next}")
        });
    let first = spin(&|bit| {
        let one = ((DEEP - 1) >> bit) & 1 == 1;
        if one { "Bit.one()" } else { "Bit.zero()" }.to_owned()
    });
    let parameters = (0..BITS)
        .rev()
        .map(|bit| format!("b{bit}: Bit"))
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "{COMMON}
        type Bit case zero case one endtype
        proc spin takes {{{parameters}}} returns r: U8 do
          let _ be (probe) endlet
          {body}
        endproc
        proc sample returns r: U8 visibility @public do
          let _ be (probe) endlet
          {first}
        endproc"
    )
}

/// The visits of `probe` in a run of `program`: one for each invocation that
/// entered it, as its ordinal and its parent.
pub(super) fn invocations(stepped: &Stepped) -> Vec<(u64, Option<u64>)> {
    stepped
        .visits
        .iter()
        .filter(|visit| visit.name == "probe")
        .map(|visit| (visit.ordinal, visit.parent))
        .collect()
}

/// Lowers a program that must lower.
#[track_caller]
pub(super) fn lowered(program: &CheckedProgram) -> Program {
    lower(program).unwrap_or_else(|error| panic!("{error}"))
}
