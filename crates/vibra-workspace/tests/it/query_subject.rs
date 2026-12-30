//! Query subjects answered over one capture (M3 step 09).
//!
//! `docs/spec/05-tooling.md`, "Workspace queries" and "Command payloads";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q33, Q36, Q37, Q42. The
//! engine resolves the subject against the capture it is handed and renders
//! the payload once: the compact metadata, and one member per include.

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_workspace::query::{
    Include, Member, MemberStatus, MemberValue, QueryOptions, QueryRefusal,
    QueryResult, ResolvedKind, query,
};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::slot::{MATH, MODEL, TWO, captured, tree};
use crate::support::{LIBRARY, TempDir};

fn answer(capture: &WorkspaceCapture, subject: &str) -> QueryResult {
    query(capture, subject, &QueryOptions::default())
        .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"))
}

fn node(path: &str, text: &str, needle: &str, through: &str) -> String {
    let start = text.find(needle).expect("the needle");
    let end = text[start..].find(through).expect("the end") + start + through.len();
    format!("{path}#{start}-{end}")
}

/// `V2-TOOL-query-revision-named`: a query answers from the captured
/// revision, and `@workspace` is the compact payload alone.
#[test]
fn the_workspace_subject_names_the_captured_revision() {
    let directory = tree("query-workspace", &[]);
    let capture = captured(&directory);
    let result = answer(&capture, "@workspace");
    assert_eq!(result.resolved_kind, ResolvedKind::Workspace);
    assert_eq!(result.workspace_revision.as_deref(), capture.revision());
    assert!(result.workspace_revision.is_some());
    assert_eq!(result.identity, None);
    assert_eq!(result.node_id, None);
    assert!(result.metadata.is_empty() && result.expansions.is_empty());
    assert_eq!(
        result.payload().to_string(),
        "{\"subject\":\"@workspace\",\"resolvedKind\":\"workspace\",\"identity\":null,\
         \"metadata\":{\"nodeId\":null,\"identity\":null,\"resolvedKind\":\"workspace\"},\
         \"expansions\":{}}"
    );
}

/// The kind, identity, and node of each subject form: an entity is a
/// declaration named by words; a section (whose node is its operand, and an
/// absent one's none), an import, a test, a block, a
/// module, and a data value are slots, each with the identity of the
/// declaration it lies in, or none; a position names the smallest node.
#[test]
fn each_subject_has_its_kind_identity_and_node() {
    let directory = tree("query-kinds", &[]);
    let capture = captured(&directory);
    let double = answer(&capture, "@app.math.double");
    assert_eq!(double.resolved_kind, ResolvedKind::Entity);
    let identity = double.identity.clone().expect("an identity");
    assert_eq!(identity.kind, "@fn");
    assert!(identity.canonical.starts_with("sha256:"), "{identity:?}");
    assert_eq!(
        double.node_id.as_deref(),
        Some(node("src/app/math.vib", MATH, "fn double", "endfn").as_str())
    );
    let body = answer(&capture, "@app.math.double.do");
    assert_eq!(body.resolved_kind, ResolvedKind::Slot);
    assert_eq!(body.identity.as_ref(), Some(&identity));
    assert_eq!(
        body.node_id.as_deref(),
        Some(node("src/app/math.vib", MATH, "return I32", "(x x)").as_str())
    );
    let absent = answer(&capture, "@app.math.double.requires");
    assert_eq!(absent.resolved_kind, ResolvedKind::Slot);
    assert_eq!(absent.node_id, None);
    let offset = MATH.find("x x)").expect("the argument");
    let position = answer(&capture, &format!("src/app/math.vib:{offset}"));
    assert_eq!(position.resolved_kind, ResolvedKind::Position);
    assert_eq!(position.identity.as_ref(), Some(&identity));
    assert_eq!(
        position.node_id,
        Some(format!("src/app/math.vib#{offset}-{}", offset + 1))
    );
    let import = answer(&capture, "@app.math.str");
    assert_eq!(import.resolved_kind, ResolvedKind::Slot);
    assert_eq!(import.identity, None);
    assert_eq!(
        import.node_id.as_deref(),
        Some(node("src/app/math.vib", MATH, "use", "enduse").as_str())
    );
    let test = answer(&capture, "@tests.math.\"doubles\"");
    assert_eq!(test.resolved_kind, ResolvedKind::Slot);
    assert_eq!(
        test.identity.map(|identity| identity.kind).as_deref(),
        Some("@test")
    );
    let block = answer(&capture, "@app.model.User.impl.\"Printable\"");
    assert_eq!(block.resolved_kind, ResolvedKind::Slot);
    assert_eq!(
        block.node_id.as_deref(),
        Some(node("src/app/model.vib", MODEL, "impl Printable", "endimpl").as_str())
    );
    let user = answer(&capture, "@app.model.User");
    assert_eq!(user.resolved_kind, ResolvedKind::Entity);
    // A block is a declaration with an identity of its own (Q4, Q46): the
    // anchor of its module, owned by `User`, of kind `@impl`, named by its
    // target's canonical text; each member's identity starts with it.
    let block_identity = block.identity.expect("the block's identity");
    assert_eq!(block_identity.kind, "@impl");
    assert_eq!(
        block_identity.canonical,
        vibra_resolve::implementation_identity(
            "t",
            "0.1.0",
            "@app.model",
            "User",
            "Printable"
        )
        .as_str()
    );
    assert_ne!(Some(&block_identity), user.identity.as_ref());
    let member = answer(&capture, "@app.model.User.impl.\"Printable\".render");
    assert_eq!(member.resolved_kind, ResolvedKind::Slot);
    let member_identity = member.identity.expect("the member's identity");
    assert_eq!(member_identity.kind, "@fn");
    assert_ne!(Some(&member_identity), user.identity.as_ref());
    assert_eq!(
        member_identity.canonical,
        format!("{}.render", block_identity.canonical)
    );
    // A position inside the block and outside its members lies in the
    // block.
    let target = MODEL.find("impl Printable").expect("the block") + "impl ".len();
    let inside = answer(&capture, &format!("src/app/model.vib:{target}"));
    assert_eq!(inside.identity.as_ref(), Some(&block_identity));
    let module = answer(&capture, "@app.math");
    assert_eq!(module.resolved_kind, ResolvedKind::Slot);
    assert_eq!(
        module.identity.map(|identity| identity.kind).as_deref(),
        Some("@module")
    );
    assert_eq!(
        module.node_id,
        Some(format!("src/app/math.vib#0-{}", MATH.len()))
    );
    let data = answer(&capture, "@\"project.vibon\".targets.(@app).effects");
    assert_eq!(data.resolved_kind, ResolvedKind::Slot);
    assert_eq!(data.identity, None);
    assert!(
        data.node_id
            .as_deref()
            .is_some_and(|id| id.starts_with("project.vibon#")),
        "{data:?}"
    );
    for subject in ["@app.deep.util", "@app"] {
        let result = answer(&capture, subject);
        assert_eq!(result.resolved_kind, ResolvedKind::Slot, "{subject}");
        assert_eq!(result.node_id, None, "{subject}");
        assert_eq!(result.identity, None, "{subject}");
    }
}

