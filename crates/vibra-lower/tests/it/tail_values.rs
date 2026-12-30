//! `docs/spec/06-runtime.md`, "Tail calls": "Every call in tail position MUST
//! replace its activation. This holds for module functions, anonymous
//! functions, captured and parameter values, functions held in fields or
//! collections […]. The captures and type arguments become the callee's."
//!
//! Each program recurses through a function value in tail position, lowered
//! from source and run on the stepper at a quota of one and unbounded. At two
//! depths, 10,000 and 100,000, it keeps the same peak of activations and of
//! live storage, and leaves nothing but the type nodes it interned. A control
//! with work pending after the same call grows with its depth, so the
//! measurement can tell the two apart.

use vibra_exec::{Callee, Program, Terminator};
use vibra_lower::lower;
use vibra_nexus::{Cell, Context, Outcome, UNBOUNDED, run};
use vibra_nexus_eval::Evaluator;

use crate::support::{LIMIT, Refusing, checked_modules};

/// The modules of a program, each `(name, source)` the module `app.<name>`.
type Modules = &'static [(&'static str, &'static str)];

/// What a run to its end measured.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Measured {
    pub(super) result: Cell,
    /// The most activations held at once.
    pub(super) peak_frames: usize,
    /// The most bytes held at once.
    pub(super) peak_live: u64,
    pub(super) tail_transfers: u64,
}

/// Runs `program` to its end at `quota`; the run must leave only the type
/// nodes it interned once its result is dropped.
pub(super) fn measured(program: &Program, quota: u64) -> Measured {
    let code = Evaluator::new(program).unwrap();
    let mut host = Refusing;
    let mut ctx = Context::new(LIMIT, code.globals(), &mut host);
    code.start(&mut ctx).unwrap();
    loop {
        match run(&mut ctx, &code, quota) {
            Outcome::Completed => break,
            Outcome::Yielded => {}
            other => panic!("{other:?}"),
        }
    }
    let result = ctx.result();
    ctx.store().drop_cell(result).unwrap();
    assert_eq!(ctx.live_size(), ctx.stats().type_bytes);
    Measured {
        result,
        peak_frames: ctx.stats().max_depth,
        peak_live: ctx.peak_size(),
        tail_transfers: ctx.stats().tail_transfers,
    }
}

