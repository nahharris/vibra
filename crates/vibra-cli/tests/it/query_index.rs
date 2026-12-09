//! `vibra query @workspace --include index` (M3 step 33;
//! `docs/spec/05-tooling.md`, "Index records"; Q28, Q33): every envelope
//! validates against the command-result schema and its index against
//! `urn:vibra:schema:v2:index`, and an index past the output bound is the
//! exhausted envelope with `metadata.index` null.

use std::time::Instant;

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, codes, envelope_in, run_in, single_document};

const MODEL: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\nendinterface\n\n\
type Memory of {lines: List(Str)}\n  impl Log\n    proc append takes {log: Self entry: Str} returns done: Void do\n      return void\n    endproc\n  endimpl\nendtype\n\n\
fn safe\n  takes {x: I32}\n  returns r: Result(I32 Str)\n  requires Ordered.greater(x 0i32)\n  do\n    return Result.ok(value: I32.add(x 1i32))\nendfn\n\n\
proc note takes {m: Memory} returns done: Void performs {Log} do\n  return await Log.append(m \"x\")\nendproc\n";

const BROKEN: &str = "fn bad returns r: I32 do\n  return I32.add(\"x\" 1i32)\nendfn\n";

/// "JSON validates": with and without `--expand declarations`, the
/// envelope of `@workspace --include index` exits 0 and validates
/// ([`envelope_in`] checks it against the command-result schema), and its
/// `metadata.index` validates against the index schema and states its
/// declarations, for a tree with an implementation and facts and for a tree
/// with a body error.
#[test]
fn every_index_envelope_validates() {
    let model =
        TempDir::project("cli-index-model", LIBRARY, &[("src/app/model.vib", MODEL)]);
    let broken =
        TempDir::project("cli-index-broken", LIBRARY, &[("src/app/bad.vib", BROKEN)]);
    for tree in [&model, &broken] {
        for expand in [&["--expand", "declarations"][..], &[]] {
            let mut arguments = vec![
                "--format",
                "json",
                "query",
                "@workspace",
                "--include",
                "index",
            ];
            arguments.extend_from_slice(expand);
            let (code, document) = envelope_in(tree.path(), &arguments);
            assert_eq!(code, 0, "{document}");
            let index = &document["payload"]["metadata"]["index"];
            assert_eq!(index["format"], "@index.v2", "{document}");
            vibra_schema::validate_against(vibra_schema::index::INDEX_SCHEMA_ID, index)
                .expect("the index validates");
            // The index is whole wherever it is stated (RB-09 of the
            // breadth review): every declaration, with or without
            // `--expand declarations`.
            assert_eq!(
                index["declarations"].as_array().map(Vec::is_empty),
                Some(false),
                "{document}"
            );
        }
    }
}

/// The number of modules of the generated tree of the bounded test.
const MODULES: usize = 10;

/// The number of functions of each module of the bounded test: 10,000 in all.
const FUNCTIONS: usize = 1_000;

/// The length of the name of each function of the bounded test: with each
/// record stated twice, in the index and in the `declarations` expansion,
/// the envelope of 10,000 records is past 16 MiB.
const NAME: usize = 300;

/// `V2-TOOL-query-index-bounded`: a generated project of 10,000 functions,
/// written into a temporary directory, whose index is past `outputBytes`.
/// The envelope is the exhausted envelope of Q28: status `unknown`,
/// `@tool.limitExceeded`, `limits.reached` `outputBytes`, `complete: false`,
/// `metadata.index` null and the expansion the empty list. It is one line
/// far under the bound and validates.
#[test]
fn an_index_past_the_bound_is_the_exhausted_envelope() {
    let pad = "a".repeat(NAME - 6);
    let modules = (0..MODULES)
        .map(|module| {
            let text = (0..FUNCTIONS)
                .map(|function| {
                    format!("fn f{module}x{function:03}{pad} returns r: I32 do return 1i32 endfn\n")
                })
                .collect::<Vec<_>>()
                .join("\n");
            (format!("src/app/m{module}.vib"), text)
        })
        .collect::<Vec<_>>();
    let files = modules
        .iter()
        .map(|(path, text)| (path.as_str(), text.as_str()))
        .collect::<Vec<_>>();
    let tree = TempDir::project("cli-index-bounded", LIBRARY, &files);
    let arguments = [
        "--format",
        "json",
        "query",
        "@workspace",
        "--include",
        "index",
        "--expand",
        "declarations",
    ];
    let started = Instant::now();
    let outcome = run_in(tree.path(), &arguments);
    eprintln!(
        "the bounded index took {:.1} s; the envelope is {} bytes",
        started.elapsed().as_secs_f64(),
        outcome.stdout.len()
    );
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(outcome.code, 1, "{document}");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["diagnostics"][0]["code"], "@tool.limitExceeded");
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(document["limits"]["complete"], false);
    assert_eq!(document["payload"]["metadata"]["index"], Value::Null);
    assert_eq!(
        document["payload"]["expansions"],
        json!({"declarations": []})
    );
    assert!(outcome.stdout.len() < 4 * 1024, "{}", outcome.stdout.len());
}

