//! M3 step 11: the `EditPlan` data type, its builder, and the fixture plans
//! (`docs/spec/05-tooling.md`, "Transactional edit plans";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q12, Q13, Q18, Q19, Q42, Q47,
//! Q49). The JSON form of these plans is tested in `vibra-schema`.

use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_workspace::approval::{Cause, CauseKind};
use vibra_workspace::edit::OperationKind;
use vibra_workspace::edit::plan::{
    AtomText, Change, Edit, EditPlan, Operation, PlanBuilder, Planned, Postcondition,
    PostconditionKind, UNAVAILABLE, UseChange, Voided, digest, document_revision,
    fixtures,
};

fn sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let hex = digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("sha256:{hex}")
}

fn builder() -> PlanBuilder {
    PlanBuilder::new("0.0.1", Some(fixtures::revision()))
}

fn edit(path: &str, start: usize, end: usize) -> Edit {
    Edit::new(path, ByteSpan::new(start, end), "x", "@name", b"")
}

fn spans(plan: &EditPlan) -> Vec<(String, usize, usize)> {
    plan.edits
        .iter()
        .map(|edit| (edit.path.clone(), edit.span.start(), edit.span.end()))
        .collect()
}

fn valid(planned: Planned) -> EditPlan {
    match planned {
        Planned::Plan(plan) => plan,
        Planned::Invalid(_, diagnostic) => panic!("refused: {diagnostic:?}"),
    }
}

/// `V2-TOOL-edit-plan-document-revision` (Q12): a document of 5 bytes has
/// the revision `sha256:` and the SHA-256 of exactly those bytes.
#[test]
fn a_document_revision_is_the_digest_of_its_exact_bytes() {
    let bytes = b"fn a\n";
    assert_eq!(bytes.len(), 5);
    assert_eq!(document_revision(bytes).as_str(), sha256(bytes));
    assert_eq!(digest(bytes), sha256(bytes));
    assert_eq!(digest(bytes).len(), "sha256:".len() + 64);
    let plan = valid(
        builder()
            .captured("src/app/a.vib", bytes)
            .edit(Edit::new(
                "src/app/a.vib",
                ByteSpan::new(3, 4),
                "b",
                "@name",
                b"a",
            ))
            .build(),
    );
    assert_eq!(plan.documents.len(), 1);
    assert_eq!(plan.documents[0].change, Change::Changed);
    assert_eq!(
        plan.documents[0]
            .revision
            .as_ref()
            .map(|revision| revision.as_str()),
        Some(sha256(bytes).as_str())
    );
    assert_ne!(document_revision(b"fn a\r\n"), document_revision(bytes));
}

/// `V2-TOOL-edit-plan-created-document` (Q12, Q13, Q49): the created
/// document is `@created` with no revision and one edit at `#0-0` with the
/// fingerprint of the empty byte string; the removed one is `@removed` with
/// its revision and no edit.
#[test]
fn the_fixture_c_creates_and_removes() {
    let plan = fixtures::c();
    let created = plan
        .documents
        .iter()
        .find(|document| document.path == "src/app/text.vib")
        .expect("the created document");
    assert_eq!(created.change, Change::Created);
    assert_eq!(created.change.as_atom(), "@created");
    assert_eq!(created.revision, None);
    let removed = plan
        .documents
        .iter()
        .find(|document| document.path == "src/app/old.vib")
        .expect("the removed document");
    assert_eq!(removed.change.as_atom(), "@removed");
    assert_eq!(
        removed.revision.as_ref().map(|revision| revision.as_str()),
        Some(sha256(fixtures::OLD.as_bytes()).as_str())
    );
    assert_eq!(plan.edits.len(), 1);
    let only = &plan.edits[0];
    assert_eq!(only.path, "src/app/text.vib");
    assert_eq!(only.span, ByteSpan::empty_at(0));
    assert_eq!(only.syntax_identity.node_id, "src/app/text.vib#0-0");
    assert_eq!(only.fingerprint, sha256(b""));
    assert_eq!(only.replacement, fixtures::TEXT);
    assert!(plan.edits.iter().all(|edit| edit.path != "src/app/old.vib"));
}

