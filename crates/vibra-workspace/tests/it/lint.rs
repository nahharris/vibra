//! `edit::lint` (M3 step 34): the check `check` runs over its coverage,
//! followed by one plan of every safe fix it offers, through the one planner
//! (`docs/spec/05-tooling.md`, "Command surface" and "Transactional edit
//! plans"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q21, Q22, Q50); and
//! the deriver of `format`, the canonical print of a module.
//!
//! The trees are those of the conformance cases `V2-TOOL-lint-*` and
//! `V2-TOOL-edit-format-*`.

use std::path::Path;

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::apply::{self, Applied, Destinations, Request};
use vibra_workspace::edit::lint::{derive, plan_lint};
use vibra_workspace::edit::{Operation, Planned, Proposal};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

use crate::edit_apply::{case_operations, case_tree, listing};
use crate::support::TempDir;

const CLEAN: &str = "V2-TOOL-lint-clean";
const TWO: &str = "V2-TOOL-lint-two-fixes";
const TARGET: &str = "V2-TOOL-lint-target";
const UNSAFE: &str = "V2-TOOL-lint-unsafe-left";
const FORMAT: &str = "V2-TOOL-edit-format-module";
const FORMAT_REPLACE: &str = "V2-TOOL-edit-format-with-replace";
const FORMAT_CANONICAL: &str = "V2-TOOL-edit-format-canonical";
const FORMAT_NOT_A_MODULE: &str = "V2-TOOL-edit-format-not-a-module";
const MAIN: &str = "src/app/main.vib";

/// The canonical print of the module `main.vib` of the `format` cases.
const CANONICAL: &str = "use @app.model enduse\n\nfn origin\n  returns cents: model.Cents\n  do\n    return model.Cents(0i32)\nendfn\n\nfn twice\n  takes {n: I32}\n  returns r: I32\n  do\n    return n\nendfn\n";

fn capture(tree: &TempDir) -> WorkspaceCapture {
    WorkspaceCapture::capture(tree.path(), Discovery::Exact)
}

/// The proposal `planned` holds.
fn proposal(planned: Option<Planned>) -> Proposal {
    match planned {
        Some(Planned::Plan(proposal)) => *proposal,
        other => panic!("no plan: {other:?}"),
    }
}

/// The paths of the documents of `proposal`'s plan, in order.
fn paths(proposal: &Proposal) -> Vec<&str> {
    proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect()
}

/// The codes of `diagnostics`.
fn codes(diagnostics: &[vibra_diagnostics::Diagnostic]) -> Vec<DiagnosticCode> {
    diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code())
        .collect()
}

/// A check with nothing to fix plans nothing.
#[test]
fn a_clean_tree_plans_nothing() {
    let tree = case_tree(CLEAN);
    let (lint, planned) = plan_lint(&capture(&tree), None);
    assert!(planned.is_none(), "{planned:?}");
    let check = lint.check().expect("a check");
    assert!(check.diagnostics().is_empty(), "{:?}", check.diagnostics());
    assert!(lint.result().is_none());
}

/// A capture with no snapshot is checked by nobody and plans nothing.
#[test]
fn no_snapshot_plans_nothing() {
    let tree = TempDir::new("lint-no-project");
    let (lint, planned) = plan_lint(&capture(&tree), None);
    assert!(planned.is_none());
    assert!(lint.check().is_none());
    assert!(lint.result().is_none());
}

/// Every safe fix becomes one change of one plan, through the one planner:
/// two documents in path order, no operation written, and a result whose
/// check over the same coverage has no error.
#[test]
fn every_safe_fix_is_one_plan() {
    let tree = case_tree(TWO);
    let (lint, planned) = plan_lint(&capture(&tree), None);
    assert_eq!(
        codes(lint.check().expect("a check").diagnostics()),
        [
            DiagnosticCode::EffectDuplicateRoot,
            DiagnosticCode::ModuleMissingRequiredImport
        ]
    );
    let proposal = proposal(planned);
    assert_eq!(paths(&proposal), ["src/app/main.vib", "tests/smoke.vib"]);
    assert!(proposal.plan.operations.is_empty());
    assert_eq!(proposal.plan.edits.len(), 2);
    assert!(proposal.plan.resulting_diagnostics.is_empty());
    let result = lint.result().expect("the result's check");
    assert!(!result.has_errors(), "{:?}", result.diagnostics());
}