// ---------------------------------------------------------------------------
// Step 38: a module that does not parse (RB-08, RB-19, Q67).

/// The sound module of the RB-07 and RB-08 probes of
/// `evidence/review-breadth.md`: an interface whose member `helper` applies
/// through the contract, and `caller`, which calls `helper`.
const SOUND: &str = "interface Source\n  visibility @public\n  fn first\n    takes {value: Self}\n    returns item: I32\n  endfn\n  impl I32\n    fn first\n      takes {value: Self}\n      returns item: I32\n      do\n        return value\n    endfn\n  endimpl\nendinterface\n\n\
fn helper\n  returns n: I32\n  visibility @public\n  do\n    return Source.first(7i32)\nendfn\n\n\
fn caller\n  returns n: I32\n  visibility @public\n  do\n    return helper()\nendfn\n";

/// The module of the RB-08 and RB-19 probes that the reader rejects.
const UNPARSED: &str = "fn bad\n  returns n: I32\n  do\n    return (1i32\nendfn\n";

/// RB-08, `V2-TOOL-fix-index-unparsed-module`: beside a module that does
/// not parse, `query @app.m.helper --include index --expand
/// declarations,references,members,calls,applications` states the
/// subject's identity and the snapshot's revision, and the index and every
/// expansion are `unavailable`, never a shorter list (Q67; chapter 05,
/// "Index records": "A module that does not parse leaves no list over the
/// package known"). A position in the sound module keeps its exact facts:
/// the reference at `helper()` names `helper`, and the application's
/// observed type is `@i32`.
#[test]
fn beside_a_module_that_does_not_parse_no_list_is_stated() {
    let tree = TempDir::project(
        "cli-index-unparsed",
        LIBRARY,
        &[("src/app/m.vib", SOUND), ("src/app/bad.vib", UNPARSED)],
    );
    let (code, document) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            "@app.m.helper",
            "--include",
            "index",
            "--expand",
            "declarations,references,members,calls,applications",
        ],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["status"], "passed");
    assert!(document["workspaceRevision"].is_string(), "{document}");
    let helper = document["payload"]["identity"]["canonical"].clone();
    assert!(helper.is_string(), "{document}");
    let unavailable = json!({"status": "unavailable", "value": null});
    assert_eq!(document["payload"]["metadata"]["index"], unavailable);
    for expand in [
        "declarations",
        "references",
        "members",
        "calls",
        "applications",
    ] {
        assert_eq!(
            document["payload"]["expansions"][expand], unavailable,
            "{expand}: {document}"
        );
    }
    let call = SOUND.find("helper()").expect("the call");
    let (code, position) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            &format!("src/app/m.vib:{call}"),
            "--include",
            "context",
        ],
    );
    assert_eq!(code, 0, "{position}");
    let context = &position["payload"]["metadata"]["context"];
    assert_eq!(
        context["role"],
        json!({"status": "exact", "value": "@codeReference"})
    );
    assert_eq!(context["identity"]["status"], "exact");
    assert_eq!(context["identity"]["value"]["canonical"], helper);
    let parenthesis = call + "helper".len();
    let (code, position) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            &format!("src/app/m.vib:{parenthesis}"),
            "--include",
            "type,signature",
        ],
    );
    assert_eq!(code, 0, "{position}");
    let metadata = &position["payload"]["metadata"];
    assert_eq!(
        metadata["type"]["observedType"],
        json!({"status": "exact", "value": "@i32"})
    );
    assert_eq!(metadata["signature"]["application"]["status"], "exact");
}

