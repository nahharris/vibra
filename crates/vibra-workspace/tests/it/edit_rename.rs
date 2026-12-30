//! `edit::rename` (M3 step 30): one renameable identity, every token
//! resolution binds to it changed, planned from the tree and written through
//! the commit (`docs/spec/05-tooling.md`, "Command surface" and
//! "Transactional edit plans"; `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q15, Q19, Q42, Q45, Q49).
//!
//! The trees are those of the conformance cases `V2-TOOL-edit-rename-*` and
//! `V2-TOOL-edit-plan-rename-*`; each case states its verdict, and these
//! tests state its payload.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use vibra_diagnostics::{DiagnosticCode, Level};
use vibra_workspace::approval::CauseKind;
use vibra_workspace::edit::apply::Applied;
use vibra_workspace::edit::coordination::hook::{self, Point};
use vibra_workspace::edit::operations::decode_operations_operand;
use vibra_workspace::edit::plan::{Change, Operation, PostconditionKind};
use vibra_workspace::edit::rename::hook::bypass_collisions;
use vibra_workspace::edit::{Planned, Proposal, plan};
use vibra_workspace::slot::{SlotKind, parse_subject, resolve};
use vibra_workspace::{Discovery, WorkspaceCapture, resolve_input};

use crate::edit_apply::{case_operations, case_tree, listing, revision_now, write};
use crate::support::TempDir;

const FN: &str = "V2-TOOL-edit-rename-fn";
const NOMINAL: &str = "V2-TOOL-edit-rename-postconditions-nominal";
const MEMBERS: &str = "V2-TOOL-edit-rename-type-members";
const CLAIMS: &str = "V2-TOOL-edit-rename-claim-of-callers";
const CASE: &str = "V2-TOOL-edit-rename-case";
const BINDINGS: &str = "V2-TOOL-edit-rename-bindings-preserved";
const COLLISION: &str = "V2-TOOL-edit-rename-collision";
const SHADOWING: &str = "V2-TOOL-edit-rename-shadowing";
const KEYWORD: &str = "V2-TOOL-edit-rename-keyword";
const PRELUDE: &str = "V2-TOOL-edit-rename-prelude";
const RECOVERED: &str = "V2-TOOL-edit-rename-recovered";
const PRIVATE: &str = "V2-TOOL-edit-rename-private-access";
const CASING: &str = "V2-TOOL-edit-rename-casing";
const SEVERAL: &str = "V2-TOOL-edit-rename-several-documents";
const VOIDS: &str = "V2-TOOL-edit-rename-into-tests-voids";
const AND_REPLACE: &str = "V2-TOOL-edit-plan-rename-and-replace";
const OVERLAP: &str = "V2-TOOL-edit-plan-rename-and-replace-overlap";
const STD: &str = "V2-TOOL-edit-rename-std-invalid";
const MODULE: &str = "V2-TOOL-edit-rename-module-invalid";

fn capture(tree: &Path) -> WorkspaceCapture {
    WorkspaceCapture::capture(tree, Discovery::Exact)
}

/// The answer of `operations` against `tree`.
fn planned_in(tree: &Path, operations: &[Operation]) -> Planned {
    plan(&capture(tree), operations).expect("an answer")
}

