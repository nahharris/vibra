//! `vibra query @workspace --include index` (M3 step 33;
//! `docs/spec/05-tooling.md`, "Index records"; Q28, Q33): every envelope
//! validates against the command-result schema and its index against
//! `urn:vibra:schema:v2:index`, and an index past the output bound is the
//! exhausted envelope with `metadata.index` null.

use std::time::Instant;

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, envelope_in, run_in, single_document};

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