/// The modules of a program at `depth`: each source with `DEPTH` replaced.
pub(super) fn at_depth<'a>(
    modules: &[(&'a str, &str)],
    depth: u32,
) -> Vec<(&'a str, String)> {
    modules
        .iter()
        .map(|(name, source)| (*name, source.replace("DEPTH", &format!("{depth}i32"))))
        .collect()
}

pub(super) fn lowered(modules: &[(&str, String)]) -> Program {
    let modules: Vec<(&str, &str)> = modules
        .iter()
        .map(|(name, source)| (*name, source.as_str()))
        .collect();
    let (_, checked) = checked_modules(&modules);
    lower(&checked).unwrap_or_else(|error| panic!("{modules:?}\n{error}"))
}

/// The number of tail transfers through a value the program's code holds.
fn indirect_tails(program: &Program) -> usize {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .filter(|block| {
            matches!(
                block.term,
                Terminator::TailCall {
                    callee: Callee::Indirect(_, _),
                    ..
                }
            )
        })
        .count()
}

/// Mutual recursion through two functions held in record fields, and its
/// result at `DEPTH`: one per hop.
const FIELDS: &[(&str, &str)] = &[(
    "core",
    "type Table of {even: (Fn {Table I32 I32} I32) odd: (Fn {Table I32 I32} I32)} endtype
    fn even takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (t.odd t (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn
    fn odd takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (t.even t (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn
    fn sample returns r: I32 do return (even (Table even = even odd = odd) DEPTH 0i32) endfn",
)];

/// The same recursion across two modules: `even` and the entry in `app.core`,
/// `odd` and the table in `app.relay`. Each hop is an indirect call of a
/// function of the other module.
const ACROSS: &[(&str, &str)] = &[
    (
        "relay",
        "type Table of {even: (Fn {Table I32 I32} I32) odd: (Fn {Table I32 I32} I32)}
       visibility @public endtype
    fn odd takes {t: Table n: I32 acc: I32} returns r: I32 visibility @public do
      if (Equatable.equal n 0i32) then return acc
      else return (t.even t (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn",
    ),
    (
        "core",
        "use @app.relay.Table
    use @app.relay.odd
    fn even takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (t.odd t (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn
    fn sample returns r: I32 do return (even (Table even = even odd = odd) DEPTH 0i32) endfn",
    ),
];

/// A closure that calls itself through its parameter.
const CLOSURE: &[(&str, &str)] = &[(
    "core",
    "type Loop of {run: (Fn {Loop I32 I32} I32)} endtype
    fn sample returns r: I32 do
      let step be lambda takes {l: Loop n: I32 acc: I32} returns r: I32 do
        if (Equatable.equal n 0i32) then return acc
        else return (l.run l (I32.sub n 1i32) (I32.add acc 1i32)) endif
      endlambda endlet
      return (step (Loop run = step) DEPTH 0i32)
    endfn",
)];

/// A callee the outgoing frame alone holds: each hop makes a closure that
/// captures `k`, binds it, and tail-calls it; the closure tail-calls `hop`.
/// Its result at `DEPTH` is `DEPTH` times `k`.
const OWNED: &[(&str, &str)] = &[(
    "core",
    "fn hop takes {n: I32 acc: I32 k: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else
        let f be lambda takes {m: I32 a: I32} returns r: I32 do
          return (hop m (I32.add a k) k)
        endlambda endlet
        return (f (I32.sub n 1i32) acc)
      endif endfn
    fn sample returns r: I32 do return (hop DEPTH 0i32 1i32) endfn",
)];

/// A generic function as a value, across modules: its wrapper holds the
/// descriptor of `Str`, which each hop uses to build a list of `T`.
const GENERIC: &[(&str, &str)] = &[
    (
        "relay",
        "type Spin(T) of {run: (Fn {(Spin T) I32 I32 T} I32)} visibility @public endtype
    fn spin(T) takes {s: (Spin T) n: I32 acc: I32 x: T} returns r: I32
      visibility @public do
      let _ be [x x] endlet
      if (Equatable.equal n 0i32) then return acc
      else return (s.run s (I32.sub n 1i32) (I32.add acc 1i32) x) endif endfn",
    ),
    (
        "core",
        "use @app.relay.Spin
    use @app.relay.spin
    fn sample returns r: I32 do
      let s: (Spin Str) be (Spin run = spin) endlet
      return (spin s DEPTH 0i32 \"a\")
    endfn",
    ),
];

/// [`FIELDS`] with work pending after the call through the value: no tail
/// call, so its activations grow with its depth.
const PENDING: &[(&str, &str)] = &[(
    "core",
    "type Table of {even: (Fn {Table I32 I32} I32) odd: (Fn {Table I32 I32} I32)} endtype
    fn even takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (I32.add (t.odd t (I32.sub n 1i32) acc) 1i32) endif endfn
    fn odd takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (I32.add (t.even t (I32.sub n 1i32) acc) 1i32) endif endfn
    fn sample returns r: I32 do return (even (Table even = even odd = odd) DEPTH 0i32) endfn",
)];

/// Each tail-recursive program, by name, with the result it computes from its
/// Each tail-recursive program, by name. Each computes its depth: one per
/// hop from zero.
const BOUNDED: [(&str, Modules); 5] = [
    ("fields", FIELDS),
    ("across modules", ACROSS),
    ("closure", CLOSURE),
    ("owned by the outgoing frame", OWNED),
    ("generic wrapper", GENERIC),
];

/// Acceptance of guide 29: both depths have equal peak activations and live
/// storage, at both quotas, for every callee kind of [`BOUNDED`], and the
/// recursion is made of tail transfers through values.
#[test]
fn tail_recursion_through_a_value_has_the_same_peak_at_both_depths() {
    for (name, modules) in BOUNDED {
        let mut peaks = Vec::new();
        for depth in [10_000, 100_000] {
            let program = lowered(&at_depth(modules, depth));
            assert!(indirect_tails(&program) > 0, "{name}: {program}");
            for quota in [1, UNBOUNDED] {
                let run = measured(&program, quota);
                assert_eq!(run.result, Cell::i32(depth), "{name} at {depth}");
                assert!(
                    run.tail_transfers >= u64::from(depth),
                    "{name} at {depth}: {run:?}"
                );
                peaks.push((run.peak_frames, run.peak_live));
            }
        }
        assert!(
            peaks.iter().all(|peak| *peak == peaks[0]),
            "{name}: {peaks:?}"
        );
        // The entry and the activation it replaces, with room for a call
        // the entry makes first.
        assert!(peaks[0].0 <= 3, "{name}: {peaks:?}");
    }
}

/// The control: the same recursion with an addition after the call keeps
/// one activation per hop, so its peak grows tenfold with its depth.
#[test]
fn pending_work_after_a_call_through_a_value_grows_with_the_depth() {
    let peaks: Vec<Measured> = [1_000, 10_000]
        .map(|depth| {
            let program = lowered(&at_depth(PENDING, depth));
            let run = measured(&program, UNBOUNDED);
            assert_eq!(run.result, Cell::i32(depth));
            run
        })
        .into_iter()
        .collect();
    assert!(peaks[0].peak_frames > 1_000, "{peaks:?}");
    assert!(peaks[1].peak_frames > 10_000, "{peaks:?}");
    assert!(peaks[1].peak_live > peaks[0].peak_live, "{peaks:?}");
}
