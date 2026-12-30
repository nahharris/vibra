//! The `effects` member and the `effectWitnesses` expansion (M3 step 21;
//! `docs/spec/05-tooling.md`, "Effect and authority projections"; Q35).
//! The rows the corpus cannot hold: the witness against its negative twin's
//! diagnostic, the attack on the authority projection, the check behind the
//! member, one shape for every subject kind, and a snapshot that does not
//! resolve.

use sha2::{Digest, Sha256};
use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{
    Expand, Include, Member, MemberValue, QueryOptions, QueryResult, query,
};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use crate::support::{LIBRARY, TempDir};

/// `save` awaits `emit`, which awaits its callback: the chain of the row
/// `{DirWriteText}` has a hop through `emit` and one through `sink`.
const CHAIN: &str = "use @std.fs.DirWriteText enduse\n\nuse @std.fs.FsError enduse\n\n\
proc emit\n  takes {line: Str sink: Proc({Str} Result(Void FsError) {DirWriteText})}\n  \
returns outcome: Result(Void FsError)\n  performs {DirWriteText}\n  do\n    \
return await sink(line)\nendproc\n\n\
proc save\n  takes {sink: Proc({Str} Result(Void FsError) {DirWriteText})}\n  \
returns outcome: Result(Void FsError)\n  performs {DirWriteText}\n  do\n    \
return await emit(\"note\" sink)\nendproc\n";

/// The entry of a binary target with a policy on `@notes.reader`.
const ENTRY: &str = "use @std.env.EnvReadArgs enduse\n\nuse @std.fs.DirReadText enduse\n\n\
use @std.fs.RelativePath enduse\n\nuse @std.io.StdoutText enduse\n\n\
use @std.process.ExitCode enduse\n\n\
proc main\n  takes {args: EnvReadArgs notes: {reader: DirReadText} out: StdoutText}\n  \
returns code: ExitCode\n  performs {EnvReadArgs DirReadText StdoutText}\n  do\n    \
let Result.ok(value = path) be RelativePath([\"a.txt\"]) endlet\n    \
let Result.ok(value = text) be await DirReadText.read(notes.reader path) else\n      \
return ExitCode(1u8)\n    endlet\n    \
let _ be await StdoutText.write(out text) endlet\n    return ExitCode(0u8)\nendproc\n";