/// The plan of `case`'s operations against its tree.
fn proposal(case: &str) -> (TempDir, Proposal) {
    let tree = case_tree(case);
    match planned_in(tree.path(), &case_operations(case)) {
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

/// One declaration as resolution records it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Declared {
    identity: String,
    source_id: String,
    owner: String,
    name: String,
}

/// The declarations of the local package of `tree`, and the target of each
/// reference by module, in written order.
fn resolved(tree: &Path) -> (Vec<Declared>, BTreeMap<String, Vec<String>>) {
    let capture = capture(tree);
    let input = resolve_input(capture.snapshot().expect("a snapshot")).expect("input");
    let resolution = vibra_resolve::resolve(&input);
    let declarations = resolution
        .declarations()
        .iter()
        .map(|declaration| Declared {
            identity: declaration.identity().as_str().to_owned(),
            source_id: declaration.source_id().to_owned(),
            owner: declaration.anchor().owner().to_owned(),
            name: declaration.anchor().name().to_owned(),
        })
        .collect();
    let mut references: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
    for reference in resolution.references() {
        references
            .entry(reference.source_id().to_owned())
            .or_default()
            .push((reference.span().start(), reference.to().as_str().to_owned()));
    }
    let references = references
        .into_iter()
        .map(|(module, mut found)| {
            found.sort();
            (module, found.into_iter().map(|(_, to)| to).collect())
        })
        .collect();
    (declarations, references)
}

/// The identity of the declaration `name` owned by `owner`, among
/// `declarations`.
fn identity(declarations: &[Declared], owner: &str, name: &str) -> String {
    declarations
        .iter()
        .find(|declaration| declaration.owner == owner && declaration.name == name)
        .unwrap_or_else(|| panic!("no declaration {owner}.{name}: {declarations:#?}"))
        .identity
        .clone()
}

fn codes(proposal: &Proposal) -> Vec<DiagnosticCode> {
    proposal
        .plan
        .resulting_diagnostics
        .iter()
        .map(vibra_diagnostics::Diagnostic::code)
        .collect()
}

/// The postconditions of `kind`, as `(declaration, before, after)`.
fn entries(
    proposal: &Proposal,
    kind: PostconditionKind,
) -> Vec<(String, Option<String>, Option<String>)> {
    proposal
        .plan
        .postconditions
        .iter()
        .filter(|entry| entry.kind == kind)
        .map(|entry| {
            (
                entry.declaration.clone(),
                entry.before.clone(),
                entry.after.clone(),
            )
        })
        .collect()
}

/// `V2-TOOL-edit-rename-fn`: the declaration and each use resolution binds
/// to it, in its module, another module, and a test module, are renamed; an
/// equal atom, an equal string, a name in a comment, and a same-spelled local
/// of another scope are left as written.
#[test]
fn every_bound_token_is_renamed_and_nothing_else() {
    let (tree, proposal) = proposal(FN);
    let documents = proposal
        .plan
        .documents
        .iter()
        .map(|document| (document.path.as_str(), document.change))
        .collect::<Vec<_>>();
    assert_eq!(
        documents,
        [
            ("src/app/math.vib", Change::Changed),
            ("src/app/report.vib", Change::Changed),
            ("tests/math.vib", Change::Changed),
        ]
    );
    assert_eq!(
        proposal.plan.edits.len(),
        3,
        "one edit per changed document"
    );
    let math = staged(&proposal, "src/app/math.vib");
    assert_eq!(
        math,
        tree.read("src/app/math.vib").replace("double", "twice")
    );
    let report = staged(&proposal, "src/app/report.vib");
    assert_eq!(
        report,
        tree.read("src/app/report.vib")
            .replace("math.double(4i32)", "math.twice(4i32)")
    );
    for kept in [
        "// `double` in a comment",
        "let double be \"double\"",
        "return double",
        "@double",
    ] {
        assert!(report.contains(kept), "{kept}: {report}");
    }
    assert_eq!(
        staged(&proposal, "tests/math.vib"),
        tree.read("tests/math.vib")
            .replace("math.double", "math.twice")
    );
    assert_eq!(proposal.plan.resulting_diagnostics, []);
    assert!(proposal.plan.voids.is_empty());
}

/// `V2-TOOL-edit-rename-postconditions-nominal`: the old identity ends and
/// the new one begins, two `@nominal` entries; each caller's witness changes,
/// its uses naming the renamed identity before and after.
#[test]
fn a_rename_reports_the_nominal_change_and_each_caller_s_witness() {
    let (tree, proposal) = proposal(NOMINAL);
    let (before, _) = resolved(tree.path());
    let old = identity(&before, "", "double");
    let nominal = entries(&proposal, PostconditionKind::Nominal);
    assert_eq!(nominal.len(), 2, "{nominal:?}");
    assert!(
        nominal.contains(&(old.clone(), Some(old.clone()), None)),
        "{nominal:?}"
    );
    let new = nominal
        .iter()
        .find_map(|(declaration, before, after)| {
            (before.is_none() && after.as_ref() == Some(declaration))
                .then(|| declaration.clone())
        })
        .expect("the new identity begins");
    assert_ne!(new, old);
    let witnesses = proposal
        .plan
        .postconditions
        .iter()
        .filter(|entry| entry.kind == PostconditionKind::Witness)
        .collect::<Vec<_>>();
    for caller in [
        identity(&before, "", "quad"),
        identity(&before, "", "eight"),
    ] {
        let entry = witnesses
            .iter()
            .find(|entry| entry.declaration == caller)
            .unwrap_or_else(|| panic!("no witness of {caller}: {witnesses:#?}"));
        assert!(
            entry
                .uses
                .iter()
                .any(|change| change.before.as_ref() == Some(&old)
                    && change.after.as_ref() == Some(&new)),
            "{entry:?}"
        );
    }
}

/// `V2-TOOL-edit-rename-type-members`: the type's identity and those of its
/// member and its `impl` block's member end and begin; the interface's
/// member is untouched.
#[test]
fn a_type_rename_changes_the_nominal_identity_of_its_members() {
    let (tree, proposal) = proposal(MEMBERS);
    let (before, _) = resolved(tree.path());
    let nominal = entries(&proposal, PostconditionKind::Nominal);
    let ended = nominal
        .iter()
        .filter(|(_, was, now)| was.is_some() && now.is_none())
        .map(|(declaration, _, _)| declaration.clone())
        .collect::<BTreeSet<_>>();
    let begun = nominal
        .iter()
        .filter(|(_, was, now)| was.is_none() && now.is_some())
        .count();
    let user = identity(&before, "", "User");
    let greet = identity(&before, "User", "greet");
    let render = before
        .iter()
        .find(|declaration| declaration.owner == "User" && declaration.name != "greet")
        .expect("the impl member")
        .identity
        .clone();
    let member = identity(&before, "Printable", "render");
    assert!(
        ended.contains(&user) && ended.contains(&greet) && ended.contains(&render),
        "{nominal:?}"
    );
    assert!(!ended.contains(&member), "{nominal:?}");
    assert_eq!(ended.len(), begun, "{nominal:?}");
    let model = staged(&proposal, "src/app/model.vib");
    assert!(!model.contains("User"), "{model}");
    assert!(
        model.contains("type Person of {name: Str}")
            && model.contains("Person.greet(value)")
    );
    let greeting = staged(&proposal, "src/app/greeting.vib");
    assert!(
        greeting.contains("use @app.model.Person enduse"),
        "{greeting}"
    );
    assert!(
        greeting.contains("takes {user: Person}")
            && greeting.contains("Person.greet(user)")
    );
    assert_eq!(proposal.plan.resulting_diagnostics, []);
}

/// `V2-TOOL-edit-rename-claim-of-callers`: the claim of every declaration
/// whose signature names the type changes.
#[test]
fn a_type_rename_changes_the_claim_of_each_signature_that_names_it() {
    let (tree, proposal) = proposal(CLAIMS);
    let (before, _) = resolved(tree.path());
    let claims = entries(&proposal, PostconditionKind::Claim)
        .into_iter()
        .map(|(declaration, _, _)| declaration)
        .collect::<BTreeSet<_>>();
    for name in ["welcome", "hello"] {
        assert!(
            claims.contains(&identity(&before, "", name)),
            "{name}: {claims:?}"
        );
    }
}

/// `V2-TOOL-edit-rename-case`: the case, its constructor, and its pattern.
#[test]
fn a_case_rename_changes_its_constructor_and_its_pattern() {
    let (tree, proposal) = proposal(CASE);
    let shapes = staged(&proposal, "src/app/shapes.vib");
    assert_eq!(
        shapes,
        tree.read("src/app/shapes.vib").replace("circle", "round")
    );
    assert_eq!(proposal.plan.resulting_diagnostics, []);
}

/// `V2-TOOL-edit-rename-bindings-preserved`: written, every reference of
/// every module is bound to the declaration it was bound to before, the
/// renamed declaration counting as itself under its new name.
#[test]
fn every_binding_survives_the_rename() {
    let tree = case_tree(BINDINGS);
    let (before, references_before) = resolved(tree.path());
    let outcome = write(tree.path(), &case_operations(BINDINGS));
    assert!(
        matches!(outcome.applied, Applied::Applied(_)),
        "{:?}",
        outcome.applied
    );
    let (after, references_after) = resolved(tree.path());
    let anchor = |declarations: &[Declared], to: &str| {
        declarations
            .iter()
            .find(|declaration| declaration.identity == to)
            .map(|declaration| {
                (
                    declaration.source_id.clone(),
                    declaration.owner.clone(),
                    declaration.name.clone(),
                )
            })
    };
    let renamed = |found: Option<(String, String, String)>| {
        found.map(|(module, owner, name)| {
            let name = if owner.is_empty() && name == "double" {
                "twice".to_owned()
            } else {
                name
            };
            (module, owner, name)
        })
    };
    assert_eq!(
        references_before.keys().collect::<Vec<_>>(),
        references_after.keys().collect::<Vec<_>>()
    );
    for (module, targets) in &references_before {
        let expected = targets
            .iter()
            .map(|to| renamed(anchor(&before, to)))
            .collect::<Vec<_>>();
        let found = references_after[module]
            .iter()
            .map(|to| anchor(&after, to))
            .collect::<Vec<_>>();
        assert_eq!(found, expected, "{module}");
    }
}

/// `V2-TOOL-edit-rename-collision`, `-shadowing`, and `-private-access`: the
/// name error the new name causes is a resulting diagnostic of a plan, and
/// the preview applies nothing.
#[test]
fn a_collision_a_shadowing_and_a_private_access_are_resulting_diagnostics() {
    for (case, code) in [
        (COLLISION, DiagnosticCode::NameRedeclaration),
        (SHADOWING, DiagnosticCode::NameRedeclaration),
        (PRIVATE, DiagnosticCode::NamePrivateAccess),
    ] {
        let (_, proposal) = proposal(case);
        assert!(
            codes(&proposal).contains(&code),
            "{case}: {:?}",
            codes(&proposal)
        );
        assert!(!proposal.plan.applied(), "{case}");
    }
}

/// `V2-TOOL-edit-rename-casing`: a name against the casing convention is a
/// warning, never a refusal.
#[test]
fn the_casing_convention_is_a_warning() {
    let (_, proposal) = proposal(CASING);
    assert!(
        codes(&proposal).contains(&DiagnosticCode::StyleCasing),
        "{:?}",
        codes(&proposal)
    );
    assert!(
        proposal
            .plan
            .resulting_diagnostics
            .iter()
            .all(|diagnostic| diagnostic.level() == Level::Warning)
    );
}

/// `V2-TOOL-edit-rename-keyword`, `-prelude`, `-std-invalid`,
/// `-module-invalid`, `-recovered`, and a discard: invalid input. The
/// recovered declaration is a slot the resolver of subjects finds: the
/// refusal is the rename's.
#[test]
fn a_subject_or_a_name_no_rename_takes_is_invalid_input() {
    for case in [KEYWORD, PRELUDE, STD, MODULE, RECOVERED] {
        let tree = case_tree(case);
        let answer = planned_in(tree.path(), &case_operations(case));
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{case}: {answer:?}"
        );
    }
    let tree = case_tree(RECOVERED);
    let subject = parse_subject("@app.bad.do").expect("a subject");
    let slot = resolve(&capture(tree.path()), &subject).expect("a slot");
    assert_eq!(slot.kind, SlotKind::Fn);
    let tree = case_tree(FN);
    for name in ["_", "a.b", "", "9x", "twice-over"] {
        let operation = Operation::Rename {
            subject: vibra_workspace::edit::plan::AtomText::parse("@app.math.double")
                .expect("an atom"),
            name: name.to_owned(),
        };
        let answer = planned_in(tree.path(), &[operation]);
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{name:?}: {answer:?}"
        );
    }
}

