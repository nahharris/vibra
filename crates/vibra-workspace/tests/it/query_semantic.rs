//! The semantic members of a query: `context`, `source`, `signature`,
//! `type`, `visibility`, and `diagnostics` (M3 step 16;
//! `docs/spec/05-tooling.md`, "Structural position and semantic envelope";
//! `docs/spec/07-diagnostics-and-conformance.md`, "Recovery"; Q32, Q33,
//! Q48). The rows the corpus cannot hold: a diagnostic's message, a second
//! position of one case, and the check behind each command.

use vibra_workspace::query::{Include, QueryOptions, query};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use crate::slot::{captured, tree};
use crate::support::{LIBRARY, TempDir};

fn including(include: &[Include]) -> QueryOptions {
    QueryOptions {
        include: include.to_vec(),
        expand: Vec::new(),
    }
}

/// A library of the modules `files`, captured.
fn library(label: &str, files: &[(&str, &str)]) -> (TempDir, WorkspaceCapture) {
    let directory = TempDir::project(label, LIBRARY, files);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    (directory, capture)
}

/// The rendered payload of `subject` with the members `include`.
fn rendered(capture: &WorkspaceCapture, subject: &str, include: &[Include]) -> String {
    query(capture, subject, &including(include))
        .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"))
        .payload()
        .to_string()
}

/// The position subject of the `nth` occurrence of `needle` in the module
/// `file` of text `text`, moved on by `delta` bytes.
fn at(file: &str, text: &str, needle: &str, nth: usize, delta: usize) -> String {
    let offset = text
        .match_indices(needle)
        .nth(nth)
        .map(|(offset, _)| offset + delta)
        .unwrap_or_else(|| panic!("no `{needle}` {nth} in {text}"));
    format!("src/app/{file}:{offset}")
}

const LOCALS: &str = "fn main returns r: I32 do\n  let a be 1i32 endlet\n  \
                      let b be I32.add(a 2i32) endlet\n  return I32.add(a b)\nendfn\n";

/// Point 4 of step 12: only `query` pays for the facts. The check behind
/// `vibra check` (and `test`, `run`, `fmt`) records no fact; the one behind
/// a query with a semantic member does, so its fields are exact.
#[test]
fn only_a_query_records_the_facts() {
    let (_directory, capture) =
        library("semantic-who-pays", &[("src/app/main.vib", LOCALS)]);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(!check.has_errors(), "{:?}", check.diagnostics());
    let facts = check.check().expect("a check").facts();
    assert_eq!(facts.nodes().count(), 0);
    let subject = at("main.vib", LOCALS, "a b)", 0, 2);
    let payload = rendered(&capture, &subject, &[Include::Context]);
    assert!(
        payload.contains("\"role\":{\"status\":\"exact\",\"value\":\"@localBinding\"}"),
        "{payload}"
    );
}

/// 05 Locals: "a `let`'s own names are not visible in its initializer": in
/// the second `let`'s initializer only the first is visible.
#[test]
fn in_a_lets_initializer_only_the_earlier_lets_are_visible() {
    let (_directory, capture) =
        library("semantic-initializer", &[("src/app/main.vib", LOCALS)]);
    let subject = at("main.vib", LOCALS, "a 2i32", 0, 0);
    let payload = rendered(&capture, &subject, &[Include::Context]);
    assert!(
        payload.contains(
            "\"visibleLocals\":{\"status\":\"exact\",\"value\":[{\"name\":\"a\",\"identity\":\
             {\"kind\":\"@localBinding\",\"canonical\":\"binder:src/app/main.vib:32-33\"}}]}"
        ),
        "{payload}"
    );
}

/// 05 Roles: "`@std.io` is an atom value in an expression and an entity
/// reference in an import".
#[test]
fn an_import_path_is_an_entity_reference_and_an_atom_an_atom_value() {
    let text =
        "use @std.io enduse\n\nfn main returns a: Atom do\n  return @std.io\nendfn\n";
    let (_directory, capture) =
        library("semantic-role-slot", &[("src/app/main.vib", text)]);
    for (nth, role) in [(0, "@entityReference"), (1, "@atomValue")] {
        let subject = at("main.vib", text, "@std.io", nth, 0);
        let payload = rendered(&capture, &subject, &[Include::Context]);
        let expected =
            format!("\"role\":{{\"status\":\"exact\",\"value\":\"{role}\"}}");
        assert!(payload.contains(&expected), "{nth}: {payload}");
    }
}