/// The project of [`ENTRY`].
const BIN: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
effects = [@std.env.EnvReadArgs @std.fs.DirReadText @std.io.StdoutText] \
grants = [@args = {provider = @host.env.args resource = {kind = @processArguments} after = []} \
@notes.reader: {provider = @host.fs.directory resource = {kind = @argumentPath index = 0u64 \
source = @args} policy = {format = @scopePolicy.v1 family = @filesystem expression = \
{kind = @fileRule root = @notes.reader prefix = [] depth = @tree actions = [@read] \
names = {kind = @suffix value = \".txt\"}}} after = [@args]} \
@out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}]}] \
dependencies = [=]}";

/// A tree of `project` and the module `main.vib` of text `text`, captured.
fn captured(label: &str, project: &str, text: &str) -> (TempDir, WorkspaceCapture) {
    let directory = TempDir::project(label, project, &[("src/app/main.vib", text)]);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    (directory, capture)
}

/// The position subject of the first `needle` in `text`, moved on by
/// `delta` bytes, and its offset.
fn at(text: &str, needle: &str, delta: usize) -> (String, usize) {
    let offset = text.find(needle).expect("the needle") + delta;
    (format!("src/app/main.vib:{offset}"), offset)
}

/// The answer to `subject` with `effects` and, when `witnesses`, the
/// `effectWitnesses` expansion.
fn answer(capture: &WorkspaceCapture, subject: &str, witnesses: bool) -> QueryResult {
    let options = QueryOptions {
        include: vec![Include::Effects],
        expand: if witnesses {
            vec![Expand::EffectWitnesses]
        } else {
            Vec::new()
        },
    };
    query(capture, subject, &options).unwrap_or_else(|refusal| panic!("{refusal:?}"))
}

/// The JSON value of `member`.
fn value(member: &Member) -> &Json {
    match &member.value {
        Some(MemberValue::Semantic(json)) => json,
        other => panic!("not a semantic member: {other:?}"),
    }
}

/// The field `name` of the object `json`.
fn field<'j>(json: &'j Json, name: &str) -> &'j Json {
    match json {
        Json::Object(fields) => fields
            .iter()
            .find_map(|(key, value)| (key == name).then_some(value))
            .unwrap_or_else(|| panic!("no `{name}` in {json:?}")),
        other => panic!("not an object: {other:?}"),
    }
}

/// The names of the fields of the object `json`.
fn names(json: &Json) -> Vec<&str> {
    match json {
        Json::Object(fields) => fields.iter().map(|(key, _)| key.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The integer `json`.
fn integer(json: &Json) -> usize {
    match json {
        Json::Integer(value) => usize::try_from(*value).expect("an offset"),
        other => panic!("not an integer: {other:?}"),
    }
}

/// The `{status, value}` field whose status is `status`.
fn has_status(json: &Json, status: &str) -> bool {
    field(json, "status") == &Json::String(status.to_owned())
}

/// The fields of the effects value, in order.
const FIELDS: [&str; 5] =
    ["enclosing", "application", "target", "authority", "awaited"];

/// `V2-TOOL-query-effects-witnesses`: the witness of `save` is the chain
/// `@effect.outsideCeiling` reports on its negative twin, the same body
/// with no ceiling, hop for hop (05: "A witness is the same chain, with the
/// same tie-breaks, that `@effect.outsideCeiling` reports"). The twin blanks
/// the row with spaces, so every span keeps its offsets.
#[test]
fn the_witness_is_the_chain_the_diagnostic_reports() {
    let (_directory, capture) = captured("effects-witness", LIBRARY, CHAIN);
    let (subject, _) = at(CHAIN, "emit(\"note\"", 4);
    let result = answer(&capture, &subject, true);
    let [(Expand::EffectWitnesses, witnesses)] = result.expansions.as_slice() else {
        panic!("{:?}", result.expansions);
    };
    let Json::Array(witnesses) = value(witnesses) else {
        panic!("{witnesses:?}");
    };
    let [witness] = witnesses.as_slice() else {
        panic!("one root: {witnesses:?}");
    };
    let Json::Array(hops) = field(witness, "hops") else {
        panic!("{witness:?}");
    };
    let spans = hops
        .iter()
        .map(|hop| {
            let span = field(hop, "span");
            (integer(field(span, "start")), integer(field(span, "end")))
        })
        .collect::<Vec<_>>();
    let ceiling = CHAIN.rfind("performs {DirWriteText}").expect("save's row");
    let mut twin = CHAIN.to_owned();
    twin.replace_range(
        ceiling..ceiling + "performs {DirWriteText}".len(),
        &" ".repeat("performs {DirWriteText}".len()),
    );
    let (_twin_directory, twin_capture) =
        captured("effects-witness-twin", LIBRARY, &twin);
    let check = check_snapshot(
        twin_capture.snapshot().expect("a snapshot"),
        None,
        &Expectations::default(),
    );
    let outside = check
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code() == DiagnosticCode::EffectOutsideCeiling)
        .collect::<Vec<_>>();
    let [diagnostic] = outside.as_slice() else {
        panic!("one diagnostic on save: {:?}", check.diagnostics());
    };
    let chain = diagnostic
        .related()
        .iter()
        .map(|related| (related.span.start(), related.span.end()))
        .collect::<Vec<_>>();
    assert_eq!(spans, chain);
    assert_eq!(spans.len(), 2, "through emit, then through the callback");
}

/// `ATK-query-authority-is-data`: the authority and target projections
/// grant nothing. The member is a JSON value, whose every variant is data
/// (the match below names them all, so a variant that carried anything
/// else would not compile), and the module that builds it names no grant
/// token (05: "It grants nothing").
#[test]
fn atk_query_authority_is_data() {
    const SOURCE: &str = include_str!("../../src/query/effects.rs");
    assert!(
        !SOURCE.contains("GrantToken"),
        "the effects projection names a grant token"
    );
    let (_directory, capture) = captured("effects-authority-data", BIN, ENTRY);
    let (subject, _) = at(ENTRY, "out text)", 0);
    let result = answer(&capture, &subject, false);
    let [(Include::Effects, effects)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    let effects = value(effects);
    let authority = field(field(effects, "authority"), "value");
    let target = field(field(effects, "target"), "value");
    assert!(matches!(authority, Json::Array(entries) if entries.len() == 3));
    assert_eq!(
        names(target),
        [
            "entry",
            "bindings",
            "possibleOperations",
            "startupOperations",
            "policies"
        ]
    );
    let mut pending = vec![authority, target];
    let mut seen = 0_usize;
    while let Some(json) = pending.pop() {
        seen += 1;
        match json {
            Json::Null | Json::Bool(_) | Json::Integer(_) | Json::String(_) => {}
            Json::Array(items) => pending.extend(items),
            Json::Object(fields) => {
                pending.extend(fields.iter().map(|(_, value)| value))
            }
        }
    }
    assert!(seen > 20, "{seen}");
}

/// `sha256:` and the lowercase hexadecimal SHA-256 of `bytes`.
fn sha256(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// Every policy hash a binding of `target` names is a key of
/// `target.policies`, and the document under it hashes to its key, so the
/// policy is there in plain terms (03: what a target may do "MUST be
/// presentable in plain terms"). A binding with no policy names `""` and no
/// key. `V2-TOOL-query-effects-target` states the same value as data.
#[test]
fn every_binding_policy_is_under_policies() {
    let (_directory, capture) = captured("effects-target-policies", BIN, ENTRY);
    let (subject, _) = at(ENTRY, "out text)", 0);
    let result = answer(&capture, &subject, false);
    let [(Include::Effects, effects)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    let target = field(field(value(effects), "target"), "value");
    let Json::Array(bindings) = field(target, "bindings") else {
        panic!("{target:?}");
    };
    let Json::Object(policies) = field(target, "policies") else {
        panic!("{target:?}");
    };
    let named = bindings
        .iter()
        .filter_map(|binding| match field(binding, "policy") {
            Json::String(hash) if hash.is_empty() => None,
            Json::String(hash) => Some(hash.as_str()),
            other => panic!("not a hash: {other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(named.len(), 1, "only `@notes.reader` has a policy");
    assert_eq!(
        policies
            .iter()
            .map(|(hash, _)| hash.as_str())
            .collect::<Vec<_>>(),
        named
    );
    for (hash, document) in policies {
        let Json::String(document) = document else {
            panic!("not a document: {document:?}");
        };
        assert!(
            document.starts_with("{format = @scopePolicy.v1 "),
            "{document}"
        );
        assert_eq!(&sha256(document.as_bytes()), hash);
    }
}

/// The `effects` value at `subject` of `capture`.
fn effects_at(capture: &WorkspaceCapture, subject: &str) -> Json {
    let result = answer(capture, subject, false);
    let [(Include::Effects, effects)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    value(effects).clone()
}

/// The report of an `await` is one value (05: "For each `await` a report
/// shows the operation, its delivery class, the driver bound for the
/// target, and the policy in plain terms"): in the entry, `awaited` names
/// the wire symbol, `@once`, and the binding of the receiver's leaf, whose
/// policy hash is a key of `target.policies`; the same `await` in a `proc`
/// that is no entry has the operation and an unavailable binding; an
/// awaited plan of a `proc` written in the package is `null`.
#[test]
fn the_report_of_an_await_is_one_value() {
    let (_entry_directory, entry) = captured("effects-await-entry", BIN, ENTRY);
    let (subject, _) = at(ENTRY, "DirReadText.read(", 16);
    let effects = effects_at(&entry, &subject);
    let awaited = field(&effects, "awaited");
    assert!(has_status(awaited, "exact"), "{awaited:?}");
    let awaited = field(awaited, "value");
    assert_eq!(field(awaited, "operation"), &Json::string("fs.readText"));
    assert_eq!(field(awaited, "delivery"), &Json::string("@once"));
    let binding = field(awaited, "binding");
    assert!(has_status(binding, "exact"), "{binding:?}");
    let binding = field(binding, "value");
    assert_eq!(field(binding, "leaf"), &Json::string("@notes.reader"));
    assert_eq!(
        field(binding, "provider"),
        &Json::string("@host.fs.directory")
    );
    let Json::String(hash) = field(binding, "policy") else {
        panic!("{binding:?}");
    };
    let Json::Object(policies) =
        field(field(field(&effects, "target"), "value"), "policies")
    else {
        panic!("{effects:?}");
    };
    assert!(policies.iter().any(|(key, _)| key == hash), "{policies:?}");

    let (_library_directory, library) =
        captured("effects-await-library", LIBRARY, ENTRY);
    let effects = effects_at(&library, &subject);
    let awaited = field(field(&effects, "awaited"), "value");
    assert_eq!(field(awaited, "operation"), &Json::string("fs.readText"));
    assert!(
        has_status(field(awaited, "binding"), "unavailable"),
        "{awaited:?}"
    );

    let (_chain_directory, chain) = captured("effects-await-plan", LIBRARY, CHAIN);
    let (subject, _) = at(CHAIN, "emit(\"note\"", 4);
    let awaited = field(&effects_at(&chain, &subject), "awaited").clone();
    assert!(has_status(&awaited, "exact"), "{awaited:?}");
    assert_eq!(field(&awaited, "value"), &Json::Null);
}

/// The names of the properties every `properties` object of the JSON
/// schema `text` declares. A scan of its tokens with its own stack: each
/// open object or array records whether it is the value of `properties`,
/// and a string followed by `:` directly inside such an object is a name.
pub(crate) fn property_names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut open = Vec::new();
    let mut key: Option<String> = None;
    let mut chars = text.chars().peekable();
    while let Some(next) = chars.next() {
        match next {
            '{' => open.push(key.take().as_deref() == Some("properties")),
            '[' => {
                key = None;
                open.push(false);
            }
            '}' | ']' => {
                open.pop();
            }
            '"' => {
                let mut string = String::new();
                while let Some(inner) = chars.next() {
                    match inner {
                        '"' => break,
                        '\\' => string.extend(chars.next()),
                        other => string.push(other),
                    }
                }
                while chars.next_if(|c| c.is_whitespace()).is_some() {}
                if chars.next_if_eq(&':').is_some() {
                    if open.last() == Some(&true) {
                        names.push(string.clone());
                    }
                    key = Some(string);
                } else {
                    key = None;
                }
            }
            _ => {}
        }
    }
    names
}

/// A payload record has a VIBON record form, so no field of the effects
/// member or of the witnesses is named by a reserved word.
#[test]
fn no_field_of_the_effects_schemas_is_a_reserved_word() {
    for schema in [
        include_str!("../../../vibra-schema/schemas/v2/query/effects.json"),
        include_str!("../../../vibra-schema/schemas/v2/query/effect-witnesses.json"),
        include_str!("../../../vibra-schema/schemas/v2/query/expansions.json"),
    ] {
        let names = property_names(schema);
        assert!(names.iter().any(|name| name == "kind"), "{names:?}");
        let reserved = names
            .iter()
            .filter(|name| vibra_syntax::is_reserved_word(name))
            .collect::<Vec<_>>();
        assert!(reserved.is_empty(), "reserved field names: {reserved:?}");
    }
}

/// Only a query records the effects: the check behind `vibra check` holds
/// none, the one behind a query with `effects` holds every local body's.
#[test]
fn only_a_query_with_effects_records_them() {
    let (_directory, capture) = captured("effects-who-pays", LIBRARY, CHAIN);
    let snapshot = capture.snapshot().expect("a snapshot");
    let check = check_snapshot(snapshot, None, &Expectations::default());
    assert!(!check.has_errors(), "{:?}", check.diagnostics());
    assert!(check.check().expect("a check").facts().effects().is_empty());
    let (subject, _) = at(CHAIN, "sink(line)", 4);
    let result = answer(&capture, &subject, false);
    let [(Include::Effects, effects)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    let enclosing = field(value(effects), "enclosing");
    assert!(has_status(enclosing, "exact"), "{enclosing:?}");
    assert!(has_status(
        field(field(enclosing, "value"), "performed"),
        "exact"
    ));
}

/// A member has one shape for every subject kind: at a position, at an
/// entity, and at a slot the value holds the same five fields, and a field
/// that does not apply is still `{status, value}`.
#[test]
fn every_subject_kind_has_the_five_fields() {
    let (_directory, capture) = captured("effects-shape", BIN, ENTRY);
    let (position, _) = at(ENTRY, "DirReadText.read(", 16);
    for subject in [
        position.as_str(),
        "@app.main.main",
        "@\"project.vibon\".targets.(@app).effects",
    ] {
        let result = answer(&capture, subject, true);
        let [(Include::Effects, effects)] = result.metadata.as_slice() else {
            panic!("{subject}: {:?}", result.metadata);
        };
        let effects = value(effects);
        assert_eq!(names(effects), FIELDS, "{subject}");
        for name in FIELDS {
            let part = field(effects, name);
            assert_eq!(names(part), ["status", "value"], "{subject} {name}");
        }
    }
}

/// RQ-01: an import that does not resolve lies in no declaration, so the
/// effects of a sound body beside it are exact; inside a declaration a
/// resolution error lies in, every field of the member is unavailable.
#[test]
fn an_unresolved_import_leaves_the_effects_of_a_sound_body() {
    let text = "use @app.missing enduse\n\n\
                proc main returns r: I32 do\n  return await log(2i32)\nendproc\n\n\
                proc log takes {n: I32} returns r: I32 do return n endproc\n\n\
                proc bad returns r: I32 do\n  return await log(nope)\nendproc\n";
    let (_directory, capture) = captured("effects-unresolved", LIBRARY, text);
    let effects_at = |needle: &str| {
        let (subject, _) = at(text, needle, 3);
        let result = answer(&capture, &subject, false);
        let [(Include::Effects, effects)] = result.metadata.as_slice() else {
            panic!("{:?}", result.metadata);
        };
        value(effects).clone()
    };
    let sound = effects_at("log(2i32)");
    for name in FIELDS {
        assert!(has_status(field(&sound, name), "exact"), "{name}");
    }
    let broken = effects_at("log(nope)");
    for name in FIELDS {
        assert!(has_status(field(&broken, name), "unavailable"), "{name}");
    }
}

/// The body of an anonymous `fn` has its effects, as any body: inside one
/// the enclosing body is the `fn`, exact, with no identity, the kind
/// `anonymousFunction`, and empty rows; `application` and `authority` are
/// decided there. Outside it the enclosing body is the `proc` around it.
#[test]
fn inside_an_anonymous_fn_the_enclosing_body_is_the_fn() {
    let text = "proc main returns r: I32 do\n  \
                let twice be fn takes {n: I32} returns m: I32 do return I32.add(n n) endfn endlet\n  \
                return twice(1i32)\nendproc\n";
    let (_directory, capture) = captured("effects-anonymous-fn", LIBRARY, text);
    let (inside, _) = at(text, "add(n n)", 3);
    let effects = effects_at(&capture, &inside);
    let enclosing = field(&effects, "enclosing");
    assert!(has_status(enclosing, "exact"), "{enclosing:?}");
    let body = field(enclosing, "value");
    assert_eq!(field(body, "identity"), &field_json("exact", Json::Null));
    assert_eq!(
        field(body, "kind"),
        &field_json("exact", Json::string("anonymousFunction"))
    );
    for row in ["ceiling", "performed"] {
        let row = field(body, row);
        assert!(has_status(row, "exact"), "{row:?}");
        assert_eq!(
            field(field(row, "value"), "roots"),
            &Json::Array(Vec::new())
        );
    }
    let application = field(&effects, "application");
    assert!(has_status(application, "exact"), "{application:?}");
    assert_eq!(
        field(field(field(application, "value"), "latent"), "roots"),
        &Json::Array(Vec::new())
    );
    let authority = field(&effects, "authority");
    assert_eq!(authority, &field_json("exact", Json::Array(Vec::new())));
    let (outside, _) = at(text, "twice(1i32)", 5);
    let effects = effects_at(&capture, &outside);
    let body = field(field(&effects, "enclosing"), "value");
    assert_eq!(
        field(body, "kind"),
        &field_json("exact", Json::string("proc"))
    );
}

/// The `{status, value}` field `{status: status, value: value}`.
fn field_json(status: &str, value: Json) -> Json {
    Json::Object(vec![
        ("status".to_owned(), Json::string(status)),
        ("value".to_owned(), value),
    ])
}

/// The probe of RQ-04 (step 27 review): a procedure that takes one grant.
const EMIT: &str = "use @std.io.StdoutText enduse\n\nuse @std.io.IoError enduse\n\n\
proc emit\n  takes {out: StdoutText}\n  returns outcome: Result(Void IoError)\n  \
performs {StdoutText}\n  do\n    return await StdoutText.write(out \"x\")\nendproc\n";

/// The rendered payload of `subject` with `context` and `effects`.
fn context_and_effects(capture: &WorkspaceCapture, subject: &str) -> String {
    let options = QueryOptions {
        include: vec![Include::Context, Include::Effects],
        expand: Vec::new(),
    };
    query(capture, subject, &options)
        .unwrap_or_else(|refusal| panic!("{subject}: {refusal:?}"))
        .payload()
        .to_string()
}

/// RQ-04 (step 27 review): `authority` is computed from the bindings visible
/// at the subject, so it is never more certain than `visibleLocals`. At an
/// entity, a slot, a parameter, and a keyword of the header the visible
/// locals are unavailable, and so is `authority`; in the body it lists the
/// grant `out`; where the locals are an exact empty list it is an exact
/// empty list. At the entry of a target, `target` still lists the bindings.
#[test]
fn authority_is_never_more_certain_than_the_visible_locals() {
    let unavailable = "{\"status\":\"unavailable\",\"value\":null}";
    let (_emit, capture) = captured("effects-authority-join", LIBRARY, EMIT);
    let parameter = at(EMIT, "out: StdoutText", 0).0;
    let end = at(EMIT, "endproc", 0).0;
    for subject in ["@app.main.emit", "@app.main.emit.takes", &parameter, &end] {
        let answer = context_and_effects(&capture, subject);
        assert!(
            answer.contains(&format!("\"authority\":{unavailable}")),
            "{subject}: {answer}"
        );
    }
    for subject in [&parameter, &end] {
        let answer = context_and_effects(&capture, subject);
        assert!(
            answer.contains(&format!("\"visibleLocals\":{unavailable}")),
            "{subject}: {answer}"
        );
    }
    let body = at(EMIT, "out \"x\"", 0).0;
    let answer = context_and_effects(&capture, &body);
    assert!(
        answer.contains("\"authority\":{\"status\":\"exact\",\"value\":[{")
            && answer.contains("\"name\":\"out\""),
        "{answer}"
    );
    let (_entry, capture) = captured("effects-authority-entry", BIN, ENTRY);
    let answer = context_and_effects(&capture, "@app.main.main");
    assert!(
        answer.contains(&format!("\"authority\":{unavailable}")),
        "{answer}"
    );
    assert!(answer.contains("\"bindings\":[{"), "{answer}");
    let none = "fn one returns r: I32 do return 1i32 endfn\n";
    let (_none, capture) = captured("effects-authority-none", LIBRARY, none);
    let answer = context_and_effects(&capture, &at(none, "1i32", 0).0);
    let empty = "{\"status\":\"exact\",\"value\":[]}";
    assert!(
        answer.contains(&format!("\"visibleLocals\":{empty}")),
        "{answer}"
    );
    assert!(
        answer.contains(&format!("\"authority\":{empty}")),
        "{answer}"
    );
}
