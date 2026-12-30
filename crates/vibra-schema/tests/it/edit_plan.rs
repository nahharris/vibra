//! M3 step 11: the JSON form of an edit plan and of the `edit` payload
//! (`urn:vibra:schema:v2:editPlan`, `urn:vibra:schema:v2:edit`;
//! `docs/spec/05-tooling.md`, "Transactional edit plans" and "Command
//! payloads"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q9, Q28, Q47,
//! Q49).
//!
//! The fixture plans here are the documents of the fixture plans of
//! `vibra_workspace::edit::plan::fixtures`, field for field: the same
//! documents, operations, spans, and kinds, with identities that are
//! well-formed digests. This crate does not depend on the workspace engine,
//! so the digests themselves are checked there.

use serde_json::{Value, json};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, ChangeDocument, CommandOutcome,
    DiagnosticDocument, EDIT_PLAN_SCHEMA_ID, EditDocument, EditPayload,
    EditPlanDocument, Envelope, Limits, OperationDocument, Payload, PlanDocumentRecord,
    PostconditionDocument, PostconditionKindDocument, SpanDocument, Status,
    SyntaxIdentityDocument, UseDocument, VoidedRecord, validate_against,
    validate_command_result,
};

const EDIT_SCHEMA_ID: &str = "urn:vibra:schema:v2:edit";

const MATH: &str = "fn double takes {x: U8} returns r: U8 do return x + x endfn\n\
fn quad takes {x: U8} returns r: U8 do return double(x) + double(x) endfn\n";
const MAIN: &str =
    "use @app.math.double enduse\nfn main returns r: I32 do return 0i32 endfn\n";
const TEXT: &str = "fn shout returns r: I32 do return 1i32 endfn\n";
const IO: &str = "proc log returns r: I32 performs {} do return 0i32 endproc\n";
const PROJECT: &str = "{format = @project.v2 package = {name = \"gate\" version = \"0.1.0\"} \
targets = [{name = @gate kind = @program root = \"src/gate\" entry = @gate.main.main effects = [] \
grants = {store = {provider = @std.fs.dir path = \"data\"}}}] dependencies = [=]}\n";

/// A well-formed digest named by `label`: 64 hexadecimal digits of an FNV-1a
/// hash of the label, repeated.
fn id(label: &str) -> String {
    let hash = label.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("sha256:{}", format!("{hash:016x}").repeat(4))
}

fn edit(
    path: &str,
    text: &str,
    (start, end): (usize, usize),
    replacement: &str,
    kind: &str,
) -> EditDocument {
    EditDocument {
        path: path.to_owned(),
        span: SpanDocument::render(
            ByteSpan::new(start, end),
            &LineIndex::new(text),
            Some(path),
        ),
        replacement: replacement.to_owned(),
        syntax_identity: SyntaxIdentityDocument {
            node_id: format!("{path}#{start}-{end}"),
            syntax_kind: kind.to_owned(),
        },
        fingerprint: id(&format!("{path}#{start}-{end}")),
    }
}

fn document(path: &str, change: ChangeDocument) -> PlanDocumentRecord {
    PlanDocumentRecord {
        path: path.to_owned(),
        change,
        revision: (change != ChangeDocument::Created).then(|| id(path)),
        written: false,
        durable: false,
    }
}

fn plan(
    operations: Vec<OperationDocument>,
    documents: Vec<PlanDocumentRecord>,
    edits: Vec<EditDocument>,
) -> EditPlanDocument {
    EditPlanDocument {
        schema_version: 2,
        tool_version: "0.0.1".to_owned(),
        workspace_revision: Some(id("workspace")),
        operations,
        documents,
        edits,
        resulting_diagnostics: Vec::new(),
        postconditions: Vec::new(),
        voids: Vec::new(),
        complete: true,
    }
}

fn fact(
    declaration: &str,
    kind: PostconditionKindDocument,
    before: Option<&str>,
    after: Option<&str>,
) -> PostconditionDocument {
    PostconditionDocument {
        declaration: id(declaration),
        kind,
        subject: None,
        before: before.map(str::to_owned),
        after: after.map(str::to_owned),
        uses: None,
    }
}

