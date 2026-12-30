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
            payload.contains("\"diagnostics\":{\"status\":\"exact\",\"value\":[]}"),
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

/// RQ-01, 05: "A complete fact stays `exact` beside an unrelated broken
/// module". Beside a module that fails to resolve, every semantic field of
/// a sound module is exact: the facts, the visible names, the candidates,
/// the signature record, and the obligations.
#[test]
fn a_module_that_fails_to_resolve_leaves_a_sound_one_exact() {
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
        &[Include::Context, Include::Type, Include::Signature],
    );
    for field in [
        "role",
        "context",
        "visibleLocals",
        "visibleImports",
        "declarationCandidates",
        "expectedType",
        "observedType",
        "declaration",
        "obligations",
    ] {
        assert!(
            payload.contains(&format!("\"{field}\":{{\"status\":\"exact\"")),
            "{field}: {payload}"
        );
    }
}

/// RQ-01: inside the declaration a resolution error lies in, no fact is
/// known, the names resolution found there included.
#[test]
fn a_declaration_that_fails_to_resolve_has_no_fact() {
    let text =
        "fn bad returns r: I32 do\n  let a be 1i32 endlet\n  return nope\nendfn\n";
    let (_directory, capture) =
        library("semantic-unresolved-inside", &[("src/app/main.vib", text)]);
    let payload = rendered(
        &capture,
        &at("main.vib", text, "1i32", 0, 0),
        &[
            Include::Context,
            Include::Type,
            Include::Signature,
            Include::Effects,
        ],
    );
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    for field in [
        "role",
        "context",
        "visibleLocals",
        "visibleImports",
        "declarationCandidates",
        "observedType",
        "declaration",
        "obligations",
        "enclosing",
        "authority",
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
        ("@app.math.double.do", "\"text\":\"return I32.add(x x)\""),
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

// ---------------------------------------------------------------------------
// Step 28 (RQ-08): a role the grammar or schema slot decides.

/// The model of RQ-08: an interface member and an `impl` member.
const MODEL: &str = "interface Printable\n  fn render takes {value: Self} returns text: Str endfn\n\
                     endinterface\n\n\
                     type User of {name: Str}\n  visibility @public\n  impl Printable\n    \
                     fn render takes {value: Self} returns text: Str do\n      \
                     return value.name\n    endfn\n  endimpl\nendtype\n";

/// The second tree of RQ-08: cases, a literal pattern, and a projection.
const SHAPES: &str = "type User of {name: Str age: I32} endtype\n\n\
                      type Shape\n  case dot\n  case box {width: I32 height: I32}\nendtype\n\n\
                      let limit: I32 be 7i32 endlet\n\n\
                      fn pick takes {u: User s: Shape n: I32} returns r: I32 do\n  \
                      let who be u.name endlet\n  \
                      let k be match n\n    case 0i32 limit\n    case limit 1i32\n    \
                      case _ I32.add(u.age n)\n  endmatch endlet\n  \
                      return match s\n    case Shape.dot() k\n    \
                      case Shape.box(width = w height = _) I32.mul(w k)\n  endmatch\nendfn\n";

/// The identity of the declaration of `hello` 0.1.0 by the formula of
/// chapter 02, "Declared types".
fn identity(module: &str, owner: &str, kind: &str, name: &str) -> String {
    vibra_resolve::declaration_identity("hello", "0.1.0", module, owner, kind, name)
}

/// `"identity":{"status":"exact","value":{"kind":kind,"canonical":canonical}}`.
fn exact_identity(kind: &str, canonical: &str) -> String {
    format!(
        "\"identity\":{{\"status\":\"exact\",\"value\":{{\"kind\":\"{kind}\",\"canonical\":\"{canonical}\"}}}}"
    )
}

/// RQ-08, 05 Roles: "a declaration's own name where it is declared is
/// `@declaration`", for an interface member, an `impl` member, and a case,
/// with the identity of each.
#[test]
fn a_member_or_case_name_where_declared_is_a_declaration() {
    let (_directory, capture) = library(
        "semantic-member-names",
        &[("src/app/model.vib", MODEL), ("src/app/main.vib", SHAPES)],
    );
    let block = vibra_resolve::implementation_identity(
        "hello",
        "0.1.0",
        "@app.model",
        "User",
        "Printable",
    );
    let rows = [
        (
            at("model.vib", MODEL, "fn render", 0, 3),
            "@fn",
            identity("@app.model", "Printable", "@fn", "render"),
        ),
        (
            at("model.vib", MODEL, "fn render", 1, 3),
            "@fn",
            format!("{}.render", block.as_str()),
        ),
        (
            at("main.vib", SHAPES, "case dot", 0, 5),
            "@case",
            identity("@app.main", "Shape", "@case", "dot"),
        ),
        (
            at("main.vib", SHAPES, "case box", 0, 5),
            "@case",
            identity("@app.main", "Shape", "@case", "box"),
        ),
    ];
    for (subject, kind, canonical) in rows {
        let payload = rendered(&capture, &subject, &[Include::Context]);
        assert!(
            payload
                .contains("\"role\":{\"status\":\"exact\",\"value\":\"@declaration\"}"),
            "{subject}: {payload}"
        );
        assert!(
            payload.contains(&exact_identity(kind, &canonical)),
            "{subject}: {payload}"
        );
    }
}

/// RQ-08: a literal pattern is `@literal`, with the context of its sibling
/// patterns, `branch`.
#[test]
fn a_literal_pattern_is_a_literal_in_its_branch() {
    let (_directory, capture) =
        library("semantic-literal-pattern", &[("src/app/main.vib", SHAPES)]);
    let subject = at("main.vib", SHAPES, "case 0i32", 0, 5);
    let payload = rendered(&capture, &subject, &[Include::Context]);
    assert!(
        payload.contains("\"role\":{\"status\":\"exact\",\"value\":\"@literal\"}"),
        "{payload}"
    );
    assert!(
        payload.contains("\"context\":{\"status\":\"exact\",\"value\":\"branch\"}"),
        "{payload}"
    );
}

/// RQ-08: the head of a projection, `u` in `u.name`, has its observed type.
#[test]
fn the_head_of_a_projection_has_its_type() {
    let (_directory, capture) =
        library("semantic-projection-head", &[("src/app/main.vib", SHAPES)]);
    let subject = at("main.vib", SHAPES, "u.name", 0, 0);
    let payload = rendered(&capture, &subject, &[Include::Context, Include::Type]);
    let user = identity("@app.main", "", "@type", "User");
    assert!(
        payload.contains(&format!(
            "\"observedType\":{{\"status\":\"exact\",\"value\":{{\"kind\":\"@declared\",\
             \"path\":\"@app.main.User\",\"seed\":\"{user}\",\"arguments\":[]}}}}"
        )),
        "{payload}"
    );
    assert!(
        payload.contains("\"role\":{\"status\":\"exact\",\"value\":\"@localBinding\"}"),
        "{payload}"
    );
}

/// RQ-08, 05 Roles: "A project entry, driver, or policy reference resolves
/// only because its typed data slot says so." A target's `entry` and an
/// entry of its `effects` are entity references with the identity of the
/// declaration they name, unavailable when none has that path; a grant's
/// `provider` names a driver, which is no declaration.
#[test]
fn a_project_reference_has_its_typed_slots_role() {
    let project = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
                   targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
                   effects = [@std.io.StdoutText @app.main.Missing] grants = [@out = {provider = \
                   @host.io.stdout resource = {kind = @processStream} after = []}]}] \
                   dependencies = [=]}";
    let main = "proc main returns r: Void do\n  return void\nendproc\n";
    let directory = TempDir::project(
        "semantic-project-reference",
        project,
        &[("src/app/main.vib", main)],
    );
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    let position = |needle: &str| {
        let offset = project
            .find(needle)
            .unwrap_or_else(|| panic!("no {needle}"));
        format!("project.vibon:{offset}")
    };
    let role = "\"role\":{\"status\":\"exact\",\"value\":\"@entityReference\"}";
    let unavailable = "\"identity\":{\"status\":\"unavailable\",\"value\":null}";
    let entry = rendered(&capture, &position("@app.main.main"), &[Include::Context]);
    assert!(entry.contains(role), "{entry}");
    assert!(
        entry.contains(&exact_identity(
            "@proc",
            &identity("@app.main", "", "@proc", "main")
        )),
        "{entry}"
    );
    let effect = rendered(
        &capture,
        &position("@std.io.StdoutText"),
        &[Include::Context],
    );
    assert!(effect.contains(role), "{effect}");
    assert!(
        effect.contains(
            "\"identity\":{\"status\":\"exact\",\"value\":{\"kind\":\"@interface\""
        ),
        "{effect}"
    );
    for needle in ["@app.main.Missing", "@host.io.stdout"] {
        let payload = rendered(&capture, &position(needle), &[Include::Context]);
        assert!(payload.contains(role), "{needle}: {payload}");
        assert!(payload.contains(unavailable), "{needle}: {payload}");
    }
}

