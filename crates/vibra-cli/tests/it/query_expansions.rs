//! `vibra query --expand references,members,calls,applications,declarations`
//! (M3 step 29; `docs/spec/05-tooling.md`, "Workspace queries" and "Index
//! records"; Q28, Q34): every envelope validates against the command-result
//! schema with the expansion `$defs`, an expansion outside the table is
//! invalid input, and an envelope over the output bound is the exhausted
//! envelope, never a truncated list.

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, envelope_in, run_in, single_document};

/// Every expansion of this step, as the option writes them.
const EXPANSIONS: &str = "references,members,calls,applications,declarations";

const MODEL: &str = "type User of {name: Str}\n  \
fn nameLength takes {user: Self} returns n: U64 do\n    \
return (Str.length user.name)\n  endfn\n  \
proc greet takes {user: Self} returns r: (Result I32 Str) do\n    \
return (Result.ok value = 1i32)\n  endproc\nendtype\n\n\
fn make returns u: User do\n  return (User name = \"a\")\nendfn\n\n\
proc plan returns r: (Result I32 Str) do\n  return await (User.greet (make))\nendproc\n";

const BROKEN: &str = "fn broken returns r: I32 do\n  return \"x\"\nendfn\n\n\
fn caller returns r: I32 do\n  return (broken)\nendfn\n";

/// The envelope of `subject` with every expansion of this step: exit 0,
/// and one member per expansion.
fn expanded(directory: &TempDir, subject: &str) -> Value {
    let (code, document) = envelope_in(
        directory.path(),
        &["--format", "json", "query", subject, "--expand", EXPANSIONS],
    );
    assert_eq!(code, 0, "{subject}: {document}");
    for name in EXPANSIONS.split(',') {
        assert_ne!(
            document["payload"]["expansions"][name],
            Value::Null,
            "{subject}: {name}"
        );
    }
    document
}

/// `V2-TOOL-query-expand-json`: every subject answers exit 0 and its
/// envelope validates ([`envelope_in`] checks it against the schema), with
/// lists and unavailable members: entities with members, applications,
/// facts and references, a position, a module, a slot, `@workspace`, and a
/// tree the check rejects.
#[test]
fn every_envelope_validates() {
    let tree =
        TempDir::project("cli-expansions", LIBRARY, &[("src/app/model.vib", MODEL)]);
    let position = format!(
        "src/app/model.vib:{}",
        MODEL.find("User(name").expect("the construction")
    );
    for subject in [
        "@app.model.User",
        "@app.model.User.greet",
        "@app.model.make",
        "@app.model.plan",
        position.as_str(),
        "@app.model",
        "@\"project.vibon\".targets",
        "@workspace",
    ] {
        expanded(&tree, subject);
    }
    let document = expanded(&tree, "@app.model.User");
    let members = document["payload"]["expansions"]["members"]
        .as_array()
        .expect("a list");
    assert_eq!(members.len(), 2);
    assert!(members.iter().all(|record| record["facts"].is_object()));
    let broken = TempDir::project(
        "cli-expansions-broken",
        LIBRARY,
        &[("src/app/broken.vib", BROKEN)],
    );
    for subject in ["@app.broken.broken", "@app.broken.caller"] {
        let document = expanded(&broken, subject);
        let references = &document["payload"]["expansions"]["references"];
        assert!(references.is_array(), "{subject}: {document}");
    }
}

/// `V2-TOOL-query-expand-unknown`: `--expand bodies` names no expansion of
/// the table: invalid input, exit 2, and an empty payload.
#[test]
fn an_unknown_expansion_is_invalid_input() {
    let tree = TempDir::project(
        "cli-expansions-unknown",
        LIBRARY,
        &[("src/app/model.vib", MODEL)],
    );
    let (code, document) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            "@app.model.User",
            "--expand",
            "bodies",
        ],
    );
    assert_eq!(code, 2, "{document}");
    assert_eq!(document["result"], "@command.invalidInput");
    assert_eq!(document["payload"], json!({}));
}

/// The length of the name of the function the bounded test references:
/// with 200 references, each record is longer than the name, so the list is
/// past [`BOUND`].
const NAME: usize = 800;