fn witness(declaration: &str, uses: Vec<UseDocument>) -> PostconditionDocument {
    PostconditionDocument {
        uses: Some(uses),
        ..fact(
            declaration,
            PostconditionKindDocument::Witness,
            Some(&id(&format!("witness {declaration} before"))),
            Some(&id(&format!("witness {declaration} after"))),
        )
    }
}

fn recipe() -> PostconditionDocument {
    PostconditionDocument {
        subject: Some("@gate.store".to_owned()),
        ..fact(
            "gate.main.main",
            PostconditionKindDocument::Recipe,
            Some(&id("recipe store data")),
            Some(&id("recipe store cache")),
        )
    }
}

fn change(site: u64, before: Option<&str>, after: Option<&str>) -> UseDocument {
    UseDocument {
        site,
        before: before.map(id),
        after: after.map(id),
    }
}

fn cause(kind: ApprovalCauseKind, subject: &str) -> ApprovalCause {
    ApprovalCause {
        kind,
        subject: subject.to_owned(),
    }
}

fn gate_voided(causes: Vec<ApprovalCause>) -> VoidedRecord {
    VoidedRecord {
        target: "@gate".to_owned(),
        identity: id("approval gate"),
        causes,
    }
}

fn p() -> EditPlanDocument {
    plan(
        vec![OperationDocument::Replace {
            subject: "@app.math.double.do".to_owned(),
            text: "return x * 2u8".to_owned(),
        }],
        vec![document("src/app/math.vib", ChangeDocument::Changed)],
        vec![edit(
            "src/app/math.vib",
            MATH,
            (41, 53),
            "return x * 2u8",
            "@block",
        )],
    )
}

fn s() -> EditPlanDocument {
    let math = "src/app/math.vib";
    let mut plan = plan(
        vec![
            OperationDocument::Rename {
                subject: "@app.math.double".to_owned(),
                name: "twice".to_owned(),
            },
            OperationDocument::Imports {
                path: "src/app/main.vib".to_owned(),
            },
        ],
        vec![
            document("src/app/main.vib", ChangeDocument::Changed),
            document(math, ChangeDocument::Changed),
        ],
        vec![
            edit(
                "src/app/main.vib",
                MAIN,
                (4, 20),
                "@app.math.twice",
                "@atom",
            ),
            edit(math, MATH, (3, 9), "twice", "@name"),
            edit(math, MATH, (106, 112), "twice", "@name"),
            edit(math, MATH, (118, 124), "twice", "@name"),
        ],
    );
    plan.postconditions = vec![
        witness(
            "app.main.main",
            vec![change(1, Some("app.math.double"), None)],
        ),
        fact(
            "app.math.double",
            PostconditionKindDocument::Claim,
            Some(&id("claim double")),
            Some(&id("claim twice")),
        ),
        witness(
            "app.math.double",
            vec![change(2, None, Some("app.math.twice"))],
        ),
        witness(
            "app.math.quad",
            vec![
                change(14, Some("app.math.double"), Some("app.math.twice")),
                change(19, Some("app.math.double"), Some("app.math.twice")),
            ],
        ),
    ];
    plan
}

fn c() -> EditPlanDocument {
    let mut created = edit("src/app/text.vib", "", (0, 0), TEXT, "@module");
    created.fingerprint = id("");
    plan(
        vec![
            OperationDocument::Insert {
                subject: "@app.text".to_owned(),
                text: TEXT.to_owned(),
            },
            OperationDocument::Remove {
                subject: "@app.old".to_owned(),
            },
        ],
        vec![
            document("src/app/old.vib", ChangeDocument::Removed),
            document("src/app/text.vib", ChangeDocument::Created),
        ],
        vec![created],
    )
}

fn binding_plan() -> EditPlanDocument {
    plan(
        vec![OperationDocument::Replace {
            subject: "@\"project.vibon\".targets.(@gate).grants.store.path".to_owned(),
            text: "\"cache\"".to_owned(),
        }],
        vec![document("project.vibon", ChangeDocument::Changed)],
        vec![edit(
            "project.vibon",
            PROJECT,
            (197, 203),
            "\"cache\"",
            "@string",
        )],
    )
}

fn v() -> EditPlanDocument {
    let mut plan = binding_plan();
    plan.voids = vec![gate_voided(vec![
        cause(ApprovalCauseKind::File, "project.vibon"),
        cause(ApprovalCauseKind::Binding, "@gate.store"),
    ])];
    plan
}