// ---------------------------------------------------------------------------
// Step 28 follow-up: every kind keeps its signature record.

/// One declaration of each kind, and a test.
const KINDS: &str = "interface Sized\n  type Unit endtype\n  \
                     fn size takes {value: Self} returns r: I32 endfn\nendinterface\n\n\
                     type Box(T) of {item: T} endtype\n\n\
                     interface Named\n  fn label takes {value: Self} returns r: Str endfn\nendinterface\n\n\
                     type Count of {n: I32}\n  impl Named\n    \
                     fn label takes {value: Self} returns r: Str do return \"c\" endfn\n  \
                     endimpl\nendtype\n\n\
                     type Shape\n  case dot\n  case box {width: I32}\nendtype\n\n\
                     let limit: I32 be 7i32 endlet\n\n\
                     fn twice takes {n: I32} returns r: I32 do return I32.add(n n) endfn\n";

/// The test beside [`KINDS`].
const KIND_TEST: &str =
    "use @std.assert enduse\n\ntest \"renders\" do\n  assert.true(true)\nendtest\n";

/// The `declaration` field of the `signature` member of `subject`.
fn declaration_field(capture: &WorkspaceCapture, subject: &str) -> String {
    let payload = rendered(capture, subject, &[Include::Signature]);
    let start = payload
        .find("\"declaration\":")
        .unwrap_or_else(|| panic!("{subject}: {payload}"));
    let end = payload[start..]
        .find(",\"application\":")
        .unwrap_or_else(|| panic!("{subject}: {payload}"));
    payload[start..start + end].to_owned()
}