/// `V2-TOOL-query-code-known`: a registered code reads the registry and
/// takes no snapshot, so it answers even where the workspace was not
/// captured, with no revision and `metadata.diagnostic` asked or not.
#[test]
fn a_code_subject_reads_the_registry() {
    let directory = TempDir::project("query-code", "{format = @project.v2}", &[]);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_none());
    let result = answer(&capture, "@type.mismatch");
    assert_eq!(result.resolved_kind, ResolvedKind::DiagnosticCode);
    assert_eq!(result.workspace_revision, None);
    assert_eq!(result.node_id, None);
    let identity = result.identity.clone().expect("the code's identity");
    assert_eq!(
        (identity.kind.as_str(), identity.canonical.as_str()),
        ("@diagnosticCode", "@type.mismatch")
    );
    let [(Include::Diagnostic, member)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    assert_eq!(member.status, MemberStatus::Exact);
    // Every field of the entry; the summary's wording is compiler data, not
    // fixed text (07), so only its presence is asserted.
    let Some(MemberValue::Diagnostic(entry)) = &member.value else {
        panic!("{member:?}");
    };
    assert_eq!(
        (entry.code, entry.level, entry.domain, entry.fix_capability),
        ("@type.mismatch", "@error", "type", "@none")
    );
    assert!(!entry.summary.trim().is_empty());
    let rendered = result.payload().to_string();
    assert!(
        rendered.contains(
            "\"diagnostic\":{\"code\":\"@type.mismatch\",\"level\":\"@error\",\
             \"domain\":\"type\",\"summary\":"
        ) && rendered.contains("\"fixCapability\":\"@none\"}}"),
        "{rendered}"
    );
    for subject in ["@typo.mismatch", "@type.mismatchh"] {
        assert!(
            matches!(
                query(&capture, subject, &QueryOptions::default()),
                Err(QueryRefusal::CaptureFault(_) | QueryRefusal::InvalidInput(_))
            ),
            "{subject}"
        );
    }
    let directory = tree("query-code-other", &[]);
    let capture = captured(&directory);
    let other = query(
        &capture,
        "@app.math.double",
        &QueryOptions {
            include: vec![Include::Diagnostic],
            expand: Vec::new(),
        },
    )
    .expect("answered");
    assert_eq!(
        other.metadata,
        [(Include::Diagnostic, Member::unavailable())]
    );
    for subject in ["@typo.mismatch", "@type.mismatchh"] {
        assert!(
            matches!(
                query(&capture, subject, &QueryOptions::default()),
                Err(QueryRefusal::InvalidInput(_))
            ),
            "{subject}"
        );
    }
}