fn r() -> EditPlanDocument {
    let mut plan = binding_plan();
    plan.postconditions = vec![recipe()];
    plan
}

fn l() -> EditPlanDocument {
    let mut plan = plan(
        vec![OperationDocument::Replace {
            subject: "@app.io.log.performs".to_owned(),
            text: "performs {Console}".to_owned(),
        }],
        vec![document("src/app/io.vib", ChangeDocument::Changed)],
        vec![edit(
            "src/app/io.vib",
            IO,
            (24, 35),
            "performs {Console}",
            "@performs",
        )],
    );
    plan.postconditions = vec![
        fact(
            "app.io.log",
            PostconditionKindDocument::Ceiling,
            Some("{}"),
            Some("{Console}"),
        ),
        fact(
            "app.io.log",
            PostconditionKindDocument::Claim,
            Some(&id("claim log before")),
            Some(&id("claim log after")),
        ),
    ];
    plan
}

fn incomplete_diagnostic() -> DiagnosticDocument {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ProjectOverlappingTargetRoots,
        ByteSpan::new(0, 1),
        "the roots of two targets overlap",
    )
    .with_source_id("project.vibon");
    DiagnosticDocument::render(&diagnostic, &LineIndex::new(PROJECT)).expect("renders")
}

fn i() -> EditPlanDocument {
    let mut plan = binding_plan();
    plan.resulting_diagnostics = vec![incomplete_diagnostic()];
    plan.voids = vec![gate_voided(vec![cause(
        ApprovalCauseKind::File,
        "project.vibon",
    )])];
    plan.complete = false;
    plan
}

fn w() -> EditPlanDocument {
    let mut plan = s();
    if let Some(first) = plan.documents.first_mut() {
        first.written = true;
        first.durable = true;
    }
    plan
}

fn f() -> EditPlanDocument {
    let mut plan = w();
    if let Some(second) = plan.documents.get_mut(1) {
        second.written = true;
    }
    plan
}

fn fixtures() -> [(&'static str, EditPlanDocument); 9] {
    [
        ("P", p()),
        ("S", s()),
        ("C", c()),
        ("V", v()),
        ("R", r()),
        ("L", l()),
        ("I", i()),
        ("W", w()),
        ("F", f()),
    ]
}

fn json_of(plan: &EditPlanDocument) -> Value {
    serde_json::to_value(plan).expect("serializes")
}

fn payload_of(plan: EditPlanDocument) -> EditPayload {
    let applied = plan.documents.iter().all(|document| document.written);
    let written = plan.documents.iter().any(|document| document.written);
    EditPayload {
        plan: Some(plan),
        applied,
        resulting_revision: (applied || written).then(|| id("resulting")),
    }
}

fn limits() -> Limits {
    Limits {
        profile: "m1Default".to_owned(),
        reached: Vec::new(),
        complete: true,
    }
}

fn io_error() -> DiagnosticDocument {
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ModuleIoError,
        ByteSpan::empty_at(0),
        "the directory flush failed",
    )
    .with_source_id("src/app/math.vib");
    DiagnosticDocument::render(&diagnostic, &LineIndex::new(MATH)).expect("renders")
}

/// The envelope of `edit plan` carrying `payload`: a preview or a complete
/// write answers `@command.ok`, a write that stopped answers
/// `@command.operationalFailure` with its `@module.ioError`.
fn envelope_of(payload: EditPayload) -> Envelope {
    let stopped = payload.plan.as_ref().is_some_and(|plan| {
        plan.documents
            .iter()
            .any(|document| document.written && !document.durable)
            || (!payload.applied
                && plan.documents.iter().any(|document| document.written))
    });
    let (status, result) = if stopped {
        (Status::Unknown, CommandOutcome::OperationalFailure)
    } else {
        (Status::Passed, CommandOutcome::Ok)
    };
    let mut envelope = Envelope::new("0.0.1", "edit plan", status, result, limits());
    envelope.workspace_revision = Some(id("workspace"));
    if stopped {
        envelope.diagnostics.push(io_error());
    }
    envelope.payload = Payload::Edit(Box::new(payload));
    envelope
}