/// 05, "Structural position and semantic envelope": "A complete fact stays
/// `exact` beside an unrelated broken module." The signature record of a
/// sound declaration of every kind that has one (a type with an `of` body,
/// a variant type, a case, an interface, an interface member, an `impl`
/// member, a module value, a function, a test) is the one of the same tree
/// without the broken module, beside a type error and beside a module that
/// does not resolve; an associated type, an `impl` block, and a module have
/// none (06, "Open signatures"), so theirs is an exact `null`.
#[test]
fn every_kind_keeps_its_signature_record_beside_an_error() {
    let (_clean, clean) = library(
        "signature-kinds-clean",
        &[("src/app/model.vib", KINDS), ("tests/main.vib", KIND_TEST)],
    );
    let snapshot = clean.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(!check.has_errors(), "{:?}", check.diagnostics());
    let recorded = [
        "@app.model.Box",
        "@app.model.Count.impl.\"Named\".label",
        "@app.model.Shape",
        "@app.model.Shape.box",
        "@app.model.Shape.dot",
        "@app.model.Sized",
        "@app.model.Sized.size",
        "@app.model.limit",
        "@app.model.twice",
        "@tests.main.\"renders\"",
    ];
    let none = [
        "@app.model.Sized.Unit",
        "@app.model.Count.impl.\"Named\"",
        "@app.model",
    ];
    let expected = recorded
        .iter()
        .map(|subject| {
            let field = declaration_field(&clean, subject);
            assert!(
                field.starts_with("\"declaration\":{\"status\":\"exact\",\"value\":{"),
                "{subject}: {field}"
            );
            field
        })
        .collect::<Vec<_>>();
    let null = "\"declaration\":{\"status\":\"exact\",\"value\":null}";
    let mut differences = Vec::new();
    for (label, broken) in [
        (
            "type-error",
            "fn bad returns r: I32 do\n  return \"x\"\nendfn\n",
        ),
        ("unresolved", "use @app.missing.Thing enduse\n"),
    ] {
        let (_directory, capture) = library(
            &format!("signature-kinds-{label}"),
            &[
                ("src/app/model.vib", KINDS),
                ("src/app/broken.vib", broken),
                ("tests/main.vib", KIND_TEST),
            ],
        );
        let wanted = recorded
            .iter()
            .zip(expected.iter().map(String::as_str))
            .chain(none.iter().map(|subject| (subject, null)));
        for (subject, field) in wanted {
            let found = declaration_field(&capture, subject);
            if found != field {
                differences.push(format!("{label} {subject}: {found}"));
            }
        }
    }
    assert!(differences.is_empty(), "{differences:#?}");
}

