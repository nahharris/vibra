//! `vibra query` (M3 step 09): every envelope of the step's rows validates
//! against the command-result schema with the query payload, and each
//! refusal has its result, exit code, and revision
//! (`docs/spec/05-tooling.md`, "Workspace queries", "Command payloads", and
//! "Versioned envelope and results"; `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q33, Q36, Q37, Q42).

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, codes, envelope, envelope_in, run_in};

const MATH: &str = "use @std.text as str enduse\n\n\
fn double takes {x: I32} returns r: I32 do\n  return (I32.add x x)\nendfn\n";

const TWO: &str =
    "use @std.text as str enduse\n\nfn str returns r: I32 do\n  return 1i32\nendfn\n";

fn library(label: &str) -> TempDir {
    TempDir::project(
        label,
        LIBRARY,
        &[("src/app/math.vib", MATH), ("src/app/two.vib", TWO)],
    )
}

fn query(directory: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json", "query"];
    line.extend_from_slice(arguments);
    envelope_in(directory.path(), &line)
}

/// RQ-11 (step 27 review), 05: "A member has one shape for every kind of
/// subject." Each include at a position, an entity, a slot, and
/// `@workspace` validates against its schema and has the same fields at
/// each, whether or not it applies there.
#[test]
fn a_member_has_one_shape_at_every_kind_of_subject() {
    let module = "fn double takes {x: I32} returns r: I32 do\n  return x\nendfn\n";
    let directory = TempDir::project(
        "cli-query-one-shape",
        LIBRARY,
        &[("src/app/math.vib", module)],
    );
    let offset = module.find("return x").expect("the operand") + 7;
    let position = format!("src/app/math.vib:{offset}");
    let subjects = [
        position.as_str(),
        "@app.math.double",
        "@app.math.double.do",
        "@workspace",
    ];
    let includes = [
        "syntax",
        "context",
        "source",
        "signature",
        "type",
        "effects",
        "visibility",
        "diagnostics",
    ];
    let joined = includes.join(",");
    let shapes = subjects.map(|subject| {
        let (code, document) = query(&directory, &[subject, "--include", &joined]);
        assert_eq!(code, 0, "{subject}: {document}");
        includes.map(|include| {
            let member = &document["payload"]["metadata"][include];
            let mut fields = member
                .as_object()
                .map(|fields| fields.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default();
            fields.sort();
            assert!(!fields.is_empty(), "{subject} {include}: {member}");
            fields
        })
    });
    for (subject, shape) in subjects.iter().zip(&shapes).skip(1) {
        for ((include, first), this) in includes.iter().zip(&shapes[0]).zip(shape) {
            assert_eq!(first, this, "{include} at {subject}");
        }
    }
}

/// `help` lists `query` as supported, offering the operation `query`.
#[test]
fn help_lists_query_as_supported() {
    let (code, document) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let capability = document["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .find(|capability| capability["command"] == "query")
        .expect("the query row")
        .clone();
    assert_eq!(capability["supported"], true);
    assert_eq!(capability["operations"], json!(["query"]));
    assert_eq!(capability["profiles"], json!(["toolingV2"]));
}

/// An answer is `@command.ok`, exit 0, from the captured revision; a code
/// subject takes no snapshot and names none.
#[test]
fn an_answer_validates_and_names_its_revision() {
    let directory = library("cli-query-answer");
    let (code, workspace) = query(&directory, &["@workspace"]);
    assert_eq!(code, 0, "{workspace}");
    assert_eq!(workspace["result"], "@command.ok");
    assert_eq!(workspace["status"], "passed");
    let revision = workspace["workspaceRevision"].clone();
    assert!(revision.is_string(), "{workspace}");
    assert_eq!(
        workspace["payload"],
        json!({
            "subject": "@workspace",
            "resolvedKind": "workspace",
            "identity": null,
            "metadata": {"nodeId": null, "identity": null, "resolvedKind": "workspace"},
            "expansions": {}
        })
    );
    let offset = MATH.find("x x)").expect("the argument").to_string();
    let position = format!("src/app/math.vib:{offset}");
    for subject in [
        "@app.math.double",
        "@app.math.double.do",
        "@app.math.double.requires",
        "@app.math",
        "@app.two.str.(1u64)",
        "@app.deep.util",
        "@\"project.vibon\".targets.(@app)",
        position.as_str(),
    ] {
        let (code, document) = query(&directory, &[subject]);
        assert_eq!(code, 0, "{subject}: {document}");
        assert_eq!(document["workspaceRevision"], revision, "{subject}");
        assert_eq!(document["payload"]["subject"], subject);
        assert_eq!(
            document["payload"]["resolvedKind"],
            document["payload"]["metadata"]["resolvedKind"]
        );
    }
    let (code, entity) = query(&directory, &["@app.math.double"]);
    assert_eq!(code, 0);
    assert_eq!(entity["payload"]["resolvedKind"], "entity");
    assert_eq!(entity["payload"]["identity"]["kind"], "@fn");
    let (code, diagnostic) = query(&directory, &["@type.mismatch"]);
    assert_eq!(code, 0);
    assert_eq!(diagnostic["workspaceRevision"], Value::Null);
    assert_eq!(
        diagnostic["payload"]["metadata"]["diagnostic"]["fixCapability"],
        "@none"
    );
    assert_eq!(
        diagnostic["payload"]["metadata"]["diagnostic"]["level"],
        "@error"
    );
    assert_eq!(
        diagnostic["payload"]["metadata"]["diagnostic"]["domain"],
        "type"
    );
}

/// The options: each value is a comma-separated list of the table's
/// names; a name outside it or given twice is invalid input. The tree
/// resolves and checks, so an expansion that applies answers its list: no
/// module refers to `double`, so its `references` are an empty list.
#[test]
fn the_options_come_from_the_closed_table() {
    let module =
        "fn double takes {x: I32} returns r: I32 do\n  return (I32.add x x)\nendfn\n";
    let directory = TempDir::project(
        "cli-query-options",
        LIBRARY,
        &[("src/app/math.vib", module)],
    );
    let (code, document) = query(
        &directory,
        &[
            "@app.math.double",
            "--include",
            "index,syntax",
            "--expand",
            "references",
        ],
    );
    assert_eq!(code, 0, "{document}");
    // The index is the package's at every subject (step 33).
    assert_eq!(
        document["payload"]["metadata"]["index"]["format"],
        "@index.v2"
    );
    assert_eq!(
        document["payload"]["metadata"]["syntax"],
        json!({
            "schemaVersion": 2, "offset": null, "sourceId": null, "span": null,
            "mode": null, "syntaxKind": null, "category": null,
            "status": "unavailable", "permittedForms": null, "permittedLabels": null
        })
    );
    assert_eq!(document["payload"]["expansions"]["references"], json!([]));
    for options in [
        &["--include", "types"][..],
        &["--include", "type,type"][..],
        &["--include", "type", "--include", "type"][..],
        &["--expand", "callers"][..],
        &["--include", ""][..],
    ] {
        let mut line = vec!["@app.math.double"];
        line.extend_from_slice(options);
        let (code, document) = query(&directory, &line);
        assert_eq!(code, 2, "{options:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{options:?}");
        assert_eq!(document["payload"], json!({}));
    }
}

/// The subject grammar row and a part that selects nothing: invalid
/// input, exit 2, no diagnostic, no revision, the empty payload.
#[test]
fn a_subject_that_selects_nothing_is_invalid_input() {
    let directory = library("cli-query-invalid");
    for subject in [
        "src/app/math.vib:x",
        "src/app/math.vib",
        "math.vib:3",
        "notes.txt:0",
        "@",
        "type.mismatch",
        "@typo.mismatch",
        "@app.math.(other)",
        "@thing(0).foo",
        "@app.math.nope",
        "@app.math.double.performs",
        "@app.math.double.(0)",
        "@app.two.str.(-1)",
        "@nope.math",
        "@\"nope.vibon\"",
    ] {
        let (code, document) = query(&directory, &[subject]);
        assert_eq!(code, 2, "{subject}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{subject}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{subject}");
        assert_eq!(document["diagnostics"], json!([]), "{subject}");
        assert_eq!(document["payload"], json!({}), "{subject}");
    }
}

/// Q42: an ambiguous subject is `@command.diagnostics` with one
/// `@tool.invalidPlan`, no primary location, and each candidate related in
/// source order, from the captured revision.
#[test]
fn an_ambiguous_subject_is_one_invalid_plan() {
    let directory = library("cli-query-ambiguous");
    let (code, document) = query(&directory, &["@app.two.str"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(codes(&document), ["@tool.invalidPlan"]);
    assert!(document["workspaceRevision"].is_string());
    let diagnostic = &document["diagnostics"][0];
    assert_eq!(diagnostic["primarySpan"]["sourceId"], Value::Null);
    let related = diagnostic["related"]
        .as_array()
        .expect("related")
        .iter()
        .map(|related| {
            (
                related["span"]["sourceId"].clone(),
                related["span"]["start"].clone(),
            )
        })
        .collect::<Vec<_>>();
    let fn_start = TWO.find("fn str").expect("fn");
    assert_eq!(
        related,
        [
            (json!("src/app/two.vib"), json!(0)),
            (json!("src/app/two.vib"), json!(fn_start)),
        ]
    );
    assert_eq!(document["payload"], json!({}));
}

/// A capture fault answers the capture's diagnostics with no revision;
/// a snapshot past the nesting limit answers the limit alone, status
/// `unknown`, with the captured revision.
#[test]
fn a_fault_or_a_limit_answers_before_the_subject() {
    let fault = TempDir::project(
        "cli-query-fault",
        "{format = @project.v2 package = {name = \"t\"}}",
        &[],
    );
    let (code, document) = query(&fault, &["@workspace"]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["workspaceRevision"], Value::Null);
    assert!(!codes(&document).is_empty());
    assert_eq!(document["payload"], json!({}));
    let depth = 1_025;
    let module = format!(
        "let x: I32 be {}1i32{} endlet\n",
        "do ".repeat(depth),
        " enddo".repeat(depth)
    );
    let deep = TempDir::project(
        "cli-query-nesting",
        LIBRARY,
        &[("src/app/main.vib", &module)],
    );
    let (_, document) = query(&deep, &["@workspace"]);
    assert_eq!(codes(&document), ["@tool.limitExceeded"], "{document}");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["limits"]["reached"], json!(["sourceNesting"]));
    assert!(document["workspaceRevision"].is_string());
    assert_eq!(document["payload"], json!({}));
}

/// The human report names the subject and its kind.
#[test]
fn the_human_report_names_the_subject() {
    let directory = library("cli-query-human");
    let outcome = run_in(directory.path(), &["query", "@app.math.double"]);
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert!(
        outcome.stdout.starts_with("@app.math.double entity\n"),
        "{}",
        outcome.stdout
    );
    assert!(
        outcome.stdout.contains("identity: @fn sha256:"),
        "{}",
        outcome.stdout
    );
}
