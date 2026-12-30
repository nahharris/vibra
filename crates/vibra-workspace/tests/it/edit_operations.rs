//! `edit::operations::plan`: the written operations planned against a
//! capture, the report computed on the staged capture (Q1, Q18, Q45, Q49).

use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::plan::{
    AtomText, Change, EditPlan, Operation, PostconditionKind,
};
use vibra_workspace::edit::{Planned, plan};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::support::TempDir;

const PROJECT: &str = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [=]}";

const MATH: &str = "fn double takes {n: I32} returns twice: I32 do\n  return I32.add(n n)\nendfn\n\nfn quad takes {n: I32} returns q: I32 do\n  return double(double(n))\nendfn\n";

const MODEL: &str = "type Shape\n  case circle {radius: I32}\n  case square {side: I32}\nendtype\n\ntype Single\n  case only {value: I32}\nendtype\n\ntype User of {name: Str}\n  fn nameLength takes {user: Self} returns n: I32 do\n    return 0i32\n  endfn\nendtype\n";

const IO: &str = "use @std.fs.DirReadText enduse\n\nuse @std.fs.DirWriteText enduse\n\nproc copy returns r: I32 performs {DirReadText} do\n  return 0i32\nendproc\n";

/// `text` as the formatter prints it: the documents of the tree are
/// canonical, so a plan's edits are those of its slots alone.
fn canonical(text: &str) -> String {
    vibra_fmt::format_document(&vibra_syntax::parse_source(None, text.as_bytes()))
        .expect("a document")
}

fn tree(label: &str) -> TempDir {
    let (math, model) = (canonical(MATH), canonical(MODEL));
    TempDir::project(
        label,
        PROJECT,
        &[("src/app/math.vib", &math), ("src/app/model.vib", &model)],
    )
}

fn atom(text: &str) -> AtomText {
    AtomText::parse(text).expect("an atom")
}

fn replace(subject: &str, text: &str) -> Operation {
    Operation::Replace {
        subject: atom(subject),
        text: text.to_owned(),
    }
}

fn insert(subject: &str, text: &str) -> Operation {
    Operation::Insert {
        subject: atom(subject),
        text: text.to_owned(),
    }
}

fn remove(subject: &str) -> Operation {
    Operation::Remove {
        subject: atom(subject),
    }
}

fn planned(directory: &TempDir, operations: &[Operation]) -> Planned {
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(
        capture.diagnostics().is_empty(),
        "{:?}",
        capture.diagnostics()
    );
    plan(&capture, operations).expect("an answer")
}

fn the_plan(directory: &TempDir, operations: &[Operation]) -> EditPlan {
    match planned(directory, operations) {
        Planned::Plan(proposal) => proposal.plan,
        other => panic!("not a plan: {other:?}"),
    }
}

/// The text of `path` after the plan's edits.
fn after(directory: &TempDir, plan: &EditPlan, path: &str) -> String {
    let mut text = if plan
        .documents
        .iter()
        .any(|document| document.path == path && document.change == Change::Created)
    {
        String::new()
    } else {
        directory.read(path)
    };
    for edit in plan.edits.iter().rev().filter(|edit| edit.path == path) {
        text.replace_range(edit.span.start()..edit.span.end(), &edit.replacement);
    }
    text
}

fn kinds(plan: &EditPlan, kind: PostconditionKind) -> usize {
    plan.postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == kind)
        .count()
}

/// `V2-TOOL-edit-replace-body` and
/// `V2-TOOL-edit-replace-body-postconditions-witness-only`.
#[test]
fn a_body_replaced_changes_witnesses_only() {
    let directory = tree("ops-body");
    let plan = the_plan(
        &directory,
        &[replace("@app.math.double.do", "return I32.mul(n 2i32)")],
    );
    assert_eq!(plan.edits.len(), 1, "{plan:?}");
    assert!(
        plan.resulting_diagnostics.is_empty(),
        "{:?}",
        plan.resulting_diagnostics
    );
    assert!(!plan.applied());
    assert!(
        after(&directory, &plan, "src/app/math.vib").contains("return I32.mul(n 2i32)")
    );
    assert!(
        kinds(&plan, PostconditionKind::Witness) >= 1,
        "{:?}",
        plan.postconditions
    );
    assert_eq!(
        kinds(&plan, PostconditionKind::Claim),
        0,
        "{:?}",
        plan.postconditions
    );
    for kind in [
        PostconditionKind::Nominal,
        PostconditionKind::Ceiling,
        PostconditionKind::Effects,
    ] {
        assert_eq!(kinds(&plan, kind), 0, "{kind:?}: {:?}", plan.postconditions);
    }
    // `double`'s `uses` names the `I32.mul` token's new target; `quad`'s
    // witness changes with `double`'s, its uses unchanged.
    let witnesses = plan
        .postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == PostconditionKind::Witness)
        .collect::<Vec<_>>();
    assert_eq!(witnesses.len(), 2, "{witnesses:?}");
    assert_eq!(
        witnesses
            .iter()
            .filter(|witness| !witness.uses.is_empty())
            .count(),
        1,
        "{witnesses:?}"
    );
    assert!(plan.complete);
}

/// `V2-TOOL-edit-replace-returns`: a signature change is a claim change.
#[test]
fn a_returns_replaced_changes_the_claim() {
    let directory = tree("ops-returns");
    let plan = the_plan(
        &directory,
        &[replace("@app.math.double.returns", "twice: I64")],
    );
    assert!(
        after(&directory, &plan, "src/app/math.vib").contains("returns twice: I64\n")
    );
    assert!(
        kinds(&plan, PostconditionKind::Claim) >= 1,
        "{:?}",
        plan.postconditions
    );
    assert!(
        !plan.resulting_diagnostics.is_empty(),
        "the caller `quad` mismatches"
    );
}