const IDLE: &str = "interface Log\n  proc append takes {log: Self} returns done: Void endproc\n\
                    endinterface\n\n\
                    proc idle returns d: Void performs {Log} do\n  return void\nendproc\n";

/// 05: "diagnostics and fix capability". An entity's `diagnostics` holds
/// each diagnostic whose primary span lies in its declaration, rendered as
/// a `DiagnosticDocument`; another declaration holds none of them; a
/// section slot holds those inside its operand alone, so the body of
/// `idle` holds not the warning of its `performs`; a position holds those
/// whose primary span holds it.
#[test]
fn diagnostics_are_those_inside_the_subject() {
    let (_directory, capture) =
        library("semantic-diagnostics", &[("src/app/main.vib", IDLE)]);
    let unused = "\"code\":\"@contract.unusedEffect\",\"level\":\"@warning\"";
    let idle = rendered(&capture, "@app.main.idle", &[Include::Diagnostics]);
    assert!(idle.contains(unused), "{idle}");
    assert!(idle.contains("\"schemaVersion\":2,"), "{idle}");
    let start = IDLE.find("{Log}").expect("the row") + 1;
    let span = format!(
        "\"primarySpan\":{{\"sourceId\":\"src/app/main.vib\",\"start\":{start},\"end\":{}",
        start + 3
    );
    assert!(idle.contains(&span), "{idle}");
    for subject in ["@app.main.Log", "@app.main.idle.do"] {
        let payload = rendered(&capture, subject, &[Include::Diagnostics]);
        assert!(
            payload.contains("\"diagnostics\":[]"),
            "{subject}: {payload}"
        );
    }
    let position = rendered(
        &capture,
        &format!("src/app/main.vib:{start}"),
        &[Include::Diagnostics],
    );
    assert!(position.contains(unused), "{position}");
}

/// 05 Contexts: `trivia` and `recovery` come from the syntax tree, with the
/// structural status, and every semantic field of such a node is
/// unavailable.
#[test]
fn trivia_and_recovery_hold_no_semantic_fact() {
    let commented =
        "fn main returns r: I32 do\n  // the answer\n  return 1i32\nendfn\n";
    let broken = "fn f returns r: I32 do\n  return 1i32\n";
    let (_directory, capture) = library(
        "semantic-trivia",
        &[
            ("src/app/main.vib", commented),
            ("src/app/broken.vib", broken),
        ],
    );
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    let comment = rendered(
        &capture,
        &at("main.vib", commented, "answer", 0, 0),
        &[Include::Context, Include::Type],
    );
    assert!(
        comment.contains("\"context\":{\"status\":\"exact\",\"value\":\"trivia\"}"),
        "{comment}"
    );
    assert!(
        comment.contains(&format!("\"role\":{unavailable}")),
        "{comment}"
    );
    assert!(
        comment.contains(&format!("\"observedType\":{unavailable}")),
        "{comment}"
    );
    let missing = format!("src/app/broken.vib:{}", broken.len() - 1);
    let recovery = rendered(&capture, &missing, &[Include::Context, Include::Type]);
    assert!(
        recovery
            .contains("\"context\":{\"status\":\"recovered\",\"value\":\"recovery\"}"),
        "{recovery}"
    );
    for field in [
        "role",
        "identity",
        "visibleLocals",
        "expectedType",
        "observedType",
    ] {
        assert!(
            recovery.contains(&format!("\"{field}\":{unavailable}")),
            "{field}: {recovery}"
        );
    }
}

