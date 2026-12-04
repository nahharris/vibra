//! `edit::fix` (M3 step 32): the safe fix of a check's diagnostic, planned
//! from the tree and written through the commit (`docs/spec/05-tooling.md`,
//! "Command surface" and "Transactional edit plans";
//! `docs/spec/07-diagnostics-and-conformance.md`, "Diagnostics are a
//! language surface"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1, Q21,
//! Q44, Q49).
//!
//! The trees are those of the conformance cases `V2-TOOL-edit-fix-*`.

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::apply::{self, Applied, Destinations, Request};
use vibra_workspace::edit::fix::{applicable_fixes, plan_fix};
use vibra_workspace::edit::operations::plan_derived;
use vibra_workspace::edit::plan::{
    AtomText, Change, Operation, PostconditionKind, document_revision,
};
use vibra_workspace::edit::{Planned, Proposal, plan};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use crate::edit_apply::{case_operations, case_tree, listing, write};
use crate::support::TempDir;

const DUPLICATE: &str = "V2-TOOL-edit-fix-duplicate-root";
const ALIAS: &str = "V2-TOOL-edit-fix-duplicate-root-alias";
const EFFECTS: &str = "V2-TOOL-edit-fix-effects-list";
const IMPORT: &str = "V2-TOOL-edit-fix-missing-import";
const NONE: &str = "V2-TOOL-edit-fix-none-applicable";
const NOT_SAFE: &str = "V2-TOOL-edit-fix-not-safe";
const TWO: &str = "V2-TOOL-edit-fix-two-applicable";

fn atom(text: &str) -> AtomText {
    AtomText::parse(text).expect("an atom")
}

fn fix(subject: &str) -> Operation {
    Operation::Fix {
        subject: atom(subject),
    }
}

fn capture(tree: &TempDir) -> WorkspaceCapture {
    WorkspaceCapture::capture(tree.path(), Discovery::Exact)
}

/// The diagnostics of `check` on the tree as it is.
fn checked(tree: &TempDir) -> Vec<Diagnostic> {
    let capture = capture(tree);
    let snapshot = capture.snapshot().expect("a snapshot");
    check_snapshot(snapshot, None, &Expectations::default())
        .diagnostics()
        .to_vec()
}

/// The plan of `case`'s operations against its tree.
fn planned(case: &str) -> (TempDir, Planned) {
    let tree = case_tree(case);
    let answer = plan(&capture(&tree), &case_operations(case)).expect("an answer");
    (tree, answer)
}

fn proposal(case: &str) -> (TempDir, Proposal) {
    match planned(case) {
        (tree, Planned::Plan(proposal)) => (tree, *proposal),
        (_, other) => panic!("{case}: no plan: {other:?}"),
    }
}

/// `files` without the coordination files a hold leaves.
fn without_locks(files: Vec<(String, Vec<u8>)>) -> Vec<(String, Vec<u8>)> {
    files
        .into_iter()
        .filter(|(path, _)| !path.ends_with(".vibra-lock"))
        .collect()
}

/// The text `proposal` stages at `path`.
fn staged(proposal: &Proposal, path: &str) -> String {
    let bytes = proposal
        .overlay
        .get(path)
        .cloned()
        .flatten()
        .unwrap_or_else(|| panic!("{path} is not written"));
    String::from_utf8(bytes).expect("UTF-8")
}

/// 07: a fix names the revision of the document it was computed against,
/// the digest of its exact bytes, and appears only for a `@safe` code.
#[test]
fn a_check_attaches_one_fix_to_each_diagnostic_of_a_safe_code() {
    for (case, path, code) in [
        (
            DUPLICATE,
            "src/app/main.vib",
            DiagnosticCode::EffectDuplicateRoot,
        ),
        (
            IMPORT,
            "tests/smoke.vib",
            DiagnosticCode::ModuleMissingRequiredImport,
        ),
        (
            EFFECTS,
            "project.vibon",
            DiagnosticCode::EffectDuplicateRoot,
        ),
    ] {
        let tree = case_tree(case);
        let diagnostics = checked(&tree);
        assert_eq!(diagnostics.len(), 1, "{case}: {diagnostics:?}");
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.code(), code, "{case}");
        assert_eq!(diagnostic.fixes().len(), 1, "{case}");
        let offered = &diagnostic.fixes()[0];
        assert!(offered.is_safe(), "{case}");
        let bytes = std::fs::read(tree.join(path)).expect("the document");
        assert_eq!(
            offered.expected_revision(),
            &document_revision(&bytes),
            "{case}"
        );
    }
    let tree = case_tree(NOT_SAFE);
    let diagnostics = checked(&tree);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code(), DiagnosticCode::TypeMismatch);
    assert!(diagnostics[0].fixes().is_empty());
}