/// `V2-TOOL-edit-replace-requires-adds-section`: an absent section is
/// written in canonical order.
#[test]
fn an_absent_section_is_written_in_canonical_order() {
    let directory = tree("ops-requires");
    let plan = the_plan(
        &directory,
        &[replace(
            "@app.math.double.requires",
            "Ordered.greater(n 0i32) else n",
        )],
    );
    let text = after(&directory, &plan, "src/app/math.vib");
    let requires = text.find("requires").expect("written");
    assert!(text.find("returns twice").unwrap() < requires, "{text}");
    assert!(requires < text.find("return I32.add").unwrap(), "{text}");
    assert!(text.contains("else n"), "{text}");
}

/// `V2-TOOL-edit-remove-returns-invalid`: a required section removed.
#[test]
fn a_required_section_removed_is_invalid_input() {
    let directory = tree("ops-remove-returns");
    let answer = planned(&directory, &[remove("@app.math.double.returns")]);
    assert!(matches!(answer, Planned::InvalidInput(_)), "{answer:?}");
}

/// `V2-TOOL-edit-replace-text-closes-early-syntax`: a syntax rejection,
/// located in the operation's text.
#[test]
fn a_text_that_closes_early_is_a_syntax_rejection() {
    let directory = tree("ops-closes-early");
    let text = "return 1i32 endfn fn evil returns n: I32 do return 2i32";
    let answer = planned(&directory, &[replace("@app.math.double.do", text)]);
    let Planned::Syntax(diagnostics, texts) = answer else {
        panic!("{answer:?}");
    };
    let at = text.find("endfn").unwrap();
    assert_eq!(
        texts.get("<operations>[0].text").map(String::as_str),
        Some(text)
    );
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(diagnostics[0].code(), DiagnosticCode::SyntaxInvalidForm);
    assert_eq!(diagnostics[0].source_id(), Some("<operations>[0].text"));
    assert_eq!(diagnostics[0].primary_span().start(), at);
}

/// `V2-TOOL-edit-insert-declaration` and `V2-TOOL-edit-insert-use-sorted`.
#[test]
fn inserted_items_go_to_their_place() {
    let directory = tree("ops-insert");
    let plan = the_plan(
        &directory,
        &[insert(
            "@app.math",
            "fn triple takes {n: I32} returns t: I32 do return I32.mul(n 3i32) endfn",
        )],
    );
    let text = after(&directory, &plan, "src/app/math.vib");
    assert!(
        text.find("fn quad").unwrap() < text.find("fn triple").unwrap(),
        "{text}"
    );
    let nominal = plan
        .postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == PostconditionKind::Nominal)
        .collect::<Vec<_>>();
    assert_eq!(nominal.len(), 1, "{:?}", plan.postconditions);
    assert!(nominal[0].before.is_none() && nominal[0].after.is_some());

    let directory = TempDir::project(
        "ops-insert-use",
        PROJECT,
        &[(
            "src/app/math.vib",
            "// imports\nuse @std.text enduse\n\nfn f returns r: I32 do return 1i32 endfn\n",
        )],
    );
    let plan = the_plan(&directory, &[insert("@app.math", "use @std.assert enduse")]);
    let text = after(&directory, &plan, "src/app/math.vib");
    let (new, comment, old) = (
        text.find("use @std.assert").unwrap(),
        text.find("// imports").unwrap(),
        text.find("use @std.text").unwrap(),
    );
    assert!(new < comment && comment < old, "{text}");
}

/// `V2-TOOL-edit-replace-body-line-comment-shape`.
#[test]
fn a_body_ending_in_a_line_comment_keeps_its_closer() {
    let directory = tree("ops-line-comment");
    let plan = the_plan(
        &directory,
        &[replace("@app.math.double.do", "return n // done")],
    );
    let text = after(&directory, &plan, "src/app/math.vib");
    assert!(text.contains("// done\nendfn"), "{text}");
}

/// `V2-TOOL-edit-plan-nesting-invalid`: two operations on nesting slots are
/// `@tool.invalidPlan`, and the plan is returned.
#[test]
fn nesting_slots_are_an_invalid_plan() {
    let directory = tree("ops-nesting");
    let answer = planned(
        &directory,
        &[
            replace(
                "@app.math.double",
                "fn double takes {n: I32} returns twice: I32 do return n endfn",
            ),
            replace("@app.math.double.do", "return n"),
        ],
    );
    let Planned::Invalid(proposal, refusal) = answer else {
        panic!("{answer:?}");
    };
    assert_eq!(refusal.code(), DiagnosticCode::ToolInvalidPlan);
    assert_eq!(proposal.plan.operations.len(), 2);
}

/// `V2-TOOL-edit-plan-two-inserts-ordered`: two inserts into one container
/// keep their list order.
#[test]
fn two_inserts_keep_their_order() {
    let directory = tree("ops-two-inserts");
    let plan = the_plan(
        &directory,
        &[
            insert("@app.math", "fn b returns r: I32 do return 2i32 endfn"),
            insert("@app.math", "fn a returns r: I32 do return 1i32 endfn"),
        ],
    );
    let text = after(&directory, &plan, "src/app/math.vib");
    assert!(
        text.find("fn b\n").unwrap() < text.find("fn a\n").unwrap(),
        "{text}"
    );
}

