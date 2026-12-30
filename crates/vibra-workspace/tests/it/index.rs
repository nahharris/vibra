//! The index, `@index.v2` (M3 step 33; `docs/spec/05-tooling.md`, "Index
//! records"): its records, its facts, its identities, and its two forms.

use std::path::{Path, PathBuf};

use vibra_workspace::identity::{Identities, identities};
use vibra_workspace::query::index::{IndexDocument, decode_index, index_text};
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{Expand, Include, QueryOptions, query};
use vibra_workspace::{
    Discovery, Expectations, WorkspaceCapture, check_snapshot, resolve_input,
};

use crate::support::{LIBRARY, TempDir};

/// The tree of the corpus case `case` of the `TOOL` section.
fn case_tree(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/TOOL")
        .join(case)
        .join("tree")
}

/// The payload of `query @workspace --include index`, with
/// `--expand declarations` when `declarations` is set.
fn payload(root: &Path, declarations: bool) -> Json {
    payload_at(root, "@workspace", declarations)
}

/// The payload of `query SUBJECT --include index`, with
/// `--expand declarations` when `declarations` is set.
fn payload_at(root: &Path, subject: &str, declarations: bool) -> Json {
    let capture = WorkspaceCapture::capture(root, Discovery::Exact);
    let options = QueryOptions {
        include: vec![Include::Index],
        expand: if declarations {
            vec![Expand::Declarations]
        } else {
            Vec::new()
        },
    };
    query(&capture, subject, &options)
        .expect("the query answers")
        .payload()
}

/// The field `name` of the object `value`.
fn get<'j>(value: &'j Json, name: &str) -> &'j Json {
    match value {
        Json::Object(fields) => fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value)
            .unwrap_or_else(|| panic!("no field `{name}` in {value}")),
        _ => panic!("{value} is no object"),
    }
}

/// The elements of the array `value`.
fn items(value: &Json) -> &[Json] {
    match value {
        Json::Array(items) => items,
        _ => panic!("{value} is no array"),
    }
}

/// The index the payload states under `metadata.index`.
fn index_of(payload: &Json) -> &Json {
    get(get(payload, "metadata"), "index")
}

/// The index of `root`, every declaration record included.
fn index(root: &Path) -> Json {
    index_of(&payload(root, true)).clone()
}

/// The declaration record whose `text` begins with `text`.
fn declaration<'j>(index: &'j Json, text: &str) -> &'j Json {
    items(get(index, "declarations"))
        .iter()
        .find(|record| matches!(get(record, "text"), Json::String(own) if own.starts_with(text)))
        .unwrap_or_else(|| panic!("no declaration `{text}` in {index}"))
}

/// The identities of every declaration of `root`, as the host computes
/// them.
fn host_identities(root: &Path) -> Identities {
    let capture = WorkspaceCapture::capture(root, Discovery::Exact);
    let snapshot = capture.snapshot().expect("the tree captures");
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
    .expect("the tree is checked")
}