/// `V2-TOOL-edit-rename-no-identity`: a subject that names no identity, a
/// section slot or a name that is a field, is invalid input; a field is
/// rewritten with `replace` of the slot that holds it (Q19).
#[test]
fn a_subject_that_names_no_identity_is_invalid_input() {
    for (case, subject) in [
        ("V2-TOOL-edit-rename-no-identity", "@app.math.double.do"),
        (MEMBERS, "@app.model.User.name"),
    ] {
        let tree = case_tree(case);
        let operation = Operation::Rename {
            subject: vibra_workspace::edit::plan::AtomText::parse(subject)
                .expect("an atom"),
            name: "renamed".to_owned(),
        };
        let answer = planned_in(tree.path(), &[operation]);
        assert!(
            matches!(answer, Planned::InvalidInput(_)),
            "{subject}: {answer:?}"
        );
    }
}

/// `V2-TOOL-edit-rename-several-documents`: three documents, no void.
#[test]
fn a_public_function_used_in_two_modules_is_three_documents() {
    let (_, proposal) = proposal(SEVERAL);
    let paths = proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "src/app/math.vib",
            "src/app/report.vib",
            "src/app/stats.vib"
        ]
    );
    assert!(proposal.plan.voids.is_empty());
}

/// `V2-TOOL-edit-rename-into-tests-voids`: the rename reaches a test module
/// the approval in force pins; the plan voids that approval for the file.
#[test]
fn a_rename_in_a_pinned_test_module_voids_its_approval() {
    let (_, proposal) = proposal(VOIDS);
    assert_eq!(
        proposal
            .plan
            .documents
            .iter()
            .map(|document| document.path.as_str())
            .collect::<Vec<_>>(),
        ["tests/helpers.vib"]
    );
    assert_eq!(proposal.plan.voids.len(), 1, "{:?}", proposal.plan.voids);
    let causes = &proposal.plan.voids[0].causes;
    assert!(
        causes.iter().any(|cause| cause.kind == CauseKind::File
            && cause.subject == "tests/helpers.vib"),
        "{causes:?}"
    );
    assert_eq!(proposal.plan.resulting_diagnostics, []);
}