/// The tree of the step 27 review's probe RQ-09.
const APPLIED: &str = "fn double takes {n: I32} returns r: I32 do\n  return I32.add(n n)\nendfn\n\n\
fn main takes {p: I32} returns r: I32 do\n  let y be double(\"x\") endlet\n  \
let z be I32.add(y p) endlet\n  let ok be I32.add(p 1i32) endlet\n  \
let q be double(p p) endlet\n  return I32.add(z ok)\nendfn\n";

/// A `match` whose `case` words are parts of it.
const MATCHED: &str = "type Pick\n  case pick {value: I32}\n  case empty\nendtype\n\
fn run takes {x: Pick} returns r: I32\n  do\n    match x\n      \
case Pick.pick(value = v) return v\n      case Pick.empty() return 0i32\n    \
endmatch\nendfn\n";

/// The span `<sourceId>#<start>-<end>` of `needle`'s `nth` occurrence in
/// `text`, through the end of `through` after it.
fn span_of(path: &str, text: &str, needle: &str, nth: usize, through: &str) -> String {
    let start = text
        .match_indices(needle)
        .nth(nth)
        .map(|(offset, _)| offset)
        .expect("the needle");
    let end = text[start..].find(through).expect("the end") + start + through.len();
    format!("{path}#{start}-{end}")
}

/// RQ-09 (step 27 review): one node per answer. The payload's `nodeId`
/// names the fact node, the node whose facts the semantic fields are, and
/// `context.nodeId` is the same; `syntax` describes the selected node and
/// states its span. The `(` of an application is a part of the
/// application, the `case` word of a `match` a part of the `match`, and an
/// identifier carries its own facts.
#[test]
fn an_answer_names_the_node_whose_facts_it_holds() {
    let (_directory, capture) = library(
        "semantic-fact-node",
        &[("src/app/main.vib", APPLIED), ("src/app/pick.vib", MATCHED)],
    );
    let paren = at("main.vib", APPLIED, "I32.add(p 1i32)", 0, 7);
    let application = span_of("src/app/main.vib", APPLIED, "I32.add(p 1i32)", 0, ")");
    let token = APPLIED.find("I32.add(p 1i32)").expect("the application") + 7;
    for include in [&[Include::Syntax, Include::Type][..], &[]] {
        let answer = rendered(&capture, &paren, include);
        assert!(
            answer.contains(&format!("\"metadata\":{{\"nodeId\":\"{application}\"")),
            "{include:?}: {answer}"
        );
    }
    let answer = rendered(&capture, &paren, &[Include::Syntax]);
    assert!(
        answer.contains(&format!(
            "\"span\":{{\"sourceId\":\"src/app/main.vib\",\"start\":{token},\"end\":{},",
            token + 1
        )),
        "{answer}"
    );
    let answer = rendered(&capture, &paren, &[Include::Context, Include::Signature]);
    assert!(
        answer.contains(&format!("\"context\":{{\"nodeId\":\"{application}\"")),
        "{answer}"
    );
    let case = at("pick.vib", MATCHED, "case Pick.pick", 0, 0);
    let matched = span_of("src/app/pick.vib", MATCHED, "match x", 0, "endmatch");
    let answer = rendered(&capture, &case, &[Include::Context]);
    assert!(
        answer.contains(&format!("\"metadata\":{{\"nodeId\":\"{matched}\"")),
        "{answer}"
    );
    assert!(
        answer.contains(&format!("\"context\":{{\"nodeId\":\"{matched}\"")),
        "{answer}"
    );
    let name = at("main.vib", APPLIED, "I32.add(p 1i32)", 0, 8);
    let identifier = span_of("src/app/main.vib", APPLIED, "p 1i32", 0, "p");
    for include in [&[Include::Context][..], &[]] {
        let answer = rendered(&capture, &name, include);
        assert!(
            answer.contains(&format!("\"metadata\":{{\"nodeId\":\"{identifier}\"")),
            "{include:?}: {answer}"
        );
    }
    let answer = rendered(&capture, &name, &[Include::Context]);
    assert!(
        answer.contains(&format!("\"context\":{{\"nodeId\":\"{identifier}\"")),
        "{answer}"
    );
}