fn refused(id: &str, value: &Value) -> bool {
    validate_against(id, value).is_err()
}

/// `V2-TOOL-edit-plan-schema`: each fixture plan rendered to JSON validates
/// against `urn:vibra:schema:v2:editPlan`, and its `edit` payload validates
/// alone and in an envelope.
#[test]
fn every_fixture_plan_validates_alone_and_in_an_envelope() {
    for (letter, plan) in fixtures() {
        let document = json_of(&plan);
        validate_against(EDIT_PLAN_SCHEMA_ID, &document)
            .unwrap_or_else(|error| panic!("{letter}: {error}"));
        assert_eq!(document["schemaVersion"], json!(2), "{letter}");
        let payload = payload_of(plan);
        let value = serde_json::to_value(&payload).expect("serializes");
        validate_against(EDIT_SCHEMA_ID, &value)
            .unwrap_or_else(|error| panic!("{letter}: {error}"));
        let envelope = envelope_of(payload);
        envelope
            .to_validated_value()
            .unwrap_or_else(|error| panic!("{letter}: {error}"));
    }
    let keys = json_of(&s())
        .as_object()
        .expect("an object")
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    let mut expected = [
        "schemaVersion",
        "toolVersion",
        "workspaceRevision",
        "operations",
        "documents",
        "edits",
        "resultingDiagnostics",
        "postconditions",
        "voids",
        "complete",
    ]
    .map(str::to_owned)
    .to_vec();
    expected.sort();
    let mut keys = keys;
    keys.sort();
    assert_eq!(keys, expected);
    let operations = json_of(&s())["operations"].clone();
    assert_eq!(
        operations,
        json!([
            {"kind": "@rename", "subject": "@app.math.double", "name": "twice"},
            {"kind": "@imports", "path": "src/app/main.vib"}
        ])
    );
    let edit = json_of(&p())["edits"][0].clone();
    assert_eq!(
        edit["syntaxIdentity"]["nodeId"],
        json!("src/app/math.vib#41-53")
    );
    assert_eq!(edit["span"]["start"], json!(41));
    assert_eq!(edit["span"]["end"], json!(53));
    assert_eq!(edit["span"]["sourceId"], json!("src/app/math.vib"));
}

/// The fixture `C` in JSON: the created document has `change: @created`, a
/// `null` revision, and the edit at `#0-0`; the removed one is `@removed`
/// with its revision. A created document with a revision, and a changed one
/// without, are refused.
#[test]
fn a_created_document_has_no_revision() {
    let document = json_of(&c());
    assert_eq!(
        document["documents"],
        json!([
            {"path": "src/app/old.vib", "change": "@removed", "revision": id("src/app/old.vib"), "written": false, "durable": false},
            {"path": "src/app/text.vib", "change": "@created", "revision": null, "written": false, "durable": false}
        ])
    );
    assert_eq!(
        document["edits"][0]["syntaxIdentity"]["nodeId"],
        json!("src/app/text.vib#0-0")
    );
    let mut revised = document.clone();
    revised["documents"][1]["revision"] = json!(id("text"));
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &revised));
    let mut unrevised = document;
    unrevised["documents"][0]["revision"] = Value::Null;
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &unrevised));
}