/// When a module fails to resolve, the check returns before it records, so
/// every semantic field of a sound module is unavailable: the facts, the
/// visible names, and the candidates.
#[test]
fn a_module_that_fails_to_resolve_leaves_every_field_unavailable() {
    let sound = "fn main returns r: I32 do\n  return 1i32\nendfn\n";
    let (_directory, capture) = library(
        "semantic-unresolved",
        &[
            ("src/app/main.vib", sound),
            ("src/app/other.vib", "use @app.nothing enduse\n"),
        ],
    );
    let payload = rendered(
        &capture,
        &at("main.vib", sound, "1i32", 0, 0),
        &[Include::Context, Include::Type],
    );
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    for field in [
        "role",
        "context",
        "identity",
        "visibleLocals",
        "visibleImports",
        "declarationCandidates",
        "expectedType",
        "observedType",
    ] {
        assert!(
            payload.contains(&format!("\"{field}\":{unavailable}")),
            "{field}: {payload}"
        );
    }
}

/// The names of step 12's points 1 and 2 carry identities that resolution
/// knows, so each has its kind: an associated type's use is
/// `@associatedType`, a `given` parameter `@localBinding`, and `Self` in an
/// interface's `impl` for `I32` the library's type.
#[test]
fn bound_and_associated_names_have_their_kinds() {
    let text = "interface Container\n  type Item endtype\n  fn first takes {c: Self} \
                returns item: Item endfn\n  impl I32\n    type Item of I32 endtype\n    \
                fn first takes {c: Self} returns item: Item do return c endfn\n  \
                endimpl\nendinterface\n\n\
                fn size(T) takes {x: T} given {T: Container} returns r: I32 do \
                return 0i32 endfn\n";
    let (_directory, capture) =
        library("semantic-bounds", &[("src/app/main.vib", text)]);
    for (needle, nth, kind) in [
        ("Item endfn", 0, "@associatedType"),
        ("T: Container", 0, "@localBinding"),
        ("Self} returns item: Item do", 0, "@type"),
    ] {
        let payload = rendered(
            &capture,
            &at("main.vib", text, needle, nth, 0),
            &[Include::Context],
        );
        let expected = format!(
            "\"identity\":{{\"status\":\"exact\",\"value\":{{\"kind\":\"{kind}\""
        );
        assert!(payload.contains(&expected), "{needle}: {payload}");
    }
}

/// An entity's `type` is the type of the name its declaration introduces: a
/// `fn` a `Fn` type, a `proc` a `Proc` type with its row.
#[test]
fn an_entity_has_the_type_of_its_name() {
    let text = "fn double takes {n: I32} returns r: I32 do return I32.add(n n) endfn\n\
                proc log takes {n: I32} returns r: I32 do return n endproc\n";
    let (_directory, capture) =
        library("semantic-entity-type", &[("src/app/main.vib", text)]);
    let double = rendered(&capture, "@app.main.double", &[Include::Type]);
    assert!(
        double.contains(
            "\"observedType\":{\"status\":\"exact\",\"value\":{\"kind\":\"@fn\",\
             \"parameters\":[\"@i32\"],\"labels\":{},\"result\":\"@i32\"}}"
        ),
        "{double}"
    );
    let log = rendered(&capture, "@app.main.log", &[Include::Type]);
    assert!(
        log.contains("\"kind\":\"@proc\"")
            && log.contains("\"effects\":{\"roots\":[]}"),
        "{log}"
    );
}

/// Q48: each slot of step 09 reads its own node's source: an import, an
/// `impl`, a test, and a data slot whole, and a section its operand alone.
#[test]
fn each_slot_reads_its_own_source() {
    let directory = tree("semantic-slot-source", &[]);
    let capture = captured(&directory);
    for (subject, text) in [
        (
            "@app.math.str",
            "\"text\":\"use @money.cents as str enduse\"",
        ),
        (
            "@app.model.User.impl.\"Printable\"",
            "\"text\":\"impl Printable\\n",
        ),
        (
            "@tests.math.\"doubles\"",
            "\"text\":\"test \\\"doubles\\\" do",
        ),
        ("@app.math.double.takes", "\"text\":\"{x: I32}\""),
        ("@app.math.double.do", "\"text\":\"return x + x\""),
    ] {
        let payload = rendered(&capture, subject, &[Include::Source]);
        assert!(payload.contains(text), "{subject}: {payload}");
    }
    let data = rendered(
        &capture,
        "@\"project.vibon\".targets.(@app).effects",
        &[Include::Source],
    );
    assert!(data.contains("\"source\":{\"span\":"), "{data}");
}
