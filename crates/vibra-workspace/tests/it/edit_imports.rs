//! `edit::imports` (M3 step 31): a module's imports sorted by the bytes of
//! their paths, every import no name of the module resolves through removed
//! unless the check reports its removal, planned from the tree and written
//! through the commit (`docs/spec/05-tooling.md`, "Transactional edit
//! plans"; `docs/spec/01-source-language.md`, "Canonical format";
//! `docs/spec/04-programs-and-packages.md`, "Tests";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q20).
//!
//! The trees are those of the conformance cases `V2-TOOL-edit-imports-*`.

use std::path::Path;

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::plan::{AtomText, Operation};
use vibra_workspace::edit::{Planned, Proposal, plan};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use crate::edit_apply::{case_operations, case_tree, listing, write, write_with};
use crate::support::TempDir;

const SORTED: &str = "V2-TOOL-edit-imports-sorted";
const KEEPS_AS: &str = "V2-TOOL-edit-imports-keeps-as";
const KEEPS_COMMENT: &str = "V2-TOOL-edit-imports-keeps-comment";
const ALREADY: &str = "V2-TOOL-edit-imports-already-sorted";
const UNCHANGED: &str = "V2-TOOL-edit-imports-resolution-unchanged";
const REMOVES: &str = "V2-TOOL-edit-imports-removes-unused";
const ROW_USE: &str = "V2-TOOL-edit-imports-keeps-row-use";
const ASSERT: &str = "V2-TOOL-edit-imports-keeps-assert";
const COMMENT_NOT_USE: &str = "V2-TOOL-edit-imports-comment-is-not-a-use";
const NOT_A_MODULE: &str = "V2-TOOL-edit-imports-not-a-module";
const DEPENDENCY: &str = "V2-TOOL-edit-imports-dependency";
const PINNED: &str = "V2-TOOL-edit-imports-pinned-voids";

const MAIN: &str = "src/app/main.vib";

/// The bodies every tree of the sorted rows shares, after its imports.
const BODIES: &str = "fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn

fn success
  returns code: ExitCode
  do
    return ExitCode(0u8)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
";

fn imports(path: &str) -> Operation {
    Operation::Imports {
        path: path.to_owned(),
    }
}

fn capture(tree: &Path) -> WorkspaceCapture {
    WorkspaceCapture::capture(tree, Discovery::Exact)
}

/// The plan of `operations` against `tree`.
fn planned_in(tree: &TempDir, operations: &[Operation]) -> Planned {
    plan(&capture(tree.path()), operations).expect("an answer")
}

/// The proposal of `case`'s operations against its tree.
fn proposal(case: &str) -> (TempDir, Proposal) {
    let tree = case_tree(case);
    match planned_in(&tree, &case_operations(case)) {
        Planned::Plan(proposal) => (tree, *proposal),
        other => panic!("{case}: no plan: {other:?}"),
    }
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

/// The resolution of `tree` as it is.
fn resolution(tree: &Path) -> vibra_resolve::Resolution {
    let capture = capture(tree);
    let input = vibra_workspace::resolve_input(capture.snapshot().expect("a snapshot"))
        .expect("an input");
    vibra_resolve::resolve(&input)
}

/// Each reference of `resolution` in `source_id`, in source order, as the
/// text it covers and the declaration it resolves to.
fn references_in(
    tree: &Path,
    resolution: &vibra_resolve::Resolution,
    source_id: &str,
) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(tree.join(source_id)).expect("the module");
    resolution
        .references()
        .iter()
        .filter(|reference| reference.source_id() == source_id)
        .map(|reference| {
            let span = reference.span();
            (
                text[span.start()..span.end()].to_owned(),
                reference.to().as_str().to_owned(),
            )
        })
        .collect()
}

/// Each import of `resolution` in `source_id`: its path, its local name, and
/// what it resolves to, sorted.
fn imports_in(
    resolution: &vibra_resolve::Resolution,
    source_id: &str,
) -> Vec<(String, String, Option<String>)> {
    let mut found = resolution
        .imports()
        .iter()
        .filter(|import| import.source_id() == source_id)
        .map(|import| {
            (
                import.path().to_owned(),
                import.name().to_owned(),
                import.to().map(|to| to.as_str().to_owned()),
            )
        })
        .collect::<Vec<_>>();
    found.sort();
    found
}

