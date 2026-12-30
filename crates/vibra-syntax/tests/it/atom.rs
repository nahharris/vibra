//! The atom of `docs/spec/01-source-language.md`, "Atoms": parts that are
//! words, strings, or one value of the data grammar in parentheses, and the
//! one canonical text that decides an atom's equality (questions Q48 and
//! Q62 of the v0.0.2 M3 plan). Every expectation is written from those
//! sentences by hand.

use vibra_diagnostics::ByteSpan;
use vibra_diagnostics::DiagnosticCode::{SyntaxInvalidForm, SyntaxInvalidName};
use vibra_syntax::source::{Atom, AtomPart};
use vibra_syntax::{
    CstNode, DataValue, Document, SyntaxKind, TokenKind, lex, nesting, parse_data,
    parse_source,
};

use crate::support::codes;

/// The atom leaves of a document, in source order.
fn atoms(document: &Document) -> Vec<&CstNode> {
    document
        .root()
        .expect("the document has a tree")
        .leaves()
        .into_iter()
        .filter(|leaf| leaf.kind() == SyntaxKind::Atom)
        .collect()
}

/// The one atom of the data document `text`, which must read cleanly.
fn read(text: &str) -> (Document, String) {
    let document = parse_data(None, text.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{text:?}: {:?}",
        document.diagnostics()
    );
    let canonical = {
        let leaves = atoms(&document);
        let [atom] = leaves.as_slice() else {
            panic!("{text:?} is one atom");
        };
        Atom::of(atom, text).unwrap().canonical().unwrap()
    };
    (document, canonical)
}

fn canonical(text: &str) -> String {
    read(text).1
}

/// The kinds of the parts of the one atom of `text`, as `w`, `s`, and `v`.
fn shape(text: &str) -> String {
    let (document, _) = read(text);
    let leaves = atoms(&document);
    Atom::of(leaves[0], text)
        .unwrap()
        .parts()
        .iter()
        .map(|part| match part {
            AtomPart::Word(_) => 'w',
            AtomPart::Text(_) => 's',
            AtomPart::Value(_) => 'v',
        })
        .collect()
}