/// `V2-TOOL-edit-insert-module-document-created` and
/// `V2-TOOL-edit-insert-module-nested-directory`.
#[test]
fn an_insert_into_a_missing_module_creates_it() {
    let directory = tree("ops-created");
    for (subject, path) in [
        ("@app.util", "src/app/util.vib"),
        ("@app.deep.util", "src/app/deep/util.vib"),
    ] {
        let plan = the_plan(
            &directory,
            &[insert(
                subject,
                "fn helper returns r: I32 do return 1i32 endfn",
            )],
        );
        assert_eq!(plan.documents.len(), 1, "{plan:?}");
        assert_eq!(plan.documents[0].path, path);
        assert_eq!(plan.documents[0].change, Change::Created);
        assert!(plan.documents[0].revision.is_none());
        assert_eq!(plan.edits.len(), 1);
        assert_eq!(plan.edits[0].syntax_identity.node_id, format!("{path}#0-0"));
        assert!(
            kinds(&plan, PostconditionKind::Nominal) >= 1,
            "{:?}",
            plan.postconditions
        );
        assert!(
            !directory.join(path).exists(),
            "the preview creates nothing"
        );
    }
    assert!(!directory.join("src/app/deep").exists());
}

/// `V2-TOOL-edit-insert-module-unknown-unit`.
#[test]
fn an_unknown_unit_selects_nothing() {
    let directory = tree("ops-unknown-unit");
    let answer = planned(
        &directory,
        &[insert(
            "@nope.util",
            "fn f returns r: I32 do return 1i32 endfn",
        )],
    );
    assert!(matches!(answer, Planned::InvalidInput(_)), "{answer:?}");
}

/// `V2-TOOL-edit-remove-only-case-syntax`: a composed document the reader
/// rejects is a syntax rejection of the plan.
#[test]
fn removing_the_only_case_is_a_syntax_rejection() {
    let directory = tree("ops-only-case");
    let answer = planned(&directory, &[remove("@app.model.Single.only")]);
    let Planned::Syntax(diagnostics, texts) = answer else {
        panic!("{answer:?}");
    };
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.code()
            == DiagnosticCode::SyntaxInvalidForm
            && diagnostic.source_id() == Some("src/app/model.vib")),
        "{diagnostics:?}"
    );
    let composed = texts.get("src/app/model.vib").expect("the composed text");
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.primary_span().end() <= composed.len()),
        "{composed}"
    );
}

/// `V2-TOOL-edit-replace-equal-text-empty`: a slot replaced by an equal
/// text changes nothing.
#[test]
fn an_equal_text_changes_nothing() {
    let directory = tree("ops-equal");
    let plan = the_plan(
        &directory,
        &[replace("@app.math.double.do", "return I32.add(n n)")],
    );
    assert!(plan.edits.is_empty(), "{plan:?}");
    assert!(plan.documents.is_empty());
    assert!(plan.postconditions.is_empty(), "{:?}", plan.postconditions);
    // Every document of a plan with none is written: it is applied.
    assert!(plan.applied());
}

/// `V2-TOOL-edit-replace-performs-postcondition-ceiling`.
#[test]
fn a_widened_ceiling_is_a_ceiling_change() {
    let directory = TempDir::project(
        "ops-ceiling",
        PROJECT,
        &[("src/app/io.vib", &canonical(IO))],
    );
    let plan = the_plan(
        &directory,
        &[replace(
            "@app.io.copy.performs",
            "{DirReadText DirWriteText}",
        )],
    );
    let ceiling = plan
        .postconditions
        .iter()
        .find(|postcondition| postcondition.kind == PostconditionKind::Ceiling)
        .unwrap_or_else(|| panic!("{:?}", plan.postconditions));
    // A row's canonical text is its resolved roots, as `@admission` writes
    // them, not the module's spelling.
    assert_eq!(ceiling.before.as_deref(), Some("{@std.fs.DirReadText}"));
    assert_eq!(
        ceiling.after.as_deref(),
        Some("{@std.fs.DirReadText @std.fs.DirWriteText}")
    );
    // Q49: the performed row is unchanged, so no `@effects`; the claim
    // holds the written row.
    assert_eq!(kinds(&plan, PostconditionKind::Effects), 0, "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Claim), 1, "{plan:?}");
}

/// A module that can spell `@std.fs.DirReadText` two ways: by its own
/// import and through its module's.
const RESPELL: &str = "use @std.fs enduse\n\nuse @std.fs.DirReadText enduse\n\nproc copy returns r: I32 performs {DirReadText} do\n  return 0i32\nendproc\n";

/// `V2-TOOL-edit-replace-performs-respelled-no-ceiling`: a ceiling respelled
/// through another import that binds the same roots changes no ceiling.
#[test]
fn a_respelled_ceiling_is_no_ceiling_change() {
    let directory = TempDir::project(
        "ops-respelled",
        PROJECT,
        &[("src/app/io.vib", &canonical(RESPELL))],
    );
    let plan = the_plan(
        &directory,
        &[replace("@app.io.copy.performs", "{fs.DirReadText}")],
    );
    assert_eq!(plan.edits.len(), 1, "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Ceiling), 0, "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Effects), 0, "{plan:?}");
}

/// A module of two procedures under a ceiling that admits a write; the
/// second performs only a read.
const FILES: &str = "use @std.fs.DirReadText enduse\n\nuse @std.fs.DirWriteText enduse\n\nuse @std.fs.FsError enduse\n\nuse @std.fs.RelativePath enduse\n\nproc copyNote takes {reader: DirReadText writer: DirWriteText path: RelativePath} returns outcome: Result(Str FsError) performs {DirReadText DirWriteText} do\n  return await DirReadText.read(reader path)\nendproc\n";