/// `V2-TOOL-edit-plan-fields` (Q13): an edit's `syntaxIdentity.nodeId` is
/// `path#start-end` and its fingerprint is the SHA-256 of the replaced
/// bytes; a span outside the document makes no edit.
#[test]
fn an_edit_names_its_node_and_fingerprints_the_replaced_bytes() {
    let edit = Edit::of_document(
        "src/app/math.vib",
        ByteSpan::new(3, 9),
        "twice",
        "@name",
        fixtures::MATH.as_bytes(),
    )
    .expect("inside the document");
    assert_eq!(edit.syntax_identity.node_id, "src/app/math.vib#3-9");
    assert_eq!(edit.syntax_identity.syntax_kind, "@name");
    assert_eq!(edit.fingerprint, sha256(b"double"));
    assert_eq!(edit.replacement, "twice");
    assert_eq!(
        Edit::of_document("a.vib", ByteSpan::new(3, 99), "", "@name", b"short"),
        None
    );
}

/// Every edit of every fixture plan replaces the bytes its fingerprint
/// digests, in the fixture document of its path, and names the node at its
/// span.
#[test]
fn every_fixture_edit_fingerprints_its_document() {
    let documents = fixtures::documents();
    for (letter, plan) in fixtures::all() {
        for edit in &plan.edits {
            let node_id =
                format!("{}#{}-{}", edit.path, edit.span.start(), edit.span.end());
            assert_eq!(edit.syntax_identity.node_id, node_id, "{letter}");
            let text = documents
                .iter()
                .find(|(path, _)| *path == edit.path)
                .map_or("", |(_, text)| *text);
            let replaced = text
                .as_bytes()
                .get(edit.span.start()..edit.span.end())
                .expect("the span lies in the document");
            assert_eq!(edit.fingerprint, sha256(replaced), "{letter}: {node_id}");
        }
        for document in &plan.documents {
            if let Some(revision) = &document.revision {
                let (_, text) = documents
                    .iter()
                    .find(|(path, _)| *path == document.path)
                    .expect("a fixture document");
                assert_eq!(revision.as_str(), sha256(text.as_bytes()), "{letter}");
            }
        }
    }
}

/// `V2-TOOL-edit-plan-operations-kept`: `operations` lists the two records
/// of `S` as written, in order, each `subject` an atom.
#[test]
fn the_fixture_s_keeps_its_operations_as_written() {
    let plan = fixtures::s();
    assert_eq!(
        plan.operations,
        vec![
            Operation::Rename {
                subject: AtomText::parse("@app.math.double").expect("an atom"),
                name: "twice".to_owned(),
            },
            Operation::Imports {
                path: "src/app/main.vib".to_owned(),
            },
        ]
    );
    let kinds = plan
        .operations
        .iter()
        .map(|operation| (operation.kind(), operation.kind_atom()))
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            (OperationKind::Rename, "@rename"),
            (OperationKind::Imports, "@imports")
        ]
    );
    for (letter, plan) in fixtures::all() {
        for operation in &plan.operations {
            if let Some(subject) = operation.subject() {
                assert_eq!(
                    AtomText::parse(subject.as_str()).as_ref(),
                    Some(subject),
                    "{letter}"
                );
            }
        }
    }
}

/// An operation's subject is an atom held as its canonical text: two
/// spellings of one atom are one subject, and text that is not one atom is
/// none.
#[test]
fn a_subject_is_one_atom_by_its_canonical_text() {
    let written = AtomText::parse("@tests.main.\"\\u{41}\"").expect("an atom");
    assert_eq!(written.as_str(), "@tests.main.\"A\"");
    assert_eq!(AtomText::parse("@tests.main.\"A\""), Some(written));
    for text in ["app.math", "@a @b", "@", "", "@a.", "\"@a\""] {
        assert_eq!(AtomText::parse(text), None, "{text}");
    }
    let removal = Operation::Remove {
        subject: AtomText::parse("@app.old").expect("an atom"),
    };
    assert_eq!(removal.kind(), OperationKind::Remove);
    assert_eq!(
        Operation::Format {
            path: "a.vib".to_owned()
        }
        .subject(),
        None
    );
}

