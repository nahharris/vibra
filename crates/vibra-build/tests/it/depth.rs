//! `docs/spec/06-runtime.md`, "Activations and memory" and "Reclamation", in
//! linked processes on a small native stack: a recursion that is no tail call,
//! and the release of a deep value. The harness runs each launch on a thread of
//! [`STACK`] bytes, which its control `stack` asks for. A return address for
//! each of 100,000 levels takes 800,000 bytes, so nothing that used the native
//! stack once per level would end.
//!
//! On a host with no native target each test prints the reason and passes, as
//! in `linked`, whose `native_with` decides it.

use vibra_build::{ArchiveProfile, build_root};
use vibra_host::exit::StatusTarget;
use vibra_host::root_data::RootKind;

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::tail_values::counters_under;
use crate::targets::{project, target_of};

/// 256 KiB, as the harness takes it.
const STACK: &str = "stack=262144";

const DEPTHS: [u32; 2] = [10_000, 100_000];

/// `sum` adds after its call, so each call keeps its activation.
const SUM: &[(&str, &str)] = &[(
    "main",
    "use @std.process.ExitCode
    fn sum takes {n: I32} returns r: I32 do
      if (Equatable.equal n 0i32) then return 0i32
      else return (I32.add 1i32 (sum (I32.sub n 1i32))) endif endfn
    proc main returns code: ExitCode do
      if (Equatable.equal (sum DEPTH) DEPTH)
      then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endproc",
)];

/// `grow` nests a value in tail position, and `linked` drops the only reference
/// to it. The module value stays until the end of the run.
const CHAIN: &[(&str, &str)] = &[(
    "main",
    "use @std.process.ExitCode
    type Chain case end case link {rest: (List Chain)} endtype
    let kept: Chain be (Chain.link rest = [(Chain.end)]) endlet
    fn grow takes {n: I32 rest: Chain} returns r: Chain do
      if (Equatable.equal n 0i32) then return rest
      else return (grow (I32.sub n 1i32) (Chain.link rest = [rest])) endif endfn
    fn linked takes {chain: Chain} returns r: Bool do
      return match chain
        case (Chain.link rest = _) (Bool.true)
        case (Chain.end) (Bool.false) endmatch endfn
    proc main returns code: ExitCode do
      if (Bool.not (linked kept)) then return (ExitCode 1u8) endif
      if (linked (grow DEPTH (Chain.end)))
      then return (ExitCode 0u8) else return (ExitCode 2u8) endif
    endproc",
)];

/// 06 Activations and memory: the native executor "MUST NOT consume host or
/// engine stack in proportion to the depth of Vibra calls", and "A call that is
/// not a tail call creates a frame". At the deepest there are the entry, which
/// compares the sum, `sum` for each number from the depth to zero, and the
/// `equal` that finds the zero. The `add` that ends each level but the last is a
/// tail call. The helper runs each depth at both quotas.
#[test]
fn non_tail_recursion_a_hundred_thousand_deep_completes_natively() {
    let tree = Tree::new("depth-sum");
    for depth in DEPTHS {
        let Some(counters) = counters_under(&tree, "", SUM, depth, &[STACK]) else {
            return;
        };
        assert_eq!(
            counters.peak_frames,
            u64::from(depth) + 3,
            "{depth}: {counters:?}"
        );
        assert_eq!(counters.tail_transfers, u64::from(depth), "{depth}");
        assert_eq!((counters.live, counters.retained), (0, 0), "{depth}");
    }
}

/// 06 Reclamation: a value nested 100,000 deep is built and released by
/// generated code. The peak holds more than a cell for each level, and what is left is
/// the module value, whatever the depth.
#[test]
fn a_value_nested_a_hundred_thousand_deep_is_dropped_natively() {
    let tree = Tree::new("depth-chain");
    let mut kept = Vec::new();
    for depth in DEPTHS {
        let Some(counters) = counters_under(&tree, "", CHAIN, depth, &[STACK]) else {
            return;
        };
        assert!(
            counters.peak_live > u64::from(depth) * 16,
            "{depth}: {counters:?}"
        );
        // `grow` is in tail position, so the depth is the value's alone.
        assert!(counters.peak_frames <= 4, "{depth}: {counters:?}");
        assert_eq!(counters.live, counters.retained, "{depth}");
        kept.push(counters.live);
    }
    assert!(kept[0] > 0, "the module value is kept");
    assert_eq!(kept[0], kept[1]);
}

/// A control the harness cannot take, or a stack the system cannot give, is a
/// failure of the harness: no frame is written.
#[test]
fn a_control_the_harness_cannot_take_runs_nothing_natively() {
    let tree = Tree::new("depth-controls");
    let Some((_, options)) = native(&tree.path(""), ArchiveProfile::Harness) else {
        return;
    };
    let source = SUM[0].1.replace("DEPTH", "1i32");
    let prepared = target_of(&project("", "[=]"), &[("main", &source)]);
    let built =
        build_root(&prepared.program, RootKind::Expression, "root", &options).unwrap();
    let runs = |arguments: &[&str]| run(&built.executable, arguments, b"");
    for arguments in [
        &["one", STACK][..],
        &["unbounded", "1048576", STACK],
        &["one", "1048576"],
    ] {
        let ran = runs(arguments);
        assert_eq!(ran.status, Some(0), "{arguments:?}: {ran:?}");
    }
    for (arguments, reason) in [
        (&["one", "stack="][..], "no number of bytes"),
        (&["one", "stack=0"], "no number of bytes"),
        (&["one", "stack=small"], "no number of bytes"),
        (&["one", "heap=1"], "unknown control"),
        (&["one", STACK, STACK], "given twice"),
        (&["one", STACK, "1048576"], "expected a quota"),
        // An exbibyte.
        (&["one", "stack=1152921504606846976"], "no thread"),
    ] {
        let ran = runs(arguments);
        assert_eq!(
            ran.status,
            Some(StatusTarget::HOST.harness_failure()),
            "{arguments:?}: {ran:?}"
        );
        assert_eq!(ran.stdout, "", "{arguments:?}");
        let [line] = ran.stderr.as_slice() else {
            panic!("{arguments:?}: {ran:?}");
        };
        assert!(line.contains(reason), "{arguments:?}: {line}");
    }
}
