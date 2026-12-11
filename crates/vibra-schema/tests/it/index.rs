//! The index schema `urn:vibra:schema:v2:index` (M3 step 33;
//! `docs/spec/05-tooling.md`, "Index records") and the index member of the
//! query payload.

use serde_json::{Map, Value, json};
use vibra_schema::index::{INDEX_FORMAT, INDEX_SCHEMA_ID};
use vibra_schema::{QueryPayload, validate_against};

const SEED: &str =
    "sha256:27e99aadd58a7dfae88858b2e02dbb34673efdf1c07011de61ac7b253e3c2934";

/// A span record.
fn span(start: u64, end: u64) -> Value {
    json!({"sourceId": "src/app/main.vib", "start": start, "end": end})
}

/// A contract application whose static selection chose the member `first`
/// of the block `SEED` (Q66).
fn application() -> Value {
    json!({
        "source": span(76, 79), "kind": "@contract", "callee": null, "calleeType": null,
        "positional": ["@u8"], "labels": {}, "resultType": "@u8",
        "dispatch": {
            "contract": SEED, "member": SEED, "receiver": "@u8", "selection": "@static",
            "destination": false, "selected": format!("{SEED}.first")
        }
    })
}

/// An index with one declaration of each shape, one implementation, and
/// one reference of each shape.
fn index() -> Value {
    let declared = json!({"kind": "@declared", "path": "@app.main.Box", "seed": SEED, "arguments": []});
    json!({
        "format": INDEX_FORMAT,
        "revision": SEED,
        "declarations": [
            {
                "id": SEED, "kind": "@module", "module": "@app.main", "owner": null,
                "access": null, "source": span(0, 90), "text": "fn f returns r: I32 do return 1i32 endfn",
                "binding": null, "facts": null
            },
            {
                "id": SEED, "kind": "@fn", "module": "@app.main", "owner": null,
                "access": "@public", "source": span(0, 40), "text": "fn f",
                "binding": {"provider": "@host.io.stdout", "wireSymbol": "write"},
                "facts": {
                    "signature": {"binders": [], "typeInfo": {"kind": "@fn", "parameters": [], "labels": {}, "result": "@i32"}},
                    "ceiling": null, "effects": null, "errors": [], "applications": null,
                    "contracts": [], "claimIdentity": SEED, "witnessIdentity": null
                }
            },
            {
                "id": format!("{SEED}.Item"), "kind": "@associatedType", "module": "@app.main",
                "owner": SEED, "access": "@private", "source": span(50, 70),
                "text": "type Item of U8 endtype", "binding": null, "facts": null
            }
        ],
        "implementations": [
            {
                "id": SEED,
                "implementation": {
                    "binders": [],
                    "contract": {"path": "@app.main.Source", "seed": SEED, "arguments": []},
                    "receiver": declared,
                    "choices": {"Item": "@u8"}
                },
                "source": span(40, 90),
                "text": "impl Source type Item of U8 endtype endimpl",
                "members": [
                    {
                        "id": format!("{SEED}.Item"), "member": SEED,
                        "source": span(52, 75), "signature": null,
                        "text": "type Item of U8 endtype", "facts": null
                    },
                    {
                        "id": format!("{SEED}.first"), "member": SEED,
                        "source": span(70, 80),
                        "signature": {"binders": [], "typeInfo": {"kind": "@fn", "parameters": [declared], "labels": {}, "result": "@u8"}},
                        "text": "fn first",
                        "facts": {"effects": null, "applications": [application()]}
                    }
                ]
            }
        ],
        "references": [
            {"from": SEED, "written": "I32", "source": span(15, 18), "to": SEED},
            {"from": format!("{SEED}.first"), "written": "Item", "source": span(75, 79), "to": SEED}
        ]
    })
}

/// "JSON validates": an index with a module, an external declaration with
/// its binding, an associated type, and an implementation whose members are
/// a choice, with no `signature` and no `facts`, and a `fn`, whose `facts`
/// state an application with its `selected`, validates; the member admits the
/// index, the unavailable member, and `null`.
#[test]
fn the_index_validates() {
    validate_against(INDEX_SCHEMA_ID, &index()).expect("the index validates");
    for member in [
        index(),
        json!({"status": "unavailable", "value": null}),
        Value::Null,
    ] {
        validate_against("urn:vibra:schema:v2:query:index", &member)
            .expect("the member validates");
    }
}

/// The schema is closed: an unknown field, a missing list, another format,
/// and a reference with no `to` are refused: a name that binds to nothing is
/// no reference. An implementation record with no `id`, an entry of its
/// `members` with no `id`, an entry whose `id` is no member's identity, an
/// entry with no `facts`, and a dispatch fact with no `selected` are refused
/// (Q66).
#[test]
fn the_index_schema_is_closed() {
    let mut extra = index();
    extra["extra"] = json!(1);
    assert!(validate_against(INDEX_SCHEMA_ID, &extra).is_err());
    let mut missing = index();
    if let Value::Object(fields) = &mut missing {
        fields.remove("references");
    }
    assert!(validate_against(INDEX_SCHEMA_ID, &missing).is_err());
    let mut format = index();
    format["format"] = json!("@index.v1");
    assert!(validate_against(INDEX_SCHEMA_ID, &format).is_err());
    let mut unbound = index();
    unbound["references"][0]["to"] = Value::Null;
    assert!(validate_against(INDEX_SCHEMA_ID, &unbound).is_err());
    let mut anonymous = index();
    if let Value::Object(fields) = &mut anonymous["implementations"][0] {
        fields.remove("id");
    }
    assert!(validate_against(INDEX_SCHEMA_ID, &anonymous).is_err());
    let mut unnamed = index();
    if let Value::Object(fields) = &mut unnamed["implementations"][0]["members"][1] {
        fields.remove("id");
    }
    assert!(validate_against(INDEX_SCHEMA_ID, &unnamed).is_err());
    let mut block = index();
    block["implementations"][0]["members"][1]["id"] = json!(SEED);
    assert!(validate_against(INDEX_SCHEMA_ID, &block).is_err());
    let mut factless = index();
    if let Value::Object(fields) = &mut factless["implementations"][0]["members"][1] {
        fields.remove("facts");
    }
    assert!(validate_against(INDEX_SCHEMA_ID, &factless).is_err());
    let mut unselected = index();
    if let Value::Object(fields) = &mut unselected["implementations"][0]["members"][1]["facts"]
        ["applications"][0]["dispatch"]
    {
        fields.remove("selected");
    }
    assert!(validate_against(INDEX_SCHEMA_ID, &unselected).is_err());
}

/// `V2-TOOL-query-index-bounded`, the payload's part: the exhausted payload
/// keeps an asked index as `null` and states none that was not asked for.
#[test]
fn the_exhausted_payload_keeps_the_index_null() {
    let mut metadata = Map::new();
    metadata.insert("index".to_owned(), index());
    let payload = QueryPayload {
        subject: "@workspace".to_owned(),
        resolved_kind: None,
        identity: None,
        metadata,
        expansions: Map::new(),
    };
    let exhausted = payload.exhausted();
    assert_eq!(exhausted.metadata.get("index"), Some(&Value::Null));
    assert_eq!(exhausted.metadata.len(), 4);
    let none = QueryPayload::default().exhausted();
    assert!(!none.metadata.contains_key("index"));
}
