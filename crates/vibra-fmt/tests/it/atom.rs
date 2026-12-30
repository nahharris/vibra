//! An atom in the canonical format: `docs/spec/01-source-language.md`,
//! "Canonical format" (an atom is printed as its one canonical text, so no
//! layout and no comment stands inside a parenthesised part) and
//! `docs/spec/05-tooling.md`, "Formatting" (the VIBON formatter removes
//! layout inside a part, since an atom has one spelling). The expected texts
//! are written by hand from those sentences.

use vibra_fmt::format_document;
use vibra_syntax::{Document, parse_data, parse_source};

/// Formats `document`, checks that a second formatting gives the same text
/// and reads without a diagnostic, and returns the text.
fn formatted(document: &Document, reparse: fn(&[u8]) -> Document) -> String {
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let output = format_document(document).expect("a text");
    let again = reparse(output.as_bytes());
    assert!(
        again.diagnostics().is_empty(),
        "{output:?}: {:?}",
        again.diagnostics()
    );
    assert_eq!(
        format_document(&again).as_deref(),
        Some(output.as_str()),
        "formatting {output:?} again changes it"
    );
    output
}

fn source(text: &str) -> String {
    formatted(&parse_source(None, text.as_bytes()), |bytes| {
        parse_source(None, bytes)
    })
}

fn data(text: &str) -> String {
    formatted(&parse_data(None, text.as_bytes()), |bytes| {
        parse_data(None, bytes)
    })
}

#[test]
fn layout_inside_a_part_is_removed() {
    assert_eq!(
        source("let a: Atom be @a.( 1 ) endlet"),
        "let a: Atom be @a.(1) endlet\n"
    );
    assert_eq!(
        source("let a: Atom be @a.({ k = 1 }) endlet"),
        "let a: Atom be @a.({k = 1}) endlet\n"
    );
    assert_eq!(data("[@a.( 1 ) @a.({ k = 1 })]"), "[@a.(1) @a.({k = 1})]\n");
    assert_eq!(data("@a.(\n  [\n    1\n    2\n  ]\n)"), "@a.([1 2])\n");
}

#[test]
fn an_atom_is_printed_as_its_canonical_text() {
    assert_eq!(
        source("let a: Atom be @a.\"\\u{41}\" endlet"),
        "let a: Atom be @a.\"A\" endlet\n"
    );
    assert_eq!(
        source("let a: Atom be @k.({b = 1 a = 2}) endlet"),
        "let a: Atom be @k.({a = 2 b = 1}) endlet\n"
    );
    assert_eq!(data("{k = @a.\"\\u{41}\"}"), "{k = @a.\"A\"}\n");
    // A canonical atom is printed as written.
    let text = "@\"some/file/path.vibon\".targets.(@gate).effects";
    assert_eq!(data(text), format!("{text}\n"));
    assert_eq!(
        source("let a: Atom be @tests.main.\"counts\" endlet"),
        "let a: Atom be @tests.main.\"counts\" endlet\n"
    );
}

#[test]
fn a_comment_inside_a_part_moves_before_the_atom() {
    assert_eq!(
        source("let a: Atom be @a.( // one\n  1 ) endlet"),
        "let a: Atom be\n  // one\n  @a.(1)\nendlet\n"
    );
    assert_eq!(
        data("[@a.( // one\n 1 ) 2]"),
        "[\n  // one\n  @a.(1)\n  2\n]\n"
    );
    assert_eq!(data("@a.( // one\n 1 )"), "// one\n@a.(1)\n");
    assert_eq!(
        data("{k = @a.( // one\n 1 )}"),
        "{\n  k =\n    // one\n    @a.(1)\n}\n"
    );
    assert_eq!(
        data("[@a.( // one\n 1 ) = 2]"),
        "[\n  // one\n  @a.(1) = 2\n]\n"
    );
}