/// `V2-TOOL-edit-plan-witness-uses`: each `@witness` postcondition of `S`
/// carries `uses` with `site`, `before`, and `after`, a side absent where
/// the use gains or loses its target.
#[test]
fn the_fixture_s_states_the_uses_of_each_witness() {
    let plan = fixtures::s();
    let witnesses = plan
        .postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == PostconditionKind::Witness)
        .collect::<Vec<_>>();
    assert_eq!(witnesses.len(), 3);
    assert!(witnesses.iter().all(|witness| !witness.uses.is_empty()));
    let uses = witnesses
        .iter()
        .flat_map(|witness| witness.uses.iter())
        .collect::<Vec<_>>();
    assert!(
        uses.iter()
            .any(|change| change.before.is_none() && change.after.is_some())
    );
    assert!(
        uses.iter()
            .any(|change| change.before.is_some() && change.after.is_none())
    );
    assert!(
        uses.iter()
            .any(|change| change.before.is_some() && change.after.is_some())
    );
    let claims = plan
        .postconditions
        .iter()
        .filter(|postcondition| postcondition.kind == PostconditionKind::Claim)
        .collect::<Vec<_>>();
    assert_eq!(claims.len(), 1);
    assert!(claims[0].uses.is_empty());
    assert_eq!(plan.postconditions.len(), 4);
    assert_eq!(plan.documents.len(), 2);
    assert_eq!(plan.edits.len(), 4);
}

/// `V2-TOOL-edit-plan-recipe-and-incomplete`: `R` has one `@recipe` with the
/// leaf as `subject` and both identities; `L` one `@ceiling` with the two
/// rows' canonical texts beside a `@claim` and no `@effects`; `I` is
/// incomplete, with empty `postconditions`, the capture's diagnostics, and
/// one void whose one cause is `@file`.
#[test]
fn the_fixtures_r_l_and_i() {
    let recipe = fixtures::r();
    assert_eq!(recipe.postconditions.len(), 1);
    let only = &recipe.postconditions[0];
    assert_eq!(only.kind, PostconditionKind::Recipe);
    assert_eq!(only.kind.as_atom(), "@recipe");
    assert_eq!(only.subject.as_deref(), Some("@gate.store"));
    assert!(only.before.is_some() && only.after.is_some());
    assert_ne!(only.before, only.after);

    let ceiling = fixtures::l();
    let kinds = ceiling
        .postconditions
        .iter()
        .map(|postcondition| postcondition.kind)
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [PostconditionKind::Ceiling, PostconditionKind::Claim]
    );
    let row = &ceiling.postconditions[0];
    assert_eq!(row.before.as_deref(), Some("{}"));
    assert_eq!(row.after.as_deref(), Some("{Console}"));
    assert!(row.subject.is_none() && row.uses.is_empty());

    let incomplete = fixtures::i();
    assert!(!incomplete.complete);
    assert!(incomplete.postconditions.is_empty());
    assert_eq!(
        incomplete.resulting_diagnostics,
        vec![fixtures::incomplete_diagnostic()]
    );
    assert_eq!(incomplete.voids.len(), 1);
    assert_eq!(
        incomplete.voids[0].causes,
        vec![Cause {
            kind: CauseKind::File,
            subject: "project.vibon".to_owned()
        }]
    );
    assert!(
        fixtures::all()
            .iter()
            .filter(|(letter, _)| *letter != "I")
            .all(|(_, plan)| plan.complete)
    );
}

/// `V2-TOOL-edit-plan-written` (Q47): in the preview `S` no document is
/// written or durable; in `W` the first is written and durable and the
/// second neither, so the plan is not applied; in `F` both are written, the
/// first durable and the second not, and the plan is applied.
#[test]
fn the_fixtures_s_w_and_f_state_what_was_committed() {
    let bits = |plan: &EditPlan| {
        plan.documents
            .iter()
            .map(|document| (document.written, document.durable))
            .collect::<Vec<_>>()
    };
    let preview = fixtures::s();
    assert_eq!(bits(&preview), [(false, false), (false, false)]);
    assert!(!preview.applied());
    let interrupted = fixtures::w();
    assert_eq!(bits(&interrupted), [(true, true), (false, false)]);
    assert!(!interrupted.applied());
    let unflushed = fixtures::f();
    assert_eq!(bits(&unflushed), [(true, true), (true, false)]);
    assert!(unflushed.applied());
    let paths = interrupted
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["src/app/main.vib", "src/app/math.vib"]);

    let mut plan = fixtures::s();
    assert!(
        !plan.record_flush("src/app/main.vib"),
        "no flush before a move"
    );
    assert_eq!(bits(&plan), [(false, false), (false, false)]);
    assert!(!plan.record_move("src/app/none.vib"));
}