#[test]
fn a_word_only_atom_is_one_leaf_whose_canonical_text_is_its_text() {
    let text = "let a: Atom be @some.nested.atom endlet";
    let document = parse_source(None, text.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let leaves = atoms(&document);
    let [atom] = leaves.as_slice() else {
        panic!("one atom");
    };
    let view = Atom::of(atom, text).unwrap();
    assert_eq!(view.text(), "@some.nested.atom");
    assert_eq!(view.canonical().unwrap(), "@some.nested.atom");
    assert_eq!(view.words().unwrap(), ["some", "nested", "atom"]);
    let parts = view.parts();
    assert_eq!(parts.len(), 3);
    assert!(
        parts
            .iter()
            .zip(["some", "nested", "atom"])
            .all(|(part, word)| matches!(part, AtomPart::Word(text) if *text == word))
    );
}

#[test]
fn a_string_part_is_a_string_and_no_word() {
    let text = "@tests.main.\"counts\"";
    let (document, spelled) = read(text);
    assert_eq!(spelled, text);
    let leaves = atoms(&document);
    let view = Atom::of(leaves[0], text).unwrap();
    assert!(view.words().is_none(), "a string part names no entity");
    let parts = view.parts();
    assert!(matches!(
        parts.as_slice(),
        [AtomPart::Word("tests"), AtomPart::Word("main"), AtomPart::Text(value)]
            if value == "counts"
    ));
}

#[test]
fn a_value_part_holds_the_value_written() {
    assert_eq!(shape("@(0).(0).(1)"), "vvv");
    assert_eq!(canonical("@(0).(0).(1)"), "@(0).(0).(1)");
    assert_eq!(shape("@(@(@a))"), "v");
    assert_eq!(canonical("@(@(@a))"), "@(@(@a))");
    assert_eq!(shape("@some.(@nested.atom)"), "wv");
    assert_eq!(shape("@({key = @value key2 = \"value2\"})"), "v");
    assert_eq!(
        canonical("@({key = @value key2 = \"value2\"})"),
        "@({key = @value key2 = \"value2\"})"
    );
    let text = "@\"some/file/path.vibon\".targets.(@gate).effects";
    assert_eq!(shape(text), "swvw");
    assert_eq!(canonical(text), text);

    let text = "@some.(@nested.atom)";
    let (document, _) = read(text);
    let parts = Atom::of(atoms(&document)[0], text).unwrap().parts();
    assert!(matches!(
        parts.as_slice(),
        [AtomPart::Word("some"), AtomPart::Value(DataValue::Atom(inner))]
            if inner == "@nested.atom"
    ));
    let text = "@(@(@a))";
    let (document, _) = read(text);
    let parts = Atom::of(atoms(&document)[0], text).unwrap().parts();
    assert!(matches!(
        parts.as_slice(),
        [AtomPart::Value(DataValue::Atom(inner))] if inner == "@(@a)"
    ));
    let text = "@({key = @value key2 = \"value2\"})";
    let (document, _) = read(text);
    let parts = Atom::of(atoms(&document)[0], text).unwrap().parts();
    let [AtomPart::Value(DataValue::Record(fields))] = parts.as_slice() else {
        panic!("one record part");
    };
    assert_eq!(fields.len(), 2);
    assert!(
        matches!(fields[0].value().value(), DataValue::Atom(atom) if atom == "@value")
    );
    assert!(
        matches!(fields[1].value().value(), DataValue::String(value) if value == "value2")
    );
}

#[test]
fn a_part_that_is_no_word_string_or_value_is_an_invalid_name_over_the_atom() {
    for text in [
        "@thing.(other)",
        "@a.(\"b\")",
        "@a.",
        "@1",
        "@a..b",
        "@a.()",
        "@a.(1 2)",
        "@a.(void void)",
        "@a.(true.x)",
        "@a.(f(1))",
        "@a.((1))",
        "@a.(\"\"\"doc\"\"\")",
        "@a.\"\\q\"",
        "@a.(1x)",
        "@a.([1u8 = 2u8 1u8: 3u8])",
        "@a.({k = 1 k = 2})",
        "@a.(300u8)",
        "@a.(@b.)",
        "@a.(@b.(c))",
    ] {
        let document = parse_data(None, text.as_bytes());
        assert_eq!(
            codes(document.diagnostics()),
            [(SyntaxInvalidName, 0, text.len())],
            "{text:?}"
        );
        assert!(document.value().is_none());
    }
}

#[test]
fn an_unclosed_part_runs_to_the_end_of_the_text() {
    let text = "[@a.(1 ]";
    let document = parse_data(None, text.as_bytes());
    let found = codes(document.diagnostics());
    assert!(
        found.contains(&(SyntaxInvalidName, 1, text.len())),
        "{found:?}"
    );
    let lexed = lex(text);
    assert_eq!(lexed.tokens.len(), 2);
    assert_eq!(lexed.tokens[1].kind, TokenKind::Atom);
    assert_eq!(lexed.tokens[1].span, ByteSpan::new(1, text.len()));
}

#[test]
fn a_paren_after_a_word_ends_the_atom() {
    let text = "@thing(0).foo";
    let kinds = lex(text)
        .tokens
        .iter()
        .map(|token| (token.kind, token.span.text(text).unwrap()))
        .collect::<Vec<_>>();
    assert_eq!(
        kinds,
        [
            (TokenKind::Atom, "@thing"),
            (TokenKind::OpenParen, "("),
            (TokenKind::Integer, "0"),
            (TokenKind::CloseParen, ")"),
            (TokenKind::Dot, "."),
            (TokenKind::Identifier, "foo"),
        ]
    );
    let source = "let x: Atom be (@thing 0).foo endlet";
    let document = parse_source(None, source.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
}

#[test]
fn a_brace_or_bracket_is_no_part() {
    // `@this` is an atom; the record after it is a second value.
    let text = "@this{is = \"not\"}";
    let document = parse_data(None, text.as_bytes());
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxInvalidForm, 5, text.len())]
    );
    // `@neither.` has an empty part; the dict after it is a second value.
    let text = "@neither.[\"this\" = @is]";
    let document = parse_data(None, text.as_bytes());
    assert_eq!(
        codes(document.diagnostics()),
        [
            (SyntaxInvalidName, 0, 9),
            (SyntaxInvalidForm, 9, text.len())
        ]
    );
}

/// Groups of spellings of one atom; two spellings of different groups are
/// different atoms.
const SPELLINGS: &[&[&str]] = &[
    &["@a.b"],
    &["@a.\"b\""],
    &["@a.(@b)"],
    &["@a.\"A\"", "@a.\"\\u{41}\"", "@a.\"\\u{0041}\""],
    &[
        "@a.(1)",
        "@a.( 1 )",
        "@a.(01)",
        "@a.(\n  1\n)",
        "@a.( // one\n 1 )",
    ],
    &["@a.(1u8)"],
    &["@a.\"1\""],
    &["@a.({k = 1})", "@a.({ k = 1 })", "@a.({k=1})"],
    &["@k.({a = 2 b = 1})", "@k.({b = 1 a = 2})"],
    &["@x.([1 = @z 2 = @y])", "@x.([2 = @y 1 = @z])"],
    &["@x.([1 2])"],
    &["@x.([2 1])"],
    &["@a.b.c"],
    &["@a.\"b.c\""],
    &["@a.(\"b\".x)", "@a.( @a.b )"],
    &["@tests.main.\"counts\""],
    &["@k.\"x y\""],
    &["@a.(-0.0f64)"],
    &["@a.(0.0f64)"],
    &["@a.('A')", "@a.('\\u{41}')"],
    &["@a.(true)"],
    &["@a.(void)"],
    &["@a.({})"],
    &["@a.([=])"],
    &["@a.([])"],
];