/// A binary project, `@app.main.main` its entry, `one` a function of the
/// code under repair.
const PINNED: &str = "{format: @project.v2 package: {name: \"hello\" version: \"0.1.0\"} targets: [{name: @app kind: @bin root: \"src/app\" entry: @app.main.main effects: [] grants: [:]}] dependencies: [:]}";

/// The entry module of [`PINNED`].
const PINNED_MAIN: &str = "use @std.process.ExitCode enduse\n\nfn one returns n: I32 do return 1i32 endfn\n\nproc main returns code: ExitCode do return ExitCode(0u8) endproc\n";

/// RB-19, `V2-TOOL-fix-index-plan-unparsed-module`: a plan over a snapshot
/// with a module that does not parse is `complete: false`, with empty
/// `postconditions` and `voids`; its `resultingDiagnostics` are the syntax
/// diagnostics of that module, which say why (Q67; chapter 05,
/// "Transactional edit plans", the cases under `complete`).
/// `V2-TOOL-fix-index-pin-unparsed-module`: the same plan under
/// `--expect-approval` of the target's current approval cannot show that
/// its result keeps the approval, so it is refused as `@tool.actionDenied`,
/// with `--write` as without it, and nothing is written (chapter 05: "a
/// mutating command whose result would void it is refused as
/// `@tool.actionDenied` with nothing written"; "no incomplete fact
/// authorizes a semantic edit").
#[test]
fn a_plan_beside_a_module_that_does_not_parse_is_incomplete() {
    let tree = TempDir::project(
        "cli-plan-unparsed",
        PINNED,
        &[("src/app/main.vib", PINNED_MAIN)],
    );
    let approved = run_in(
        tree.path(),
        &["--format", "json", "approve", "@app", "--write"],
    );
    assert_eq!(approved.code, 0, "{}", approved.stdout);
    let approval = single_document(&approved.stdout)["payload"]["approval"]["identity"]
        .as_str()
        .expect("the approval's identity")
        .to_owned();
    tree.write("src/app/bad.vib", UNPARSED);
    let edit = [
        "--format",
        "json",
        "edit",
        "replace",
        "@app.main.one.do",
        "\"return 2i32\"",
    ];
    let preview = run_in(tree.path(), &edit);
    let document = single_document(&preview.stdout);
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(preview.code, 1, "{document}");
    let plan = &document["payload"]["plan"];
    assert_eq!(plan["complete"], false, "{document}");
    assert_eq!(plan["postconditions"], json!([]), "{document}");
    assert_eq!(plan["voids"], json!([]), "{document}");
    let resulting = plan["resultingDiagnostics"]
        .as_array()
        .expect("resulting diagnostics");
    assert!(!resulting.is_empty(), "{document}");
    for diagnostic in resulting {
        assert!(
            diagnostic["code"]
                .as_str()
                .is_some_and(|code| code.starts_with("@syntax.")),
            "{document}"
        );
        assert_eq!(diagnostic["primarySpan"]["sourceId"], "src/app/bad.vib");
    }
    let before = tree.read("src/app/main.vib");
    for write in [&[][..], &["--write"]] {
        let mut arguments = edit.to_vec();
        arguments.extend_from_slice(&["--expect-approval", &approval]);
        arguments.extend_from_slice(write);
        let pinned = run_in(tree.path(), &arguments);
        let document = single_document(&pinned.stdout);
        vibra_schema::validate_command_result(&document)
            .expect("the envelope validates");
        assert_eq!(pinned.code, 1, "{document}");
        assert_eq!(codes(&document), ["@tool.actionDenied"], "{document}");
        assert_eq!(document["payload"]["applied"], false, "{document}");
        assert_eq!(tree.read("src/app/main.vib"), before);
    }
}