/// RQ-07 (step 27 review): a comment is a part of no node of the checked
/// tree. At a position in one, `context.context` is the exact `trivia` and
/// every other semantic field of every member is unavailable: the five other
/// fields of `context`, the two of `type`, the four of `signature`, and the
/// five of `effects`. Rows: a comment in a body, one between the
/// declarations of a module, and one at its top.
#[test]
fn a_comment_holds_no_semantic_fact() {
    let top =
        "// the top of the module\nfn first returns r: I32 do return 1i32 endfn\n";
    let (_directory, capture) = library(
        "semantic-comment",
        &[
            ("src/app/model.vib", crate::query_subject::PROBE),
            ("src/app/top.vib", top),
        ],
    );
    let probe = crate::query_subject::PROBE;
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    for subject in [
        at("model.vib", probe, "// only a comment", 0, 3),
        at("model.vib", probe, "// leading comment of one", 0, 3),
        at("top.vib", top, "// the top", 0, 0),
    ] {
        let answer = rendered(
            &capture,
            &subject,
            &[
                Include::Context,
                Include::Type,
                Include::Signature,
                Include::Effects,
            ],
        );
        assert!(
            answer.contains("\"context\":{\"status\":\"exact\",\"value\":\"trivia\"}"),
            "{subject}: {answer}"
        );
        assert_eq!(
            answer.matches(unavailable).count(),
            16,
            "{subject}: {answer}"
        );
    }
}

/// Probe P43 (step 27 review): a position in a module of a `@path`
/// dependency is a position of the snapshot like any other. The use of the
/// parameter `n` in `@money.cents.cents` answers every member from the one
/// check: its node, the declaration it lies in, its role, context, and
/// identity, its exact types, the signature of its declaration, and the
/// effects of its body.
#[test]
fn a_position_in_a_dependency_answers_every_member() {
    let project = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} \