/// `V2-TOOL-edit-imports-sorted`: one edit; the imports ordered by the UTF-8
/// bytes of their paths, `@app.model`, `@std.process.ExitCode`, `@std.str`;
/// the bindings are unchanged, so the plan states no postcondition.
#[test]
fn the_imports_are_sorted_by_the_bytes_of_their_paths() {
    let (_tree, proposal) = proposal(SORTED);
    assert_eq!(proposal.plan.edits.len(), 1, "{:?}", proposal.plan.edits);
    assert_eq!(
        staged(&proposal, MAIN),
        format!(
            "use @app.model enduse\n\nuse @std.process.ExitCode enduse\n\nuse @std.str enduse\n\n{BODIES}"
        )
    );
    assert!(
        proposal.plan.postconditions.is_empty(),
        "{:?}",
        proposal.plan.postconditions
    );
    assert!(proposal.plan.voids.is_empty());
}

/// `V2-TOOL-edit-imports-keeps-as`: a written `as` stays on its import.
#[test]
fn a_written_as_is_kept() {
    let (_tree, proposal) = proposal(KEEPS_AS);
    assert_eq!(
        staged(&proposal, MAIN),
        "use @app.model as money enduse

use @std.str enduse

fn origin
  returns cents: money.Cents
  do
    return money.Cents(0i32)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
"
    );
}

/// `V2-TOOL-edit-imports-keeps-comment`: a comment moves with the `use` it
/// precedes.
#[test]
fn a_comment_moves_with_its_use() {
    let (_tree, proposal) = proposal(KEEPS_COMMENT);
    assert_eq!(
        staged(&proposal, MAIN),
        "// The money of the app.
use @app.model enduse

use @std.str enduse

fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn

fn same
  takes {text: str.Str}
  returns copy: str.Str
  do
    return text
endfn
"
    );
}

/// `V2-TOOL-edit-imports-already-sorted`: a sorted block with every import
/// used is the empty plan.
#[test]
fn a_sorted_block_of_used_imports_is_the_empty_plan() {
    let (_tree, proposal) = proposal(ALREADY);
    assert!(proposal.plan.edits.is_empty(), "{:?}", proposal.plan.edits);
    assert!(proposal.plan.documents.is_empty());
    assert!(proposal.overlay.is_empty());
    assert!(proposal.plan.resulting_diagnostics.is_empty());
    assert!(proposal.plan.postconditions.is_empty());
}

/// `V2-TOOL-edit-imports-resolution-unchanged`: written, the plan leaves
/// every reference of every module resolving to what it resolved to before,
/// in the same order, and every import with its path, name, and target.
#[test]
fn organizing_imports_changes_no_resolution() {
    let tree = case_tree(UNCHANGED);
    let before = resolution(tree.path());
    let modules = ["src/app/main.vib", "src/app/model.vib"];
    let references_before =
        modules.map(|module| references_in(tree.path(), &before, module));
    let imports_before = imports_in(&before, MAIN);
    assert!(
        references_before[0].len() >= 4,
        "the body's references: {:?}",
        references_before[0]
    );

    let outcome = write(tree.path(), &case_operations(UNCHANGED));
    let Applied::Applied(written) = &outcome.applied else {
        panic!("not applied: {:?}", outcome.applied);
    };
    assert!(
        written.proposal.plan.resulting_diagnostics.is_empty(),
        "{:?}",
        written.proposal.plan.resulting_diagnostics
    );
    let after = resolution(tree.path());
    assert_eq!(
        modules.map(|module| references_in(tree.path(), &after, module)),
        references_before
    );
    assert_eq!(imports_in(&after, MAIN), imports_before);
}

/// `V2-TOOL-edit-imports-removes-unused`: an import nothing of the module
/// resolves through is removed with its comment; the declarations' bindings
/// are the same, so no postcondition is stated.
#[test]
fn an_unused_import_is_removed_with_its_comment() {
    let (_tree, proposal) = proposal(REMOVES);
    assert_eq!(
        staged(&proposal, MAIN),
        "use @app.model enduse

fn origin
  returns cents: model.Cents
  do
    return model.Cents(0i32)
endfn
"
    );
    assert!(
        proposal.plan.postconditions.is_empty(),
        "{:?}",
        proposal.plan.postconditions
    );
    assert!(proposal.plan.resulting_diagnostics.is_empty());
}

