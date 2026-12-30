//! `docs/spec/02-type-system.md`, "Guards with `else`" and "Guards and
//! callable types", on Windows: the guards of an anonymous callable and of a
//! contract's supplied and inherited members, built as one harness root and
//! run as a linked process at a quota of one and unbounded. Each call fails
//! its entry check or, past it, a deliberately failing exit check; the
//! result says which consequence each call returned, and a replaced
//! candidate leaves nothing live.

use vibra_build::{ArchiveProfile, build_root};
use vibra_host::root_data::{RootEnding, RootKind, decode_frame};
use vibra_ir::arena::tree::Node;

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::targets::{project, target_of};

/// Each result holds a list, so a candidate the exit check replaces is
/// storage the run releases. The digest weighs each call's consequence (7 for
/// the entry check, 9 for the exit check) by a power of ten.
const GUARDS: &str = "use @std.process.ExitCode
    type Out of {v: I32 pad: (List U8)} endtype
    fn allowed takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
    fn denied returns r: Out do return (Out v = 7i32 pad = [7u8]) endfn
    fn never takes {r: Out} returns b: Bool do return (Bool.false) endfn
    fn replace returns r: Out do return (Out v = 9i32 pad = [9u8]) endfn
    fn body takes {n: U8} returns r: Out do return (Out v = 2i32 pad = [n]) endfn
    fn other takes {n: U8} returns r: Out do return (Out v = 3i32 pad = [n]) endfn
    fn apply takes {f: (Fn {U8} Out) n: U8} returns r: Out do return (f n) endfn
    interface Sized
      fn size
        takes {value: Self n: U8}
        returns r: Out
        requires (allowed n) else (denied)
        ensures (never r) else (replace)
      endfn
      fn area
        takes {value: Self n: U8}
        returns r: Out
        requires (allowed n) else (denied)
        ensures (never r) else (replace)
        do
          return (body n)
      endfn
    endinterface
    type A of U8
      impl Sized
        fn size takes {value: Self m: U8} returns s: Out do return (other m) endfn
      endimpl
    endtype
    fn measure(T) takes {t: T k: U8} returns r: Out given {T: Sized} do
      return (Sized.area t k)
    endfn
    fn weigh takes {o: Out w: I32} returns r: I32 do return (I32.mul o.v w) endfn
    proc main returns code: ExitCode do
      let c be lambda takes {x: U8} returns s: Out
        requires (allowed x) else (denied)
        ensures (never s) else (replace)
        do return (body x) endlambda endlet
      let held: Sized be (A 1u8) endlet
      let d1 be (I32.add (weigh (c 0u8) 1i32) (weigh (apply c 1u8) 10i32)) endlet
      let d2 be (I32.add d1 (weigh (Sized.size held 0u8) 100i32)) endlet
      let d3 be (I32.add d2 (weigh (Sized.size (A 1u8) 1u8) 1000i32)) endlet
      let d4 be (I32.add d3 (weigh (measure (A 1u8) 0u8) 10000i32)) endlet
      let d5 be (I32.add d4 (weigh (Sized.area held 1u8) 100000i32)) endlet
      if (Equatable.equal d5 979797i32) then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc";

/// Guide 52, acceptance: a failed entry check bypasses a failing exit check
/// and a passing one replaces the candidate, for an anonymous callable, a
/// supplied member and an inherited member, at a closed receiver, through an
/// interface value and at a bounded type parameter, in a linked process.
#[test]
fn native_guards_return_each_declared_consequence() {
    let tree = Tree::new("guards");
    let prepared = target_of(&project("", "[=]"), &[("main", GUARDS)]);
    let Some((_, options)) = native(&tree.path("root"), ArchiveProfile::Harness) else {
        return;
    };
    let built = build_root(&prepared.program, RootKind::Expression, "root", &options)
        .unwrap_or_else(|error| panic!("{error}"));
    for quota in ["one", "unbounded"] {
        let ran = run(&built.executable, &[quota], b"");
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
    }
}

/// A named callable with both guards, called directly, passed as a
/// parameter, bound at its callable type and returned from a function. Each
/// use fails the entry check (7) or, past it, the exit check (9), weighted by
/// a power of ten; a proved guard (`proved`) adds nothing and its operand
/// `double` still runs.
const CONVERTED: &str = "use @std.process.ExitCode
    type Out of {v: I32 pad: (List U8)} endtype
    fn allowed takes {n: U8} returns b: Bool do return (Equatable.equal n 1u8) endfn
    fn denied returns r: Out do return (Out v = 7i32 pad = [7u8]) endfn
    fn never takes {r: Out} returns b: Bool do return (Bool.false) endfn
    fn replace returns r: Out do return (Out v = 9i32 pad = [9u8]) endfn
    fn body takes {n: U8} returns r: Out do return (Out v = 2i32 pad = [n]) endfn
    fn guarded takes {n: U8} returns r: Out
      requires (allowed n) else (denied)
      ensures (never r) else (replace)
      do return (body n) endfn
    fn apply takes {f: (Fn {U8} Out) n: U8} returns r: Out do return (f n) endfn
    fn pick returns f: (Fn {U8} Out) do return guarded endfn
    fn double takes {x: U8} returns r: U8 do return (U8.add x x) endfn
    fn proved takes {n: U8} returns r: U8 requires (allowed 1u8) else 0u8 do return n endfn
    fn weigh takes {o: Out w: I32} returns r: I32 do return (I32.mul o.v w) endfn
    proc main returns code: ExitCode do
      let f: (Fn {U8} Out) be guarded endlet
      let g be (pick) endlet
      let d1 be (I32.add (weigh (guarded 0u8) 1i32) (weigh (guarded 1u8) 10i32)) endlet
      let d2 be (I32.add d1 (weigh (apply guarded 0u8) 100i32)) endlet
      let d3 be (I32.add d2 (weigh (apply guarded 1u8) 1000i32)) endlet
      let d4 be (I32.add d3 (weigh (f 0u8) 10000i32)) endlet
      let d5 be (I32.add d4 (weigh (g 1u8) 100000i32)) endlet
      let ok be (Equatable.equal (proved (double 3u8)) 6u8) endlet
      if (Bool.and ok (Equatable.equal d5 979797i32)) then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc";

/// Guide 53, acceptance: a converted callable returns the same declared
/// consequence through every use, and a proved guard adds no work and keeps
/// its operand, in a linked process at both quotas.
#[test]
fn native_converted_callables_keep_their_checks() {
    let tree = Tree::new("converted");
    let prepared = target_of(&project("", "[=]"), &[("main", CONVERTED)]);
    let Some((_, options)) = native(&tree.path("root"), ArchiveProfile::Harness) else {
        return;
    };
    let built = build_root(&prepared.program, RootKind::Expression, "root", &options)
        .unwrap_or_else(|error| panic!("{error}"));
    for quota in ["one", "unbounded"] {
        let ran = run(&built.executable, &[quota], b"");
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
    }
}