/// `V2-TOOL-edit-replace-body-postcondition-effects`: a body that performs
/// more changes `@effects` and the witness, and no `@ceiling` or `@claim`
/// (Q49).
#[test]
fn a_body_that_performs_more_is_an_effects_change() {
    let directory = TempDir::project(
        "ops-effects",
        PROJECT,
        &[("src/app/files.vib", &canonical(FILES))],
    );
    let plan = the_plan(
        &directory,
        &[replace(
            "@app.files.copyNote.do",
            "let text be try await DirReadText.read(reader path) endlet \
             let written be try await DirWriteText.write(writer path text) endlet \
             return await DirReadText.read(reader path)",
        )],
    );
    assert_eq!(kinds(&plan, PostconditionKind::Effects), 1, "{plan:?}");
    let effects = plan
        .postconditions
        .iter()
        .find(|postcondition| postcondition.kind == PostconditionKind::Effects)
        .unwrap_or_else(|| panic!("{:?}", plan.postconditions));
    assert_eq!(effects.before.as_deref(), Some("{@std.fs.DirReadText}"));
    assert_eq!(
        effects.after.as_deref(),
        Some("{@std.fs.DirReadText @std.fs.DirWriteText}")
    );
    assert_eq!(kinds(&plan, PostconditionKind::Witness), 1, "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Ceiling), 0, "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Claim), 0, "{plan:?}");
}

/// `V2-TOOL-edit-replace-use-swap-reports-uses`: two imports of functions of
/// one signature swap their local names; the caller's text and claim are
/// unchanged, and its witness names the two uses whose target changed, in
/// an unchanged document (Q49, Q57).
#[test]
fn swapped_imports_change_the_uses() {
    let directory = TempDir::project(
        "ops-swap",
        PROJECT,
        &[
            (
                "src/app/one.vib",
                "fn first returns r: I32 visibility @public do\n  return 1i32\nendfn\n",
            ),
            (
                "src/app/two.vib",
                "fn second returns r: I32 visibility @public do\n  return 2i32\nendfn\n",
            ),
            (
                "src/app/user.vib",
                "use @app.one.first as a enduse\n\nuse @app.two.second as b enduse\n\n\
                 fn sum returns r: I32 do\n  return I32.sub(a() b())\nendfn\n",
            ),
        ],
    );
    let plan = the_plan(
        &directory,
        &[
            replace("@app.user.a", "use @app.one.first as b enduse"),
            replace("@app.user.b", "use @app.two.second as a enduse"),
        ],
    );
    assert!(plan.resulting_diagnostics.is_empty(), "{plan:?}");
    assert_eq!(kinds(&plan, PostconditionKind::Claim), 0, "{plan:?}");
    // `sum` is the one declaration whose facts change.
    let [witness] = plan.postconditions.as_slice() else {
        panic!("{:?}", plan.postconditions);
    };
    assert_eq!(witness.kind, PostconditionKind::Witness);
    assert_eq!(witness.uses.len(), 2, "{witness:?}");
    assert_eq!(witness.uses[0].before, witness.uses[1].after);
    assert_eq!(witness.uses[0].after, witness.uses[1].before);
}

/// `V2-TOOL-edit-route-back`: a capture that failed at the root's project
/// file admits the project file alone, and the plan says what it can.
#[test]
fn the_route_back_replaces_the_project_file() {
    let directory = TempDir::project(
        "ops-route-back",
        "{format = @project.v2",
        &[("src/app/math.vib", MATH)],
    );
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_none());
    let answer =
        plan(&capture, &[replace("@\"project.vibon\"", PROJECT)]).expect("an answer");
    let Planned::Plan(proposal) = answer else {
        panic!("{answer:?}");
    };
    let plan = proposal.plan;
    assert_eq!(plan.workspace_revision, None);
    assert!(!plan.complete);
    assert!(plan.postconditions.is_empty() && plan.voids.is_empty());
    assert_eq!(plan.documents.len(), 1);
    assert_eq!(plan.documents[0].path, "project.vibon");
    assert!(plan.documents[0].revision.is_some());
    assert!(matches!(
        vibra_workspace::edit::plan(&capture, &[remove("@app.math.double")]),
        Some(Planned::InvalidInput(_))
    ));
}

/// The claim and witness of every declaration of the local units of the
/// capture of `directory`, by identity.
fn identities_of(
    directory: &TempDir,
) -> std::collections::BTreeMap<String, (String, String)> {
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = vibra_workspace::check_snapshot(
        snapshot,
        None,
        &vibra_workspace::Expectations::default(),
    );
    let input = vibra_workspace::resolve_input(snapshot).expect("resolved");
    let resolution = vibra_resolve::resolve(&input);
    let identities = vibra_workspace::identity::identities(
        snapshot,
        &input,
        &resolution,
        check.check(),
        check.entries(),
        check.covered(),
    )
    .expect("identities");
    identities
        .declarations
        .into_iter()
        .filter_map(|(identity, found)| {
            Some((identity, (found.claim.ok()?, found.witness.ok()?)))
        })
        .collect()
}

/// `ATK-edit-report-recomputed`: the plan's edits applied by hand to a copy,
/// captured, give exactly the identities the postconditions state after,
/// and every declaration the postconditions do not name keeps its
/// identities.
#[test]
fn atk_edit_report_recomputed() {
    let directory = tree("ops-recomputed");
    let plan = the_plan(
        &directory,
        &[
            replace("@app.math.double.do", "return I32.mul(n 2i32)"),
            insert(
                "@app.math",
                "fn triple takes {n: I32} returns t: I32 do return I32.mul(n 3i32) endfn",
            ),
        ],
    );
    let copy = TempDir::project(
        "ops-recomputed-copy",
        PROJECT,
        &[
            (
                "src/app/math.vib",
                &after(&directory, &plan, "src/app/math.vib"),
            ),
            ("src/app/model.vib", &directory.read("src/app/model.vib")),
        ],
    );
    let before = identities_of(&directory);
    let now = identities_of(&copy);
    let named = plan
        .postconditions
        .iter()
        .map(|postcondition| postcondition.declaration.clone())
        .collect::<std::collections::BTreeSet<_>>();
    for postcondition in &plan.postconditions {
        let identity = &postcondition.declaration;
        let expected = match postcondition.kind {
            PostconditionKind::Nominal => {
                postcondition.after.as_ref().map(|_| identity.clone())
            }
            PostconditionKind::Claim => {
                now.get(identity).map(|(claim, _)| claim.clone())
            }
            PostconditionKind::Witness => {
                now.get(identity).map(|(_, witness)| witness.clone())
            }
            _ => continue,
        };
        assert_eq!(postcondition.after, expected, "{postcondition:?}");
        if postcondition.kind == PostconditionKind::Nominal {
            assert!(now.contains_key(identity) && !before.contains_key(identity));
        }
    }
    for (identity, found) in &now {
        if !named.contains(identity) {
            assert_eq!(
                before.get(identity),
                Some(found),
                "{identity} changed unreported"
            );
        }
    }
    assert!(
        named.len() >= 3,
        "double, quad, triple: {:?}",
        plan.postconditions
    );
}

