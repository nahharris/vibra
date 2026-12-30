//! The VIBON projection of a JSON document of the tool's domain
//! (`docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
//! inputs"; Q30, Q60), and the handlers that answer unavailable.

use vibra_conformance::projection::{SAFE_INTEGER, same_value, to_vibon};

/// Whether `json` projects to the value of the VIBON text `expected`.
fn projects_to(json: &str, expected: &str) -> bool {
    same_value("expected.vibon", expected.as_bytes(), json)
        .unwrap_or_else(|error| panic!("{json}: {error}"))
}

/// The projection table: a record, a dict, a list, both integer literals,
/// a boolean, `@null`, and a string that spells an atom.
#[test]
fn the_projection_follows_its_table() {
    for (json, expected) in [
        (r#"{"line": 1, "column": 2}"#, "{column = 2u64 line = 1u64}"),
        (
            r#"{"sha256:ab": "x", "src/app": "y"}"#,
            r#"["sha256:ab" = "x" "src/app" = "y"]"#,
        ),
        ("[[1, 2], [], [[3]]]", "[[1u64 2u64] [] [[3u64]]]"),
        ("2", "2u64"),
        ("-1", "-1i64"),
        ("true", "true"),
        ("false", "false"),
        ("null", "@null"),
        (r#""@fn""#, r#""@fn""#),
        (r#""a\"b\\c\né😀""#, "\"a\\\"b\\\\c\\n\u{e9}\u{1f600}\""),
    ] {
        assert!(projects_to(json, expected), "{json} is {expected}");
    }
    assert_eq!(
        to_vibon(r#"{"line": 1, "column": 2}"#).expect("projects"),
        "{column = 2u64 line = 1u64}"
    );
    // A key that is a reserved word, or not an identifier, makes a dict.
    assert!(projects_to(r#"{"type": 1}"#, r#"["type" = 1u64]"#));
    assert!(projects_to(r#"{"a-b": 1}"#, r#"["a-b" = 1u64]"#));
    // A record and a dict whose keys spell alike are two values.
    assert!(!projects_to(r#"{"a": 1}"#, r#"["a" = 1u64]"#));
    assert!(!projects_to(r#"{"sha256:ab": 1}"#, "{a = 1u64}"));
}

/// `ATK-projection-reordered-keys`: two serializations of one object
/// project to one text, its keys sorted by their UTF-8 bytes, as a record
/// and as a dict alike.
#[test]
fn atk_projection_reordered_keys() {
    let record = [r#"{"b": 1, "a": 2}"#, r#"{"a": 2, "b": 1}"#];
    let dict = [r#"{"b:": 1, "a:": 2}"#, r#"{"a:": 2, "b:": 1}"#];
    for (pair, expected) in [
        (record, "{a = 2u64 b = 1u64}"),
        (dict, r#"["a:" = 2u64 "b:" = 1u64]"#),
    ] {
        let projected = pair.map(|json| to_vibon(json).expect("projects"));
        assert_eq!(projected[0], expected);
        assert_eq!(projected[1], expected);
    }
    // UTF-8 bytes, not scalar or case order: `B` (0x42) before `a` (0x61)
    // before `é` (0xC3 0xA9).
    assert_eq!(
        to_vibon(r#"{"é": 1, "a": 2, "B": 3}"#).expect("projects"),
        r#"["B" = 3u64 "a" = 2u64 "é" = 1u64]"#
    );
}

/// `ATK-projection-boundary-numbers`: the integers at the edges of the
/// domain are mapped by value, and `1E0`, a spelling the tool never emits,
/// is refused.
#[test]
fn atk_projection_boundary_numbers() {
    let largest = SAFE_INTEGER.to_string();
    let smallest = format!("-{SAFE_INTEGER}");
    for (json, expected) in [
        ("0".to_owned(), "0u64".to_owned()),
        (largest.clone(), format!("{largest}u64")),
        ("-1".to_owned(), "-1i64".to_owned()),
        (smallest.clone(), format!("{smallest}i64")),
        ("-0".to_owned(), "0u64".to_owned()),
    ] {
        assert_eq!(to_vibon(&json).expect("in the domain"), expected, "{json}");
    }
    assert_eq!(SAFE_INTEGER, 9_007_199_254_740_991);
    let refused = to_vibon("1E0").expect_err("an exponent is outside the domain");
    assert!(refused.message().contains("`1E0`"), "{refused}");
}

/// `ATK-projection-empty-object`: `{}` projects to the empty dict, never a
/// record, at the top of a payload and nested in a dict's value, and the
/// expectation `expansions = [=]` compares equal.
#[test]
fn atk_projection_empty_object() {
    assert_eq!(to_vibon("{}").expect("projects"), "[=]");
    let payload =
        r#"{"subject": "@workspace", "metadata": {"nodeId": "x"}, "expansions": {}}"#;
    assert!(projects_to(
        payload,
        r#"{expansions = [=] metadata = {nodeId = "x"} subject = "@workspace"}"#
    ));
    assert!(projects_to(
        r#"{"sha256:ab": {}}"#,
        r#"["sha256:ab" = [=]]"#
    ));
    assert!(
        !projects_to("{}", "{}"),
        "the empty tuple is not the empty dict"
    );
}

/// `ATK-projection-out-of-domain-refused`: a fraction, an exponent, and
/// every magnitude past the safe range are refused, and so is a key named
/// twice and text that is not one JSON document; nothing is compared.
#[test]
fn atk_projection_out_of_domain_refused() {
    for json in [
        "1.5",
        "1e3",
        "9007199254740992",
        "-9007199254740992",
        "18446744073709551615",
        "[1, 2.0]",
        r#"{"a": 1, "a": 2}"#,
        "01",
        "[1,]",
        "{} {}",
        r#""\ud800""#,
        "",
    ] {
        assert!(to_vibon(json).is_err(), "{json} is refused");
        assert!(
            same_value("expected.vibon", b"0u64", json).is_err(),
            "{json} compares nothing"
        );
    }
}

/// A projected expectation is compared as decoded values: an expectation
/// laid out over several lines, with a comment, equals the projection.
#[test]
fn the_projection_compares_as_values() {
    let expectation = "// the compact metadata\n{\n  subject = \"@workspace\"\n\n  \
                       expansions = [=]\n  counts = [\n    1u64\n    -2i64\n  ]\n}\n";
    let json = r#"{"counts":[1,-2],"expansions":{},"subject":"@workspace"}"#;
    assert!(
        same_value("expected/query.vibon", expectation.as_bytes(), json)
            .expect("both decode")
    );
    assert!(same_value("bad.vibon", b"{a = ", json).is_err());
}

/// A document nested far deeper than any host stack would allow for a
/// recursive reader projects through the reader's own stack.
#[test]
fn a_deep_document_projects_without_recursion() {
    let depth = 200_000;
    let json = format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let projected = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || to_vibon(&json).map(|text| text.len()))
        .expect("a thread")
        .join()
        .expect("no overflow");
    assert_eq!(projected.expect("projects"), 2 * depth);
}