/// `V2-TOOL-query-index-at-entity`: the `index` member answers at an entity subject with the
/// index of the local package, which describes the workspace and not the
/// subject (05, "Index records").
#[test]
fn the_index_include_answers_at_an_entity() {
    let directory = tree("query-index-at-entity", &[]);
    let capture = captured(&directory);
    let result = query(
        &capture,
        "@app.math.double",
        &QueryOptions {
            include: vec![Include::Index],
            expand: Vec::new(),
        },
    )
    .expect("answered");
    assert_eq!(result.metadata.len(), 1);
    assert_ne!(result.metadata[0].1, Member::unavailable());
    assert!(
        result
            .payload()
            .to_string()
            .contains("\"index\":{\"format\":\"@index.v2\"")
    );
}

/// Q42: an ambiguous part is one `@tool.invalidPlan` with no primary
/// location and each candidate related in source order; a part that
/// selects nothing is invalid input with no diagnostic.
#[test]
fn an_ambiguous_subject_relates_each_candidate() {
    let directory = tree("query-ambiguous", &[("src/app/two.vib", TWO)]);
    let capture = captured(&directory);
    let Err(QueryRefusal::Ambiguous(diagnostic)) =
        query(&capture, "@app.two.str", &QueryOptions::default())
    else {
        panic!("ambiguous");
    };
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolInvalidPlan);
    assert_eq!(diagnostic.source_id(), None);
    let related = diagnostic
        .related()
        .iter()
        .map(|related| (related.source_id.as_deref(), related.span))
        .collect::<Vec<_>>();
    let import_end = TWO.find("enduse").expect("enduse") + "enduse".len();
    let fn_start = TWO.find("fn str").expect("fn");
    let fn_end = TWO.find("endfn").expect("endfn") + "endfn".len();
    assert_eq!(
        related,
        [
            (Some("src/app/two.vib"), ByteSpan::new(0, import_end)),
            (Some("src/app/two.vib"), ByteSpan::new(fn_start, fn_end)),
        ]
    );
    assert!(matches!(
        query(&capture, "@app.math.nope", &QueryOptions::default()),
        Err(QueryRefusal::InvalidInput(_))
    ));
}

/// `V2-TOOL-query-capture-fault`: a project that does not decode answers
/// the capture's diagnostics, and no subject but a code is resolved.
#[test]
fn a_capture_fault_answers_the_capture_diagnostics() {
    let directory = TempDir::project(
        "query-fault",
        "{format = @project.v2 package = {name = \"t\"}}",
        &[],
    );
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.revision().is_none());
    for subject in ["@workspace", "@app.math.double", "src/app/main.vib:0"] {
        let Err(QueryRefusal::CaptureFault(diagnostics)) =
            query(&capture, subject, &QueryOptions::default())
        else {
            panic!("{subject}: a capture fault");
        };
        assert_eq!(diagnostics, capture.diagnostics(), "{subject}");
        assert!(!diagnostics.is_empty());
    }
}

/// `V2-TOOL-query-nesting-limit`: a snapshot holding a document past the
/// source nesting limit answers the limit alone; the revision was taken.
#[test]
fn a_snapshot_past_the_nesting_limit_answers_the_limit_alone() {
    let depth = 1_025;
    let module = format!(
        "let x: I32 be {}1i32{} endlet\n",
        "do ".repeat(depth),
        " enddo".repeat(depth)
    );
    let directory =
        TempDir::project("query-nesting", LIBRARY, &[("src/app/main.vib", &module)]);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.revision().is_some());
    let Err(QueryRefusal::LimitExceeded(diagnostics)) =
        query(&capture, "@workspace", &QueryOptions::default())
    else {
        panic!("the limit");
    };
    let codes = diagnostics
        .iter()
        .map(vibra_diagnostics::Diagnostic::code)
        .collect::<Vec<_>>();
    assert_eq!(codes, [DiagnosticCode::ToolLimitExceeded]);
}

/// The tree of the step 27 review's probes RQ-07, RQ-08, RQ-10, and RQ-11.
pub(crate) const PROBE: &str = "use @std.io.StdoutText enduse\n\n\
interface Printable\n  fn render takes {value: Self} returns text: Str endfn\nendinterface\n\n\
type User of {name: Str}\n  visibility @public\n  impl Printable\n    \
fn render takes {value: Self} returns text: Str do\n      return value.name\n    endfn\n  \
endimpl\nendtype\n\n\
// leading comment of one\n\
fn one returns r: I32 do return 1i32 endfn // trailing\n\n\
proc quiet returns r: Void performs {} do return void endproc\n\n\
fn bare returns r: Void do\n  // only a comment\n  return void\nendfn\n";