/// `V2-TOOL-edit-plan-written` (Q47): `S` previews with every document
/// neither written nor durable; `W` has the first written and durable, the
/// second neither, and `applied: false`; `F` has both written, the first
/// durable, the second not, and `applied: true`. The schema requires
/// `written` and `durable` on every document, refuses a durable document
/// not written, and relates `applied` to the documents.
#[test]
fn every_document_states_what_was_committed() {
    let bits = |plan: &EditPlanDocument| {
        json_of(plan)["documents"]
            .as_array()
            .expect("a list")
            .iter()
            .map(|document| (document["written"].clone(), document["durable"].clone()))
            .collect::<Vec<_>>()
    };
    let no = (json!(false), json!(false));
    let yes = (json!(true), json!(true));
    assert_eq!(bits(&s()), [no.clone(), no.clone()]);
    assert_eq!(bits(&w()), [yes.clone(), no]);
    assert_eq!(bits(&f()), [yes, (json!(true), json!(false))]);

    let interrupted = payload_of(w());
    assert!(!interrupted.applied);
    let unflushed = payload_of(f());
    assert!(unflushed.applied);
    let mut lying = serde_json::to_value(&interrupted).expect("serializes");
    validate_against(EDIT_SCHEMA_ID, &lying).expect("not applied");
    lying["applied"] = json!(true);
    assert!(
        refused(EDIT_SCHEMA_ID, &lying),
        "applied with a document not written"
    );
    let mut hiding = serde_json::to_value(&unflushed).expect("serializes");
    validate_against(EDIT_SCHEMA_ID, &hiding).expect("applied");
    hiding["applied"] = json!(false);
    assert!(
        refused(EDIT_SCHEMA_ID, &hiding),
        "not applied with every document written"
    );
    // A plan with no document has every document written: it is applied
    // and states its revision, in a preview as after a write, unless the
    // command was refused, which writes nothing (RE-04).
    let mut empty = s();
    empty.documents.clear();
    let nothing = payload_of(empty);
    assert!(nothing.applied);
    let mut unchanged = serde_json::to_value(&nothing).expect("serializes");
    validate_against(EDIT_SCHEMA_ID, &unchanged).expect("applied with no document");
    unchanged["applied"] = json!(false);
    unchanged["resultingRevision"] = Value::Null;
    validate_against(EDIT_SCHEMA_ID, &unchanged).expect("refused with no document");
    for field in ["written", "durable"] {
        let mut missing = json_of(&s());
        missing["documents"][0]
            .as_object_mut()
            .expect("an object")
            .remove(field);
        assert!(refused(EDIT_PLAN_SCHEMA_ID, &missing), "{field}");
    }
    let mut durable = json_of(&s());
    durable["documents"][0]["durable"] = json!(true);
    assert!(
        refused(EDIT_PLAN_SCHEMA_ID, &durable),
        "durable but not written"
    );
}

/// `V2-TOOL-edit-plan-voids-causes` (Q9, Q49, Q61): the void of `V` holds
/// `@file` then `@binding`; each of the five kinds validates in a void and a
/// sixth is refused; a void with no cause is refused.
#[test]
fn a_void_holds_one_cause_or_more_of_the_five_kinds() {
    let document = json_of(&v());
    assert_eq!(
        document["voids"],
        json!([{
            "target": "@gate",
            "identity": id("approval gate"),
            "causes": [
                {"kind": "@file", "subject": "project.vibon"},
                {"kind": "@binding", "subject": "@gate.store"}
            ]
        }])
    );
    for kind in ["@file", "@binding", "@claim", "@selection", "@toolchain"] {
        let mut one = document.clone();
        one["voids"][0]["causes"] = json!([{"kind": kind, "subject": "x"}]);
        validate_against(EDIT_PLAN_SCHEMA_ID, &one)
            .unwrap_or_else(|error| panic!("{kind}: {error}"));
    }
    let mut sixth = document.clone();
    sixth["voids"][0]["causes"] = json!([{"kind": "@source", "subject": "x"}]);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &sixth));
    let mut none = document.clone();
    none["voids"][0]["causes"] = json!([]);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &none));
    let mut extra = document;
    extra["voids"][0]["causes"][0]["extra"] = json!(1);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &extra));
}

/// The fixtures `R`, `L`, and `I` in JSON: the recipe names its leaf as
/// `subject`; the ceiling carries the two rows' canonical texts; the
/// incomplete plan has no postcondition, the capture's diagnostic, and one
/// void with the one cause `@file`. An incomplete plan with a postcondition,
/// and a plan of no snapshot that claims completeness, are refused.
#[test]
fn the_fixtures_r_l_and_i_in_json() {
    let recipe = json_of(&r())["postconditions"][0].clone();
    assert_eq!(recipe["kind"], json!("@recipe"));
    assert_eq!(recipe["subject"], json!("@gate.store"));
    assert_eq!(recipe["uses"], Value::Null);
    let ceiling = json_of(&l())["postconditions"][0].clone();
    assert_eq!(ceiling["kind"], json!("@ceiling"));
    assert_eq!(ceiling["before"], json!("{}"));
    assert_eq!(ceiling["after"], json!("{Console}"));
    let incomplete = json_of(&i());
    assert_eq!(incomplete["complete"], json!(false));
    assert_eq!(incomplete["postconditions"], json!([]));
    assert_eq!(
        incomplete["resultingDiagnostics"][0]["code"],
        json!("@project.overlappingTargetRoots")
    );
    assert_eq!(
        incomplete["voids"][0]["causes"],
        json!([{"kind": "@file", "subject": "project.vibon"}])
    );
    let mut claimed = incomplete.clone();
    claimed["postconditions"] = json!([recipe]);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &claimed));
    let mut no_snapshot = json_of(&p());
    no_snapshot["workspaceRevision"] = Value::Null;
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &no_snapshot));
    no_snapshot["complete"] = json!(false);
    validate_against(EDIT_PLAN_SCHEMA_ID, &no_snapshot)
        .expect("no snapshot, incomplete");
}

