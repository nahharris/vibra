//! The `references`, `members`, `calls`, `applications`, and `declarations`
//! expansions (M3 step 29; `docs/spec/05-tooling.md`, "Workspace queries"
//! and "Index records"; Q34). The rows the corpus cannot hold: a record's
//! claim and witness identities are compared with the identities of steps
//! 08 and 13, computed here from a check of their own, and every other field
//! is written by hand from the spec.

use sha2::{Digest, Sha256};
use vibra_workspace::identity::{Identities, identities};
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{
    Expand, Include, Member, MemberStatus, MemberValue, QueryOptions, query,
};
use vibra_workspace::{
    Discovery, Expectations, WorkspaceCapture, check_snapshot, resolve_input,
};

use crate::support::{LIBRARY, TempDir};

/// A type with two `fn` members, one of them guarded, and a `proc` member,
/// a function that constructs it, and a `proc` that applies the member.
const MODEL: &str = "type User of {name: Str}\n  \
fn nameLength takes {user: Self} returns n: U64 do\n    \
return (Str.length user.name)\n  endfn\n  \
fn clamp takes {x: I32} returns r: I32 requires (Ordered.greater x 0i32) do\n    \
return x\n  endfn\n  \
proc greet takes {user: Self} returns r: (Result I32 Str) do\n    \
return (Result.ok value = 1i32)\n  endproc\nendtype\n\n\
fn make returns u: User do\n  return (User name = \"a\")\nendfn\n\n\
proc plan returns r: (Result I32 Str) do\n  return await (User.greet (make))\nendproc\n";

/// A type with a member that checks on its own and one whose body has a
/// type error.
const BOX: &str = "type Box of {n: I32}\n  \
fn good returns r: I32 do\n    return 1i32\n  endfn\n  \
fn bad returns r: I32 do\n    return \"x\"\n  endfn\nendtype\n";

/// The fields of a declaration record, in the chapter's order.
const DECLARATION: [&str; 9] = [
    "id", "kind", "module", "owner", "access", "source", "text", "binding", "facts",
];

/// The fields of a `facts` record, in the chapter's order.
const FACTS: [&str; 8] = [
    "signature",
    "ceiling",
    "effects",
    "errors",
    "applications",
    "contracts",
    "claimIdentity",
    "witnessIdentity",
];

/// The fields of an application fact of the index, in the chapter's order.
const APPLICATION: [&str; 8] = [
    "source",
    "kind",
    "callee",
    "calleeType",
    "positional",
    "labels",
    "resultType",
    "dispatch",
];

