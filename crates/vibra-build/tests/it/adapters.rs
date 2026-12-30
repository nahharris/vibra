//! `docs/spec/02-type-system.md`, "Iteration", on Windows: chains of the
//! adapters of `Iter`, built as harness roots and run as linked processes at a
//! quota of one and unbounded. The pulls and the callback entries of the same
//! chains are counted on the stepper, in `adapters` of `vibra-lower`.

use vibra_build::{ArchiveProfile, build_root};
use vibra_host::exit::RuntimeEnding;
use vibra_host::root_data::{RootEnding, RootKind, decode_frame};

use crate::discovery::Tree;
use crate::linked::{native, run};
use crate::tail_values::counters;
use crate::targets::{project, target_of};

const SOURCE: &str = "use @std.process.ExitCode
    type Naturals of U64
      impl Iter
        type Item of U64 endtype
        fn next takes {value: Self} returns step: (Option {Item Self}) do
          let (Naturals n) be value endlet
          return (Option.some value = {n (Naturals (U64.add n 1u64))})
        endfn
      endimpl
    endtype
    fn grow takes {xs: (List U64) n: U64} returns r: (List U64) do
      if (Equatable.equal n 0u64) then return xs
      else return (grow (List.concat xs xs) (U64.sub n 1u64)) endif
    endfn
    fn digest takes {xs: (List U64)} returns r: U64 do
      return (Iter.fold
        xs
        0u64
        lambda takes {seen: U64 n: U64} returns r: U64 do
          return (U64.add (U64.mul seen 100u64) n)
        endlambda
      )
    endfn
    fn ends takes {ok: Bool} returns code: ExitCode do
      if ok then return (ExitCode 0u8) else return (ExitCode 1u8) endif
    endfn";

fn main_of(body: &str) -> String {
    format!("{SOURCE}\n    proc main returns code: ExitCode do {body} endproc")
}

/// Guide 40, acceptance: an unused adapter, a `take` of zero over a filter
/// that accepts nothing, a short consumer, two consumers of one adapter, and
/// a callback with a capture, all over an endless source, end with the same
/// counters but the yields at both quotas, and leave nothing live.
#[test]
fn native_adapters_over_an_endless_source_ask_only_for_what_is_used() {
    let source = main_of(
        "let base be [100u64 200u64] endlet
         let shifted be Iter.map(
           Naturals(0u64)
           fn takes {n: U64} returns r: U64 do
             return U64.add(n List.length(grow(base 3u64)))
           endfn
         ) endlet
         let nothing be Iter.filter(shifted fn takes {n: U64} returns r: Bool do return false endfn) endlet
         let none be Iter.collect(Iter.take(nothing 0u64)) endlet
         let head be Iter.collect(Iter.take(shifted 2u64)) endlet
         let tail be Iter.collect(Iter.take(Iter.skip(shifted 2u64) 2u64)) endlet
         let got be List.concat(List.concat(none head) tail) endlet
         return ends(Equatable.equal(digest(got) 16171819u64))",
    );
    let tree = Tree::new("adapters");
    let Some(counters) = counters(&tree, "", &[("main", source.as_str())], 1) else {
        return;
    };
    assert_eq!(counters.yields, 0);
}

/// An item `filter` or `skip` passes over leaves nothing behind: the call for
/// the next one replaces the activation, so that the peak of activations and
/// of live storage is the same at 1,000 and at 10,000 items.
#[test]
fn native_adapters_pass_over_items_in_constant_space() {
    let bodies = [
        (
            "filter",
            "Iter.filter(Naturals(0u64) fn takes {n: U64} returns r: Bool do
               return Equatable.equal(n COUNT) endfn)",
        ),
        ("skip", "Iter.skip(Naturals(0u64) COUNT)"),
    ];
    for (name, adapter) in bodies {
        let tree = Tree::new(&format!("adapters-{name}"));
        let mut peaks = Vec::new();
        for depth in [1_000, 10_000] {
            let source = main_of(&format!(
                "let Option.some(value: {{item _}}) be Iter.next({adapter})
                   else return ExitCode(2u8) endlet
                 return ends(Equatable.equal(item COUNT))"
            ))
            .replace("COUNT", &format!("{depth}u64"));
            let Some(counters) =
                counters(&tree, "", &[("main", source.as_str())], depth)
            else {
                return;
            };
            assert!(
                counters.tail_transfers >= u64::from(depth),
                "{name} at {depth}: {counters:?}"
            );
            peaks.push((counters.peak_frames, counters.peak_live));
        }
        assert_eq!(peaks[0], peaks[1], "{name}");
    }
}

/// Memory runs out inside the callback of the first item: the process ends as
/// memory exhaustion at both quotas and its frame holds nothing live but what
/// a run retains.
#[test]
fn native_exhaustion_inside_a_callback_releases_the_chain() {
    let source = main_of(
        "let grown be Iter.map(
           Naturals(0u64)
           fn takes {n: U64} returns r: U64 do return List.length(grow([n] 20u64)) endfn
         ) endlet
         return ends(Equatable.equal(digest(Iter.collect(Iter.take(grown 1u64))) 1048576u64))",
    );
    let tree = Tree::new("adapters-exhausted");
    let prepared = target_of(&project("", "[=]"), &[("main", source.as_str())]);
    let Some((_, options)) = native(&tree.path("root"), ArchiveProfile::Harness) else {
        return;
    };
    let built = build_root(&prepared.program, RootKind::Expression, "root", &options)
        .unwrap_or_else(|error| panic!("{error}"));
    for quota in ["one", "unbounded"] {
        // The control: the limit alone is what ends the other run.
        for (limit, ending, status) in [
            (None, RootEnding::Returned, 0),
            (
                Some("65536"),
                RootEnding::MemoryExhausted,
                RuntimeEnding::MemoryExhausted.status(),
            ),
        ] {
            let arguments: Vec<&str> =
                [Some(quota), limit].into_iter().flatten().collect();
            let ran = run(&built.executable, &arguments, b"");
            assert_eq!(ran.status, Some(status), "{arguments:?}: {:?}", ran.stderr);
            let line = ran.stdout.strip_suffix('\n').expect("an ended line");
            let frame = decode_frame(line.as_bytes()).unwrap();
            assert_eq!(frame.ending, ending, "{arguments:?}");
            assert_eq!(
                frame.counters.live, frame.counters.retained,
                "{arguments:?}"
            );
        }
    }
}