targets = [{name = @app kind = @lib root = \"src/app\"}] \
dependencies = [\"money\" = {kind = @path path = \"money\"}]}";
    let money = "{format = @project.v2 package = {name = \"money\" version = \"0.1.0\"} \
targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}";
    let cents = "fn cents takes {n: I32} returns r: I32\n  visibility @public\n  do\n  \
return I32.add(n 100i32)\nendfn\n";
    let main = "use @money.cents enduse\n\nfn total returns r: I32 do\n  \
return cents.cents(1i32)\nendfn\n";
    let directory = TempDir::project(
        "semantic-dependency",
        project,
        &[
            ("src/app/main.vib", main),
            ("money/project.vibon", money),
            ("money/src/money/cents.vib", cents),
        ],
    );
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    let path = "money/src/money/cents.vib";
    let offset = cents.find("n 100i32").expect("the use of n");
    let subject = format!("{path}:{offset}");
    let result = query(
        &capture,
        &subject,
        &including(&[
            Include::Syntax,
            Include::Context,
            Include::Signature,
            Include::Type,
            Include::Effects,
            Include::Diagnostics,
        ]),
    )
    .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"));
    let identity = result.identity.clone().expect("the declaration of cents");
    assert_eq!(identity.kind, "@fn");
    let answer = result.payload().to_string();
    let node = format!("\"{path}#{offset}-{}\"", offset + 1);
    for expected in [
        format!("\"metadata\":{{\"nodeId\":{node}"),
        format!("\"context\":{{\"nodeId\":{node}"),
        "\"syntaxKind\":\"@identifier\"".to_owned(),
        "\"role\":{\"status\":\"exact\",\"value\":\"@localBinding\"}".to_owned(),
        "\"context\":{\"status\":\"exact\",\"value\":\"argument\"}".to_owned(),
        format!(
            "\"identity\":{{\"status\":\"exact\",\"value\":{{\"kind\":\"@localBinding\",\
             \"canonical\":\"binder:{path}:16-17\"}}}}"
        ),
        "\"observedType\":{\"status\":\"exact\",\"value\":\"@i32\"}".to_owned(),
        "\"declaration\":{\"status\":\"exact\",\"value\":{\"binders\":[]".to_owned(),
        "\"kind\":{\"status\":\"exact\",\"value\":\"function\"}".to_owned(),
        "\"diagnostics\":{\"status\":\"exact\",\"value\":[]}".to_owned(),
    ] {
        assert!(answer.contains(&expected), "{expected}: {answer}");
    }
    assert_eq!(cents.find("n: I32"), Some(16));
}

/// Follow-up of the step 27 review, Q32: inside recovery `context` is the
/// recovered `recovery` and every other semantic field of every member is
/// unavailable, the four of `signature` and the five of `effects` too.
/// Rows: a zero-width recovery node (the missing `endfn`) and a recovered
/// token inside a body (a stray `)`), beside a module that checks.
#[test]
fn a_position_inside_recovery_holds_no_semantic_fact() {
    let missing = "fn f returns r: I32 do\n  return 1i32\n";
    let stray = "fn g returns r: I32 do\n  return ) 1i32\nendfn\n";
    let sound = "fn h returns r: I32 do\n  return 1i32\nendfn\n";
    let (_directory, capture) = library(
        "semantic-recovery",
        &[
            ("src/app/missing.vib", missing),
            ("src/app/stray.vib", stray),
            ("src/app/sound.vib", sound),
        ],
    );
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    let closer = stray.find(") 1i32").expect("the stray closer");
    for (subject, span) in [
        (
            format!("src/app/missing.vib:{}", missing.len() - 1),
            (missing.len() - 1, missing.len() - 1),
        ),
        (format!("src/app/stray.vib:{closer}"), (closer, closer + 1)),
    ] {
        let answer = rendered(
            &capture,
            &subject,
            &[
                Include::Syntax,
                Include::Context,
                Include::Type,
                Include::Signature,
                Include::Effects,
            ],
        );
        assert!(
            answer.contains("\"category\":\"recovery\""),
            "{subject}: {answer}"
        );
        assert!(
            answer.contains(&format!("\"start\":{},\"end\":{},", span.0, span.1)),
            "{subject}: {answer}"
        );
        assert!(
            answer.contains(
                "\"context\":{\"status\":\"recovered\",\"value\":\"recovery\"}"
            ),
            "{subject}: {answer}"
        );
        assert_eq!(
            answer.matches(unavailable).count(),
            16,
            "{subject}: {answer}"
        );
    }
}

// ---------------------------------------------------------------------------
// Step 28: the facts beside an error, at one node (RQ-01 with RQ-07, RQ-09).

/// A sound module with a comment in its body.
const SOUND: &str = "fn main takes {p: I32} returns r: I32 do\n  // a note\n  \
                     let ok be I32.add(p 1i32) endlet\n  return ok\nendfn\n";

/// A declaration whose body names what does not resolve.
const UNRESOLVED: &str =
    "fn bad takes {p: I32} returns r: I32 do\n  return I32.add(p nope)\nendfn\n";

/// The value of the first `"<key>":{"nodeId":` in `answer`.
fn node_after(answer: &str, key: &str) -> String {
    let needle = format!("\"{key}\":{{\"nodeId\":");
    let start = answer
        .find(&needle)
        .unwrap_or_else(|| panic!("{key}: {answer}"))
        + needle.len();
    let end = answer[start..]
        .find([',', '}'])
        .unwrap_or_else(|| panic!("{key}: {answer}"));
    answer[start..start + end].to_owned()
}

/// RQ-01 with RQ-07 and RQ-09: beside a module that does not resolve and a
/// declaration that names what does not resolve, a position on the `(` of
/// an application of a sound module answers the application's node with
/// exact facts; a comment there has the context `trivia` and no other fact;
/// inside the broken declaration the payload's node is the selected node,
/// the `(` itself, and every semantic field is unavailable, `authority`
/// included. At an entity and a slot, in the sound module and in the broken
/// one, `context`'s node is the payload's.
#[test]
fn the_facts_beside_an_error_are_at_one_node() {
    let (_directory, capture) = library(
        "semantic-one-node-beside-error",
        &[
            ("src/app/main.vib", SOUND),
            ("src/app/other.vib", "use @app.nothing enduse\n"),
            ("src/app/bad.vib", UNRESOLVED),
        ],
    );
    let every = [
        Include::Context,
        Include::Type,
        Include::Signature,
        Include::Effects,
    ];
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";

    let paren = at("main.vib", SOUND, "I32.add(p 1i32)", 0, 7);
    let application = format!(
        "\"{}\"",
        span_of("src/app/main.vib", SOUND, "I32.add(p 1i32)", 0, ")")
    );
    let answer = rendered(&capture, &paren, &every);
    assert_eq!(node_after(&answer, "metadata"), application, "{answer}");
    assert_eq!(node_after(&answer, "context"), application, "{answer}");
    for expected in [
        "\"role\":{\"status\":\"exact\",\"value\":\"@application\"}",
        "\"context\":{\"status\":\"exact\",\"value\":\"letValue\"}",
        "\"application\":{\"status\":\"exact\",\"value\":{\"kind\":\"@function\"",
        "\"observedType\":{\"status\":\"exact\",\"value\":\"@i32\"}",
        "\"declaration\":{\"status\":\"exact\",\"value\":{",
        "\"obligations\":{\"status\":\"exact\",\"value\":[]}",
        "\"visibleLocals\":{\"status\":\"exact\",",
        "\"authority\":{\"status\":\"exact\",\"value\":[]}",
    ] {
        assert!(answer.contains(expected), "{expected}: {answer}");
    }

    let comment = at("main.vib", SOUND, "// a note", 0, 3);
    let answer = rendered(&capture, &comment, &every);
    assert!(
        answer.contains("\"context\":{\"status\":\"exact\",\"value\":\"trivia\"}"),
        "{answer}"
    );
    assert_eq!(answer.matches(unavailable).count(), 16, "{answer}");

    let inside = UNRESOLVED.find("I32.add(p nope)").expect("the application") + 7;
    let answer = rendered(&capture, &format!("src/app/bad.vib:{inside}"), &every);
    let selected = format!("\"src/app/bad.vib#{inside}-{}\"", inside + 1);
    assert_eq!(node_after(&answer, "metadata"), selected, "{answer}");
    assert_eq!(node_after(&answer, "context"), selected, "{answer}");
    assert_eq!(answer.matches(unavailable).count(), 17, "{answer}");
    assert!(
        answer.contains(&format!("\"authority\":{unavailable}")),
        "{answer}"
    );

    for subject in [
        "@app.main.main",
        "@app.main.main.do",
        "@app.bad.bad",
        "@app.bad.bad.do",
    ] {
        let answer = rendered(&capture, subject, &[Include::Context]);
        assert_eq!(
            node_after(&answer, "context"),
            node_after(&answer, "metadata"),
            "{subject}: {answer}"
        );
    }
}

/// RQ-01 beside an unsupported form: a body the checker does not record as
/// written (`pick`'s contract call on `T`, whose bound leaves `Item` open)
/// leaves the application of an unrelated sound module with exact facts,
/// its declaration and obligations included, as it has without that body.
#[test]
fn an_unsupported_form_in_another_body_leaves_a_sound_one_exact() {
    let (_directory, capture) = library(
        "semantic-beside-unsupported",
        &[
            ("src/app/main.vib", SOUND),
            (
                "src/app/holder.vib",
                &crate::identities::HOLDER
                    .replace("BODY", "let _ be Iter.next(source) endlet"),
            ),
        ],
    );
    let (_alone, without) = library(
        "semantic-beside-unsupported-alone",
        &[("src/app/main.vib", SOUND)],
    );
    let every = [
        Include::Context,
        Include::Type,
        Include::Signature,
        Include::Effects,
    ];
    let paren = at("main.vib", SOUND, "I32.add(p 1i32)", 0, 7);
    let answer = rendered(&capture, &paren, &every);
    for expected in [
        "\"role\":{\"status\":\"exact\",\"value\":\"@application\"}",
        "\"application\":{\"status\":\"exact\",\"value\":{\"kind\":\"@function\"",
        "\"observedType\":{\"status\":\"exact\",\"value\":\"@i32\"}",
        "\"declaration\":{\"status\":\"exact\",\"value\":{",
        "\"obligations\":{\"status\":\"exact\",\"value\":[]}",
        "\"authority\":{\"status\":\"exact\",\"value\":[]}",
    ] {
        assert!(answer.contains(expected), "{expected}: {answer}");
    }
    assert_eq!(answer, rendered(&without, &paren, &every));
}