/// The plan is a function of the tree: planned twice, it is the same.
#[test]
fn the_plan_is_a_function_of_the_tree() {
    let tree = case_tree(TWO);
    let first = proposal(plan_lint(&capture(&tree), None).1);
    let second = proposal(plan_lint(&capture(&tree), None).1);
    assert_eq!(first.plan, second.plan);
    assert_eq!(first.overlay, second.overlay);
}

/// The coverage is the check's: `@app` covers neither `tests/` nor its
/// fault, so the plan omits it, and the result over `@app`, the plan's
/// resulting diagnostics included, has no error.
#[test]
fn a_target_covers_what_check_covers() {
    let tree = case_tree(TARGET);
    let (lint, planned) = plan_lint(&capture(&tree), Some("@app"));
    assert_eq!(
        codes(lint.check().expect("a check").diagnostics()),
        [DiagnosticCode::EffectDuplicateRoot]
    );
    let proposal = proposal(planned);
    assert_eq!(paths(&proposal), ["src/app/main.vib"]);
    assert!(
        proposal.plan.resulting_diagnostics.is_empty(),
        "{:?}",
        proposal.plan.resulting_diagnostics
    );
    let result = lint.result().expect("the result's check");
    assert!(!result.has_errors(), "{:?}", result.diagnostics());
}

/// One coverage for the fixes and the verdict: with an error in `tests/`
/// that offers no fix and a fix in `src/`, `lint @app` judges the fixed tree
/// as `check @app` would, with no error, while `lint` with no target covers
/// `@tests` and keeps the error.
#[test]
fn a_target_judges_its_result_over_the_target() {
    let tree = case_tree(UNSAFE);
    let (lint, planned) = plan_lint(&capture(&tree), Some("@app"));
    let target = proposal(planned);
    assert_eq!(paths(&target), ["src/app/main.vib"]);
    assert!(target.plan.resulting_diagnostics.is_empty());
    let result = lint.result().expect("the result's check");
    assert!(!result.has_errors(), "{:?}", result.diagnostics());
    let (lint, planned) = plan_lint(&capture(&tree), None);
    let whole = proposal(planned);
    assert_eq!(
        codes(&whole.plan.resulting_diagnostics),
        [DiagnosticCode::TypeMismatch]
    );
    assert!(lint.result().expect("the result's check").has_errors());
}

/// A diagnostic that offers no fix is left: the plan fixes the other, and
/// the result's check still reports it.
#[test]
fn an_unsafe_diagnostic_is_left() {
    let tree = case_tree(UNSAFE);
    let (lint, planned) = plan_lint(&capture(&tree), None);
    let proposal = proposal(planned);
    assert_eq!(paths(&proposal), ["src/app/main.vib"]);
    assert_eq!(
        codes(lint.result().expect("the result's check").diagnostics()),
        [DiagnosticCode::TypeMismatch]
    );
}

/// The lint's plan goes through the one gate and commit: written, the tree
/// holds both fixes and checks clean.
#[test]
fn the_plan_is_written_through_the_commit() {
    let tree = case_tree(TWO);
    let expectations = Expectations::default();
    let plan = |capture: &WorkspaceCapture| {
        plan_lint(capture, None)
            .1
            .unwrap_or_else(|| Planned::InvalidInput("no fix".to_owned()))
    };
    let request = Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &expectations,
        destinations: Destinations::Source,
        fits: &|_| true,
        plan: &plan,
    };
    let before = listing(tree.path());
    let outcome = apply::publish_source(&request);
    let Applied::Applied(written) = outcome.applied else {
        panic!("not applied: {:?}", outcome.applied);
    };
    assert!(written.proposal.plan.applied());
    assert_ne!(listing(tree.path()), before);
    assert!(
        tree.read("tests/smoke.vib")
            .starts_with("use @std.assert enduse\n")
    );
    let (lint, planned) = plan_lint(&capture(&tree), None);
    assert!(planned.is_none(), "{planned:?}");
    assert!(lint.check().expect("a check").diagnostics().is_empty());
}