/// `V2-TOOL-edit-plan-voids-causes` (Q9, Q49): the void of `V` lists its
/// causes `@file` then `@binding`, in the order of Q9, though they were
/// given in the other order; a void holding every kind lists them in that
/// order too.
#[test]
fn the_causes_of_a_void_follow_the_order_of_q9() {
    let plan = fixtures::v();
    assert_eq!(plan.voids.len(), 1);
    let kinds = plan.voids[0]
        .causes
        .iter()
        .map(|cause| cause.kind.as_atom())
        .collect::<Vec<_>>();
    assert_eq!(kinds, ["@file", "@binding"]);
    assert_eq!(plan.edits.len(), 1);

    let every = [
        CauseKind::Toolchain,
        CauseKind::Selection,
        CauseKind::Claim,
        CauseKind::Binding,
        CauseKind::File,
    ];
    let voided = Voided {
        target: "@gate".to_owned(),
        identity: fixtures::id("approval"),
        causes: every
            .into_iter()
            .map(|kind| Cause {
                kind,
                subject: kind.as_atom().to_owned(),
            })
            .collect(),
    };
    let plan = valid(builder().voided(voided).build());
    let kinds = plan.voids[0]
        .causes
        .iter()
        .map(|cause| cause.kind.as_atom())
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        ["@file", "@binding", "@claim", "@selection", "@toolchain"]
    );
}

/// sorted (05: "Edits are ordered by path and span"): edits given out of
/// order over two paths are sorted by path, then span.
#[test]
fn edits_are_sorted_by_path_then_span() {
    let plan = valid(
        builder()
            .captured("b.vib", b"0123456789")
            .captured("a.vib", b"0123456789")
            .edit(edit("b.vib", 6, 8))
            .edit(edit("a.vib", 4, 5))
            .edit(edit("b.vib", 1, 2))
            .edit(edit("a.vib", 0, 3))
            .build(),
    );
    assert_eq!(
        spans(&plan),
        [
            ("a.vib".to_owned(), 0, 3),
            ("a.vib".to_owned(), 4, 5),
            ("b.vib".to_owned(), 1, 2),
            ("b.vib".to_owned(), 6, 8),
        ]
    );
    let paths = plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .collect::<Vec<_>>();
    assert_eq!(paths, ["a.vib", "b.vib"]);
}

/// `ATK-edit-plan-overlap-refused` (Q18, Q42): two edits whose spans
/// overlap, then two whose spans nest, are `Planned::Invalid` with the plan
/// as built and `@tool.invalidPlan` relating both spans, never a trap; an
/// edit of a document the plan removes is refused the same way.
#[test]
fn overlapping_and_nesting_edits_are_an_invalid_plan() {
    for (first, second, relation) in
        [((3, 6), (5, 8), "overlap"), ((2, 9), (4, 6), "nest")]
    {
        let planned = builder()
            .captured("a.vib", b"0123456789")
            .operation(Operation::Remove {
                subject: AtomText::parse("@app.a.f").expect("an atom"),
            })
            .edit(edit("a.vib", second.0, second.1))
            .edit(edit("a.vib", first.0, first.1))
            .build();
        let Planned::Invalid(plan, diagnostic) = planned else {
            panic!("{relation}: {planned:?}");
        };
        assert_eq!(diagnostic.code(), DiagnosticCode::ToolInvalidPlan);
        assert_eq!(diagnostic.source_id(), None, "no primary location");
        assert_eq!(diagnostic.primary_span(), ByteSpan::empty_at(0));
        assert!(
            diagnostic.message().contains(relation),
            "{}",
            diagnostic.message()
        );
        let related = diagnostic
            .related()
            .iter()
            .map(|related| (related.source_id.as_deref(), related.span))
            .collect::<Vec<_>>();
        assert_eq!(
            related,
            [
                (Some("a.vib"), ByteSpan::new(first.0, first.1)),
                (Some("a.vib"), ByteSpan::new(second.0, second.1)),
            ]
        );
        assert_eq!(
            spans(&plan),
            [
                ("a.vib".to_owned(), first.0, first.1),
                ("a.vib".to_owned(), second.0, second.1),
            ]
        );
        assert_eq!(plan.operations.len(), 1);
        assert!(!plan.applied() || plan.documents.is_empty());
    }
    let equal = builder()
        .edit(edit("a.vib", 3, 5))
        .edit(edit("a.vib", 3, 5))
        .build();
    assert!(matches!(equal, Planned::Invalid(..)));
    let inside_insert = builder()
        .edit(edit("a.vib", 3, 7))
        .edit(edit("a.vib", 5, 5))
        .build();
    assert!(matches!(inside_insert, Planned::Invalid(..)));

    let removed = builder()
        .remove("src/app/old.vib", fixtures::OLD.as_bytes())
        .edit(edit("src/app/old.vib", 0, 2))
        .build();
    let Planned::Invalid(plan, diagnostic) = removed else {
        panic!("{removed:?}");
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolInvalidPlan);
    assert_eq!(plan.documents[0].change, Change::Removed);
}

