//! `docs/spec/06-runtime.md`, "Tail calls", on Windows: recursion through a
//! function value in tail position, built as a harness root and run as a
//! linked process at a quota of one and unbounded. The counters of its frame
//! give the same peak of activations and of live storage at 10,000 and at
//! 100,000 hops, for each callee kind; the same recursion with work pending
//! after the call grows with its depth.

use vibra_build::{ArchiveProfile, build_root};
use vibra_host::exit::RuntimeEnding;
use vibra_host::root_data::{
    RootCounters as Counters, RootEnding, RootKind, decode_frame,
};
use vibra_ir::arena::tree::Node;

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::targets::{project, target_of};

/// Mutual recursion through two functions held in record fields, across two
/// modules: `even` and the entry in `app.main`, `odd` and the table in
/// `app.relay`.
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
        "main",
        "use @app.relay.Table
    use @app.relay.odd
    use @std.process.ExitCode
    fn even takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (t.odd t (I32.sub n 1i32) (I32.add acc 1i32)) endif endfn
    proc main returns code: ExitCode do
      if (Equatable.equal (even (Table even = even odd = odd) DEPTH 0i32) DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
    ),
];

/// A closure that calls itself through its parameter.
const CLOSURE: &[(&str, &str)] = &[(
    "main",
    "use @std.process.ExitCode
    type Loop of {run: (Fn {Loop I32 I32} I32)} endtype
    proc main returns code: ExitCode do
      let step be lambda takes {l: Loop n: I32 acc: I32} returns r: I32 do
        if (Equatable.equal n 0i32) then return acc
        else return (l.run l (I32.sub n 1i32) (I32.add acc 1i32)) endif
      endlambda endlet
      if (Equatable.equal (step (Loop run = step) DEPTH 0i32) DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
)];

/// A callee the outgoing frame alone holds: each hop makes a closure that
/// captures `k` and tail-calls it, and the closure tail-calls `hop`.
const OWNED: &[(&str, &str)] = &[(
    "main",
    "use @std.process.ExitCode
    fn hop takes {n: I32 acc: I32 k: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else
        let f be lambda takes {m: I32 a: I32} returns r: I32 do
          return (hop m (I32.add a k) k)
        endlambda endlet
        return (f (I32.sub n 1i32) acc)
      endif endfn
    proc main returns code: ExitCode do
      if (Equatable.equal (hop DEPTH 0i32 1i32) DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
)];

/// A generic function of another module as a value: its wrapper holds the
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
        "main",
        "use @app.relay.Spin
    use @app.relay.spin
    use @std.process.ExitCode
    proc main returns code: ExitCode do
      let s: (Spin Str) be (Spin run = spin) endlet
      if (Equatable.equal (spin s DEPTH 0i32 \"a\") DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
    ),
];

/// [`ACROSS`] with an addition after the call through the value.
const PENDING: &[(&str, &str)] = &[
    (
        "relay",
        "type Table of {even: (Fn {Table I32 I32} I32) odd: (Fn {Table I32 I32} I32)}
       visibility @public endtype
    fn odd takes {t: Table n: I32 acc: I32} returns r: I32 visibility @public do
      if (Equatable.equal n 0i32) then return acc
      else return (I32.add (t.even t (I32.sub n 1i32) acc) 1i32) endif endfn",
    ),
    (
        "main",
        "use @app.relay.Table
    use @app.relay.odd
    use @std.process.ExitCode
    fn even takes {t: Table n: I32 acc: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return acc
      else return (I32.add (t.odd t (I32.sub n 1i32) acc) 1i32) endif endfn
    proc main returns code: ExitCode do
      if (Equatable.equal (even (Table even = even odd = odd) DEPTH 0i32) DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
    ),
];

/// [`counters_under`] no control.
pub(crate) fn counters(
    tree: &Tree,
    effects: &str,
    modules: &[(&str, &str)],
    depth: u32,
) -> Option<Counters> {
    counters_under(tree, effects, modules, depth, &[])
}

/// The counters of the root `modules`, which performs `effects`, at `depth`,
/// built in `tree`, run under the named `controls` of the harness at a quota of
/// one and unbounded: the two runs return `ExitCode(0)` with the same counters
/// but the yields, and hold no more than they retain.
pub(crate) fn counters_under(
    tree: &Tree,
    effects: &str,
    modules: &[(&str, &str)],
    depth: u32,
    controls: &[&str],
) -> Option<Counters> {
    let sources: Vec<(&str, String)> = modules
        .iter()
        .map(|(name, source)| (*name, source.replace("DEPTH", &format!("{depth}i32"))))
        .collect();
    let sources: Vec<(&str, &str)> = sources
        .iter()
        .map(|(name, source)| (*name, source.as_str()))
        .collect();
    let prepared = target_of(&project(effects, "[=]"), &sources);
    let directory = tree.path(&format!("{depth}"));
    let (_, options) = native(&directory, ArchiveProfile::Harness)?;
    let built = build_root(&prepared.program, RootKind::Expression, "root", &options)
        .unwrap_or_else(|error| panic!("{sources:?}: {error}"));
    let [one, unbounded] = ["one", "unbounded"].map(|quota| {
        let ran = run(&built.executable, &[&[quota], controls].concat(), b"");
        assert_eq!(ran.status, Some(0), "{quota}: {:?}", ran.stderr);
        let line = ran.stdout.strip_suffix('\n').expect("an ended line");
        let frame = decode_frame(line.as_bytes()).unwrap();
        assert_eq!(frame.ending, RootEnding::Returned, "{quota}");
        let payload = frame.payload.expect("the tree of the result");
        assert!(
            matches!(
                payload.nodes(),
                [Node::Object { .. }, Node::Scalar { bits: 0, .. }]
            ),
            "{quota}: {payload:?}"
        );
        assert_eq!(frame.counters.live, frame.counters.retained, "{quota}");
        frame.counters
    });
    assert_eq!(
        Counters { yields: 0, ..one },
        Counters {
            yields: 0,
            ..unbounded
        },
        "the quota changes the yields alone"
    );
    Some(unbounded)
}

/// Guide 29, acceptance: indirect, cross-module, closure, owned and generic
/// recursion through a callback at 10,000 and 100,000 hops has constant peak
/// activations and live storage in a linked process.
#[test]
fn native_tail_recursion_through_a_value_has_the_same_peak_at_both_depths() {
    for (name, modules) in [
        ("across modules", ACROSS),
        ("closure", CLOSURE),
        ("owned by the outgoing frame", OWNED),
        ("generic wrapper", GENERIC),
    ] {
        let tree = Tree::new(&format!("tail-{}", name.replace(' ', "-")));
        let mut peaks = Vec::new();
        for depth in [10_000, 100_000] {
            let Some(counters) = counters(&tree, "", modules, depth) else {
                return;
            };
            assert!(
                counters.tail_transfers >= u64::from(depth),
                "{name} at {depth}: {counters:?}"
            );
            peaks.push((counters.peak_frames, counters.peak_live));
        }
        assert_eq!(peaks[0], peaks[1], "{name}");
        assert!(peaks[0].0 <= 3, "{name}: {peaks:?}");
    }
}

/// The control: work pending after the call through the value keeps an
/// activation per hop in a linked process too.
#[test]
fn native_pending_work_after_a_call_through_a_value_grows_with_the_depth() {
    let tree = Tree::new("tail-pending");
    let mut peaks = Vec::new();
    for depth in [1_000, 10_000] {
        let Some(counters) = counters(&tree, "", PENDING, depth) else {
            return;
        };
        assert!(counters.peak_frames > u64::from(depth), "{counters:?}");
        peaks.push(counters.peak_live);
    }
    assert!(peaks[1] > peaks[0], "{peaks:?}");
}

#[path = "../../../vibra-lower/tests/support/fold.rs"]
mod fixture;

#[test]
fn registry_fold_in_a_linked_root() {
    let tree = Tree::new("registry-fold");
    for (index, (items, expected)) in fixture::vectors().into_iter().enumerate() {
        let Some((_, options)) =
            native(&tree.path(&index.to_string()), ArchiveProfile::Harness)
        else {
            return;
        };
        let program = fixture::fold(&items, true, expected.is_none());
        let built =
            build_root(&program, RootKind::Expression, "fold", &options).unwrap();
        for quota in ["one", "unbounded"] {
            let ran = run(&built.executable, &[quota], b"");
            let status = if expected.is_some() {
                0
            } else {
                RuntimeEnding::DefectTrap.status()
            };
            assert_eq!(ran.status, Some(status), "{quota}: {:?}", ran.stderr);
            let frame = decode_frame(ran.stdout.trim_end().as_bytes()).unwrap();
            if let Some(n) = expected {
                assert_eq!(frame.ending, RootEnding::Returned);
                let payload = frame.payload.unwrap();
                assert!(
                    matches!(payload.nodes(), [Node::Scalar { bits, .. }] if *bits == u64::from(n.cast_unsigned())),
                    "{payload:?}"
                );
            } else {
                assert_eq!(frame.ending, RootEnding::Trap);
            }
            if quota == "one" && !items.is_empty() {
                assert!(frame.counters.yields > 0);
            }
            assert_eq!(frame.counters.live, frame.counters.retained);
        }
    }
}