/// 05: `edit fix` needs exactly one applicable safe fix: the diagnostics of
/// a safe code whose primary span lies in the subject's slot.
#[test]
fn the_applicable_fixes_are_the_safe_diagnostics_in_the_slot() {
    for (case, subject, count) in [
        (DUPLICATE, "@app.main.read", 1),
        (ALIAS, "@app.main.read", 1),
        (IMPORT, "@tests.smoke.\"starts\"", 1),
        (IMPORT, "@tests.smoke", 1),
        (IMPORT, "@app.main", 0),
        (EFFECTS, "@\"project.vibon\".targets.(@app).effects", 1),
        (EFFECTS, "@\"project.vibon\".targets.(@app).entry", 0),
        (NONE, "@app.main.read", 0),
        (NOT_SAFE, "@app.main.wrong", 0),
        (TWO, "@app.main", 2),
        (TWO, "@app.main.again", 1),
    ] {
        let tree = case_tree(case);
        let found = applicable_fixes(&capture(&tree), &atom(subject))
            .unwrap_or_else(|answer| panic!("{case} {subject}: {answer:?}"));
        assert_eq!(found.len(), count, "{case} {subject}: {found:?}");
        assert!(
            found
                .iter()
                .all(|diagnostic| !diagnostic.fixes().is_empty())
        );
    }
}

/// `V2-TOOL-edit-fix-duplicate-root`: one edit, of the row, removing the
/// later entry and its separator; no resulting diagnostic; the declaration's
/// witness changes.
#[test]
fn a_duplicate_root_is_removed_from_its_row() {
    let (_tree, proposal) = proposal(DUPLICATE);
    let plan = &proposal.plan;
    assert_eq!(plan.operations, [fix("@app.main.read")]);
    assert_eq!(plan.documents.len(), 1);
    assert_eq!(plan.documents[0].path, "src/app/main.vib");
    assert_eq!(plan.documents[0].change, Change::Changed);
    assert_eq!(plan.edits.len(), 1, "{:?}", plan.edits);
    assert_eq!(plan.edits[0].replacement, "{DirReadText}");
    assert_eq!(plan.edits[0].syntax_identity.syntax_kind, "@row");
    assert!(plan.resulting_diagnostics.is_empty(), "{plan:?}");
    assert!(
        plan.postconditions
            .iter()
            .any(|postcondition| postcondition.kind == PostconditionKind::Witness),
        "{:?}",
        plan.postconditions
    );
    assert!(plan.complete);
    assert!(
        staged(&proposal, "src/app/main.vib").contains("performs {DirReadText}\n"),
        "the print is canonical"
    );
}

/// `V2-TOOL-edit-fix-duplicate-root-alias`: which entry is the later repeat
/// is decided by what the entries resolve to: `fs.DirReadText` stays, the
/// later `DirReadText` goes.
#[test]
fn the_later_spelling_of_one_interface_is_removed() {
    let (_tree, proposal) = proposal(ALIAS);
    let plan = &proposal.plan;
    assert_eq!(plan.edits.len(), 1, "{:?}", plan.edits);
    assert_eq!(plan.edits[0].replacement, "{fs.DirReadText}");
    assert!(plan.resulting_diagnostics.is_empty(), "{plan:?}");
}