const FACTS: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\nendinterface\n\n\
type Memory of {lines: List(Str)}\n  impl Log\n    proc append takes {log: Self entry: Str} returns done: Void do\n      return void\n    endproc\n  endimpl\nendtype\n\n\
fn safe\n  takes {x: I32}\n  returns r: Result(I32 Str)\n  requires Ordered.greater(x 0i32)\n  do\n    return Result.ok(value = I32.add(x 1i32))\nendfn\n\n\
proc note takes {m: Memory} returns done: Void performs {Log} do\n  return await Log.append(m \"x\")\nendproc\n";

const BROKEN: &str = "interface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\nendinterface\n\n\
fn bad returns r: I32 do\n  return I32.add(\"x\" 1i32)\nendfn\n\n\
proc rejected takes {log: Log} returns done: Void performs {Log} do\n  return 1i32\nendproc\n";

/// `V2-TOOL-index-round-trip`: the JSON form of the example's index,
/// written as VIBON led by the schema, is the chapter's example as the case
/// states it, decoded value for decoded value; its canonical bytes decode
/// and give the same bytes again.
#[test]
fn the_index_round_trips() {
    let case = case_tree("V2-TOOL-index-example");
    let payload = payload(&case, true);
    let document = IndexDocument::from_json(index_of(&payload))
        .expect("the JSON form is an index");
    assert_eq!(
        index_text(&payload).as_deref(),
        Some(document.canonical_bytes())
    );
    let decoded =
        decode_index(document.canonical_bytes().as_bytes()).expect("the VIBON decodes");
    assert_eq!(decoded.canonical_bytes(), document.canonical_bytes());
    let written =
        std::fs::read(case.join("../index.vibon")).expect("the case's expectation");
    let expected = decode_index(&written).expect("the case's expectation decodes");
    assert_eq!(expected.canonical_bytes(), document.canonical_bytes());
}

/// `V2-TOOL-index-facts`: a checked `fn` states its signature, its errors,
/// its applications, its contracts, and both identities; a `proc` with a
/// row its ceiling and its effects; an `impl` its implementation record
/// with its members.
#[test]
fn a_fn_a_proc_and_an_impl_state_their_facts() {
    let tree = TempDir::project("index-facts", LIBRARY, &[("src/app/main.vib", FACTS)]);
    let index = index(tree.path());
    let safe = get(declaration(&index, "fn safe"), "facts");
    assert!(matches!(get(safe, "signature"), Json::Object(_)), "{safe}");
    assert_eq!(items(get(safe, "errors")).len(), 1, "{safe}");
    assert!(!items(get(safe, "applications")).is_empty(), "{safe}");
    assert_eq!(items(get(safe, "contracts")).len(), 1, "{safe}");
    assert!(
        matches!(get(safe, "claimIdentity"), Json::String(_)),
        "{safe}"
    );
    assert!(
        matches!(get(safe, "witnessIdentity"), Json::String(_)),
        "{safe}"
    );
    let note = get(declaration(&index, "proc note"), "facts");
    assert!(matches!(get(note, "ceiling"), Json::Object(_)), "{note}");
    assert!(matches!(get(note, "effects"), Json::Object(_)), "{note}");
    let implementations = items(get(&index, "implementations"));
    assert_eq!(implementations.len(), 1, "{index}");
    let members = items(get(&implementations[0], "members"));
    assert_eq!(members.len(), 1, "{index}");
    let append = items(get(&index, "declarations"))
        .iter()
        .find(|record| {
            matches!(get(record, "text"), Json::String(text) if text.starts_with("proc append"))
                && matches!(get(record, "owner"), Json::String(_))
        })
        .expect("the interface member");
    assert_eq!(get(&members[0], "member"), get(append, "id"));
}

/// `V2-TOOL-index-identities-match`: in both trees of
/// `V2-TOOL-claim-body-edit-same`, each declaration's `claimIdentity` and
/// `witnessIdentity` are the host's [`Identities`].
#[test]
fn the_identities_are_the_host_s() {
    for case in [
        "V2-TOOL-claim-body-edit-same",
        "V2-TOOL-claim-body-edit-same-changed",
    ] {
        let root = case_tree(case);
        let host = host_identities(&root);
        let index = index(&root);
        let mut stated = 0;
        for record in items(get(&index, "declarations")) {
            let Json::String(id) = get(record, "id") else {
                panic!("{record}");
            };
            let facts = get(record, "facts");
            if matches!(facts, Json::Null) {
                assert!(
                    host.claim(id).is_none() && host.witness(id).is_none(),
                    "{case} {id}"
                );
                continue;
            }
            stated += 1;
            assert_eq!(
                get(facts, "claimIdentity"),
                &Json::optional(host.claim(id)),
                "{case}"
            );
            assert_eq!(
                get(facts, "witnessIdentity"),
                &Json::optional(host.witness(id)),
                "{case}"
            );
        }
        assert_eq!(stated, 1, "{case}: {index}");
    }
}

/// `V2-TOOL-index-body-error`: a declaration whose body has an error states
/// its claim and its header side, and no witness and no applications.
#[test]
fn a_body_error_keeps_the_header_side() {
    let tree =
        TempDir::project("index-body-error", LIBRARY, &[("src/app/main.vib", BROKEN)]);
    let index = index(tree.path());
    let bad = get(declaration(&index, "fn bad"), "facts");
    assert!(
        matches!(get(bad, "claimIdentity"), Json::String(_)),
        "{bad}"
    );
    assert!(matches!(get(bad, "signature"), Json::Object(_)), "{bad}");
    assert_eq!(get(bad, "errors"), &Json::Array(Vec::new()));
    assert_eq!(get(bad, "contracts"), &Json::Array(Vec::new()));
    assert_eq!(get(bad, "witnessIdentity"), &Json::Null, "{bad}");
    assert_eq!(get(bad, "applications"), &Json::Null, "{bad}");
    assert_eq!(get(bad, "effects"), &Json::Null, "{bad}");
}

/// `V2-TOOL-index-rejected-body`: a rejected `proc` states its ceiling, and
/// neither its effects nor its applications.
#[test]
fn a_rejected_proc_states_its_ceiling_and_no_row() {
    let tree =
        TempDir::project("index-rejected", LIBRARY, &[("src/app/main.vib", BROKEN)]);
    let index = index(tree.path());
    let rejected = get(declaration(&index, "proc rejected"), "facts");
    assert_eq!(
        items(get(get(rejected, "ceiling"), "roots")).len(),
        1,
        "{rejected}"
    );
    assert_eq!(get(rejected, "effects"), &Json::Null, "{rejected}");
    assert_eq!(get(rejected, "applications"), &Json::Null, "{rejected}");
}

/// `V2-TOOL-index-reference-beside-error`: a reference is recorded where
/// resolution binds the name, so it always names its target. A reference in
/// a body with a type error keeps its `to`; an unresolved name binds to
/// nothing, is no reference, and leaves no reference record.
#[test]
fn a_reference_beside_an_error_keeps_its_target() {
    let tree = TempDir::project(
        "index-beside-type",
        LIBRARY,
        &[("src/app/main.vib", BROKEN)],
    );
    let index = index(tree.path());
    let bad = get(declaration(&index, "fn bad"), "id");
    let add = items(get(&index, "references"))
        .iter()
        .find(|reference| {
            get(reference, "from") == bad
                && get(reference, "written") == &Json::string("I32.add")
        })
        .expect("the reference to I32.add");
    assert!(matches!(get(add, "to"), Json::String(_)), "{add}");

    let unresolved =
        "fn lost returns r: I32 do\n  return I32.add(missing() 1i32)\nendfn\n";
    let tree = TempDir::project(
        "index-beside-name",
        LIBRARY,
        &[("src/app/main.vib", unresolved)],
    );
    let index = index_of(&payload(tree.path(), false)).clone();
    let references = items(get(&index, "references"));
    assert!(
        references
            .iter()
            .any(|reference| get(reference, "written") == &Json::string("I32.add")),
        "{index}"
    );
    for reference in references {
        assert_ne!(
            get(reference, "written"),
            &Json::string("missing"),
            "{index}"
        );
        assert!(
            matches!(get(reference, "to"), Json::String(_)),
            "{reference}"
        );
    }
}

/// `V2-TOOL-index-local-only`: a `@path` dependency and the standard
/// library have no declaration record; references name their identities.
#[test]
fn the_index_covers_the_local_package() {
    let project = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [\"money\" = {kind = @path path = \"money\"}]}";
    let tree = TempDir::project(
        "index-local",
        project,
        &[
            (
                "money/project.vibon",
                "{format = @project.v2 package = {name = \"money\" version = \"0.1.0\"} targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}",
            ),
            (
                "money/src/money/cents.vib",
                "fn cents returns r: I32 visibility @public do\n  return 100i32\nendfn\n",
            ),
            (
                "src/app/main.vib",
                "use @money.cents enduse\n\nfn twice returns r: I32 do\n  return I32.add(cents.cents() cents.cents())\nendfn\n",
            ),
        ],
    );
    let host = host_identities(tree.path());
    let index = index(tree.path());
    let declarations = items(get(&index, "declarations"));
    assert_eq!(declarations.len(), 2, "{index}");
    for record in declarations {
        assert_eq!(
            get(record, "module"),
            &Json::string("@app.main"),
            "{record}"
        );
    }
    let targets = items(get(&index, "references"))
        .iter()
        .map(|reference| match get(reference, "to") {
            Json::String(to) => to.clone(),
            other => panic!("{other}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(targets.len(), 4, "{index}");
    let cents = host
        .declarations
        .keys()
        .find(|id| targets.contains(id))
        .expect("a reference names the dependency's function");
    assert_eq!(
        targets.iter().filter(|to| *to == cents).count(),
        2,
        "{index}"
    );
}

const FEED: &str = "interface Feed(T)\n  fn take takes {value: Self item: T} returns r: I32 endfn\nendinterface\n\n\
interface Source\n  type Item endtype\n  fn first takes {value: Self} returns item: Item endfn\nendinterface\n\n";

/// The tree whose type `Box` implements `Feed(U8)` and `Feed(Str)` and
/// chooses `choice` as the `Item` of `Source`.
fn feed(label: &str, choice: &str) -> TempDir {
    let text = format!(
        "{FEED}type Box of I32\n  impl Feed(U8)\n    fn take takes {{value: Self item: U8}} returns r: I32 do return 1i32 endfn\n  endimpl\n  \
impl Feed(Str)\n    fn take takes {{value: Self item: Str}} returns r: I32 do return 2i32 endfn\n  endimpl\n  \
impl Source\n    type Item of {choice} endtype\n    fn first takes {{value: Self}} returns item: Item do return Box.first(value) endfn\n  endimpl\nendtype\n"
    );
    TempDir::project(label, LIBRARY, &[("src/app/main.vib", &text)])
}

/// `V2-TOOL-index-implementation-identity`: two applications of one
/// generic interface on one type are two implementation records, and a
/// changed choice changes the implementation record and the receiver's
/// claim.
#[test]
fn implementations_are_identified_by_interface_and_receiver() {
    let first = index(feed("index-feed-u8", "U8").path());
    let second = index(feed("index-feed-str", "Str").path());
    let implementations = items(get(&first, "implementations"));
    assert_eq!(implementations.len(), 3, "{first}");
    let contracts = implementations
        .iter()
        .map(|record| get(get(record, "implementation"), "contract").clone())
        .collect::<Vec<_>>();
    assert_ne!(contracts[0], contracts[1], "{first}");
    let source = |index: &Json| {
        items(get(index, "implementations"))
            .iter()
            .find(|record| {
                matches!(get(record, "text"), Json::String(text) if text.starts_with("impl Source"))
            })
            .map(|record| get(get(record, "implementation"), "choices").clone())
            .expect("the implementation of Source")
    };
    assert_ne!(source(&first), source(&second));
    let claim = |index: &Json| {
        get(
            get(declaration(index, "type Box"), "facts"),
            "claimIdentity",
        )
        .clone()
    };
    assert_ne!(claim(&first), claim(&second));
}

/// `V2-TOOL-index-impl-members`: an `impl` block with one choice and one
/// `fn` has two entries in its implementation's `members`, in written
/// order: the choice, whose `member` is the associated type it chooses and
/// which has no `signature`, then the `fn`, whose `member` is the contract
/// member it implements. Neither is a record of `declarations`.
#[test]
fn a_choice_is_a_member_of_its_block() {
    let index = index(feed("index-members", "U8").path());
    let source = items(get(&index, "implementations"))
        .iter()
        .find(|record| {
            matches!(get(record, "text"), Json::String(text) if text.starts_with("impl Source"))
        })
        .expect("the implementation of Source");
    let members = items(get(source, "members"));
    assert_eq!(members.len(), 2, "{source}");
    assert_eq!(
        get(&members[0], "text"),
        &Json::string("type Item of U8 endtype"),
        "{source}"
    );
    assert_eq!(
        get(&members[0], "member"),
        get(declaration(&index, "type Item endtype"), "id")
    );
    assert_eq!(get(&members[0], "signature"), &Json::Null);
    assert!(
        matches!(get(&members[1], "text"), Json::String(text) if text.starts_with("fn first")),
        "{source}"
    );
    assert_eq!(
        get(&members[1], "member"),
        get(
            declaration(
                &index,
                "fn first takes {value: Self} returns item: Item endfn"
            ),
            "id"
        )
    );
    assert!(matches!(get(&members[1], "signature"), Json::Object(_)));
    for member in members {
        for record in items(get(&index, "declarations")) {
            assert_ne!(get(record, "source"), get(member, "source"), "{record}");
        }
    }
}

/// `V2-TOOL-index-impl-identities` (Q66): each index implementation record
/// states its block's identity as `id`, and each entry of its `members` the
/// identity of its member or choice, the block's identity, `.`, and its
/// name. One derivation gives each: the `id` is the identity `query` states
/// at the block's slot and at the member's slot, which an edit's subject
/// names through the same resolver, and the `from` of each reference
/// written inside a member's text.
#[test]
fn an_implementation_states_its_identities() {
    let tree = feed("index-impl-identities", "U8");
    let index = index(tree.path());
    let identity = |subject: &str| {
        get(
            get(&payload_at(tree.path(), subject, false), "identity"),
            "canonical",
        )
        .clone()
    };
    let mut blocks = 0;
    for record in items(get(&index, "implementations")) {
        let Json::String(text) = get(record, "text") else {
            panic!("{record}");
        };
        let target = text
            .strip_prefix("impl ")
            .and_then(|rest| rest.split_whitespace().next())
            .expect("the block's target");
        let block = format!("@app.main.Box.impl.\"{target}\"");
        assert_eq!(get(record, "id"), &identity(&block), "{block}");
        let Json::String(id) = get(record, "id") else {
            panic!("{record}");
        };
        for entry in items(get(record, "members")) {
            let Json::String(member) = get(entry, "id") else {
                panic!("{entry}");
            };
            let name = member
                .strip_prefix(id.as_str())
                .and_then(|rest| rest.strip_prefix('.'))
                .unwrap_or_else(|| panic!("{member} is no member of {id}"));
            assert_eq!(
                get(entry, "id"),
                &identity(&format!("{block}.{name}")),
                "{block}.{name}"
            );
            let source = get(entry, "source");
            let span = |name: &str| match get(source, name) {
                Json::Integer(number) => *number,
                other => panic!("{other}"),
            };
            for reference in items(get(&index, "references")) {
                let at = get(reference, "source");
                let inside = get(at, "sourceId") == get(source, "sourceId")
                    && matches!(get(at, "start"), Json::Integer(start) if *start >= span("start"))
                    && matches!(get(at, "end"), Json::Integer(end) if *end <= span("end"));
                if inside {
                    assert_eq!(get(reference, "from"), get(entry, "id"), "{reference}");
                }
            }
        }
        blocks += 1;
    }
    assert_eq!(blocks, 3, "{index}");
}

/// `V2-TOOL-index-module-declaration`: the module record has no `access`
/// and no `facts`, and its whole formatted text.
#[test]
fn a_module_has_no_access_and_no_facts() {
    let index = index(&case_tree("V2-TOOL-index-example"));
    let module = items(get(&index, "declarations"))
        .iter()
        .find(|record| get(record, "kind") == &Json::string("@module"))
        .expect("the module record");
    assert_eq!(get(module, "access"), &Json::Null);
    assert_eq!(get(module, "facts"), &Json::Null);
    assert_eq!(
        get(module, "text"),
        &Json::string(
            "use @std.process.ExitCode enduse proc main returns code: ExitCode do return ExitCode(0u8) endproc"
        )
    );
}

/// `V2-TOOL-index-external-binding`, for the local package: an external
/// declaration is accepted only in the embedded standard library, so no
/// local record has a binding.
#[test]
fn no_local_declaration_has_a_binding() {
    let tree =
        TempDir::project("index-binding", LIBRARY, &[("src/app/main.vib", FACTS)]);
    let index = index(tree.path());
    for record in items(get(&index, "declarations")) {
        assert_eq!(get(record, "binding"), &Json::Null, "{record}");
    }
}

/// `V2-TOOL-index-at-entity`: the index describes the workspace, not the
/// subject: at an entity subject it is the index at `@workspace` byte for
/// byte, with and without `--expand declarations`.
#[test]
fn the_index_is_the_same_at_every_subject() {
    let tree =
        TempDir::project("index-at-entity", LIBRARY, &[("src/app/main.vib", FACTS)]);
    for declarations in [true, false] {
        let workspace = index_text(&payload(tree.path(), declarations))
            .expect("the index at @workspace");
        for subject in ["@app.main.safe", "@app.main.Memory", "@app.main"] {
            let entity = index_text(&payload_at(tree.path(), subject, declarations))
                .expect("the index at an entity");
            assert_eq!(entity, workspace, "{subject}");
        }
    }
}

/// `V2-TOOL-index-without-expand` (RB-09 of the breadth review): the index
/// is whole wherever it is stated. `--include index` alone states every
/// declaration of the local package, so its index is the one
/// `--expand declarations` gives, byte for byte, and its `declarations` is
/// not empty.
#[test]
fn the_index_is_whole_without_the_expansion() {
    let tree =
        TempDir::project("index-no-expand", LIBRARY, &[("src/app/main.vib", FACTS)]);
    let alone = payload(tree.path(), false);
    let whole = payload(tree.path(), true);
    assert_eq!(index_of(&alone), index_of(&whole));
    assert_eq!(index_text(&alone), index_text(&whole));
    assert!(!items(get(index_of(&alone), "declarations")).is_empty());
}

/// The tree of RB-10 (`evidence/review-breadth.md`): an interface with an
/// associated type, an abstract `fn` member, and an abstract operation; a
/// variant type with two cases; a function; and a module value whose
/// initializer applies the function.
const NO_BODY: &str = "interface Source\n  type Item endtype\n  fn first takes {value: Self} returns item: Item endfn\n  \
proc emit takes {value: Self} returns done: Void endproc\nendinterface\n\n\
type Shape\n  case circle {r: I32}\n  case dot\nendtype\n\n\
fn seven returns n: I32 do return 7i32 endfn\n\n\
let answer: I32 be seven() endlet\n";

/// RB-10, `V2-TOOL-fix-index-no-body`: a declaration with no body has no
/// body side. The interface, its associated type, its abstract `fn` and
/// abstract operation, the type, and its two cases each state `effects`
/// and `applications` as `null` wherever they state `facts`; the module
/// value, whose initializer is a body, states its one application, the call
/// of `seven`, and `seven` its empty list.
#[test]
fn a_declaration_with_no_body_has_no_body_side() {
    let tree =
        TempDir::project("index-no-body", LIBRARY, &[("src/app/main.vib", NO_BODY)]);
    let index = index(tree.path());
    for text in [
        "interface Source",
        "type Item endtype",
        "fn first takes",
        "proc emit takes",
        "type Shape",
        "case circle",
        "case dot",
    ] {
        let facts = get(declaration(&index, text), "facts");
        if matches!(facts, Json::Null) {
            continue;
        }
        assert_eq!(get(facts, "applications"), &Json::Null, "{text}: {facts}");
        assert_eq!(get(facts, "effects"), &Json::Null, "{text}: {facts}");
    }
    let seven = get(declaration(&index, "fn seven"), "id").clone();
    let answer = get(declaration(&index, "let answer"), "facts");
    let applications = items(get(answer, "applications"));
    assert_eq!(applications.len(), 1, "{answer}");
    assert_eq!(get(&applications[0], "callee"), &seven);
    assert_eq!(
        get(
            get(declaration(&index, "fn seven"), "facts"),
            "applications"
        ),
        &Json::Array(Vec::new())
    );
}

/// RB-22, `V2-TOOL-fix-index-two-forms`: the canonical `@index.v2` VIBON
/// document defines the index, and the `index` member of the payload is its
/// JSON form, the records of each list in the document's order (chapter 05,
/// "Index records": "the same facts, the records of each list in the same
/// order"). On a tree with several declarations, an implementation, and
/// references, the `id` of each declaration record, then of each
/// implementation record and each entry of its `members`, and the `from`
/// and `to` of each reference record of the JSON form are, in order, those
/// the canonical document writes.
#[test]
fn the_json_form_keeps_the_order_of_the_document() {
    let tree =
        TempDir::project("index-two-forms", LIBRARY, &[("src/app/main.vib", FACTS)]);
    let payload = payload(tree.path(), false);
    let index = index_of(&payload);
    let text = index_text(&payload).expect("the index is stated");
    let written = |key: &str| {
        let marker = format!("{key}: \"");
        let mut found = Vec::new();
        let mut rest = text.as_str();
        while let Some(at) = rest.find(&marker) {
            let preceded = rest[..at]
                .chars()
                .next_back()
                .is_none_or(|before| !before.is_ascii_alphanumeric());
            rest = &rest[at + marker.len()..];
            let end = rest.find('"').expect("a closed string");
            if preceded {
                found.push(Json::String(rest[..end].to_owned()));
            }
        }
        found
    };
    let stated = |list: &str, key: &str| {
        items(get(index, list))
            .iter()
            .map(|record| get(record, key).clone())
            .collect::<Vec<_>>()
    };
    let mut ids = stated("declarations", "id");
    assert!(ids.len() > 4, "{index}");
    let implementations = items(get(index, "implementations"));
    assert!(!implementations.is_empty(), "{index}");
    for record in implementations {
        ids.push(get(record, "id").clone());
        ids.extend(
            items(get(record, "members"))
                .iter()
                .map(|entry| get(entry, "id").clone()),
        );
    }
    assert_eq!(ids, written("id"));
    let mut references = stated("references", "from");
    references.extend(stated("references", "to"));
    let mut document = written("from");
    document.extend(written("to"));
    assert!(!references.is_empty(), "{index}");
    assert_eq!(references, document);
}
