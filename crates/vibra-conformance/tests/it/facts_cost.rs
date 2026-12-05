//! What recording the checker's facts costs (step 12 of milestone 3; the
//! architecture's risk 9): the check of each of the three largest corpus
//! trees with its facts recorded takes less than one fifth more time than
//! the check of the same tree with none recorded ([`vibra_types::without_facts`]).
//!
//! The bound is on times, so the test is ignored in a run of the whole
//! suite, where the tests beside it and the machine's load decide the
//! result. It is run alone:
//! `cargo test -p vibra-conformance --test it -- --ignored recording_the_facts`.

use std::time::{Duration, Instant};

use crate::support::workspace_root;

/// The three largest sources of the corpus, each its tree's one module.
const LARGEST: [&str; 3] = [
    "TYPE-CONTROL/V2-TYPE-CONTROL-unsupported-coverage",
    "TOOL/V2-TOOL-sequence-lets",
    "TOOL/V2-TOOL-nesting-1025-levels",
];

/// The worker stack of the conformance runner, which the nesting case needs.
const STACK: usize = 64 * 1024 * 1024;

/// How many times each check is timed, without recording and with it in
/// turn. Load only adds time, so the least time of each is the estimate of
/// its cost, and the ratio of the two least times is what is bounded.
const ROUNDS: usize = 7;

/// The time `body` takes.
fn timed(body: impl FnOnce()) -> Duration {
    let start = Instant::now();
    body();
    start.elapsed()
}

/// The estimated bytes the facts of `result` keep.
fn kept(result: &vibra_types::CheckResult) -> usize {
    let nodes = result
        .facts()
        .nodes()
        .map(|(key, fact)| {
            std::mem::size_of_val(key)
                + std::mem::size_of_val(fact)
                + fact
                    .enclosing
                    .as_ref()
                    .map_or(0, |enclosing| enclosing.len())
        })
        .sum::<usize>();
    let edges = result
        .checked_edges()
        .iter()
        .map(|edge| {
            std::mem::size_of_val(edge)
                + edge.from.len()
                + edge.to.len()
                + edge.instantiation.len()
        })
        .sum::<usize>();
    nodes + edges
}

fn measure() {
    let root = workspace_root().join("conformance/cases");
    for case in LARGEST {
        let path = root.join(case).join("tree/src/app/main.vib");
        let source = std::fs::read_to_string(&path).expect("a corpus source");
        let mut least_baseline = Duration::MAX;
        let mut least_recorded = Duration::MAX;
        let mut facts = 0;
        for _ in 0..ROUNDS {
            let baseline = timed(|| {
                let result = vibra_types::without_facts(|| {
                    vibra_types::check_source("src/app/main.vib", &source)
                });
                assert_eq!(result.facts().nodes().count(), 0);
            });
            let recorded = timed(|| {
                let result = vibra_types::check_source("src/app/main.vib", &source);
                facts = kept(&result);
            });
            least_baseline = least_baseline.min(baseline);
            least_recorded = least_recorded.min(recorded);
        }
        let (baseline, recorded) = (least_baseline, least_recorded);
        let ratio = recorded.as_secs_f64() / baseline.as_secs_f64();
        println!(
            "{case}: {} bytes of source; the least time of {ROUNDS} checks is \
             {baseline:?} without recording and {recorded:?} with it \
             (x{ratio:.3}); the facts keep about {facts} bytes",
            source.len()
        );
        assert!(facts > 0, "{case}: nothing was recorded");
        assert!(
            ratio < 1.2,
            "{case}: the check took {recorded:?} with recording against \
             {baseline:?} without"
        );
    }
}

#[test]
#[ignore = "a bound on times: run alone, never beside the whole suite"]
fn recording_the_facts_costs_less_than_a_fifth() {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(measure)
        .expect("a measuring thread")
        .join()
        .expect("the measurement passes");
}