/// The declaration identity of the anchor of package `hello` 0.1.0
/// (`docs/spec/02-type-system.md`, "Declared types").
fn anchor(module: &str, owner: &str, kind: &str, name: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"vibraDeclarationIdentityV2\0");
    for part in ["hello", "0.1.0", module, owner, kind, name] {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

/// The tree of [`LIBRARY`] with `module` as `src/app/model.vib`, captured.
fn captured(label: &str, module: &str) -> (TempDir, WorkspaceCapture) {
    let directory = TempDir::project(label, LIBRARY, &[("src/app/model.vib", module)]);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    (directory, capture)
}

/// The identities of the declarations of `capture`, from a check and a
/// resolution of their own.
fn identities_of(capture: &WorkspaceCapture) -> Identities {
    let snapshot = capture.snapshot().expect("a snapshot");
    let input = resolve_input(snapshot).expect("the library loads");
    let resolution = vibra_resolve::resolve(&input);
    let check = check_snapshot(snapshot, None, &Expectations::default());
    identities(
        snapshot,
        &input,
        &resolution,
        check.check(),
        check.entries(),
        check.covered(),
    )
    .expect("the identities")
}

/// The one expansion `expand` of `subject`.
fn expansion(capture: &WorkspaceCapture, subject: &str, expand: Expand) -> Member {
    let options = QueryOptions {
        include: Vec::new(),
        expand: vec![expand],
    };
    let result = query(capture, subject, &options)
        .unwrap_or_else(|refusal| panic!("{refusal:?}"));
    let [(answered, member)] =
        <[_; 1]>::try_from(result.expansions).expect("one expansion");
    assert_eq!(answered, expand);
    member
}

/// The list of the expansion `expand` of `subject`.
fn list(capture: &WorkspaceCapture, subject: &str, expand: Expand) -> Vec<Json> {
    match expansion(capture, subject, expand).value {
        Some(MemberValue::Semantic(Json::Array(items))) => items,
        other => panic!("{subject} {expand:?}: not a list: {other:?}"),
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

/// The names of the fields of the object `json`, in order.
fn names(json: &Json) -> Vec<&str> {
    match json {
        Json::Object(fields) => fields.iter().map(|(key, _)| key.as_str()).collect(),
        other => panic!("not an object: {other:?}"),
    }
}

/// The string `text`.
fn string(text: &str) -> Json {
    Json::String(text.to_owned())
}

/// The span record of the first `needle` of `text` in `src/app/model.vib`,
/// `needle` running from its start for `length` bytes.
fn span(text: &str, needle: &str, length: usize) -> Json {
    let start = text.find(needle).expect("the needle");
    Json::Object(vec![
        ("sourceId".to_owned(), string("src/app/model.vib")),
        ("start".to_owned(), Json::Integer(start as u64)),
        ("end".to_owned(), Json::Integer((start + length) as u64)),
    ])
}

/// The span record of the member of [`MODEL`] that starts with `opener`
/// and ends with the first `closer` after it.
fn member_span(opener: &str, closer: &str) -> Json {
    let start = MODEL.find(opener).expect("the opener");
    let end = start + MODEL[start..].find(closer).expect("the closer") + closer.len();
    span(MODEL, opener, end - start)
}

/// `V2-TOOL-query-expand-members`: the members of `User` are the
/// declaration records of its two `fn` members and its `proc` member,
/// sorted by the UTF-8 bytes of `id`, each with every field of the chapter
/// in its order: the owner is `User`, both members are private, the text is
/// the formatted source, and an established `facts` holds the identities of
/// steps 08 and 13.
#[test]
fn members_are_the_declaration_records_of_the_members() {
    let (_directory, capture) = captured("expand-members", MODEL);
    let identities = identities_of(&capture);
    let owner = anchor("@app.model", "", "@type", "User");
    let mut expected = [
        (
            anchor("@app.model", "User", "@fn", "nameLength"),
            "@fn",
            member_span("fn nameLength", "endfn"),
            "fn nameLength takes {user: Self} returns n: U64 do \
             return (Str.length user.name) endfn",
        ),
        (
            anchor("@app.model", "User", "@fn", "clamp"),
            "@fn",
            member_span("fn clamp", "endfn"),
            "fn clamp takes {x: I32} returns r: I32 requires (Ordered.greater x 0i32) do \
             return x endfn",
        ),
        (
            anchor("@app.model", "User", "@proc", "greet"),
            "@proc",
            member_span("proc greet", "endproc"),
            "proc greet takes {user: Self} returns r: (Result I32 Str) do \
             return (Result.ok value = 1i32) endproc",
        ),
    ];
    expected.sort_by(|left, right| left.0.as_bytes().cmp(right.0.as_bytes()));
    let members = list(&capture, "@app.model.User", Expand::Members);
    assert_eq!(members.len(), expected.len(), "{members:?}");
    for (record, (id, kind, source, text)) in members.iter().zip(expected) {
        assert_eq!(names(record), DECLARATION);
        assert_eq!(field(record, "id"), &string(&id));
        assert_eq!(field(record, "kind"), &string(kind));
        assert_eq!(field(record, "module"), &string("@app.model"));
        assert_eq!(field(record, "owner"), &string(&owner));
        assert_eq!(field(record, "access"), &string("@private"));
        assert_eq!(field(record, "source"), &source);
        assert_eq!(field(record, "text"), &string(text));
        assert_eq!(field(record, "binding"), &Json::Null);
        let known = identities.declarations.get(&id).expect("a claim");
        let facts = field(record, "facts");
        assert_eq!(
            field(facts, "claimIdentity"),
            &string(known.claim().expect("a claim"))
        );
        assert_eq!(
            field(facts, "witnessIdentity"),
            &string(known.witness().expect("a witness"))
        );
    }
}

/// A declaration with no members has none, and the members of a member
/// are its own.
#[test]
fn a_declaration_without_members_has_an_empty_list() {
    let (_directory, capture) = captured("expand-members-none", MODEL);
    assert!(list(&capture, "@app.model.make", Expand::Members).is_empty());
    assert!(list(&capture, "@app.model.User.greet", Expand::Members).is_empty());
}

/// `V2-TOOL-query-expand-declaration-facts`: the `facts` of a guarded `fn`
/// and of a `proc` hold every field in the chapter's order: the signature
/// record, the written and the performed row of the `proc` only, the
/// ordinary result error type `Str` of `Result(I32 Str)`, the applications
/// of the body sorted by source, the guard with no consequence, and the two
/// identities of steps 08 and 13.
#[test]
fn the_facts_of_a_declaration_hold_every_field() {
    let (_directory, capture) = captured("expand-facts", MODEL);
    let identities = identities_of(&capture);
    let members = list(&capture, "@app.model.User", Expand::Members);
    let record = |id: &str| {
        members
            .iter()
            .find(|record| field(record, "id") == &string(id))
            .unwrap_or_else(|| panic!("no record {id}"))
            .clone()
    };
    let empty_row = Json::Object(vec![("roots".to_owned(), Json::Array(Vec::new()))]);

    let clamp_id = anchor("@app.model", "User", "@fn", "clamp");
    let clamp = record(&clamp_id);
    let facts = field(&clamp, "facts");
    assert_eq!(names(facts), FACTS);
    let signature = field(facts, "signature");
    assert_eq!(field(signature, "binders"), &Json::Array(Vec::new()));
    assert_eq!(
        field(signature, "typeInfo"),
        &Json::Object(vec![
            ("kind".to_owned(), string("@fn")),
            ("parameters".to_owned(), Json::Array(vec![string("@i32")])),
            ("labels".to_owned(), Json::Object(Vec::new())),
            ("result".to_owned(), string("@i32")),
        ])
    );
    assert_eq!(field(facts, "ceiling"), &Json::Null);
    assert_eq!(field(facts, "effects"), &Json::Null);
    assert_eq!(field(facts, "errors"), &Json::Array(Vec::new()));
    let Json::Array(applications) = field(facts, "applications") else {
        panic!("{facts:?}");
    };
    let [guard] = applications.as_slice() else {
        panic!("{applications:?}");
    };
    assert_eq!(names(guard), APPLICATION);
    assert_eq!(field(guard, "kind"), &string("@contract"));
    assert_eq!(
        field(guard, "source"),
        &span(
            MODEL,
            "Ordered.greater(x 0i32)",
            "Ordered.greater(x 0i32)".len()
        )
    );
    assert_eq!(field(guard, "callee"), &Json::Null);
    assert_eq!(
        field(guard, "positional"),
        &Json::Array(vec![string("@i32"), string("@i32")])
    );
    assert_ne!(field(guard, "dispatch"), &Json::Null);
    assert_eq!(
        field(facts, "contracts"),
        &Json::Array(vec![Json::Object(vec![
            ("kind".to_owned(), string("@requires")),
            ("predicate".to_owned(), string("Ordered.greater(x 0i32)")),
            ("consequence".to_owned(), Json::Null),
        ])])
    );
    let known = identities.declarations.get(&clamp_id).expect("a claim");
    assert_eq!(
        field(facts, "claimIdentity"),
        &string(known.claim().expect("a claim"))
    );
    assert_eq!(
        field(facts, "witnessIdentity"),
        &string(known.witness().expect("a witness"))
    );

    let greet = record(&anchor("@app.model", "User", "@proc", "greet"));
    let facts = field(&greet, "facts");
    assert_eq!(names(facts), FACTS);
    let type_info = field(field(facts, "signature"), "typeInfo");
    assert_eq!(field(type_info, "kind"), &string("@proc"));
    let result = field(type_info, "result");
    assert_eq!(field(result, "path"), &string("@std.result.Result"));
    let Json::Array(arguments) = field(result, "arguments") else {
        panic!("{result:?}");
    };
    let [ok, error] = arguments.as_slice() else {
        panic!("{arguments:?}");
    };
    assert_eq!(ok, &string("@i32"));
    assert_eq!(field(error, "path"), &string("@std.str.Str"));
    assert_eq!(field(facts, "errors"), &Json::Array(vec![error.clone()]));
    assert_eq!(field(facts, "ceiling"), &empty_row);
    assert_eq!(field(facts, "effects"), &empty_row);
    let Json::Array(applications) = field(facts, "applications") else {
        panic!("{facts:?}");
    };
    let [construction] = applications.as_slice() else {
        panic!("{applications:?}");
    };
    assert_eq!(field(construction, "kind"), &string("@constructor"));
    assert_eq!(
        field(construction, "source"),
        &span(
            MODEL,
            "Result.ok(value: 1i32)",
            "Result.ok(value: 1i32)".len()
        )
    );
    assert_eq!(field(construction, "resultType"), result);
    assert_eq!(field(facts, "contracts"), &Json::Array(Vec::new()));

    let length = record(&anchor("@app.model", "User", "@fn", "nameLength"));
    let Json::Array(applications) = field(field(&length, "facts"), "applications")
    else {
        panic!("{length:?}");
    };
    let sources = applications
        .iter()
        .map(|application| field(application, "source").clone())
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        [
            span(
                MODEL,
                "Str.length(user.name)",
                "Str.length(user.name)".len()
            ),
            span(MODEL, "user.name)", "user.name".len()),
        ],
        "sorted by source"
    );
    // R5: a function's callee type is its own; a projection applies its
    // record, `user` of type `User`; a constructor and a contract apply no
    // value. Every application has its result type.
    let [call, projection] = applications.as_slice() else {
        panic!("{applications:?}");
    };
    assert_eq!(field(field(call, "calleeType"), "kind"), &string("@fn"));
    let user = field(projection, "calleeType");
    assert_eq!(field(user, "path"), &string("@app.model.User"));
    assert_eq!(
        field(user, "seed"),
        &string(&anchor("@app.model", "", "@type", "User"))
    );
    assert_eq!(
        field(field(projection, "resultType"), "path"),
        &string("@std.str.Str")
    );
    assert_eq!(field(construction, "calleeType"), &Json::Null);
    assert_eq!(field(guard, "calleeType"), &Json::Null);
    assert_ne!(field(guard, "resultType"), &Json::Null);
}

/// `V2-TOOL-query-expand-declaration-body-error`: a member whose body has
/// an error keeps its claim, since no field of a claim is computed from a
/// body, and has no witness, since its body is not checked to the end; its
/// `facts` state the claim and a `null` witness. The member beside it that
/// checks keeps both identities, and its `facts` state both.
#[test]
fn a_declaration_with_a_body_error_states_its_claim_alone() {
    let (_directory, capture) = captured("expand-no-facts", BOX);
    let identities = identities_of(&capture);
    let bad = anchor("@app.model", "Box", "@fn", "bad");
    let good = anchor("@app.model", "Box", "@fn", "good");
    assert!(identities.claim(&bad).is_some(), "{identities:?}");
    assert!(identities.witness(&bad).is_none(), "{identities:?}");
    assert!(identities.claim(&good).is_some(), "{identities:?}");
    assert!(identities.witness(&good).is_some(), "{identities:?}");
    let members = list(&capture, "@app.model.Box", Expand::Members);
    let facts_of = |name: &str| {
        let id = anchor("@app.model", "Box", "@fn", name);
        members
            .iter()
            .find(|record| field(record, "id") == &string(&id))
            .map(|record| field(record, "facts").clone())
            .unwrap_or_else(|| panic!("no record {name}: {members:?}"))
    };
    let facts = facts_of("bad");
    assert_eq!(
        field(&facts, "claimIdentity"),
        &string(identities.claim(&bad).unwrap_or_default())
    );
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
    let facts = facts_of("good");
    assert_eq!(
        field(&facts, "claimIdentity"),
        &string(identities.claim(&good).unwrap_or_default())
    );
    assert_eq!(
        field(&facts, "witnessIdentity"),
        &string(identities.witness(&good).unwrap_or_default())
    );
}

/// `V2-TOOL-query-expand-applications`: the applications of a type are its
/// constructions and those of a `proc` the building of its plans, each an
/// application fact whose callee is the subject; a call through `await`
/// builds the plan it awaits.
#[test]
fn applications_are_every_application_of_the_subject() {
    let (_directory, capture) = captured("expand-applications", MODEL);
    let user = anchor("@app.model", "", "@type", "User");
    let constructions = list(&capture, "@app.model.User", Expand::Applications);
    let [construction] = constructions.as_slice() else {
        panic!("{constructions:?}");
    };
    assert_eq!(names(construction), APPLICATION);
    assert_eq!(field(construction, "kind"), &string("@constructor"));
    assert_eq!(field(construction, "callee"), &string(&user));
    assert_eq!(
        field(construction, "source"),
        &span(MODEL, "User(name: \"a\")", "User(name: \"a\")".len())
    );
    assert_eq!(field(construction, "positional"), &Json::Array(Vec::new()));
    assert_eq!(
        field(field(construction, "resultType"), "seed"),
        &string(&user)
    );
    assert_eq!(field(construction, "dispatch"), &Json::Null);

    let greet = anchor("@app.model", "User", "@proc", "greet");
    let plans = list(&capture, "@app.model.User.greet", Expand::Applications);
    let [plan] = plans.as_slice() else {
        panic!("{plans:?}");
    };
    assert_eq!(field(plan, "kind"), &string("@procPlan"));
    assert_eq!(field(plan, "callee"), &string(&greet));
    assert_eq!(
        field(plan, "source"),
        &span(MODEL, "User.greet(make())", "User.greet(make())".len())
    );
    assert_eq!(field(field(plan, "calleeType"), "kind"), &string("@proc"));
    assert_eq!(
        list(&capture, "@app.model.User.greet", Expand::Calls),
        plans,
        "building a plan is a call"
    );
    assert!(list(&capture, "@app.model.User", Expand::Calls).is_empty());
}

/// An expansion is unavailable where it has no subject declaration: at
/// `@workspace` and at a slot of `project.vibon`. In a snapshot with a name
/// error each is still the index's records filtered (RB-07 of the breadth
/// review): `references` and `members` are exact, and `calls`, which reads
/// a body that was not checked to its end, is `recovered`. `declarations`
/// is decided per declaration, so beside the name error it lists `f` and
/// its module.
#[test]
fn an_expansion_without_its_inputs_is_unavailable() {
    let (_directory, capture) = captured("expand-unavailable", MODEL);
    for (subject, expand) in [
        ("@workspace", Expand::References),
        ("@workspace", Expand::Members),
        ("@\"project.vibon\".targets", Expand::Calls),
    ] {
        let member = expansion(&capture, subject, expand);
        assert!(member.value.is_none(), "{subject} {expand:?}: {member:?}");
    }
    let (_broken, unresolved) = captured(
        "expand-unresolved",
        "fn f returns r: I32 do return (g) endfn\n",
    );
    for (expand, status) in [
        (Expand::References, MemberStatus::Exact),
        (Expand::Calls, MemberStatus::Recovered),
        (Expand::Members, MemberStatus::Exact),
    ] {
        let member = expansion(&unresolved, "@app.model.f", expand);
        assert_eq!(member.status, status, "{expand:?}: {member:?}");
        assert_eq!(
            member.value,
            Some(MemberValue::Semantic(Json::Array(Vec::new()))),
            "{expand:?}"
        );
    }
    let records = list(&unresolved, "@app.model.f", Expand::Declarations);
    let mut kinds = records
        .iter()
        .map(|record| field(record, "kind").clone())
        .collect::<Vec<_>>();
    kinds.sort_by_key(|kind| format!("{kind:?}"));
    assert_eq!(kinds, [string("@fn"), string("@module")], "{records:?}");
}

/// `declarations` is the same list at every subject: the records of the
/// local package, the module's with no `access` and no `facts`, every other
/// with its `access`, and, in a snapshot that checks, the `facts` of every
/// declaration with a claim, with the identities of steps 08 and 13.
#[test]
fn declarations_are_the_records_of_the_package() {
    let (_directory, capture) = captured("expand-declarations", MODEL);
    let identities = identities_of(&capture);
    let records = list(&capture, "@workspace", Expand::Declarations);
    for subject in ["@app.model.User", "@app.model.make", "src/app/model.vib:0"] {
        assert_eq!(
            list(&capture, subject, Expand::Declarations),
            records,
            "{subject}"
        );
    }
    let ids = records
        .iter()
        .map(|record| match field(record, "id") {
            Json::String(id) => id.clone(),
            other => panic!("{other:?}"),
        })
        .collect::<Vec<_>>();
    let mut sorted = ids.clone();
    sorted.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    assert_eq!(ids, sorted, "sorted by id");
    let module = anchor("@app.model", "", "@module", "model");
    for record in &records {
        assert_eq!(names(record), DECLARATION);
        let Json::String(id) = field(record, "id") else {
            panic!("{record:?}");
        };
        if id == &module {
            assert_eq!(field(record, "kind"), &string("@module"));
            assert_eq!(field(record, "access"), &Json::Null);
            assert_eq!(field(record, "facts"), &Json::Null);
            assert_eq!(
                field(record, "source"),
                &span(MODEL, "type User", MODEL.len())
            );
        } else {
            assert_eq!(field(record, "access"), &string("@private"), "{id}");
            let known = identities.declarations.get(id).expect("a claim");
            let facts = field(record, "facts");
            assert_eq!(
                field(facts, "claimIdentity"),
                &string(known.claim().expect("a claim"))
            );
            assert_eq!(
                field(facts, "witnessIdentity"),
                &string(known.witness().expect("a witness"))
            );
        }
    }
    let expected = [
        module.clone(),
        anchor("@app.model", "", "@type", "User"),
        anchor("@app.model", "User", "@fn", "nameLength"),
        anchor("@app.model", "User", "@fn", "clamp"),
        anchor("@app.model", "User", "@proc", "greet"),
        anchor("@app.model", "", "@fn", "make"),
        anchor("@app.model", "", "@proc", "plan"),
    ];
    let mut expected = expected.to_vec();
    expected.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    assert_eq!(ids, expected);
}

/// An interface whose abstract operation writes no `performs` and whose
/// operation with a body writes `{Clock}`.
const LOG: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\n  \
proc appendTwice takes {log: Self entry: Str} returns done: Void performs {Clock} do\n    \
let _ be await (Log.append log entry) endlet\n    return await (Log.append log entry)\n  \
endproc\nendinterface\n\n\
interface Clock\n  proc now takes {clock: Self} returns at: I64 endproc\nendinterface\n";

/// The entity reference record of the interface `name` of `@app.model`.
fn interface_root(name: &str) -> Json {
    Json::Object(vec![
        ("path".to_owned(), string(&format!("@app.model.{name}"))),
        (
            "seed".to_owned(),
            string(&anchor("@app.model", "", "@interface", name)),
        ),
    ])
}

/// The row of `roots`.
fn row(roots: Vec<Json>) -> Json {
    Json::Object(vec![("roots".to_owned(), Json::Array(roots))])
}

/// Step 29 report, R6: `ceiling` is the ceiling the effects projection
/// states for the same declaration, the written `performs` with its owner
/// for an operation, so the abstract operation `append` has the ceiling
/// `{Log}` and no `effects`, having no body; `appendTwice` has `{Clock Log}`,
/// equal to `effects.enclosing.ceiling` at a position in its body, and its
/// performed row equal to `enclosing.performed` there.
#[test]
fn the_ceiling_is_the_projection_s_and_needs_no_body() {
    let (_directory, capture) = captured("expand-ceiling", LOG);
    let members = list(&capture, "@app.model.Log", Expand::Members);
    let facts_of = |name: &str| {
        let id = anchor("@app.model", "Log", "@proc", name);
        members
            .iter()
            .find(|record| field(record, "id") == &string(&id))
            .map(|record| field(record, "facts").clone())
            .unwrap_or_else(|| panic!("no record {name}: {members:?}"))
    };
    let append = facts_of("append");
    assert_eq!(field(&append, "ceiling"), &row(vec![interface_root("Log")]));
    assert_eq!(field(&append, "effects"), &Json::Null);

    let twice = facts_of("appendTwice");
    assert_eq!(
        field(&twice, "ceiling"),
        &row(vec![interface_root("Clock"), interface_root("Log")])
    );
    let offset = LOG.find("Log.append(log entry) endlet").expect("the await");
    let options = QueryOptions {
        include: vec![Include::Effects],
        expand: Vec::new(),
    };
    let result = query(&capture, &format!("src/app/model.vib:{offset}"), &options)
        .unwrap_or_else(|refusal| panic!("{refusal:?}"));
    let [(Include::Effects, effects)] = result.metadata.as_slice() else {
        panic!("{:?}", result.metadata);
    };
    let Some(MemberValue::Semantic(effects)) = &effects.value else {
        panic!("{effects:?}");
    };
    let enclosing = field(field(effects, "enclosing"), "value");
    assert_eq!(
        field(field(enclosing, "identity"), "value"),
        &Json::Object(vec![
            ("kind".to_owned(), string("@proc")),
            (
                "canonical".to_owned(),
                string(&anchor("@app.model", "Log", "@proc", "appendTwice"))
            ),
        ])
    );
    assert_eq!(
        field(field(enclosing, "ceiling"), "value"),
        field(&twice, "ceiling")
    );
    assert_eq!(
        field(field(enclosing, "performed"), "value"),
        field(&twice, "effects")
    );
    assert_eq!(field(&twice, "effects"), &row(vec![interface_root("Log")]));
}

/// The module of RI-13 (`evidence/fix-identity.md`): a sound function, one
/// whose body has a type error, and a caller of that one.
const RI13: &str = "fn ok returns n: I32 visibility @public do return 1i32 endfn\n\n\
fn broken returns n: I32 visibility @public do return \"x\" endfn\n\n\
fn caller returns n: I32 visibility @public do return (broken) endfn\n";

/// The tree of [`LIBRARY`] with each of `files` under `src/app`, captured.
fn captured_modules(
    label: &str,
    files: &[(&str, &str)],
) -> (TempDir, WorkspaceCapture) {
    let files = files
        .iter()
        .map(|(path, text)| (format!("src/app/{path}"), *text))
        .collect::<Vec<_>>();
    let files = files
        .iter()
        .map(|(path, text)| (path.as_str(), *text))
        .collect::<Vec<_>>();
    let directory = TempDir::project(label, LIBRARY, &files);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    (directory, capture)
}

/// The `facts` of the record of `id` in the `declarations` expansion of
/// `capture`.
fn declared_facts(capture: &WorkspaceCapture, id: &str) -> Json {
    let records = list(capture, "@workspace", Expand::Declarations);
    records
        .iter()
        .find(|record| field(record, "id") == &string(id))
        .map(|record| field(record, "facts").clone())
        .unwrap_or_else(|| panic!("no record {id}: {records:?}"))
}

/// The identity `found`, or `null`.
fn stated(found: Option<&str>) -> Json {
    found.map_or(Json::Null, string)
}

/// RI-13, `V2-TOOL-fix-identity-query-each-identity`: a query states each
/// identity that exists and `null` for the other. `ok` states both;
/// `broken`, whose body has a type error, states its claim and a `null`
/// witness; `caller` states its claim and a `null` witness, its dependency
/// having none. Each stated identity is the one of steps 08 and 13.
#[test]
fn ri13_a_query_states_each_identity_that_exists() {
    let (_directory, capture) = captured("ri13-each", RI13);
    let identities = identities_of(&capture);
    for (name, witnessed) in [("ok", true), ("broken", false), ("caller", false)] {
        let id = anchor("@app.model", "", "@fn", name);
        let claim = identities.claim(&id);
        let witness = identities.witness(&id);
        assert!(claim.is_some(), "{name}: {identities:?}");
        assert_eq!(witness.is_some(), witnessed, "{name}: {identities:?}");
        let facts = declared_facts(&capture, &id);
        assert_eq!(names(&facts), FACTS, "{name}");
        assert_eq!(field(&facts, "claimIdentity"), &stated(claim), "{name}");
        assert_eq!(field(&facts, "witnessIdentity"), &stated(witness), "{name}");
    }
}

/// RI-13, `V2-TOOL-fix-identity-query-header-error`: a labelled default of
/// the wrong type is an error in the header, so the declaration has neither
/// identity and its record has no `facts`; `ok` beside it states both.
#[test]
fn ri13_a_header_error_leaves_no_facts() {
    let module = "fn ok returns n: I32 do return 1i32 endfn\n\n\
                  fn wrong labelled {by: I32 be \"x\"} returns n: I32 do return by endfn\n";
    let (_directory, capture) = captured("ri13-header", module);
    let identities = identities_of(&capture);
    let wrong = anchor("@app.model", "", "@fn", "wrong");
    assert!(identities.claim(&wrong).is_none(), "{identities:?}");
    assert!(identities.witness(&wrong).is_none(), "{identities:?}");
    assert_eq!(declared_facts(&capture, &wrong), Json::Null);
    let ok = anchor("@app.model", "", "@fn", "ok");
    let facts = declared_facts(&capture, &ok);
    assert_eq!(
        field(&facts, "claimIdentity"),
        &stated(identities.claim(&ok))
    );
    assert_eq!(
        field(&facts, "witnessIdentity"),
        &stated(identities.witness(&ok))
    );
    assert_ne!(field(&facts, "witnessIdentity"), &Json::Null);
}

/// RI-13, `V2-TOOL-fix-identity-query-name-error`: a name error in another
/// module leaves the `declarations` expansion stated, decided per
/// declaration: the sound declarations of [`RI13`] state the identities of
/// the tree without that module, and the declaration that holds the name
/// error states its claim and a `null` witness.
#[test]
fn ri13_a_name_error_elsewhere_leaves_the_records_stated() {
    let unresolved = "fn lost returns n: I32 do return (missing) endfn\n";
    let (_broken, capture) = captured_modules(
        "ri13-name",
        &[("model.vib", RI13), ("other.vib", unresolved)],
    );
    let (_repaired, repaired) = captured("ri13-name-repaired", RI13);
    let expected = identities_of(&repaired);
    for name in ["ok", "broken", "caller"] {
        let id = anchor("@app.model", "", "@fn", name);
        let facts = declared_facts(&capture, &id);
        assert_eq!(
            field(&facts, "claimIdentity"),
            &stated(expected.claim(&id)),
            "{name}"
        );
        assert_eq!(
            field(&facts, "witnessIdentity"),
            &stated(expected.witness(&id)),
            "{name}"
        );
    }
    let lost = anchor("@app.other", "", "@fn", "lost");
    let facts = declared_facts(&capture, &lost);
    assert_ne!(field(&facts, "claimIdentity"), &Json::Null);
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
}

/// The module of the body side of `facts` (`evidence/fix-identity.md`,
/// RI-13): `one`, a sound body that applies nothing; `twice`, two sound
/// calls and then a type error; `broken`, a type error; `caller`, a sound
/// body that calls `broken`; and the operation `appendBroken`, which writes
/// `{Clock}`, awaits `Log.append`, and then returns a value of the wrong
/// type.
const BODY_SIDE: &str = "fn one returns n: I32 do return 1i32 endfn\n\n\
fn twice returns n: I32 do\n  let _ be (one) endlet\n  let _ be (one) endlet\n  return \"x\"\nendfn\n\n\
fn broken returns n: I32 do return \"x\" endfn\n\n\
fn caller returns n: I32 do return (broken) endfn\n\n\
interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\n  \
proc appendBroken takes {log: Self entry: Str} returns done: Void performs {Clock} do\n    \
let _ be await (Log.append log entry) endlet\n    return 1i32\n  \
endproc\nendinterface\n\n\
interface Clock\n  proc now takes {clock: Self} returns at: I64 endproc\nendinterface\n";

/// The `facts` of the declaration `name` of `owner` and `kind` in the
/// `declarations` expansion of [`BODY_SIDE`].
fn body_side(capture: &WorkspaceCapture, owner: &str, kind: &str, name: &str) -> Json {
    declared_facts(capture, &anchor("@app.model", owner, kind, name))
}

/// The `callee` of each application record of `facts`.
fn callees(facts: &Json) -> Vec<Json> {
    match field(facts, "applications") {
        Json::Array(applications) => applications
            .iter()
            .map(|application| field(application, "callee").clone())
            .collect(),
        other => panic!("no list of applications: {other:?}"),
    }
}

/// RI-13, the body side of `facts`: the name-error tree. `lost` states its
/// claim, a `null` witness, and `applications: null`, since its body is not
/// checked to its end; never `[]`.
#[test]
fn ri13_a_name_error_leaves_the_body_side_null() {
    let unresolved = "fn lost returns n: I32 do return (missing) endfn\n";
    let (_broken, capture) = captured_modules(
        "ri13-body-name",
        &[("model.vib", RI13), ("other.vib", unresolved)],
    );
    let facts = declared_facts(&capture, &anchor("@app.other", "", "@fn", "lost"));
    assert_ne!(field(&facts, "claimIdentity"), &Json::Null);
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
    assert_eq!(field(&facts, "applications"), &Json::Null);
}

/// RI-13, the body side of `facts`: a body with a type error after two
/// sound calls states `applications: null`, not the two calls.
#[test]
fn ri13_a_body_error_after_sound_calls_states_no_applications() {
    let (_directory, capture) = captured("ri13-body-twice", BODY_SIDE);
    let facts = body_side(&capture, "", "@fn", "twice");
    assert_ne!(field(&facts, "claimIdentity"), &Json::Null);
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
    assert_eq!(field(&facts, "applications"), &Json::Null);
}

/// RI-13, the body side of `facts`: a sound body that applies nothing states
/// `applications: []`, the body checked whole.
#[test]
fn ri13_a_sound_body_with_no_call_states_an_empty_list() {
    let (_directory, capture) = captured("ri13-body-one", BODY_SIDE);
    let facts = body_side(&capture, "", "@fn", "one");
    assert_ne!(field(&facts, "witnessIdentity"), &Json::Null);
    assert_eq!(field(&facts, "applications"), &Json::Array(Vec::new()));
}

/// RI-13, the body side of `facts`: an operation whose body has an error
/// states its ceiling, decided by its header, and `null` for each member of
/// the body side, `effects` and `applications`.
#[test]
fn ri13_a_proc_with_a_body_error_states_its_ceiling_alone() {
    let (_directory, capture) = captured("ri13-body-proc", BODY_SIDE);
    let facts = body_side(&capture, "Log", "@proc", "appendBroken");
    assert_ne!(field(&facts, "claimIdentity"), &Json::Null);
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
    assert_eq!(
        field(&facts, "ceiling"),
        &row(vec![interface_root("Clock"), interface_root("Log")])
    );
    assert_eq!(field(&facts, "effects"), &Json::Null);
    assert_eq!(field(&facts, "applications"), &Json::Null);
}

/// RI-13, the body side of `facts`: `caller`'s own body is checked to its
/// end, so it states its applications, the call of `broken`; it has no
/// witness, since `broken` has none. The witness names a closure and the
/// applications one body.
#[test]
fn ri13_a_sound_body_that_reaches_no_witness_states_its_applications() {
    let (_directory, capture) = captured("ri13-body-caller", BODY_SIDE);
    let facts = body_side(&capture, "", "@fn", "caller");
    assert_eq!(field(&facts, "witnessIdentity"), &Json::Null);
    assert_eq!(
        callees(&facts),
        vec![string(&anchor("@app.model", "", "@fn", "broken"))]
    );
}

// ---------------------------------------------------------------------------
// Step 38, the fixes of the breadth review (part b): RB-07, RB-21, RB-23.

/// The module of RB-07 (`evidence/review-breadth.md`): the interface
/// `Source`, its abstract member `first` and the implementation of it on
/// `I32`; `helper`, which applies `Source.first` through the contract; and
/// `caller`, which calls `helper`.
const RB07: &str = "interface Source\n  visibility @public\n  fn first\n    takes {value: Self}\n    returns item: I32\n  endfn\n  \
impl I32\n    fn first\n      takes {value: Self}\n      returns item: I32\n      do\n        return value\n    endfn\n  endimpl\nendinterface\n\n\
fn helper\n  returns n: I32\n  visibility @public\n  do\n    return (Source.first 7i32)\nendfn\n\n\
fn caller\n  returns n: I32\n  visibility @public\n  do\n    return (helper)\nendfn\n";

/// The test module of RB-07: it calls `caller` and holds a name error.
const RB07_TEST: &str = "use @std.assert\n\nuse @app.m\n\ntest \"t\"\n  do\n    assert.equal(m.caller() missing())\nendtest\n";

/// A module of `@app` whose header holds a name error.
const HEADER_NAME_ERROR: &str =
    "fn odd takes {x: Missing} returns n: I32 do return 1i32 endfn\n";

/// A module of `@app` whose body holds a type error.
const BODY_TYPE_ERROR: &str = "fn bad returns n: I32 do return \"x\" endfn\n";

/// The tree of [`LIBRARY`] with each of `files`, captured.
fn captured_files(label: &str, files: &[(&str, &str)]) -> (TempDir, WorkspaceCapture) {
    let directory = TempDir::project(label, LIBRARY, files);
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    (directory, capture)
}

/// The four expansions of this step's rows.
const FOUR: [Expand; 4] = [
    Expand::References,
    Expand::Members,
    Expand::Calls,
    Expand::Applications,
];

/// The index and each of [`FOUR`] at `subject`, from one query
/// (`--include index --expand references,members,calls,applications`).
fn answered(
    capture: &WorkspaceCapture,
    subject: &str,
) -> (Json, Vec<(Expand, Member)>) {
    let options = QueryOptions {
        include: vec![Include::Index],
        expand: FOUR.to_vec(),
    };
    let result = query(capture, subject, &options)
        .unwrap_or_else(|refusal| panic!("{refusal:?}"));
    let payload = result.payload();
    let index = field(field(&payload, "metadata"), "index").clone();
    (index, result.expansions)
}

/// The elements of the array `json`.
fn elements(json: &Json) -> &[Json] {
    match json {
        Json::Array(items) => items,
        other => panic!("not a list: {other:?}"),
    }
}

/// The order of the index's `source`: by `sourceId`, then `start`, then
/// `end`.
fn source_key(record: &Json) -> (String, u64, u64) {
    let source = field(record, "source");
    let number = |name: &str| match field(source, name) {
        Json::Integer(number) => *number,
        other => panic!("{other:?}"),
    };
    let Json::String(source_id) = field(source, "sourceId") else {
        panic!("{source:?}");
    };
    (source_id.clone(), number("start"), number("end"))
}

/// Whether the application fact `record` applies `subject`: its `callee`
/// is the subject, or its `dispatch.member` is, or its `dispatch.selected`
/// is (Q34, Q66).
fn applies(record: &Json, subject: &str) -> bool {
    let dispatch = field(record, "dispatch");
    field(record, "callee") == &string(subject)
        || matches!(dispatch, Json::Object(_)
            if field(dispatch, "member") == &string(subject)
                || field(dispatch, "selected") == &string(subject))
}

/// The `applications` of the `facts` of `record`, a declaration record or
/// an entry of an implementation record's `members`, where stated.
fn stated_applications(record: &Json) -> Vec<Json> {
    match field(record, "facts") {
        Json::Object(_) => match field(field(record, "facts"), "applications") {
            Json::Array(applications) => applications.clone(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// The index's records that the expansion `expand` at `subject` is, by
/// Q34 and nothing else: `references` the reference records whose `to` is
/// the subject; `members` the declaration records whose `owner` is the
/// subject, or for a module the records of its module with no `owner`;
/// `calls` and `applications` the application facts of the declaration
/// records' `facts` and of the `facts` of the entries of the implementation
/// records that apply the subject, `calls` those of kind `@function`,
/// `@procPlan`, or `@contract`, sorted by `source`.
fn filtered(index: &Json, subject: &str, expand: Expand) -> Vec<Json> {
    let declarations = elements(field(index, "declarations"));
    match expand {
        Expand::References => elements(field(index, "references"))
            .iter()
            .filter(|record| field(record, "to") == &string(subject))
            .cloned()
            .collect(),
        Expand::Members => {
            let own = declarations
                .iter()
                .find(|record| field(record, "id") == &string(subject))
                .expect("the subject's record");
            declarations
                .iter()
                .filter(|record| {
                    if field(own, "kind") == &string("@module") {
                        field(record, "kind") != &string("@module")
                            && field(record, "module") == field(own, "module")
                            && field(record, "owner") == &Json::Null
                    } else {
                        field(record, "owner") == &string(subject)
                    }
                })
                .cloned()
                .collect()
        }
        Expand::Calls | Expand::Applications => {
            let entries = elements(field(index, "implementations"))
                .iter()
                .flat_map(|implementation| elements(field(implementation, "members")));
            let mut found = declarations
                .iter()
                .chain(entries)
                .flat_map(stated_applications)
                .filter(|record| applies(record, subject))
                .filter(|record| {
                    expand == Expand::Applications
                        || ["@function", "@procPlan", "@contract"]
                            .iter()
                            .any(|kind| field(record, "kind") == &string(kind))
                })
                .collect::<Vec<_>>();
            found.sort_by_key(source_key);
            found
        }
        other => panic!("{other:?}"),
    }
}

/// The list and the status of `member`.
fn stated_list(member: &Member) -> (Vec<Json>, MemberStatus) {
    match &member.value {
        Some(MemberValue::Semantic(Json::Array(items))) => {
            (items.clone(), member.status)
        }
        other => panic!("not a list: {other:?}"),
    }
}

/// RB-07, `V2-TOOL-fix-query-expansion-beside-name-error`: beside a name
/// error in a test, and beside one in a header of `@app`, `references` at
/// `helper` is the index's one record, `exact`, since it rests on
/// resolution alone; `calls` and `applications` state the one call by
/// `caller` with the status `recovered`, since a body of the local package
/// was not checked to its end.
#[test]
fn rb07_an_expansion_beside_a_name_error_is_the_index_s() {
    for (label, other, text) in [
        ("rb07-test", "tests/t.vib", RB07_TEST),
        ("rb07-header", "src/app/odd.vib", HEADER_NAME_ERROR),
    ] {
        let (_directory, capture) =
            captured_files(label, &[("src/app/m.vib", RB07), (other, text)]);
        let helper = anchor("@app.m", "", "@fn", "helper");
        let (index, members) = answered(&capture, "@app.m.helper");
        for (expand, member) in &members {
            let (items, status) = stated_list(member);
            assert_eq!(
                items,
                filtered(&index, &helper, *expand),
                "{label} {expand:?}"
            );
            let expected = match expand {
                Expand::References | Expand::Members => MemberStatus::Exact,
                _ => MemberStatus::Recovered,
            };
            assert_eq!(status, expected, "{label} {expand:?}");
            let count = usize::from(*expand != Expand::Members);
            assert_eq!(items.len(), count, "{label} {expand:?}: {items:?}");
        }
    }
}

/// RB-07, `V2-TOOL-fix-query-expansion-equals-index`: in a tree with a name
/// error and in one with a type error, each of [`FOUR`] at a function, an
/// interface, an interface member, and a module is the index's records
/// filtered by the subject.
#[test]
fn rb07_every_expansion_is_the_index_filtered() {
    for (label, other, text) in [
        ("rb07-equal-name", "tests/t.vib", RB07_TEST),
        ("rb07-equal-type", "src/app/bad.vib", BODY_TYPE_ERROR),
    ] {
        let (_directory, capture) =
            captured_files(label, &[("src/app/m.vib", RB07), (other, text)]);
        for (subject, id) in [
            ("@app.m.helper", anchor("@app.m", "", "@fn", "helper")),
            (
                "@app.m.Source",
                anchor("@app.m", "", "@interface", "Source"),
            ),
            (
                "@app.m.Source.first",
                anchor("@app.m", "Source", "@fn", "first"),
            ),
            ("@app.m", anchor("@app.m", "", "@module", "m")),
        ] {
            let (index, members) = answered(&capture, subject);
            for (expand, member) in &members {
                let (items, _) = stated_list(member);
                assert_eq!(
                    items,
                    filtered(&index, &id, *expand),
                    "{label} {subject} {expand:?}"
                );
            }
        }
    }
}

/// RB-21, `V2-TOOL-fix-query-calls-interface-member`: an application
/// through the contract applies the interface member its dispatch names, so
/// `calls` and `applications` at `Source.first` hold `helper`'s one
/// `@contract` fact, `exact` in a sound tree. The selection is `static`
/// and its `dispatch.selected` is the member of the `impl` block, so at that
/// member `calls` and `applications` hold the same one fact, `exact`, the
/// index's records filtered by the entry's `id` (Q66); `references` is an
/// exact empty list, since no token names such a member.
#[test]
fn rb21_calls_at_an_interface_member_hold_its_contract_applications() {
    let (_directory, capture) = captured_files("rb21", &[("src/app/m.vib", RB07)]);
    let first = anchor("@app.m", "Source", "@fn", "first");
    let (_, members) = answered(&capture, "@app.m.Source.first");
    for (expand, member) in &members {
        if matches!(expand, Expand::Calls | Expand::Applications) {
            let (items, status) = stated_list(member);
            assert_eq!(status, MemberStatus::Exact, "{expand:?}");
            let [application] = items.as_slice() else {
                panic!("{expand:?}: {items:?}");
            };
            assert_eq!(field(application, "kind"), &string("@contract"));
            assert_eq!(
                field(field(application, "dispatch"), "member"),
                &string(&first)
            );
        }
    }
    let (index, members) = answered(&capture, "@app.m.Source.impl.\"I32\".first");
    let [implementation] = elements(field(&index, "implementations")) else {
        panic!("{index:?}");
    };
    let [entry] = elements(field(implementation, "members")) else {
        panic!("{implementation:?}");
    };
    let Json::String(selected) = field(entry, "id") else {
        panic!("{entry:?}");
    };
    for (expand, member) in &members {
        match expand {
            Expand::Calls | Expand::Applications => {
                let (items, status) = stated_list(member);
                assert_eq!(status, MemberStatus::Exact, "{expand:?}");
                assert_eq!(items, filtered(&index, selected, *expand), "{expand:?}");
                let [application] = items.as_slice() else {
                    panic!("{expand:?}: {items:?}");
                };
                let dispatch = field(application, "dispatch");
                assert_eq!(field(dispatch, "member"), &string(&first));
                assert_eq!(field(dispatch, "selection"), &string("@static"));
                assert_eq!(field(dispatch, "selected"), &string(selected));
            }
            Expand::References => {
                assert_eq!(stated_list(member), (Vec::new(), MemberStatus::Exact));
            }
            _ => {}
        }
    }
}

/// RB-23, `V2-TOOL-fix-query-members-module`: `members` at a module holds
/// the declaration records of its top-level declarations, those whose
/// `module` it is and that have no `owner`, sorted by `id`: `Source`,
/// `helper`, and `caller`, `exact`, and equal to the index's records so
/// filtered.
#[test]
fn rb23_members_at_a_module_are_its_top_level_declarations() {
    let (_directory, capture) = captured_files("rb23", &[("src/app/m.vib", RB07)]);
    let module = anchor("@app.m", "", "@module", "m");
    let (index, members) = answered(&capture, "@app.m");
    let (_, member) = members
        .iter()
        .find(|(expand, _)| *expand == Expand::Members)
        .expect("members");
    let (items, status) = stated_list(member);
    assert_eq!(status, MemberStatus::Exact);
    assert_eq!(items, filtered(&index, &module, Expand::Members));
    let ids = items
        .iter()
        .map(|record| field(record, "id").clone())
        .collect::<Vec<_>>();
    let mut expected = [
        anchor("@app.m", "", "@interface", "Source"),
        anchor("@app.m", "", "@fn", "helper"),
        anchor("@app.m", "", "@fn", "caller"),
    ];
    expected.sort_by(|left, right| left.as_bytes().cmp(right.as_bytes()));
    assert_eq!(
        ids,
        expected.iter().map(|id| string(id)).collect::<Vec<_>>()
    );
}

/// An `impl` member whose body calls a top-level function.
const IMPL_CALLS: &str = "interface Source\n  visibility @public\n  fn first\n    takes {value: Self}\n    returns item: I32\n  endfn\n  \
impl I32\n    fn first\n      takes {value: Self}\n      returns item: I32\n      do\n        return (helper)\n    endfn\n  endimpl\nendinterface\n\n\
fn helper\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n";

/// Q34 and Q66, `V2-TOOL-fix-query-calls-from-impl-member`: `calls` and
/// `applications` hold the applications of every body of the local
/// package, the bodies of `impl` members included, which the index states
/// in the `facts` of the member's entry: at `helper`, which only the body
/// of the member of the `impl` block calls, both hold that one `@function`
/// application, `exact`, the index's records filtered by `helper`.
#[test]
fn calls_hold_the_applications_of_an_impl_member_s_body() {
    let (_directory, capture) =
        captured_files("impl-calls", &[("src/app/m.vib", IMPL_CALLS)]);
    let helper = anchor("@app.m", "", "@fn", "helper");
    let call = u64::try_from(IMPL_CALLS.find("helper()").expect("the call"))
        .expect("an offset");
    let (index, members) = answered(&capture, "@app.m.helper");
    for (expand, member) in &members {
        if matches!(expand, Expand::Calls | Expand::Applications) {
            let (items, status) = stated_list(member);
            assert_eq!(status, MemberStatus::Exact, "{expand:?}");
            let [application] = items.as_slice() else {
                panic!("{expand:?}: {items:?}");
            };
            assert_eq!(field(application, "kind"), &string("@function"));
            assert_eq!(field(application, "callee"), &string(&helper));
            assert_eq!(
                field(field(application, "source"), "start"),
                &Json::Integer(call),
                "{expand:?}: {application:?}"
            );
            assert_eq!(filtered(&index, &helper, *expand), items, "{expand:?}");
        }
    }
}