/// exhausted form (Q28): the exhausted payload of an applied plan is
/// `{plan: null, applied: true, resultingRevision}` and validates; the
/// exhausted envelope of a preview carries `{plan: null, applied: false,
/// resultingRevision: null}` and validates.
#[test]
fn the_exhausted_payload_keeps_the_commit_fields() {
    let applied = payload_of(f());
    let revision = applied.resulting_revision.clone().expect("a revision");
    let exhausted = applied.exhausted();
    let value = serde_json::to_value(&exhausted).expect("serializes");
    assert_eq!(
        value,
        json!({"plan": null, "applied": true, "resultingRevision": revision})
    );
    validate_against(EDIT_SCHEMA_ID, &value).expect("validates");

    let preview = envelope_of(payload_of(s()));
    let limit = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        "the output exceeds outputBytes",
    );
    let diagnostic =
        DiagnosticDocument::render(&limit, &LineIndex::new("")).expect("renders");
    let envelope = preview.exhausted("outputBytes", diagnostic);
    let document = envelope.to_validated_value().expect("validates");
    assert_eq!(
        document["payload"],
        json!({"plan": null, "applied": false, "resultingRevision": null})
    );
    assert!(serde_json::to_string(&document).expect("serializes").len() < 4096);
}

/// postconditions of every kind (05): one postcondition of each of the seven
/// kinds validates, `@ceiling` and `@effects` with their rows' canonical
/// texts as `before` and `after`; `uses` belongs to `@witness` and `subject`
/// to `@recipe` alone.
#[test]
fn a_postcondition_of_every_kind_validates() {
    let mut plan = p();
    plan.postconditions = vec![
        fact(
            "a",
            PostconditionKindDocument::Admission,
            Some("[@std.io.Console]"),
            Some("[]"),
        ),
        fact(
            "a",
            PostconditionKindDocument::Ceiling,
            Some("{}"),
            Some("{Console}"),
        ),
        fact(
            "a",
            PostconditionKindDocument::Claim,
            Some(&id("c0")),
            Some(&id("c1")),
        ),
        fact(
            "a",
            PostconditionKindDocument::Effects,
            Some("{Console}"),
            Some("{Console, Clock}"),
        ),
        fact(
            "a",
            PostconditionKindDocument::Nominal,
            None,
            Some(&id("n1")),
        ),
        recipe(),
        witness("a", vec![change(0, Some("x"), None)]),
    ];
    let document = json_of(&plan);
    validate_against(EDIT_PLAN_SCHEMA_ID, &document).expect("validates");
    let kinds = document["postconditions"]
        .as_array()
        .expect("a list")
        .iter()
        .map(|postcondition| postcondition["kind"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            "@admission",
            "@ceiling",
            "@claim",
            "@effects",
            "@nominal",
            "@recipe",
            "@witness"
        ]
        .map(|kind| json!(kind))
    );
    assert_eq!(document["postconditions"][1]["before"], json!("{}"));
    assert_eq!(
        document["postconditions"][3]["after"],
        json!("{Console, Clock}")
    );
    assert_eq!(document["postconditions"][4]["before"], Value::Null);
    let mut unavailable = document.clone();
    unavailable["postconditions"][6]["uses"][0]["after"] = json!("@unavailable");
    validate_against(EDIT_PLAN_SCHEMA_ID, &unavailable).expect("an unavailable side");

    for (index, field, wrong) in [
        (6, "uses", Value::Null),
        (2, "uses", json!([])),
        (5, "subject", Value::Null),
        (2, "subject", json!("@gate.store")),
    ] {
        let mut changed = document.clone();
        changed["postconditions"][index][field] = wrong;
        assert!(refused(EDIT_PLAN_SCHEMA_ID, &changed), "{index} {field}");
    }
    let mut kind = document.clone();
    kind["postconditions"][0]["kind"] = json!("@identity");
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &kind));
    let mut sideless = document;
    sideless["postconditions"][6]["uses"][0]["before"] = Value::Null;
    assert!(
        refused(EDIT_PLAN_SCHEMA_ID, &sideless),
        "a use that changes nothing"
    );
}