/// The two operations of `case` in written order, and reversed.
fn both_orders(case: &str) -> [Vec<Operation>; 2] {
    let operations = case_operations(case);
    let reversed = operations.iter().rev().cloned().collect();
    [operations, reversed]
}

/// `V2-TOOL-edit-plan-rename-and-replace`: a rename and the replacement of a
/// body that holds none of its tokens compose in one plan, the same in either
/// order; the rename's `@nominal` entries stand beside the body's witness.
#[test]
fn a_rename_and_a_replace_compose_in_either_order() {
    let mut plans = Vec::new();
    for operations in both_orders(AND_REPLACE) {
        let tree = case_tree(AND_REPLACE);
        let (before, _) = resolved(tree.path());
        let Planned::Plan(proposal) = planned_in(tree.path(), &operations) else {
            panic!("no plan");
        };
        let kind = identity(&before, "", "kind");
        assert!(
            entries(&proposal, PostconditionKind::Witness)
                .iter()
                .any(|(declaration, _, _)| *declaration == kind)
        );
        assert_eq!(entries(&proposal, PostconditionKind::Nominal).len(), 2);
        assert!(staged(&proposal, "src/app/report.vib").contains("return @twice"));
        plans.push(proposal.plan);
    }
    assert_eq!(plans[0].documents, plans[1].documents);
    assert_eq!(plans[0].edits, plans[1].edits);
    assert_eq!(plans[0].postconditions, plans[1].postconditions);
    assert_eq!(
        plans[0].resulting_diagnostics,
        plans[1].resulting_diagnostics
    );
}

