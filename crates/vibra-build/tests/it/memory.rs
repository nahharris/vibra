//! Chapter 06, Activations and memory and Entry outcome, in linked processes.

use std::path::{Path, PathBuf};

use vibra_build::{ArchiveProfile, build_target};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;

use crate::discovery::Tree;
use crate::executable::ends;
use crate::linked::{decoded, native, run};
use crate::tail_values::counters_under;
use crate::targets::{project, target_of};

const SMALL: &str = "65536";
const LARGE: &str = "4194304";
const WORLD: &[u8] = b"{format = @hostWorld.v2}";

/// The addition keeps each frame. If exhaustion became an error value,
/// `try` would propagate it to the entry and the `else` would return seven.
fn recursion(tree: &Tree, profile: ArchiveProfile, finite: bool) -> Option<PathBuf> {
    let (_, options) = native(&tree.path(""), profile)?;
    let step = if finite {
        "if Equatable.equal(n 0i32) then return Result.ok(value: 0i32) endif
         let value be try descend(I32.sub(n 1i32)) endlet"
    } else {
        "let value be try descend(n) endlet"
    };
    let source = format!(
        "use @std.process.ExitCode
        fn descend takes {{n: I32}} returns r: (Result I32 I32) do
          {step}
          return (Result.ok value = (I32.add value 1i32))
        endfn
        proc main returns code: ExitCode do
          let (Result.ok value = answer) be (descend 1000i32)
            else return (ExitCode 7u8) endlet
          if (Equatable.equal answer 1000i32) then return (ExitCode 0u8)
          else return (ExitCode 1u8) endif
        endproc"
    );
    let prepared = target_of(&project("", "[=]"), &[("main", &source)]);
    Some(build_target(&prepared, &options).unwrap().executable)
}

/// The target document carries the operational failure. The accompanying
/// diagnostic distinguishes exhaustion from other operational failures.
fn exhausted(executable: &Path, quota: &str, limit: &str) -> String {
    let ran = run(executable, &[quota, limit], WORLD);
    ends(
        &ran,
        RuntimeEnding::MemoryExhausted.status(),
        Some(DiagnosticCode::RuntimeMemoryExhausted),
    );
    let document = decoded(&ran.stdout);
    assert_eq!(document.result, "@command.operationalFailure", "{ran:?}");
    assert_eq!(document.trap, None, "{ran:?}");
    assert_eq!(document.application_code, None, "{ran:?}");
    ran.stdout
}

#[test]
fn a_recursion_with_no_base_case_is_the_host_event_natively() {
    let tree = Tree::new("memory-unbounded");
    let Some(harness) = recursion(&tree, ArchiveProfile::Harness, false) else {
        return;
    };
    for limit in [SMALL, LARGE] {
        assert_eq!(
            exhausted(&harness, "one", limit),
            exhausted(&harness, "unbounded", limit),
            "{limit}"
        );
    }

    // Just one launch at SYSTEM_MEMORY_LIMIT and the system's fixed quota.
    let system = recursion(&tree, ArchiveProfile::System, false).unwrap();
    let ran = run(&system, &[] as &[&str], b"");
    assert!(ran.stdout.is_empty(), "{ran:?}");
    ends(
        &ran,
        RuntimeEnding::MemoryExhausted.status(),
        Some(DiagnosticCode::RuntimeMemoryExhausted),
    );
}

#[test]
fn finite_recursion_recovers_with_more_memory_natively() {
    let tree = Tree::new("memory-finite");
    let Some(harness) = recursion(&tree, ArchiveProfile::Harness, true) else {
        return;
    };
    let [one, unbounded] = ["one", "unbounded"].map(|quota| {
        let small = exhausted(&harness, quota, SMALL);
        let ran = run(&harness, &[quota, LARGE], WORLD);
        ends(&ran, 0, None);
        let document = decoded(&ran.stdout);
        assert_eq!(document.result, "@command.ok");
        assert_eq!(document.application_code, Some(0));
        assert_eq!(document.trap, None);
        (small, ran.stdout)
    });
    assert_eq!(one, unbounded);
}

#[test]
fn an_allocating_loop_keeps_live_and_peak_storage_constant_natively() {
    let tree = Tree::new("memory-loop");
    let source = "use @std.process.ExitCode
        fn loop takes {n: I32} returns r: Bool do
          if (Equatable.equal n 0i32) then return true endif
          let pair be [n n] endlet
          if (Equatable.equal (List.length pair) 2u64)
          then return (loop (I32.sub n 1i32)) else return false endif
        endfn
        proc main returns code: ExitCode do
          if (loop DEPTH) then return (ExitCode 0u8) else return (ExitCode 1u8) endif
        endproc";
    let mut sizes = Vec::new();
    for depth in [10_000, 100_000] {
        let Some(counters) =
            counters_under(&tree, "", &[("main", source)], depth, &[SMALL])
        else {
            return;
        };
        assert!(counters.tail_transfers >= u64::from(depth), "{counters:?}");
        assert!(counters.peak_live > counters.live, "{counters:?}");
        sizes.push((counters.live, counters.peak_live));
    }
    assert_eq!(sizes[0], sizes[1]);
}