/// A copy of the corpus's gate tree, a binary target under a current
/// approval, walked iteratively.
fn gate(label: &str) -> TempDir {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/GRANT/V2-GRANT-approval-body-edit-current/tree");
    let directory = TempDir::new(label);
    let mut pending = vec![std::path::PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in std::fs::read_dir(source.join(&relative)).expect("a directory") {
            let entry = entry.expect("an entry");
            let name = relative.join(entry.file_name());
            if entry.file_type().expect("a type").is_dir() {
                pending.push(name);
            } else {
                let text = std::fs::read_to_string(entry.path()).expect("a text");
                directory.write(&name.to_string_lossy().replace('\\', "/"), &text);
            }
        }
    }
    directory
}

/// `V2-TOOL-edit-project-effects-remove`: the admission ceiling and the
/// recipes are written in the project file, so a removed `effects` entry is
/// one `@admission` and no `@recipe`, although the entry no longer checks
/// (Q44, Q49).
#[test]
fn a_removed_admission_entry_changes_no_recipe() {
    let directory = gate("ops-admission");
    let plan = the_plan(
        &directory,
        &[remove("@\"project.vibon\".targets.(@gate).effects.(5)")],
    );
    let admission = plan
        .postconditions
        .iter()
        .find(|postcondition| postcondition.kind == PostconditionKind::Admission)
        .unwrap_or_else(|| panic!("{:?}", plan.postconditions));
    assert!(
        admission
            .before
            .as_deref()
            .is_some_and(|row| row.contains("@std.io.StdoutText"))
    );
    assert!(
        admission
            .after
            .as_deref()
            .is_some_and(|row| !row.contains("@std.io.StdoutText"))
    );
    assert_eq!(kinds(&plan, PostconditionKind::Recipe), 0, "{plan:?}");
    assert!(
        plan.resulting_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code() == DiagnosticCode::EffectOutsideCeiling),
        "{:?}",
        plan.resulting_diagnostics
    );
}

/// `V2-TOOL-edit-project-dependency-insert-captured`: an entry inserted
/// into the empty dict `dependencies: [:]` takes the place of its `:`; the
/// staged capture holds the dependency, so a body importing it has no
/// resulting error.
#[test]
fn a_dependency_inserted_into_an_empty_dict_is_captured() {
    let directory = TempDir::project(
        "ops-dependency",
        PROJECT,
        &[
            ("src/app/math.vib", &canonical(MATH)),
            (
                "money/project.vibon",
                "{format = @project.v2 package = {name = \"money\" version = \"0.1.0\"} targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}",
            ),
            (
                "money/src/money/cents.vib",
                "fn cents returns r: I32 visibility @public do\n  return 100i32\nendfn\n",
            ),
        ],
    );
    let plan = the_plan(
        &directory,
        &[
            insert(
                "@\"project.vibon\".dependencies",
                "\"money\" = {kind = @path path = \"money\"}",
            ),
            insert("@app.math", "use @money.cents enduse"),
            replace("@app.math.quad.do", "return cents.cents()"),
        ],
    );
    assert!(
        plan.resulting_diagnostics.is_empty(),
        "{:?}",
        plan.resulting_diagnostics
    );
    let project = after(&directory, &plan, "project.vibon");
    assert!(
        project
            .contains("dependencies = [\"money\" = {kind = @path path = \"money\"}]"),
        "{project}"
    );
}

/// `V2-TOOL-edit-project-root-added-captured`: a root the plan adds brings
/// its modules into the staged capture; the plan carries the staged text of
/// each document its resulting diagnostics name, a module no capture before
/// held included.
#[test]
fn a_new_root_carries_its_module_text() {
    let main = "proc main returns code: U8 do\n  return 0u8\nendproc\n";
    let directory = TempDir::project(
        "ops-root",
        PROJECT,
        &[
            ("src/app/math.vib", &canonical(MATH)),
            ("src/tool/main.vib", main),
        ],
    );
    let answer = planned(
        &directory,
        &[insert(
            "@\"project.vibon\".targets",
            "{name = @tool kind = @bin root = \"src/tool\" entry = @tool.main.main effects = [] grants = [=]}",
        )],
    );
    let Planned::Plan(proposal) = answer else {
        panic!("{answer:?}");
    };
    assert!(
        proposal
            .plan
            .resulting_diagnostics
            .iter()
            .any(|diagnostic| {
                diagnostic.related().iter().any(|related| {
                    related.source_id.as_deref() == Some("src/tool/main.vib")
                })
            }),
        "{:?}",
        proposal.plan.resulting_diagnostics
    );
    assert_eq!(
        proposal.texts.get("src/tool/main.vib").map(String::as_str),
        Some(main)
    );
    assert!(proposal.texts.contains_key("project.vibon"));
}