/// `V2-TOOL-edit-plan-rename-and-replace-overlap`: a renamed token lies in
/// the body the replace writes: the slots overlap, one `@tool.invalidPlan`,
/// in either order.
#[test]
fn a_rename_and_a_replace_of_a_body_holding_its_token_overlap() {
    for operations in both_orders(OVERLAP) {
        let tree = case_tree(OVERLAP);
        match planned_in(tree.path(), &operations) {
            Planned::Invalid(_, refusal) => {
                assert_eq!(refusal.code(), DiagnosticCode::ToolInvalidPlan);
                assert_eq!(refusal.related().len(), 2);
            }
            other => panic!("{other:?}"),
        }
    }
}

/// An injected failure.
fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// `ATK-edit-rename-apply-one-module`: every use in the declaring module, the
/// one document replaced; applied, written, and the tree checks as before.
#[test]
fn atk_edit_rename_apply_one_module() {
    let tree = case_tree(FN);
    std::fs::remove_file(tree.join("src/app/report.vib")).expect("remove");
    std::fs::remove_file(tree.join("tests/math.vib")).expect("remove");
    let outcome = write(tree.path(), &case_operations(FN));
    let Applied::Applied(written) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    let documents = &written.proposal.plan.documents;
    assert_eq!(documents.len(), 1);
    assert_eq!(documents[0].path, "src/app/math.vib");
    assert!(documents[0].written && written.proposal.plan.applied());
    assert_eq!(written.proposal.plan.resulting_diagnostics, []);
    assert!(
        tree.read("src/app/math.vib")
            .contains("return twice(twice(n))")
    );
}

/// `ATK-edit-rename-apply-several`: the three documents moved in path order,
/// every one written; with a hook failing the third move, the first two are
/// written, the third is not, nothing is applied, and the resulting revision
/// names the tree as it is.
#[test]
fn atk_edit_rename_apply_several() {
    let tree = case_tree(SEVERAL);
    let moves = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = std::sync::Arc::clone(&moves);
    let installed = hook::install(tree.path(), move |point| {
        if let Point::Move(path) = point {
            seen.lock().expect("moves").push((*path).to_owned());
        }
        Ok(())
    });
    let outcome = write(tree.path(), &case_operations(SEVERAL));
    drop(installed);
    let Applied::Applied(written) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert!(
        written
            .proposal
            .plan
            .documents
            .iter()
            .all(|document| document.written)
    );
    assert_eq!(
        *moves.lock().expect("moves"),
        [
            "src/app/math.vib",
            "src/app/report.vib",
            "src/app/stats.vib"
        ]
    );
    let tree = case_tree(SEVERAL);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/stats.vib") => Err(failure()),
        _ => Ok(()),
    });
    let outcome = write(tree.path(), &case_operations(SEVERAL));
    let Applied::Interrupted(written, diagnostic) = &outcome.applied else {
        panic!("{:?}", outcome.applied);
    };
    assert_eq!(diagnostic.source_id(), Some("src/app/stats.vib"));
    let bits = written
        .proposal
        .plan
        .documents
        .iter()
        .map(|document| (document.path.as_str(), document.written))
        .collect::<Vec<_>>();
    assert_eq!(
        bits,
        [
            ("src/app/math.vib", true),
            ("src/app/report.vib", true),
            ("src/app/stats.vib", false)
        ]
    );
    assert!(!written.proposal.plan.applied());
    assert_eq!(written.resulting_revision, revision_now(tree.path()));
    assert!(tree.read("src/app/stats.vib").contains("math.double"));
}

