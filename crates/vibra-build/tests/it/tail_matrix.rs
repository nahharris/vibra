//! `docs/spec/06-runtime.md`, "Tail calls", row by row, in linked processes:
//! the programs the tests of `vibra-lower` step. Those that must keep one peak
//! are the modules of one executable, whose peak would show the growth of any
//! of them.

use crate::discovery::Tree;
use crate::tail_values::counters;
use crate::tails::{
    CALLEES, ENDINGS, OTHER_POSITIONS, TAIL_POSITIONS, after, dispatched, positioned,
};

/// The modules `m0`, `m1`, … of `sources` and the `main` that runs each: it
/// ends in 0 when each gives its depth. The interface of a module has the
/// number of the module in its name, since `main` names each in its ceiling
/// and the target in its effects, which come first.
fn bundled(sources: &[String], awaits: bool) -> (String, Vec<(String, String)>) {
    let run = if awaits { "await " } else { "" };
    let [mut uses, mut row, mut checks, mut effects] = [const { String::new() }; 4];
    let mut modules = Vec::new();
    for (at, source) in sources.iter().enumerate() {
        let mut source = source.replace(
            " sample returns r: I32",
            &format!(" sample{at} returns r: I32 visibility @public"),
        );
        for interface in ["Spin", "Walk"] {
            let numbered = format!("{interface}{at}");
            if source.contains(&format!("interface {interface}")) {
                source = source.replace(interface, &numbered).replace(
                    &format!("interface {numbered}"),
                    &format!("interface {numbered} visibility @public"),
                );
                if awaits {
                    uses.push_str(&format!("use @app.m{at}.{numbered} enduse\n"));
                    row.push_str(&format!("{numbered} "));
                    effects.push_str(&format!("@app.m{at}.{numbered} "));
                }
            }
        }
        uses.push_str(&format!("use @app.m{at}.sample{at} enduse\n"));
        checks.push_str(&format!(
            "if Bool.not(Equatable.equal({run}sample{at}() DEPTH)) then return ExitCode(1u8) endif\n"
        ));
        modules.push((format!("m{at}"), source));
    }
    let main = format!(
        "{uses}use @std.process.ExitCode enduse
        proc main returns code: ExitCode performs {{{row}}} do
          {checks} return ExitCode(0u8) endproc"
    );
    modules.push(("main".to_owned(), main));
    (effects, modules)
}

/// The peaks of activations and of live storage of one executable that runs
/// `sources` at `depth`.
fn peaks(
    tree: &Tree,
    sources: &[String],
    awaits: bool,
    depth: u32,
) -> Option<(u64, u64)> {
    let (effects, modules) = bundled(sources, awaits);
    let modules = modules
        .iter()
        .map(|(name, source)| (name.as_str(), source.as_str()))
        .collect::<Vec<_>>();
    let counters = counters(tree, &effects, &modules, depth)?;
    Some((counters.peak_frames, counters.peak_live))
}

fn bounded(name: &str, awaits: bool) {
    let sources = TAIL_POSITIONS
        .iter()
        .map(|(_, body)| positioned(body, "", awaits))
        .chain(CALLEES.iter().map(|(_, body)| dispatched(body, awaits)))
        .collect::<Vec<_>>();
    let tree = Tree::new(name);
    let Some(few) = peaks(&tree, &sources, awaits, 10_000) else {
        return;
    };
    let many = peaks(&tree, &sources, awaits, 100_000).unwrap();
    assert_eq!(few, many);
    // The entry, `sample`, an activation, and what computes its next operands:
    // at the deepest the three of the order of `Str`, for a key of a dict.
    assert!(few.0 <= 6, "{few:?}");
}

#[test]
fn native_calls_in_tail_position_reuse_their_activation_whatever_the_callee() {
    bounded("tail-matrix-calls", false);
}

#[test]
fn native_awaits_in_tail_position_reuse_their_activation_whatever_the_callee() {
    bounded("tail-matrix-awaits", true);
}

/// C2: an activation that reboxes or widens the result stays, one that passes
/// it on does not, and the hops of the member cost nothing in either.
#[test]
fn native_reboxing_and_widening_keep_one_activation() {
    for awaits in [false, true] {
        let mut frames = Vec::new();
        for (at, (name, _, last)) in ENDINGS.iter().enumerate() {
            let sources = [after(last, awaits)];
            let tree = Tree::new(&format!("tail-ending-{at}-{awaits}"));
            let Some(many) = peaks(&tree, &sources, awaits, 100_000) else {
                return;
            };
            assert!(many.0 <= 6, "{name}, {awaits}: {many:?}");
            frames.push(many.0);
        }
        assert_eq!(frames[1], frames[0] + 1, "{awaits}: {frames:?}");
        assert_eq!(frames[3], frames[2] + 1, "{awaits}: {frames:?}");
    }
}

/// The control: an arm that ends in a call or an await under a pending
/// `ensures … else` keeps one activation per hop.
#[test]
fn native_work_after_an_arm_keeps_one_activation_per_hop() {
    let (_, guard, body) = OTHER_POSITIONS[6];
    for awaits in [false, true] {
        let tree = Tree::new(&format!("tail-arm-{awaits}"));
        let sources = [positioned(body, guard, awaits)];
        let Some(few) = peaks(&tree, &sources, awaits, 1_000) else {
            return;
        };
        let many = peaks(&tree, &sources, awaits, 10_000).unwrap();
        assert!(few.0 > 1_000 && many.0 > 10_000, "{few:?} {many:?}");
        assert!(many.1 > few.1, "{few:?} {many:?}");
    }
}