/// `V2-TOOL-edit-imports-keeps-row-use`: resolution records each import used
/// only in a `performs` row, only in a type, only in a pattern, and only as
/// an `impl` target, and the plan keeps each, sorted.
#[test]
fn an_import_used_only_in_a_row_a_type_a_pattern_or_an_impl_target_is_kept() {
    let tree = case_tree(ROW_USE);
    let resolved = resolution(tree.path());
    let text = std::fs::read_to_string(tree.path().join(MAIN)).expect("the module");
    let mut used = resolved
        .import_uses()
        .iter()
        .filter(|found| found.source_id() == MAIN)
        .map(|found| {
            let (import, span) = (found.import(), found.span());
            (
                text[import.start()..import.end()].to_owned(),
                text[span.start()..span.end()].to_owned(),
            )
        })
        .collect::<Vec<_>>();
    used.sort();
    used.dedup();
    assert_eq!(
        used,
        [
            (
                "use @app.shapes.Printable enduse".to_owned(),
                "Printable".to_owned()
            ),
            (
                "use @std.io.StdoutText enduse".to_owned(),
                "StdoutText".to_owned()
            ),
            ("use @std.process enduse".to_owned(), "process".to_owned()),
            (
                "use @std.process.ExitCode enduse".to_owned(),
                "ExitCode".to_owned()
            ),
        ]
    );
    let Planned::Plan(proposal) = planned_in(&tree, &case_operations(ROW_USE)) else {
        panic!("no plan");
    };
    let staged = staged(&proposal, MAIN);
    assert!(
        staged.starts_with(
            "use @app.shapes.Printable enduse

use @std.io.StdoutText enduse

use @std.process enduse

use @std.process.ExitCode enduse

proc quiet"
        ),
        "{staged}"
    );
    // The row names an effect the body never performs, which the check of
    // the tree reports before the plan as after it: the import of the row
    // is what the plan keeps.
    let codes = |diagnostics: &[vibra_diagnostics::Diagnostic]| {
        diagnostics
            .iter()
            .map(vibra_diagnostics::Diagnostic::code)
            .collect::<Vec<_>>()
    };
    let capture = capture(tree.path());
    let check = check_snapshot(
        capture.snapshot().expect("a snapshot"),
        None,
        &Expectations::default(),
    );
    assert_eq!(
        codes(check.diagnostics()),
        [DiagnosticCode::ContractUnusedEffect]
    );
    assert_eq!(
        codes(&proposal.plan.resulting_diagnostics),
        codes(check.diagnostics())
    );
}

/// `V2-TOOL-edit-imports-keeps-assert`: the `@std.assert` import of a test
/// module, which no reference uses, is kept because the check reports its
/// removal; the unused `@std.str` beside it is removed. No path is exempt
/// by name: the same import in a module of the library is removed.
#[test]
fn the_required_import_of_a_test_module_is_kept() {
    let (_tree, proposal) = proposal(ASSERT);
    let test_module = staged(&proposal, "tests/main.vib");
    assert!(
        test_module.starts_with("use @std.assert enduse\n\ntest "),
        "{test_module}"
    );
    assert!(!test_module.contains("@std.str"), "{test_module}");
    assert!(proposal.plan.resulting_diagnostics.is_empty());

    let tree = TempDir::new("imports-assert-in-library");
    for (path, text) in [
        (
            "project.vibon",
            "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}\n",
        ),
        (
            MAIN,
            "use @std.assert enduse\n\nfn one\n  returns r: I32\n  do\n    return 1i32\nendfn\n",
        ),
    ] {
        tree.write(path, text);
    }
    let Planned::Plan(proposal) = planned_in(&tree, &[imports(MAIN)]) else {
        panic!("no plan");
    };
    assert_eq!(
        staged(&proposal, MAIN),
        "fn one\n  returns r: I32\n  do\n    return 1i32\nendfn\n"
    );
}

/// `V2-TOOL-edit-imports-comment-is-not-a-use`: a name in a comment and in a
/// string is no use; the import is removed.
#[test]
fn a_name_in_a_comment_or_a_string_is_no_use() {
    let (_tree, proposal) = proposal(COMMENT_NOT_USE);
    let staged = staged(&proposal, MAIN);
    assert!(!staged.contains("use @std.str"), "{staged}");
    assert!(
        staged.starts_with("use @app.model enduse\n\n// Returns"),
        "{staged}"
    );
    assert!(staged.contains("return \"str\""), "{staged}");
}