/// The rendered payload of `subject` over `capture` with `include`.
fn payload(capture: &WorkspaceCapture, subject: &str, include: &[Include]) -> String {
    let options = QueryOptions {
        include: include.to_vec(),
        ..QueryOptions::default()
    };
    query(capture, subject, &options)
        .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"))
        .payload()
        .to_string()
}

/// RQ-10 (step 27 review): a present section's node is its operand, the
/// node `edit replace` takes, so the payload's `nodeId` and the span of
/// `source` are one span; an absent section has a place and no node, so its
/// `nodeId` is `null` and `source` holds the empty place with empty text.
/// The three absent sections of `one` share the place after its `returns`.
#[test]
fn a_section_names_its_operand_and_an_absent_one_no_node() {
    let directory =
        TempDir::project("query-sections", LIBRARY, &[("src/app/model.vib", PROBE)]);
    let capture = captured(&directory);
    let one = PROBE.find("fn one").expect("one");
    let bare = PROBE.find("fn bare").expect("bare");
    let place = one + "fn one returns r: I32".len();
    let operand = |from: usize, text: &'static str| {
        let start = PROBE[from..].find(text).expect("the operand") + from;
        (start, start + text.len(), text)
    };
    for section in ["requires", "ensures", "visibility"] {
        let subject = format!("@app.model.one.{section}");
        let answer = payload(&capture, &subject, &[Include::Source]);
        assert!(answer.contains("\"nodeId\":null"), "{subject}: {answer}");
        assert!(
            answer.contains(&format!(
                "\"source\":{{\"span\":{{\"sourceId\":\"src/app/model.vib\",\"start\":{place},\"end\":{place},"
            )),
            "{subject}: {answer}"
        );
        assert!(answer.contains("\"text\":\"\"}"), "{subject}: {answer}");
    }
    for (subject, (start, end, text)) in [
        ("@app.model.one.do", operand(one, "return 1i32")),
        ("@app.model.bare.do", operand(bare, "return void")),
    ] {
        let answer = payload(&capture, subject, &[Include::Source]);
        assert!(
            answer.contains(&format!("\"nodeId\":\"src/app/model.vib#{start}-{end}\"")),
            "{subject}: {answer}"
        );
        assert!(
            answer.contains(&format!(
                "\"source\":{{\"span\":{{\"sourceId\":\"src/app/model.vib\",\"start\":{start},\"end\":{end},"
            )),
            "{subject}: {answer}"
        );
        assert!(
            answer.contains(&format!("\"text\":\"{text}\"}}")),
            "{subject}: {answer}"
        );
    }
}

/// The JSON value after the first `"key":` that follows `after` in
/// `payload`, up to its comma: a `nodeId`, a string or `null`.
fn node_after(payload: &str, after: &str) -> String {
    let start = payload.find(after).expect("the member") + after.len();
    let rest = &payload[start..];
    let value =
        &rest[rest.find("\"nodeId\":").expect("a nodeId") + "\"nodeId\":".len()..];
    value[..value.find(',').expect("the end")].to_owned()
}

/// Follow-up of the step 27 review: an answer has one node at every kind of
/// subject that names one. The payload's `nodeId` and `context`'s are one:
/// at an entity the declaration, whose role and identity `context` holds;
/// at a slot its node; at a position its fact node.
#[test]
fn the_payload_and_context_name_one_node() {
    let directory =
        TempDir::project("query-one-node", LIBRARY, &[("src/app/model.vib", PROBE)]);
    let capture = captured(&directory);
    let one = PROBE.find("fn one").expect("one");
    let declaration = format!(
        "\"src/app/model.vib#{one}-{}\"",
        PROBE[one..].find("endfn").expect("endfn") + one + "endfn".len()
    );
    let literal = PROBE.find("1i32").expect("the literal");
    for (subject, node) in [
        ("@app.model.one".to_owned(), Some(declaration)),
        ("@app.model.one.do".to_owned(), None),
        (format!("src/app/model.vib:{literal}"), None),
    ] {
        let answer = payload(&capture, &subject, &[Include::Context]);
        let metadata = node_after(&answer, "\"metadata\":");
        assert_ne!(metadata, "null", "{subject}: {answer}");
        assert_eq!(
            metadata,
            node_after(&answer, "\"context\":"),
            "{subject}: {answer}"
        );
        if let Some(node) = node {
            assert_eq!(metadata, node, "{subject}: {answer}");
            assert!(
                answer.contains(
                    "\"role\":{\"status\":\"exact\",\"value\":\"@declaration\"}"
                ),
                "{subject}: {answer}"
            );
        }
    }
}