/// `ATK-edit-rename-binding-guard`: with the collision check bypassed, the
/// binding map of the colliding rename differs (the callers of the renamed
/// function and of the one it collides with are bound to one of them): the
/// plan is refused as `@tool.invalidPlan` and nothing is written.
#[test]
fn atk_edit_rename_binding_guard() {
    let tree = case_tree(COLLISION);
    let operations = case_operations(COLLISION);
    assert!(matches!(
        planned_in(tree.path(), &operations),
        Planned::Plan(_)
    ));
    let before = listing(tree.path());
    let _bypass = bypass_collisions(tree.path());
    match planned_in(tree.path(), &operations) {
        Planned::Invalid(_, refusal) => {
            assert_eq!(refusal.code(), DiagnosticCode::ToolInvalidPlan);
        }
        other => panic!("{other:?}"),
    }
    let outcome = write(tree.path(), &operations);
    assert!(
        matches!(outcome.applied, Applied::Unplanned(Planned::Invalid(..))),
        "{:?}",
        outcome.applied
    );
    let without_locks = |files: Vec<(String, Vec<u8>)>| {
        files
            .into_iter()
            .filter(|(path, _)| !path.ends_with(".vibra-lock"))
            .collect::<Vec<_>>()
    };
    assert_eq!(without_locks(listing(tree.path())), without_locks(before));
}

/// The record list of a rename is decoded as any operation's.
#[test]
fn a_rename_record_is_an_operation() {
    let operations = decode_operations_operand(
        "[{kind = @rename name = \"twice\" subject = @app.math.double}]",
    )
    .expect("operations");
    assert!(
        matches!(&operations[..], [Operation::Rename { name, .. }] if name == "twice")
    );
}

const INTERFACE: &str = "V2-TOOL-edit-rename-interface-member";
const IMPL: &str = "V2-TOOL-edit-rename-impl-member";

/// `V2-TOOL-edit-rename-interface-member`: the interface member, the member
/// of each `impl` the checker paired with it (two, in two modules), its
/// calls through a bound and on a concrete type, and its use in a default
/// member are renamed; the default member, which no `impl` supplies, keeps
/// its name; the result is clean.
#[test]
fn an_interface_member_is_renamed_with_its_implementations() {
    let (tree, proposal) = proposal(INTERFACE);
    assert_eq!(proposal.plan.resulting_diagnostics, []);
    let paths = proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "src/app/circle.vib",
            "src/app/measure.vib",
            "src/app/shape.vib",
            "src/app/square.vib"
        ]
    );
    for path in paths {
        let before = tree.read(path);
        assert_eq!(
            staged(&proposal, path),
            before.replace("area", "size"),
            "{path}"
        );
    }
    assert!(staged(&proposal, "src/app/shape.vib").contains("fn twice"));
}

/// `V2-TOOL-edit-rename-interface-member`, written: every reference of every
/// module is bound to the declaration it was bound to before, the interface
/// member and the members implementing it counting as themselves under the
/// new name.
#[test]
fn an_interface_member_rename_keeps_every_binding() {
    let tree = case_tree(INTERFACE);
    let (before, references_before) = resolved(tree.path());
    let outcome = write(tree.path(), &case_operations(INTERFACE));
    assert!(
        matches!(outcome.applied, Applied::Applied(_)),
        "{:?}",
        outcome.applied
    );
    let (after, references_after) = resolved(tree.path());
    let anchor = |declarations: &[Declared], to: &str| {
        declarations
            .iter()
            .find(|declaration| declaration.identity == to)
            .map(|declaration| {
                let name = if declaration.name == "area" {
                    "size".to_owned()
                } else {
                    declaration.name.clone()
                };
                (
                    declaration.source_id.clone(),
                    declaration.owner.clone(),
                    name,
                )
            })
    };
    let fresh = |declarations: &[Declared], to: &str| {
        declarations
            .iter()
            .find(|declaration| declaration.identity == to)
            .map(|declaration| {
                (
                    declaration.source_id.clone(),
                    declaration.owner.clone(),
                    declaration.name.clone(),
                )
            })
    };
    assert_eq!(
        references_before.keys().collect::<Vec<_>>(),
        references_after.keys().collect::<Vec<_>>()
    );
    for (module, targets) in &references_before {
        let expected = targets
            .iter()
            .map(|to| anchor(&before, to))
            .collect::<Vec<_>>();
        let found = references_after[module]
            .iter()
            .map(|to| fresh(&after, to))
            .collect::<Vec<_>>();
        assert_eq!(found, expected, "{module}");
    }
    assert!(after.iter().any(|declaration| declaration.name == "size"));
}

/// `V2-TOOL-edit-rename-impl-member`: a rename whose subject is one member
/// of an `impl` renames that member's own tokens and nothing else; its
/// implementation then does not conform, and the resulting diagnostics say
/// so, as a collision's do.
#[test]
fn an_impl_member_renamed_alone_no_longer_conforms() {
    let (tree, proposal) = proposal(IMPL);
    let paths = proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["src/app/square.vib"]);
    assert_eq!(
        staged(&proposal, "src/app/square.vib"),
        tree.read("src/app/square.vib").replace("area", "size")
    );
    let found = codes(&proposal);
    assert!(
        found.contains(&DiagnosticCode::TypeMissingAbstractMember),
        "{found:?}"
    );
    assert!(
        found.contains(&DiagnosticCode::NameUnknownSymbol),
        "{found:?}"
    );
}

