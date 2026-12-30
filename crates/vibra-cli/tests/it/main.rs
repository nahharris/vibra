//! The `vibra-cli` host tests, one test target.

#![allow(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::unwrap_used,
    missing_docs
)]

mod support;

// The inputs of the recursion probes, the same file the tests of
// `vibra-workspace` run the stages over; this crate uses some of them.
#[allow(dead_code)]
#[path = "../../../vibra-workspace/tests/it/probes.rs"]
mod probes;

// The temporary project trees of the tests of `vibra-workspace`; this crate
// uses `TempDir` and `LIBRARY`.
#[allow(dead_code)]
#[path = "../../../vibra-workspace/tests/it/support.rs"]
mod workspace_support;

mod approval;
mod approve;
mod approve_write;
mod build_refusals;
mod check;
mod edit_apply;
mod edit_fix;
mod edit_imports;
mod edit_operations;
mod edit_rename;
mod endings;
mod eval;
mod examples;
mod exit;
mod fix_breadth;
mod fmt;
mod gate;
mod help;
mod installed_build;
mod invalid_input;
mod inventory;
mod limits;
mod lint;
mod nesting;
mod output_bound;
mod query_effects;
mod query_expansions;
mod query_index;
mod query_semantic;
mod query_structural;
mod query_subject;
mod read_only;
mod reference;
mod reference_card;
mod run_command;
mod standalone;
mod test_command;
mod unavailable;

/// Q56: `check` on a tree with a `@path` dependency holds the root alone,
/// grows its set when discovery names the dependency, and releases its hold
/// itself once the capture is complete; every call is a no-op until step 19.
mod coordination {
    use vibra_workspace::edit::coordination::{Event, Mode, record};

    use crate::support::{LIBRARY, TempDir};

    #[test]
    fn check_holds_the_root_then_both_packages_and_releases_once() {
        let money = LIBRARY
            .replace("\"hello\"", "\"money\"")
            .replace("@app", "@money")
            .replace("src/app", "src/money");
        let root = LIBRARY.replace(
            "dependencies = [=]",
            "dependencies = [\"money\" = {kind = @path path = \"lib/money\"}]",
        );
        let tree = TempDir::project(
            "held-check",
            &root,
            &[
                (
                    "src/app/main.vib",
                    "fn f returns r: I32 do return 1i32 endfn\n",
                ),
                ("lib/money/project.vibon", &money),
                (
                    "lib/money/src/money/amount.vib",
                    "fn g returns r: I32 do return 2i32 endfn\n",
                ),
            ],
        );
        let invocation = vibra_cli::args::parse(&["check".into()], tree.path())
            .expect("a well-formed line");
        let (response, events) = record(|| vibra_cli::check::run(&invocation));
        assert!(
            response.diagnostics.is_empty(),
            "{:?}",
            response.diagnostics
        );
        let canonical = std::fs::canonicalize(tree.path()).expect("the root");
        let dependency =
            std::fs::canonicalize(tree.join("lib/money")).expect("the dependency");
        let mut both = vec![canonical.clone(), dependency];
        both.sort_by(|left, right| {
            left.as_os_str()
                .as_encoded_bytes()
                .cmp(right.as_os_str().as_encoded_bytes())
        });
        assert_eq!(
            events,
            [
                Event::Acquire(vec![canonical.clone()], Mode::Shared),
                Event::Release(vec![canonical]),
                Event::Acquire(both.clone(), Mode::Shared),
                Event::Release(both),
            ]
        );
    }
}