/// schema rejects an unknown field (05: "Unknown input fields and versions
/// are rejected"; "each `subject` an atom"): a plan with `extra: 1`, an
/// operation of an unknown `kind`, an operation whose `subject` is not an
/// atom, and another version are each refused.
#[test]
fn the_schema_refuses_what_it_does_not_know() {
    let document = json_of(&p());
    validate_against(EDIT_PLAN_SCHEMA_ID, &document).expect("validates");
    let mut extra = document.clone();
    extra["extra"] = json!(1);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &extra));
    let mut kind = document.clone();
    kind["operations"][0]["kind"] = json!("@move");
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &kind));
    for subject in ["app.math.double.do", "@", ""] {
        let mut word = document.clone();
        word["operations"][0]["subject"] = json!(subject);
        assert!(refused(EDIT_PLAN_SCHEMA_ID, &word), "{subject:?}");
    }
    let mut version = document.clone();
    version["schemaVersion"] = json!(3);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &version));
    let mut operation_field = document.clone();
    operation_field["operations"][0]["name"] = json!("twice");
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &operation_field));
    let mut edit_field = document;
    edit_field["edits"][0]["extra"] = json!(1);
    assert!(refused(EDIT_PLAN_SCHEMA_ID, &edit_field));
    let mut payload = serde_json::to_value(payload_of(p())).expect("serializes");
    payload["extra"] = json!(1);
    assert!(refused(EDIT_SCHEMA_ID, &payload));
}

/// The envelope routes the `edit` payload: an `edit` line that planned
/// carries it and refuses the empty payload; an unavailable one, and invalid
/// input, carry the empty payload and refuse it.
#[test]
fn the_envelope_routes_the_edit_payload() {
    let preview = envelope_of(payload_of(p()));
    let mut value = serde_json::to_value(&preview).expect("serializes");
    validate_command_result(&value).expect("validates");
    value["payload"] = json!({});
    assert!(validate_command_result(&value).is_err());
    let mut unavailable = Envelope::new(
        "0.0.1",
        "edit replace",
        Status::Unsupported,
        CommandOutcome::Unavailable,
        limits(),
    );
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolUnavailable,
        ByteSpan::empty_at(0),
        "unavailable",
    );
    unavailable.diagnostics.push(
        DiagnosticDocument::render(&diagnostic, &LineIndex::new("")).expect("renders"),
    );
    let mut value = serde_json::to_value(&unavailable).expect("serializes");
    validate_command_result(&value).expect("the empty payload");
    value["payload"] = serde_json::to_value(payload_of(p())).expect("serializes");
    assert!(validate_command_result(&value).is_err());
}

/// `ATK-fix-edit-applied-revision-forms` (RE-01): an applied payload states
/// the revision of the tree its write produced, and `null` when that tree
/// has no snapshot; both forms validate, and an applied payload with a
/// document not written is refused in both.
#[test]
fn an_applied_payload_states_a_revision_or_none() {
    let applied = payload_of(f());
    let revised = serde_json::to_value(&applied).expect("serializes");
    assert!(revised["resultingRevision"].is_string());
    validate_against(EDIT_SCHEMA_ID, &revised).expect("applied with a revision");
    let mut unrevised = revised.clone();
    unrevised["resultingRevision"] = Value::Null;
    validate_against(EDIT_SCHEMA_ID, &unrevised).expect("applied with no snapshot");
    for mut form in [revised, unrevised] {
        form["plan"]["documents"][1]["written"] = json!(false);
        form["plan"]["documents"][1]["durable"] = json!(false);
        assert!(
            refused(EDIT_SCHEMA_ID, &form),
            "applied with a document not written"
        );
    }
}