/// adjacent not overlapping (05: "do not overlap"): spans `3..5` and `5..7`
/// of one document are accepted, as are edits with equal spans in two
/// documents and an empty span at either end of another.
#[test]
fn adjacent_spans_do_not_overlap() {
    let plan = valid(
        builder()
            .edit(edit("a.vib", 5, 7))
            .edit(edit("a.vib", 3, 5))
            .build(),
    );
    assert_eq!(
        spans(&plan),
        [("a.vib".to_owned(), 3, 5), ("a.vib".to_owned(), 5, 7)]
    );
    valid(
        builder()
            .edit(edit("a.vib", 3, 5))
            .edit(edit("b.vib", 3, 5))
            .build(),
    );
    valid(
        builder()
            .edit(edit("a.vib", 3, 7))
            .edit(edit("a.vib", 3, 3))
            .edit(edit("a.vib", 7, 7))
            .build(),
    );
}

/// postconditions sorted (Q19): five postconditions of the kinds given out
/// of order are sorted by declaration, then the kind's atom; `before` and
/// `after` stay absent where they were left absent.
#[test]
fn postconditions_are_sorted_by_declaration_then_kind() {
    let a = fixtures::id("a");
    let b = fixtures::id("b");
    let (first, second) = if a < b { (a, b) } else { (b, a) };
    let plan = valid(
        builder()
            .postcondition(Postcondition::fact(
                second.clone(),
                PostconditionKind::Nominal,
                None,
                Some("after".to_owned()),
            ))
            .postcondition(Postcondition::witness(
                first.clone(),
                Some("w0".to_owned()),
                Some("w1".to_owned()),
                vec![UseChange {
                    site: 0,
                    before: Some(UNAVAILABLE.to_owned()),
                    after: Some("x".to_owned()),
                }],
            ))
            .postcondition(Postcondition::fact(
                first.clone(),
                PostconditionKind::Effects,
                Some("{}".to_owned()),
                Some("{Console}".to_owned()),
            ))
            .postcondition(Postcondition::recipe(
                second.clone(),
                "@gate.store",
                Some("r0".to_owned()),
                Some("r1".to_owned()),
            ))
            .postcondition(Postcondition::fact(
                first.clone(),
                PostconditionKind::Admission,
                Some("before".to_owned()),
                None,
            ))
            .build(),
    );
    let order = plan
        .postconditions
        .iter()
        .map(|postcondition| {
            (
                postcondition.declaration.clone(),
                postcondition.kind.as_atom(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            (first.clone(), "@admission"),
            (first.clone(), "@effects"),
            (first, "@witness"),
            (second.clone(), "@nominal"),
            (second, "@recipe"),
        ]
    );
    assert_eq!(plan.postconditions[0].after, None);
    assert_eq!(plan.postconditions[0].before.as_deref(), Some("before"));
    assert_eq!(plan.postconditions[3].before, None);
    assert_eq!(
        PostconditionKind::ALL.map(PostconditionKind::as_atom),
        [
            "@nominal",
            "@claim",
            "@witness",
            "@ceiling",
            "@effects",
            "@admission",
            "@recipe"
        ]
    );
}

/// voids sorted (Q49): two voids given out of order are sorted by target.
#[test]
fn voids_are_sorted_by_target() {
    let voided = |target: &str| Voided {
        target: target.to_owned(),
        identity: fixtures::id(target),
        causes: vec![Cause {
            kind: CauseKind::Claim,
            subject: fixtures::id("entry"),
        }],
    };
    let plan = valid(
        builder()
            .voided(voided("@zeta"))
            .voided(voided("@alpha"))
            .build(),
    );
    let targets = plan
        .voids
        .iter()
        .map(|voided| voided.target.as_str())
        .collect::<Vec<_>>();
    assert_eq!(targets, ["@alpha", "@zeta"]);
}