/// An import used only as a bare constant pattern is used, and kept.
#[test]
fn an_import_used_only_as_a_constant_pattern_is_kept() {
    let tree = TempDir::new("imports-constant-pattern");
    for (path, text) in [
        (
            "project.vibon",
            "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}\n",
        ),
        (
            "src/app/limits.vib",
            "let zero: I32 visibility @public be 0i32 endlet\n",
        ),
        (
            MAIN,
            "use @std.str enduse\n\nuse @app.limits.zero enduse\n\nfn f\n  takes {x: I32}\n  returns r: I32\n  do\n    match x case zero return 1i32 case _ return 0i32 endmatch\nendfn\n",
        ),
    ] {
        tree.write(path, text);
    }
    let Planned::Plan(proposal) = planned_in(&tree, &[imports(MAIN)]) else {
        panic!("no plan");
    };
    assert!(
        proposal.plan.resulting_diagnostics.is_empty(),
        "{:?}",
        proposal.plan.resulting_diagnostics
    );
    assert_eq!(
        staged(&proposal, MAIN),
        "use @app.limits.zero enduse\n\nfn f\n  takes {x: I32}\n  returns r: I32\n  do\n    match x case zero return 1i32 case _ return 0i32 endmatch\nendfn\n"
    );
}

/// What is used is what resolution says, never a spelling: a parameter
/// spelled as the import's name is a binder, no reference, though the check
/// reports it shadowing the import; the import is removed, and with it the
/// diagnostic.
#[test]
fn a_binder_spelled_as_an_import_is_no_use_of_it() {
    let tree = TempDir::new("imports-shadowed");
    for (path, text) in [
        (
            "project.vibon",
            "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}\n",
        ),
        (
            MAIN,
            "use @std.str enduse\n\nfn same\n  takes {str: Str}\n  returns copy: Str\n  do\n    let model be str endlet\n    return model\nendfn\n",
        ),
    ] {
        tree.write(path, text);
    }
    let resolved = resolution(tree.path());
    assert!(
        resolved
            .import_uses()
            .iter()
            .all(|found| found.source_id() != MAIN),
        "{:?} {:?}",
        resolved.import_uses(),
        resolved.diagnostics()
    );
    assert_eq!(
        resolved
            .diagnostics()
            .iter()
            .map(vibra_diagnostics::Diagnostic::code)
            .collect::<Vec<_>>(),
        [DiagnosticCode::NameRedeclaration]
    );
    let Planned::Plan(proposal) = planned_in(&tree, &[imports(MAIN)]) else {
        panic!("no plan");
    };
    assert!(proposal.plan.resulting_diagnostics.is_empty());
    assert_eq!(
        staged(&proposal, MAIN),
        "fn same\n  takes {str: Str}\n  returns copy: Str\n  do\n    let model be str endlet\n    return model\nendfn\n"
    );
}

/// `V2-TOOL-edit-imports-not-a-module` and `V2-TOOL-edit-imports-dependency`:
/// a path that names no module of the local units is invalid input.
#[test]
fn a_path_that_is_no_local_module_is_invalid_input() {
    for case in [NOT_A_MODULE, DEPENDENCY] {
        let tree = case_tree(case);
        let answer = planned_in(&tree, &case_operations(case));
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{case}: {answer:?}"
        );
    }
    let tree = case_tree(SORTED);
    for path in ["src/app/missing.vib", "src\\app\\main.vib", "std/str.vib"] {
        let answer = planned_in(&tree, &[imports(path)]);
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{path}: {answer:?}"
        );
    }
}

/// The identity of the one approval of `tree`.
fn approval_identity(tree: &Path) -> String {
    let capture = capture(tree);
    let states =
        vibra_workspace::approval::state(capture.snapshot().expect("snapshot"), None);
    states.first().expect("an approval").identity.clone()
}

/// `V2-TOOL-edit-imports-pinned-voids`: the unused import of a pinned test
/// module is removed; the plan states the approval it voids, with the
/// document as its cause, and no postcondition.
#[test]
fn organizing_a_pinned_test_module_voids_its_approval() {
    let (tree, proposal) = proposal(PINNED);
    let staged = staged(&proposal, "tests/main.vib");
    assert!(!staged.contains("@std.env.EnvReadVar"), "{staged}");
    // The header, a blank line before the first import, belongs to no
    // form: it stays first.
    assert!(
        staged.starts_with(
            "// The release program under a test world: every grant the entry takes comes\n\
             // from the `TestWorld` the test receives.\n\nuse @gate.main enduse\n\n\
             use @std.assert enduse\n\n"
        ),
        "{staged}"
    );
    let voids = &proposal.plan.voids;
    assert_eq!(voids.len(), 1, "{voids:?}");
    assert_eq!(voids[0].identity, approval_identity(tree.path()));
    assert_eq!(
        voids[0]
            .causes
            .iter()
            .map(|cause| (cause.kind, cause.subject.as_str()))
            .collect::<Vec<_>>(),
        [(CauseKind::File, "tests/main.vib")]
    );
    assert!(proposal.plan.postconditions.is_empty());
}