/// `V2-TOOL-edit-fix-effects-list`: the plan edits `project.vibon`; the
/// admission ceiling is a set, which the fix leaves unchanged, so no
/// `@admission` postcondition is stated (05: a row's canonical text is its
/// resolved roots, sorted; Q21).
#[test]
fn a_repeat_in_a_target_effects_list_is_removed_from_the_project_file() {
    let (_tree, proposal) = proposal(EFFECTS);
    let plan = &proposal.plan;
    assert_eq!(
        plan.operations,
        [fix("@\"project.vibon\".targets.(@app).effects")]
    );
    assert_eq!(plan.documents.len(), 1);
    assert_eq!(plan.documents[0].path, "project.vibon");
    assert_eq!(plan.documents[0].change, Change::Changed);
    assert_eq!(plan.edits.len(), 1, "{:?}", plan.edits);
    assert!(plan.resulting_diagnostics.is_empty(), "{plan:?}");
    let text = staged(&proposal, "project.vibon");
    assert!(text.contains("effects: [@app.main.Log]"), "{text}");
    assert!(
        plan.postconditions
            .iter()
            .all(|postcondition| postcondition.kind != PostconditionKind::Admission),
        "{:?}",
        plan.postconditions
    );
    // The tree holds the approval of `@app` over the repeated list, in force
    // beside the repeat: the project file is pinned, so the fix voids it.
    let voids = plan
        .voids
        .iter()
        .map(|voided| {
            (
                voided.target.as_str(),
                voided
                    .causes
                    .iter()
                    .map(|cause| (cause.kind, cause.subject.as_str()))
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(voids, [("@app", vec![(CauseKind::File, "project.vibon")])]);
}

/// `V2-TOOL-edit-fix-missing-import`: `use @std.assert enduse` inserted into
/// the test module; no resulting diagnostic.
#[test]
fn the_assert_import_is_inserted_into_a_test_module() {
    let (_tree, proposal) = proposal(IMPORT);
    let plan = &proposal.plan;
    assert_eq!(plan.documents.len(), 1);
    assert_eq!(plan.documents[0].path, "tests/smoke.vib");
    assert_eq!(plan.edits.len(), 1, "{:?}", plan.edits);
    assert!(plan.resulting_diagnostics.is_empty(), "{plan:?}");
    assert_eq!(
        staged(&proposal, "tests/smoke.vib"),
        "use @std.assert enduse\n\ntest \"starts\"\n  do\nendtest\n"
    );
}

/// The import goes in sorted position among the module's imports.
#[test]
fn the_assert_import_is_inserted_in_sorted_position() {
    let tree = case_tree(IMPORT);
    tree.write(
        "src/app/main.vib",
        "fn one\n  returns r: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n",
    );
    tree.write(
        "tests/smoke.vib",
        "use @app.main enduse\n\nuse @std.test.TestWorld enduse\n\n\
         test \"starts\"\n  takes {world: TestWorld}\n  do\n    let _ be main.one() endlet\nendtest\n",
    );
    let answer = plan(&capture(&tree), &[fix("@tests.smoke")]).expect("an answer");
    let Planned::Plan(proposal) = answer else {
        panic!("no plan: {answer:?}");
    };
    let text = staged(&proposal, "tests/smoke.vib");
    let at = |needle: &str| {
        text.find(needle)
            .unwrap_or_else(|| panic!("{needle}: {text}"))
    };
    assert!(
        at("use @app.main enduse") < at("use @std.assert enduse"),
        "{text}"
    );
    assert!(
        at("use @std.assert enduse") < at("use @std.test.TestWorld enduse"),
        "{text}"
    );
}

/// `V2-TOOL-edit-fix-none-applicable`, `-not-safe`, `-two-applicable`: a
/// subject at which no safe fix, or more than one, applies is invalid input.
#[test]
fn a_subject_without_exactly_one_safe_fix_is_invalid_input() {
    for case in [NONE, NOT_SAFE, TWO] {
        let (_tree, answer) = planned(case);
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{case}: {answer:?}"
        );
    }
}

/// Two fixes in one plan are one unit: each planned from the capture, both
/// staged and checked together.
#[test]
fn two_fixes_are_planned_as_one_unit() {
    let tree = case_tree(TWO);
    let capture = capture(&tree);
    let both = [fix("@app.main.read"), fix("@app.main.again")];
    let Some(Planned::Plan(proposal)) = plan(&capture, &both) else {
        panic!("no plan");
    };
    assert_eq!(proposal.plan.operations, both);
    assert_eq!(proposal.plan.documents.len(), 1);
    assert!(proposal.plan.resulting_diagnostics.is_empty());
    let text = staged(&proposal, "src/app/main.vib");
    assert_eq!(
        text.matches("performs {DirReadText}\n").count(),
        2,
        "{text}"
    );
    assert!(!text.contains("DirReadText DirReadText"), "{text}");
}

/// `ATK-edit-fix-stale-fix-revision`: a fix computed against a document that
/// changed since is `@tool.stalePlan`, and nothing is written.
#[test]
fn a_fix_of_a_changed_document_is_stale_and_writes_nothing() {
    let tree = case_tree(DUPLICATE);
    let found =
        applicable_fixes(&capture(&tree), &atom("@app.main.read")).expect("fixes");
    let [diagnostic] = found.as_slice() else {
        panic!("{found:?}");
    };
    // The document changes after the fix was computed: a comment, so the
    // diagnostic is still there, at another offset.
    let text = tree.read("src/app/main.vib");
    tree.write("src/app/main.vib", &format!("// changed\n{text}"));
    let before = without_locks(listing(tree.path()));
    let operations = [fix("@app.main.read")];
    let outcome = apply::publish_source(&Request {
        workspace: tree.path(),
        discovery: Discovery::Exact,
        expectations: &Expectations::default(),
        destinations: Destinations::Source,
        fits: &|_| true,
        plan: &|capture: &WorkspaceCapture| match plan_fix(capture, diagnostic) {
            Ok(change) => plan_derived(
                capture,
                &operations,
                &std::collections::BTreeMap::from([(0, vec![change])]),
            ),
            Err(answer) => *answer,
        },
    });
    match outcome.applied {
        Applied::Unplanned(Planned::Stale(refusal)) => {
            assert_eq!(refusal.code(), DiagnosticCode::ToolStalePlan);
            assert_eq!(refusal.source_id(), None, "no location");
        }
        other => panic!("not stale: {other:?}"),
    }
    assert_eq!(
        without_locks(listing(tree.path())),
        before,
        "nothing written"
    );
}

/// `ATK-edit-fix-apply`: each fix written, the project file's included; a
/// following check has no diagnostic of the code.
#[test]
fn each_fix_written_leaves_no_diagnostic_of_its_code() {
    for (case, code) in [
        (DUPLICATE, DiagnosticCode::EffectDuplicateRoot),
        (ALIAS, DiagnosticCode::EffectDuplicateRoot),
        (EFFECTS, DiagnosticCode::EffectDuplicateRoot),
        (IMPORT, DiagnosticCode::ModuleMissingRequiredImport),
    ] {
        let tree = case_tree(case);
        assert!(
            checked(&tree)
                .iter()
                .any(|diagnostic| diagnostic.code() == code),
            "{case}: the tree has the fault"
        );
        let outcome = write(tree.path(), &case_operations(case));
        assert!(
            matches!(outcome.applied, Applied::Applied(_)),
            "{case}: {:?}",
            outcome.applied
        );
        let after = checked(&tree);
        assert!(
            after.iter().all(|diagnostic| diagnostic.code() != code),
            "{case}: {after:?}"
        );
    }
}

/// The body of `@app.main.read` replaced: another file read.
fn replace_body() -> Operation {
    Operation::Replace {
        subject: atom("@app.main.read.do"),
        text: "let Result.ok(value: at) be RelativePath([\"b.txt\"]) endlet\n\
               return await DirReadText.read(reader at)"
            .to_owned(),
    }
}

/// The plan of `operations` against a fresh tree of `case`.
fn planned_list(case: &str, operations: &[Operation]) -> Planned {
    let tree = case_tree(case);
    plan(&capture(&tree), operations).expect("an answer")
}

/// 05: a plan is a list of operations applied as one unit, so its order
/// decides nothing: a body replaced and the fix of the same declaration's
/// row give the same plan in either order.
#[test]
fn a_fix_and_a_replace_plan_alike_in_either_order() {
    let answers = [
        planned_list(DUPLICATE, &[replace_body(), fix("@app.main.read")]),
        planned_list(DUPLICATE, &[fix("@app.main.read"), replace_body()]),
    ];
    let [Planned::Plan(first), Planned::Plan(second)] = &answers else {
        panic!("not two plans: {answers:?}");
    };
    let (first, second) = (&first.plan, &second.plan);
    assert_eq!(first.documents, second.documents);
    assert_eq!(first.edits, second.edits);
    assert_eq!(first.postconditions, second.postconditions);
    assert_eq!(first.resulting_diagnostics, second.resulting_diagnostics);
    assert!(first.resulting_diagnostics.is_empty(), "{first:?}");
    assert_eq!(first.operations.len(), 2);
}

/// A kind outside this release is unavailable wherever it stands in the
/// list, with the same diagnostic.
#[test]
fn a_rename_is_unavailable_in_either_order() {
    let rename = Operation::Rename {
        subject: atom("@app.main.read"),
        name: "load".to_owned(),
    };
    let answers = [
        planned_list(DUPLICATE, &[replace_body(), rename.clone()]),
        planned_list(DUPLICATE, &[rename, replace_body()]),
    ];
    let [Planned::Unavailable(first), Planned::Unavailable(second)] = &answers else {
        panic!("not unavailable twice: {answers:?}");
    };
    assert_eq!(first, second);
    assert_eq!(first.code(), DiagnosticCode::ToolUnavailable);
}

/// Every change of a plan is computed against the capture, a derived one
/// as a written one: a fix whose change overlaps a written operation's slot
/// makes the unit invalid (`@tool.invalidPlan`, Q18), as two written
/// operations on one slot do, in either order. A fix never sees a fault an
/// earlier operation of its list writes.
#[test]
fn a_fix_overlapping_a_written_change_is_an_invalid_plan() {
    let performs = Operation::Replace {
        subject: atom("@app.main.read.performs"),
        text: "{DirReadText}".to_owned(),
    };
    for list in [
        [performs.clone(), fix("@app.main.read")],
        [fix("@app.main.read"), performs.clone()],
    ] {
        let answer = planned_list(DUPLICATE, &list);
        let Planned::Invalid(_, refusal) = &answer else {
            panic!("not invalid: {answer:?}");
        };
        assert_eq!(refusal.code(), DiagnosticCode::ToolInvalidPlan);
    }
}