/// The lines of the sources of composition: the slot parser and composer,
/// the staged tree, and the planner.
fn composition_sources() -> Vec<(String, Vec<String>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    [
        (
            "vibra-syntax/src/slot.rs",
            root.join("../vibra-syntax/src/slot.rs"),
        ),
        (
            "vibra-workspace/src/edit/staged.rs",
            root.join("src/edit/staged.rs"),
        ),
        (
            "vibra-workspace/src/edit/operations.rs",
            root.join("src/edit/operations.rs"),
        ),
    ]
    .into_iter()
    .map(|(name, path)| {
        let text = std::fs::read_to_string(&path).expect("a source");
        (name.to_owned(), text.lines().map(str::to_owned).collect())
    })
    .collect()
}

/// Every splice site of `sources`: a byte-range replacement or an insertion
/// into a string, a `push_str` that writes no leaf of a built tree, or text
/// bytes appended outside `parse`, which builds a fragment's host.
fn splices(sources: &[(String, Vec<String>)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, lines) in sources {
        let mut function = String::new();
        for (number, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let declared = ["pub fn ", "pub(crate) fn ", "fn "]
                .iter()
                .find_map(|opener| trimmed.strip_prefix(opener));
            if let Some(rest) = declared {
                function = rest.split(['(', '<']).next().unwrap_or_default().to_owned();
            }
            let at = format!("{path}:{}", number + 1);
            for token in [
                "replace_range(",
                ".splice(",
                "insert_str(",
                ".replace(",
                ".replacen(",
            ] {
                if line.contains(token) {
                    found.push(format!("{at} calls `{token}`"));
                }
            }
            if line.contains("push_str(")
                && !lines
                    .iter()
                    .skip(number + 1)
                    .take(3)
                    .any(|next| next.contains("CstNode::leaf("))
            {
                found.push(format!("{at} writes text that is no leaf of a tree"));
            }
            if line.contains("extend_from_slice(")
                && line.contains("as_bytes()")
                && function != "parse"
            {
                found.push(format!("{at} appends text outside `parse`"));
            }
        }
    }
    found
}

/// `ATK-edit-compose-no-splice` (Q1: "No text is spliced into text"): the
/// composed document's text is the texts of its leaves; no source of
/// composition replaces a byte range of a document or writes text that is
/// no leaf of the tree it builds.
#[test]
fn atk_edit_compose_no_splice() {
    let sources = composition_sources();
    let found = splices(&sources);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The scan reports a hook that splices the fragment's text into the
/// document's text.
#[test]
fn a_splice_is_reported() {
    let mut sources = composition_sources();
    sources.push((
        "vibra-workspace/src/edit/splice.rs".to_owned(),
        vec![
            "fn spliced(text: &mut String, span: Range<usize>, fragment: &str) {"
                .to_owned(),
            "    text.replace_range(span, fragment);".to_owned(),
            "    text.push_str(fragment);".to_owned(),
            "    bytes.extend_from_slice(fragment.as_bytes());".to_owned(),
            "}".to_owned(),
        ],
    ));
    let found = splices(&sources);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].contains("splice.rs:2 calls `replace_range(`"));
    assert!(found[1].contains("splice.rs:3 writes text"));
    assert!(found[2].contains("splice.rs:4 appends text outside `parse`"));
}

/// A model module whose `Shape` writes its cases, then `visibility`, as the
/// formatter orders them, and whose `Reading` writes `of`.
const SWITCH: &str = "type Shape\n  case circle {radius: I32}\n  case square {side: I32}\n  visibility @public\nendtype\n\ntype Reading of I32\n  visibility @public\nendtype\n";

/// The same `Shape` with its `visibility` written before its cases.
const SWITCH_VISIBILITY_FIRST: &str = "type Shape\n  visibility @public\n  case circle {radius: I32}\n  case square {side: I32}\nendtype\n\ntype Reading of I32\n  visibility @public\nendtype\n";

fn switch_tree(label: &str, model: &str) -> TempDir {
    TempDir::project(label, PROJECT, &[("src/app/model.vib", model)])
}

/// The `@nominal` postconditions of `plan`, each `(before, after)` present.
fn nominal(plan: &EditPlan) -> Vec<(bool, bool)> {
    plan.postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == PostconditionKind::Nominal)
        .map(|postcondition| {
            (
                postcondition.before.is_some(),
                postcondition.after.is_some(),
            )
        })
        .collect()
}

/// Whether `plan` holds one `@claim`, the switched type's: no other
/// declaration of the tree changes its claim, and no case added or removed
/// holds it.
fn claims_once(plan: &EditPlan) -> bool {
    let of_kind = |kind: PostconditionKind| {
        plan.postconditions
            .iter()
            .filter(move |postcondition| postcondition.kind == kind)
            .map(|postcondition| postcondition.declaration.as_str())
    };
    let claimed = of_kind(PostconditionKind::Claim).collect::<Vec<_>>();
    claimed.len() == 1
        && of_kind(PostconditionKind::Nominal)
            .all(|declaration| !claimed.contains(&declaration))
}

/// `V2-TOOL-edit-plan-representation-switch` (Q1: "a representation switch
/// is the plan that removes every case and replaces `.of`, valid as a
/// unit"), on a canonical tree and on one that writes `visibility` first:
/// one plan, `@claim` for `Shape`, `@nominal` for each case removed.
#[test]
fn a_representation_switch_is_one_plan() {
    let canonical_model = canonical(SWITCH);
    assert_eq!(canonical_model, SWITCH, "the canonical layout");
    for (label, model) in [
        ("ops-switch", SWITCH),
        ("ops-switch-first", SWITCH_VISIBILITY_FIRST),
    ] {
        let directory = switch_tree(label, model);
        let plan = the_plan(
            &directory,
            &[
                remove("@app.model.Shape.circle"),
                remove("@app.model.Shape.square"),
                replace("@app.model.Shape.of", "F64"),
            ],
        );
        let text = after(&directory, &plan, "src/app/model.vib");
        assert!(text.contains("type Shape of F64\n"), "{label}: {text}");
        assert!(!text.contains("case "), "{label}: {text}");
        assert!(
            plan.resulting_diagnostics.is_empty(),
            "{label}: {:?}",
            plan.resulting_diagnostics
        );
        assert!(claims_once(&plan), "{label}: {:?}", plan.postconditions);
        assert_eq!(
            nominal(&plan),
            [(true, false), (true, false)],
            "{label}: {:?}",
            plan.postconditions
        );
    }
}