/// No cycle: `edit::lint` uses the planner, the fixes, and the check, and
/// none of them names it; the operation table names only the `format`
/// deriver, which uses none of them.
#[test]
fn nothing_lint_uses_names_it() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for file in [
        "edit/operations.rs",
        "edit/fix.rs",
        "edit/apply.rs",
        "edit/plan.rs",
        "semantic.rs",
    ] {
        let text = std::fs::read_to_string(source.join(file)).expect("a source");
        assert!(!text.contains("lint::"), "{file} names `lint`");
    }
    let table = std::fs::read_to_string(source.join("edit/mod.rs")).expect("a source");
    assert_eq!(
        table.matches("lint::").count(),
        table.matches("lint::derive").count()
    );
    assert_eq!(table.matches("lint::derive").count(), 1);
}

/// The plan of `operations` against the tree of `tree`, through the table.
fn planned(tree: &TempDir, operations: &[Operation]) -> Planned {
    vibra_workspace::edit::plan(&capture(tree), operations).expect("operations")
}

/// The bytes `proposal` stages at `path`, as text.
fn staged(proposal: &Proposal, path: &str) -> String {
    let bytes = proposal
        .overlay
        .get(path)
        .and_then(Option::as_ref)
        .unwrap_or_else(|| panic!("`{path}` is not staged"));
    String::from_utf8(bytes.clone()).expect("text")
}

/// `format PATH` brings a module that is not canonical into the plan: one
/// document, one edit, the formatter's print, and no slot of its own.
#[test]
fn format_prints_a_module_canonically() {
    let tree = case_tree(FORMAT);
    let proposal = proposal(Some(planned(&tree, &case_operations(FORMAT))));
    assert_eq!(paths(&proposal), [MAIN]);
    assert_eq!(proposal.plan.edits.len(), 1);
    assert_eq!(proposal.plan.operations, case_operations(FORMAT));
    assert!(proposal.plan.resulting_diagnostics.is_empty());
    assert_eq!(staged(&proposal, MAIN), CANONICAL);
}

/// A `format` and a `replace` in one module overlap nothing: either order
/// plans the same document, the replaced body printed with the rest.
#[test]
fn format_and_a_replace_in_one_module_plan_in_either_order() {
    let tree = case_tree(FORMAT_REPLACE);
    let operations = case_operations(FORMAT_REPLACE);
    let mut reversed = operations.clone();
    reversed.reverse();
    let first = proposal(Some(planned(&tree, &operations)));
    let second = proposal(Some(planned(&tree, &reversed)));
    assert_eq!(first.overlay, second.overlay);
    assert_eq!(paths(&first), [MAIN]);
    assert_eq!(first.plan.edits.len(), 1);
    assert_eq!(
        staged(&first, MAIN),
        CANONICAL.replace("model.Cents(0i32)", "model.Cents(1i32)")
    );
}

/// A module already canonical prints to its own bytes: the empty plan.
#[test]
fn format_of_a_canonical_module_is_the_empty_plan() {
    let tree = case_tree(FORMAT_CANONICAL);
    assert_eq!(tree.read(MAIN), CANONICAL);
    let proposal = proposal(Some(planned(&tree, &case_operations(FORMAT_CANONICAL))));
    assert!(proposal.plan.documents.is_empty(), "{:?}", proposal.plan);
    assert!(proposal.plan.edits.is_empty());
    assert!(proposal.overlay.is_empty());
}

/// A path that is no module of a local unit is invalid input: the project
/// file, a module that does not exist, a file under no unit; and the
/// deriver refuses an operation that is no `format`.
#[test]
fn format_of_no_module_of_a_local_unit_is_invalid_input() {
    let tree = case_tree(FORMAT_NOT_A_MODULE);
    for path in ["project.vibon", "src/app/missing.vib", "notes/a.vib", ""] {
        let answer = planned(
            &tree,
            &[Operation::Format {
                path: path.to_owned(),
            }],
        );
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{path}: {answer:?}"
        );
    }
    let other = Operation::Imports {
        path: MAIN.to_owned(),
    };
    assert!(matches!(
        derive(&capture(&tree), &other).map_err(|answer| *answer),
        Err(Planned::InvalidInput(_))
    ));
}