/// The bound the bounded test runs under: the published bound is 16 MiB,
/// and the test lowers it so that a list past it is a small tree.
const BOUND: u64 = 64 * 1024;

/// `V2-TOOL-query-expand-bounded`: a generated tree whose function is
/// referenced 200 times, by a name of [`NAME`] bytes, so the list of its
/// reference records is past `outputBytes`, lowered to [`BOUND`]. The
/// envelope is the exhausted envelope of Q28: status `unknown`,
/// `@tool.limitExceeded`,
/// `limits.reached` `outputBytes`, `complete: false`, and the expansion
/// asked for is the empty list, never a shorter one. It is one line far
/// under the bound and validates.
#[test]
fn an_expansion_past_the_bound_is_the_exhausted_envelope() {
    let name = format!("n{}", "a".repeat(NAME - 1));
    let calls = vec![format!("{name}(x)"); 100].join(" ");
    let mut text =
        format!("fn {name} takes {{x: I32}} returns r: I32 do return x endfn\n");
    for index in 0..2 {
        text.push_str(&format!(
            "\nfn use{index} takes {{x: I32}} returns r: List(I32) do return [{calls}] endfn\n"
        ));
    }
    let tree = TempDir::project(
        "cli-expansions-bounded",
        LIBRARY,
        &[("src/app/main.vib", &text)],
    );
    let subject = format!("@app.main.{name}");
    let arguments = [
        "--format",
        "json",
        "query",
        subject.as_str(),
        "--expand",
        "references",
    ];
    let outcome =
        vibra_cli::render::with_output_limit(BOUND, || run_in(tree.path(), &arguments));
    let document = single_document(&outcome.stdout);
    vibra_schema::validate_command_result(&document).expect("the envelope validates");
    assert_eq!(outcome.code, 1, "{document}");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["diagnostics"][0]["code"], "@tool.limitExceeded");
    assert_eq!(document["limits"]["reached"], json!(["outputBytes"]));
    assert_eq!(document["limits"]["complete"], false);
    assert_eq!(document["payload"]["expansions"], json!({"references": []}));
    assert!(outcome.stdout.len() < 4 * 1024, "{}", outcome.stdout.len());
}

// ---------------------------------------------------------------------------
// Step 38: a member is called through its interface's path (RB-11).

/// RB-11, `V2-TYPE-NAMES-interface-member-through-path`: the review's
/// module with the member called through its interface's path,
/// `Source.first(value)` for a `value` of the type parameter `T` under
/// `given {T: Source}`, is accepted by `check`, and the application at its
/// parenthesis is a contract application whose dispatch is `closed`, the
/// receiver a type parameter in scope (chapter 05, the dispatch fact). Its
/// two neighbours, `T.first(value)` and `T.second(value)`, are the cases
/// `V2-TYPE-NAMES-parameter-member` and
/// `V2-TYPE-NAMES-parameter-unknown-member`.
#[test]
fn a_member_through_its_interface_s_path_is_closed() {
    let module = "interface Source\n  visibility @public\n  fn first\n    takes {value: Self}\n    returns item: I32\n  endfn\nendinterface\n\n\
fn viaParameter(T)\n  takes {value: T}\n  returns n: I32\n  given {T: Source}\n  visibility @public\n  do\n    return (Source.first value)\nendfn\n";
    let tree =
        TempDir::project("cli-through-path", LIBRARY, &[("src/app/m.vib", module)]);
    let (code, checked) = envelope_in(tree.path(), &["--format", "json", "check"]);
    assert_eq!(code, 0, "{checked}");
    assert_eq!(checked["diagnostics"], json!([]), "{checked}");
    let at = module.find("(value)").expect("the call");
    let (code, document) = envelope_in(
        tree.path(),
        &[
            "--format",
            "json",
            "query",
            &format!("src/app/m.vib:{at}"),
            "--include",
            "signature",
        ],
    );
    assert_eq!(code, 0, "{document}");
    let application = &document["payload"]["metadata"]["signature"]["application"];
    assert_eq!(application["status"], "exact", "{document}");
    assert_eq!(application["value"]["kind"], "@contract", "{document}");
    assert_eq!(
        application["value"]["dispatch"]["value"]["selection"], "closed",
        "{document}"
    );
}