/// `V2-TOOL-edit-plan-representation-switch-to-cases`: the opposite switch,
/// `.of` removed and cases inserted, is one plan too, with `@claim` for
/// `Reading` and `@nominal` for each case it adds.
#[test]
fn the_opposite_switch_is_one_plan() {
    let directory = switch_tree("ops-switch-cases", SWITCH);
    let plan = the_plan(
        &directory,
        &[
            remove("@app.model.Reading.of"),
            insert(
                "@app.model.Reading",
                "case celsius {value: I32}\ncase kelvin {value: I32}",
            ),
        ],
    );
    let text = after(&directory, &plan, "src/app/model.vib");
    assert!(!text.contains("of I32"), "{text}");
    assert!(text.contains("case celsius {value: I32}"), "{text}");
    assert!(
        plan.resulting_diagnostics.is_empty(),
        "{:?}",
        plan.resulting_diagnostics
    );
    assert!(claims_once(&plan), "{:?}", plan.postconditions);
    assert_eq!(
        nominal(&plan),
        [(false, true), (false, true)],
        "{:?}",
        plan.postconditions
    );
}

/// `V2-TOOL-edit-replace-of-beside-cases-syntax` and
/// `V2-TOOL-edit-plan-remove-every-case-syntax`: each half of a switch
/// alone composes a `type` with neither or both alternatives of the
/// grammar, a syntax rejection of the plan over the composed document, in
/// either direction.
#[test]
fn each_half_of_a_switch_alone_is_a_syntax_rejection() {
    let halves: [(&str, &[Operation]); 4] = [
        ("of", &[replace("@app.model.Shape.of", "F64")]),
        (
            "cases",
            &[
                remove("@app.model.Shape.circle"),
                remove("@app.model.Shape.square"),
            ],
        ),
        ("remove-of", &[remove("@app.model.Reading.of")]),
        (
            "insert-case",
            &[insert("@app.model.Reading", "case celsius {value: I32}")],
        ),
    ];
    for (label, operations) in halves {
        for (layout, model) in
            [("canonical", SWITCH), ("first", SWITCH_VISIBILITY_FIRST)]
        {
            let directory = switch_tree(&format!("ops-half-{label}-{layout}"), model);
            let answer = planned(&directory, operations);
            let Planned::Syntax(diagnostics, texts) = answer else {
                panic!("{label} {layout}: {answer:?}");
            };
            assert!(
                diagnostics.iter().any(|diagnostic| diagnostic.code()
                    == DiagnosticCode::SyntaxInvalidForm
                    && diagnostic.source_id() == Some("src/app/model.vib")),
                "{label} {layout}: {diagnostics:?}"
            );
            assert!(texts.contains_key("src/app/model.vib"), "{label} {layout}");
        }
    }
}

/// The operand each section of a `fn` takes in the rows of step 26 (RE-08):
/// a section the row of `fn` admits and this table lacks fails the row, so a
/// section added to the grammar later is covered.
const FN_OPERANDS: &[(&str, &str)] = &[
    ("given", "{T: Ordered}"),
    ("requires", "Ordered.greater(n 0i32)"),
    ("ensures", "Ordered.greater(twice 0i32)"),
    ("visibility", "@public"),
    ("external", "@host"),
    ("symbol", "\"math.double\""),
    ("native", "\"math.double\""),
    ("doc", "\"\"\"Doubles.\"\"\""),
];

/// The absent sections of `double`, from the row of `fn` of
/// [`ADMISSIBLE_SECTIONS`], each with its operand.
fn absent_sections_of_double() -> Vec<(&'static str, &'static str)> {
    let row = vibra_syntax::source::keyword::ADMISSIBLE_SECTIONS
        .iter()
        .find(|(kind, _)| *kind == "fn")
        .map(|(_, sections)| *sections)
        .expect("the row of `fn`");
    row.iter()
        .map(|section| {
            let operand = FN_OPERANDS
                .iter()
                .find(|(name, _)| name == section)
                .map(|(_, operand)| *operand)
                .unwrap_or_else(|| panic!("no operand for the section `{section}`"));
            (*section, operand)
        })
        .collect()
}