/// A changed document is staged in its canonical layout, which may move a
/// section and the names in it: the binding guard compares a module's
/// bindings, not their places, so a rename in a module written out of
/// order is no rebinding.
#[test]
fn the_binding_guard_reads_a_module_staging_lays_out_anew() {
    let tree = case_tree(INTERFACE);
    let written = tree.read("src/app/measure.vib");
    let reordered = written.replace(
        "  returns n: I32\n  given {T: Shape}\n",
        "  given {T: Shape}\n  returns n: I32\n",
    );
    assert_ne!(written, reordered);
    std::fs::write(tree.join("src/app/measure.vib"), reordered).expect("write");
    let operation = Operation::Rename {
        subject: vibra_workspace::edit::plan::AtomText::parse("@app.measure.total")
            .expect("an atom"),
        name: "sum".to_owned(),
    };
    match planned_in(tree.path(), &[operation]) {
        Planned::Plan(proposal) => assert_eq!(proposal.plan.resulting_diagnostics, []),
        other => panic!("{other:?}"),
    }
}

const ASSOCIATED: &str = "V2-TOOL-edit-rename-associated-type";
const CHOICE: &str = "V2-TOOL-edit-rename-associated-choice";

/// `V2-TOOL-edit-rename-associated-type` (Q65): the associated type, the
/// choice of each `impl` resolution paired with it (two, in two modules),
/// the use inside each `impl`, and the label that names it through a bound
/// are renamed; the result is clean.
#[test]
fn an_associated_type_is_renamed_with_its_choices() {
    let (tree, proposal) = proposal(ASSOCIATED);
    assert_eq!(proposal.plan.resulting_diagnostics, []);
    let paths = proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "src/app/measure.vib",
            "src/app/source.vib",
            "src/app/square.vib",
            "src/app/word.vib"
        ]
    );
    for path in paths {
        let before = tree.read(path);
        assert_eq!(
            staged(&proposal, path),
            before.replace("Item", "Element"),
            "{path}"
        );
    }
}

/// `V2-TOOL-edit-rename-associated-type`, written: every reference of every
/// module is bound to the declaration it was bound to before, the
/// associated type and the choices paired with it counting as themselves
/// under the new name.
#[test]
fn an_associated_type_rename_keeps_every_binding() {
    let tree = case_tree(ASSOCIATED);
    let (before, references_before) = resolved(tree.path());
    let outcome = write(tree.path(), &case_operations(ASSOCIATED));
    assert!(
        matches!(outcome.applied, Applied::Applied(_)),
        "{:?}",
        outcome.applied
    );
    let (after, references_after) = resolved(tree.path());
    let place = |declarations: &[Declared], to: &str, renamed: bool| {
        declarations
            .iter()
            .find(|declaration| declaration.identity == to)
            .map(|declaration| {
                let name = if renamed && declaration.name == "Item" {
                    "Element".to_owned()
                } else {
                    declaration.name.clone()
                };
                (
                    declaration.source_id.clone(),
                    declaration.owner.clone(),
                    name,
                )
            })
    };
    assert_eq!(
        references_before.keys().collect::<Vec<_>>(),
        references_after.keys().collect::<Vec<_>>()
    );
    for (module, targets) in &references_before {
        let expected = targets
            .iter()
            .map(|to| place(&before, to, true))
            .collect::<Vec<_>>();
        let found = references_after[module]
            .iter()
            .map(|to| place(&after, to, false))
            .collect::<Vec<_>>();
        assert_eq!(found, expected, "{module}");
    }
    let named = |name: &str| {
        after
            .iter()
            .filter(|declaration| declaration.name == name)
            .count()
    };
    assert_eq!((named("Element"), named("Item")), (3, 0));
}

/// `V2-TOOL-edit-rename-associated-choice` (Q65): a rename whose subject is
/// one choice of an `impl` renames that choice's own name and nothing else;
/// its implementation then does not conform, and the resulting diagnostics
/// say so, as for a member renamed alone.
#[test]
fn a_choice_renamed_alone_no_longer_conforms() {
    let (tree, proposal) = proposal(CHOICE);
    let paths = proposal
        .plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["src/app/square.vib"]);
    assert_eq!(
        staged(&proposal, "src/app/square.vib"),
        tree.read("src/app/square.vib")
            .replace("type Item of", "type Element of")
    );
    let found = codes(&proposal);
    assert!(
        found.contains(&DiagnosticCode::TypeMissingAbstractMember),
        "{found:?}"
    );
    assert!(
        found.contains(&DiagnosticCode::NameUnknownSymbol),
        "{found:?}"
    );
}