/// `ATK-edit-imports-pinned-denied`: the write under the pin of the approval
/// it voids is refused, and nothing is written.
#[test]
fn atk_edit_imports_pinned_denied() {
    let tree = case_tree(PINNED);
    let before = listing(tree.path());
    let pinned = Expectations {
        revision: None,
        approval: Some(approval_identity(tree.path())),
    };
    let outcome = write_with(tree.path(), &case_operations(PINNED), &pinned);
    let Applied::Denied(_, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolActionDenied);
    let after = listing(tree.path())
        .into_iter()
        .filter(|(path, _)| !path.ends_with(".vibra-lock"))
        .collect::<Vec<_>>();
    assert!(after == before, "nothing written");
}

/// `ATK-edit-imports-apply`: the plan is written through the commit, and a
/// following `check` of the tree accepts it.
#[test]
fn atk_edit_imports_apply() {
    for case in [SORTED, REMOVES, ASSERT, PINNED] {
        let tree = case_tree(case);
        let before = listing(tree.path());
        let outcome = write(tree.path(), &case_operations(case));
        let Applied::Applied(written) = &outcome.applied else {
            panic!("{case}: not applied: {:?}", outcome.applied);
        };
        assert!(written.proposal.plan.applied(), "{case}");
        assert!(listing(tree.path()) != before, "{case}: written");
        let capture = capture(tree.path());
        let check = check_snapshot(
            capture.snapshot().expect("a snapshot"),
            None,
            &Expectations::default(),
        );
        assert!(
            check
                .diagnostics()
                .iter()
                .all(|diagnostic| !diagnostic.is_error()),
            "{case}: {:?}",
            check.diagnostics()
        );
        // Written again, the organized block is the empty plan.
        let Planned::Plan(again) =
            plan(&capture, &case_operations(case)).expect("an answer")
        else {
            panic!("{case}: no plan");
        };
        assert!(
            again.plan.edits.is_empty(),
            "{case}: {:?}",
            again.plan.edits
        );
    }
}

/// The import block is the slot `imports` names: an insert whose text holds
/// a `use`, or a change of one of its imports, overlaps it and the plan is
/// invalid; an insert of another form and a change of a body beside it are
/// planned with it, in either order.
#[test]
fn an_insert_of_a_use_or_a_change_of_an_import_overlaps_the_block() {
    let tree = case_tree(SORTED);
    let atom = |text: &str| AtomText::parse(text).expect("an atom");
    let insert_use = Operation::Insert {
        subject: atom("@app.main"),
        text: "use @std.str enduse".to_owned(),
    };
    let replace_use = Operation::Replace {
        subject: atom("@app.main.str"),
        text: "use @std.str enduse".to_owned(),
    };
    for other in [insert_use, replace_use] {
        for list in [
            [imports(MAIN), other.clone()],
            [other.clone(), imports(MAIN)],
        ] {
            let answer = planned_in(&tree, &list);
            let Planned::Invalid(_, refusal) = &answer else {
                panic!("not invalid: {answer:?}");
            };
            assert_eq!(refusal.code(), DiagnosticCode::ToolInvalidPlan);
        }
    }
    let insert = Operation::Insert {
        subject: atom("@app.main"),
        text: "fn two returns r: I32 do return 2i32 endfn".to_owned(),
    };
    let body = Operation::Replace {
        subject: atom("@app.main.origin.do"),
        text: "return model.Cents(1i32)".to_owned(),
    };
    for (other, written) in [(insert, "fn two"), (body, "return model.Cents(1i32)")] {
        let first = planned_in(&tree, &[imports(MAIN), other.clone()]);
        let second = planned_in(&tree, &[other, imports(MAIN)]);
        let (Planned::Plan(first), Planned::Plan(second)) = (&first, &second) else {
            panic!("no plan: {first:?} {second:?}");
        };
        assert_eq!(first.overlay, second.overlay);
        let staged = staged(first, MAIN);
        assert!(staged.starts_with("use @app.model enduse\n\n"), "{staged}");
        assert!(staged.contains(written), "{staged}");
    }
}

/// The imports deriver answers invalid input for another operation.
#[test]
fn the_deriver_refuses_another_operation() {
    let tree = case_tree(SORTED);
    let answer = vibra_workspace::edit::imports::derive(
        &capture(tree.path()),
        &Operation::Format {
            path: MAIN.to_owned(),
        },
    );
    match answer {
        Err(refusal) => {
            assert!(matches!(*refusal, Planned::InvalidInput(_)), "{refusal:?}")
        }
        Ok(changes) => panic!("derived: {changes:?}"),
    }
}