#[test]
fn equal_atoms_have_one_canonical_text_and_different_atoms_two() {
    let mut seen: Vec<(String, usize)> = Vec::new();
    for (group, spellings) in SPELLINGS.iter().enumerate() {
        let mut texts = Vec::new();
        for spelling in *spellings {
            let document = parse_data(None, spelling.as_bytes());
            if !document.diagnostics().is_empty() {
                // `@a.("b".x)` is no atom: its value part is an
                // application, which the data grammar does not admit.
                assert_eq!(*spelling, "@a.(\"b\".x)");
                continue;
            }
            texts.push(canonical(spelling));
        }
        let Some(first) = texts.first().cloned() else {
            continue;
        };
        assert!(
            texts.iter().all(|text| *text == first),
            "{spellings:?} read as {texts:?}"
        );
        for (other, other_group) in &seen {
            assert_ne!(*other, first, "groups {other_group} and {group} differ");
        }
        seen.push((first, group));
    }
    assert_eq!(canonical("@a.\"\\u{41}\""), "@a.\"A\"");
    assert_eq!(canonical("@a.( 1 )"), "@a.(1)");
    assert_eq!(canonical("@a.({ k = 1 })"), "@a.({k = 1})");
    assert_eq!(canonical("@k.({b = 1 a = 2})"), "@k.({a = 2 b = 1})");
    assert_eq!(canonical("@x.([2 = @y 1 = @z])"), "@x.([1 = @z 2 = @y])");
    assert_eq!(canonical("@a.( @a.b )"), "@a.(@a.b)");
}

#[test]
fn the_reader_holds_the_canonical_text_as_the_value() {
    let document = parse_data(None, b"[@a.\"\\u{41}\" @a.( 1 )]");
    let Some(DataValue::List(elements)) = document.value().map(|node| node.value())
    else {
        panic!("a list: {:?}", document.diagnostics());
    };
    let texts = elements
        .iter()
        .map(|element| match element.value() {
            DataValue::Atom(text) => text.as_str(),
            other => panic!("{other:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(texts, ["@a.\"A\"", "@a.(1)"]);
    // Two spellings of one atom are one dict key.
    let document = parse_data(None, b"[@a.\"A\" = 1 @a.\"\\u{41}\" = 2]");
    assert_eq!(
        document
            .diagnostics()
            .first()
            .map(|diagnostic| diagnostic.code()),
        Some(vibra_diagnostics::DiagnosticCode::DataDuplicateKey)
    );
    // A word and a string are two keys.
    let document = parse_data(None, b"[@a.b = 1 @a.\"b\" = 2]");
    assert!(document.diagnostics().is_empty());
}

#[test]
fn the_comments_inside_a_part_are_its_own() {
    let text = "@a.( // one\n 1 // two\n )";
    let (document, spelled) = read(text);
    assert_eq!(spelled, "@a.(1)");
    let view = Atom::of(atoms(&document)[0], text).unwrap();
    assert_eq!(view.comments(), ["// one", "// two"]);
}

#[test]
fn a_part_counts_one_level_toward_the_nesting() {
    let deep =
        |levels: usize| format!("@a.({}1u8{})", "[".repeat(levels), "]".repeat(levels));
    let text = deep(1023);
    let document = parse_data(None, text.as_bytes());
    assert!(document.diagnostics().is_empty());
    let measured = nesting(&document, 1024);
    assert_eq!(measured.deepest, 1024);
    assert_eq!(measured.first_over, None);

    let text = deep(1024);
    let document = parse_data(None, text.as_bytes());
    let measured = nesting(&document, 1024);
    assert_eq!(measured.deepest, 1025);
    let element = text.find("1u8").unwrap();
    assert_eq!(
        measured.first_over,
        Some(ByteSpan::new(element, element + 3))
    );

    // Inside a list, the atom's part adds one level to the list's.
    let text = "[@a.([1u8])]";
    let document = parse_data(None, text.as_bytes());
    assert_eq!(nesting(&document, 1024).deepest, 3);
    // A nested atom's part is one more level.
    let text = "@a.(@b.(1u8))";
    let document = parse_data(None, text.as_bytes());
    assert_eq!(nesting(&document, 1024).deepest, 2);
}

#[test]
fn deep_atoms_read_without_a_deep_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let levels = 20_000;
            let text = format!("{}@a{}", "@(".repeat(levels), ")".repeat(levels));
            let document = parse_data(None, text.as_bytes());
            assert!(document.diagnostics().is_empty());
            let leaves = atoms(&document);
            assert_eq!(leaves.len(), 1);
            let spelled = Atom::of(leaves[0], &text).unwrap().canonical().unwrap();
            assert_eq!(spelled, text);
            assert_eq!(nesting(&document, usize::MAX).deepest, levels);
        })
        .unwrap()
        .join()
        .unwrap();
}