/// The module of the review's rename that rebinds a name (RB-02): renaming
/// `Thing` to `T` makes the second parameter of `keep` name its type
/// parameter.
const GUARD_BOX: &str = "type Thing of I32\n  visibility @public\nendtype\n\nfn keep(T)\n  takes {value: T other: Thing}\n  returns same: T\n  visibility @public\n  do\n    return value\nendfn\n\nfn make\n  returns thing: Thing\n  visibility @public\n  do\n    return Thing(1i32)\nendfn\n";

/// The other module of the guard's trees, with a body that holds nothing,
/// a name error, a syntax error, or a type error.
fn guard_tree(label: &str, body: Option<&str>) -> TempDir {
    let other = body.map(|body| {
        format!("fn broken\n  returns n: I32\n  visibility @public\n  do\n    {body}\nendfn\n")
    });
    let mut files = vec![("src/app/box.vib", GUARD_BOX)];
    if let Some(other) = &other {
        files.push(("src/app/other.vib", other.as_str()));
    }
    TempDir::project(label, crate::support::LIBRARY, &files)
}

/// The bodies of the other module: none, a name error, a syntax error, and
/// a type error.
const GUARD_OTHERS: [Option<&str>; 4] = [
    None,
    Some("return missing(1i32)"),
    Some("return (1i32"),
    Some("return \"x\""),
];

/// The rename of the guard's trees.
fn guard_rename() -> Vec<Operation> {
    decode_operations_operand(
        "[{kind = @rename name = \"T\" subject = @app.box.Thing}]",
    )
    .expect("operations")
}

/// `V2-TOOL-fix-rename-guard-beside-errors` (RB-02): the rename's answer
/// is a function of the module it touches. Beside nothing, a name error, a
/// syntax error, and a type error of another module, the plan is the same:
/// the same edits of `src/app/box.vib`, and `@name.redeclaration` at the type
/// parameter `T` of `keep`, related to the renamed type's name, which states
/// the binding the rename changes.
#[test]
fn v2_tool_fix_rename_guard_beside_errors() {
    let mut answers = Vec::new();
    for other in GUARD_OTHERS {
        let tree = guard_tree("guard-errors", other);
        let Planned::Plan(proposal) = planned_in(tree.path(), &guard_rename()) else {
            panic!("{other:?}: no plan");
        };
        let edits = proposal
            .plan
            .edits
            .iter()
            .filter(|edit| edit.path == "src/app/box.vib")
            .map(|edit| (edit.span, edit.replacement.clone()))
            .collect::<Vec<_>>();
        let stated = proposal
            .plan
            .resulting_diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.source_id() == Some("src/app/box.vib"))
            .map(|diagnostic| {
                (
                    diagnostic.code(),
                    diagnostic.primary_span(),
                    diagnostic
                        .related()
                        .iter()
                        .map(|related| related.span)
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            stated,
            [(
                DiagnosticCode::NameRedeclaration,
                vibra_diagnostics::ByteSpan::new(52, 53),
                vec![vibra_diagnostics::ByteSpan::new(5, 6)],
            )],
            "{other:?}"
        );
        answers.push(edits);
    }
    assert!(
        answers.windows(2).all(|pair| pair[0] == pair[1]),
        "{answers:?}"
    );
}

/// `ATK-fix-breadth-rename-guard-seam` (RB-02): with the test seam, no
/// diagnostic admits the binding the rename changes, so the rename is
/// refused as `@tool.invalidPlan` whatever the other module holds, and its
/// write writes nothing.
#[test]
fn atk_fix_breadth_rename_guard_seam() {
    for other in GUARD_OTHERS {
        let tree = guard_tree("guard-seam", other);
        let before = listing(tree.path());
        let _bypass = bypass_collisions(tree.path());
        match planned_in(tree.path(), &guard_rename()) {
            Planned::Invalid(_, refusal) => {
                assert_eq!(
                    refusal.code(),
                    DiagnosticCode::ToolInvalidPlan,
                    "{other:?}"
                );
            }
            answer => panic!("{other:?}: {answer:?}"),
        }
        let outcome = write(tree.path(), &guard_rename());
        assert!(
            matches!(outcome.applied, Applied::Unplanned(Planned::Invalid(..))),
            "{other:?}: {:?}",
            outcome.applied
        );
        let without_locks = |files: Vec<(String, Vec<u8>)>| {
            files
                .into_iter()
                .filter(|(path, _)| !path.ends_with(".vibra-lock"))
                .collect::<Vec<_>>()
        };
        assert_eq!(without_locks(listing(tree.path())), without_locks(before));
    }
}