/// `V2-TOOL-fix-edit-absent-sections` (RE-08): two different sections of one
/// declaration are two slots, so a plan of two absent sections of `double`
/// is planned whichever pair and whichever order: never `@tool.invalidPlan`,
/// the same answer in both orders, and, when it is a plan, the one composed
/// text, its sections in canonical order.
#[test]
fn fix_edit_every_pair_of_absent_sections_is_one_plan() {
    let directory = tree("fix-edit-absent-pairs");
    let sections = absent_sections_of_double();
    let order = vibra_syntax::source::keyword::SECTIONS;
    let rank = |section: &str| {
        order
            .iter()
            .position(|known| *known == section)
            .expect("a section keyword")
    };
    for (at, (first, first_text)) in sections.iter().enumerate() {
        for (second, second_text) in sections.iter().skip(at + 1) {
            let one = replace(&format!("@app.math.double.{first}"), first_text);
            let two = replace(&format!("@app.math.double.{second}"), second_text);
            let forward = planned(&directory, &[one.clone(), two.clone()]);
            let backward = planned(&directory, &[two, one]);
            for answer in [&forward, &backward] {
                assert!(
                    !matches!(answer, Planned::Invalid(..)),
                    "{first} and {second}: {answer:?}"
                );
            }
            match (forward, backward) {
                (Planned::Plan(forward), Planned::Plan(backward)) => {
                    let text = after(&directory, &forward.plan, "src/app/math.vib");
                    assert_eq!(
                        text,
                        after(&directory, &backward.plan, "src/app/math.vib"),
                        "{first} and {second}: one result in either order"
                    );
                    let double = text.split("endfn").next().unwrap_or_default();
                    let at_line = |section: &str| {
                        double
                            .find(&format!("\n  {section} "))
                            .unwrap_or_else(|| panic!("{section} is written: {double}"))
                    };
                    let (early, late) = if rank(first) < rank(second) {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    assert!(
                        at_line(early) < at_line(late),
                        "{early} before {late}: {double}"
                    );
                }
                (forward, backward) => {
                    // An `external`, a `symbol`, or a `native` beside a body
                    // is the reader's to reject; every other pair composes.
                    let foreign = ["external", "symbol", "native"];
                    assert!(
                        foreign.contains(first) || foreign.contains(second),
                        "{first} and {second} compose: {forward:?}"
                    );
                    assert_eq!(
                        std::mem::discriminant(&forward),
                        std::mem::discriminant(&backward),
                        "{first} and {second}: {forward:?} {backward:?}"
                    );
                }
            }
        }
    }
}

/// `V2-TOOL-fix-edit-same-absent-section-twice` (RE-08): two operations on
/// one absent section are one slot written twice: `@tool.invalidPlan`.
#[test]
fn fix_edit_one_absent_section_twice_is_an_invalid_plan() {
    let directory = tree("fix-edit-absent-twice");
    let answer = planned(
        &directory,
        &[
            replace("@app.math.double.visibility", "@public"),
            replace("@app.math.double.visibility", "@private"),
        ],
    );
    let Planned::Invalid(_, diagnostic) = answer else {
        panic!("not an invalid plan: {answer:?}");
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolInvalidPlan);
}

/// `V2-TOOL-fix-edit-replace-module-absent-invalid` (RE-12): `replace` at a
/// module that does not exist selects nothing, as `remove` of one does;
/// creation is `insert`'s alone.
#[test]
fn fix_edit_replace_of_an_absent_module_is_invalid_input() {
    let directory = tree("fix-edit-replace-absent");
    for operation in [
        replace(
            "@app.newmod",
            "fn helper returns r: I32 do return 1i32 endfn",
        ),
        remove("@app.newmod"),
    ] {
        let answer = planned(&directory, std::slice::from_ref(&operation));
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{operation:?}: {answer:?}"
        );
    }
}

/// `V2-TOOL-fix-edit-insert-rejected-module-name-invalid` (RE-09): a module
/// name the layout of chapter 04 rejects names no place for a module: a
/// reserved word, and a name that differs only by case from a module of the
/// unit or from a directory of its modules (`@module.caseCollision` "on
/// every host"). Each is invalid input at resolution, before any plan.
#[test]
fn fix_edit_a_name_the_layout_rejects_selects_nothing() {
    let directory = tree("fix-edit-rejected-name");
    directory.write(
        "src/app/deep/util.vib",
        "fn util returns r: I32 do\n  return 1i32\nendfn\n",
    );
    for subject in ["@app.do", "@app.MATH", "@app.Deep.other", "@app.deep.Util"] {
        let answer = planned(
            &directory,
            &[insert(
                subject,
                "fn helper returns r: I32 do return 1i32 endfn",
            )],
        );
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{subject}: {answer:?}"
        );
    }
    let created = the_plan(
        &directory,
        &[insert(
            "@app.deep.other",
            "fn helper returns r: I32 do return 1i32 endfn",
        )],
    );
    assert_eq!(created.documents[0].path, "src/app/deep/other.vib");
}

/// The root project of [`dependency_tree`]: `@app` with the `@path`
/// dependency `money` at `lib/money`.
const WITH_MONEY: &str = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [\"money\" = {kind = @path path = \"lib/money\"}]}";

/// The dependency's project: its library `@money` at `src/money`.
const MONEY: &str = "{format = @project.v2 package = {name = \"money\" version = \"0.1.0\"} targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}";

/// A root with a `@path` dependency whose unit's root exists and holds no
/// module.
fn dependency_tree(label: &str) -> TempDir {
    let directory = TempDir::project(
        label,
        WITH_MONEY,
        &[
            ("src/app/math.vib", &canonical(MATH)),
            ("lib/money/project.vibon", MONEY),
        ],
    );
    std::fs::create_dir_all(directory.join("lib/money/src/money")).expect("root");
    directory
}

/// `V2-TOOL-fix-edit-insert-dependency-unit-empty` (RE-11): the root of a
/// unit of a local package comes from the project file that declares it, so
/// an insert into a dependency's unit that holds no module creates the
/// module under the target's `root`.
#[test]
fn fix_edit_an_empty_dependency_unit_is_a_place() {
    let directory = dependency_tree("fix-edit-empty-unit");
    let plan = the_plan(
        &directory,
        &[insert(
            "@money.cents",
            "fn cents returns r: I32 do return 100i32 endfn",
        )],
    );
    assert_eq!(plan.documents.len(), 1, "{plan:?}");
    assert_eq!(plan.documents[0].path, "lib/money/src/money/cents.vib");
    assert_eq!(plan.documents[0].change, Change::Created);
}

/// RE-11: a unit of `@std` stays invalid input, as a unit of no local
/// package does.
#[test]
fn fix_edit_a_unit_of_std_stays_invalid_input() {
    let directory = dependency_tree("fix-edit-std-unit");
    for subject in ["@std.fresh", "@std.assert", "@nope.fresh"] {
        let answer = planned(
            &directory,
            &[insert(subject, "fn f returns r: I32 do return 1i32 endfn")],
        );
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{subject}: {answer:?}"
        );
    }
}
