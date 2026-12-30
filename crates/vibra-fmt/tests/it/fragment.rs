//! The canonical source text of a node: `docs/spec/05-tooling.md`,
//! "Snapshot, claim and witness identity" (the `@witness.v2` vector and the
//! canonical source of a guard), with the rulings Q2, Q6, Q46, Q57, and Q62
//! of the M3 specification questions.

use std::path::{Path, PathBuf};

use vibra_diagnostics::ByteSpan;
use vibra_fmt::format_document;
use vibra_fmt::fragment::{
    CanonicalDocument, canonical_declaration_text, canonical_ordinals, canonical_text,
};
use vibra_syntax::canonical::{canonical_tokens, type_expr_nodes};
use vibra_syntax::source::{Construct, Impl};
use vibra_syntax::{CstNode, Document, SyntaxKind, parse_source};

/// The `@witness.v2` vector's body, as the formatter lays it out.
const VECTOR: &str =
    "proc main\n  returns code: ExitCode\n  do\n    return ExitCode(0u8)\nendproc\n";

/// Its canonical text, as the chapter writes it.
const VECTOR_TEXT: &str =
    "proc main returns code: ExitCode do return ExitCode(0u8) endproc";

/// `source` read as a source document, which MUST have no diagnostic.
fn read(source: &str) -> Document {
    let document = parse_source(None, source.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{source:?}: {:?}",
        document.diagnostics()
    );
    document
}

/// Every node of `kind` below `root`, in source order.
fn all_of(root: &CstNode, kind: SyntaxKind) -> Vec<&CstNode> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == kind {
            found.push(node);
        }
        stack.extend(node.children().iter().rev());
    }
    found
}

/// The first node of `kind` below `root`.
fn first_of(root: &CstNode, kind: SyntaxKind) -> &CstNode {
    all_of(root, kind)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("a node of kind {kind:?}"))
}

/// The first top-level declaration of `document`.
fn declaration(document: &Document) -> &CstNode {
    document
        .root()
        .expect("a tree")
        .children()
        .iter()
        .find(|child| {
            !matches!(child.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
        })
        .expect("a declaration")
}

/// The canonical text of the first declaration of `source`.
fn text_of(source: &str) -> String {
    let document = read(source);
    canonical_text(&document, declaration(&document)).expect("a canonical text")
}

#[test]
fn the_witness_vectors_body() {
    assert_eq!(text_of(VECTOR), VECTOR_TEXT);
    let document = read(VECTOR);
    let text = document.text().expect("a text");
    let construct = Construct::new(declaration(&document), text).expect("a construct");
    assert_eq!(
        canonical_declaration_text(&document, &construct).as_deref(),
        Some(VECTOR_TEXT)
    );
}

#[test]
fn a_comment_is_dropped() {
    let commented = "proc main\n  returns code: ExitCode\n  do // note\n    return ExitCode(0u8)\nendproc\n";
    assert_eq!(text_of(commented), VECTOR_TEXT);
    let own_line = "// before\nproc main\n  returns code: ExitCode\n  do\n    // note\n    return ExitCode(0u8)\nendproc // after\n";
    assert_eq!(text_of(own_line), VECTOR_TEXT);
}

#[test]
fn layout_is_dropped() {
    assert_eq!(text_of(VECTOR_TEXT), VECTOR_TEXT);
    let spread = "proc main\n\n\n\n  returns code: ExitCode\n\n\n\n  do\n\n\n\n    return ExitCode(0u8)\n\n\n\nendproc";
    assert_eq!(text_of(spread), VECTOR_TEXT);
    let crlf = VECTOR.replace('\n', "\r\n");
    assert_eq!(text_of(&crlf), VECTOR_TEXT);
}

/// The formatter writes `doc` after `returns` (the section order of
/// `docs/spec/01-source-language.md`, "Canonical format"), so the canonical
/// text, which is the formatter's token sequence, does too.
#[test]
fn a_doc_string_stays() {
    let written = r#"fn f doc """d""" returns n: I32 do return 1i32 endfn"#;
    let expected = r#"fn f returns n: I32 doc """d""" do return 1i32 endfn"#;
    assert_eq!(text_of(written), expected);
    assert_eq!(text_of(expected), expected);
}

#[test]
fn a_multi_line_doc_string_keeps_its_line_endings() {
    let written = "fn f\n  returns n: I32\n  doc \"\"\"first\n  second\n  third\"\"\"\n  do\n    return 1i32\nendfn\n";
    let text = text_of(written);
    assert_eq!(
        text,
        "fn f returns n: I32 doc \"\"\"first\n  second\n  third\"\"\" do return 1i32 endfn"
    );
    assert_eq!(text.matches('\n').count(), 2, "{text:?}");
    let doc_start = text.find("\"\"\"").expect("the doc string");
    let doc_end = text.rfind("\"\"\"").expect("its end") + 3;
    assert!(
        !text[..doc_start].contains('\n') && !text[doc_end..].contains('\n'),
        "no line ending outside the token: {text:?}"
    );
}

#[test]
fn doc_indentation_differs() {
    let shallow = "fn f\n  returns n: I32\n  doc \"\"\"\n  a\n  \"\"\"\n  do\n    return 1i32\nendfn\n";
    let deep = "fn f\n  returns n: I32\n  doc \"\"\"\n      a\n      \"\"\"\n  do\n    return 1i32\nendfn\n";
    assert_ne!(text_of(shallow), text_of(deep));
}

#[test]
fn brackets_and_colons() {
    let document = read("type R of { a : I32 b : Str } endtype");
    let record = first_of(document.root().expect("a tree"), SyntaxKind::RecordType);
    assert_eq!(
        canonical_text(&document, record).as_deref(),
        Some("{a: I32 b: Str}")
    );
    assert_eq!(
        text_of("type R of { a : I32 b : Str } endtype"),
        "type R of {a: I32 b: Str} endtype"
    );
}

#[test]
fn application_and_projection() {
    let document = read("fn h returns r: I32 do return ( f ( g x ) y ) endfn");
    let postfix = first_of(document.root().expect("a tree"), SyntaxKind::Postfix);
    assert_eq!(
        canonical_text(&document, postfix).as_deref(),
        Some("(f (g x) y)")
    );
    let document = read("fn h returns r: Str do return user . name endfn");
    let postfix = first_of(document.root().expect("a tree"), SyntaxKind::Postfix);
    assert_eq!(
        canonical_text(&document, postfix).as_deref(),
        Some("user.name")
    );
}

#[test]
fn an_escape_stays() {
    let plain = text_of(r#"fn h returns r: Str do return "A" endfn"#);
    let escaped = text_of(r#"fn h returns r: Str do return "\u{41}" endfn"#);
    assert_eq!(escaped, r#"fn h returns r: Str do return "\u{41}" endfn"#);
    assert_ne!(plain, escaped);
}

#[test]
fn a_line_ending_inside_a_string() {
    let crlf = text_of("fn h returns r: Str do return \"a\r\nb\" endfn");
    let lf = text_of("fn h returns r: Str do return \"a\nb\" endfn");
    assert_eq!(crlf, "fn h returns r: Str do return \"a\r\nb\" endfn");
    assert_eq!(lf, "fn h returns r: Str do return \"a\nb\" endfn");
    assert_ne!(crlf, lf);
}

#[test]
fn an_expression_node() {
    let source = "fn f\n  takes {x: I32}\n  returns r: I32\n  requires Ordered.greater( x  0i32 ) // positive\n  do\n    return x\nendfn\n";
    let document = read(source);
    let requires = first_of(document.root().expect("a tree"), SyntaxKind::Requires);
    let predicate: Vec<&CstNode> = requires
        .children()
        .iter()
        .skip(1)
        .filter(|child| {
            !matches!(child.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
        })
        .collect();
    let [predicate] = predicate.as_slice() else {
        panic!("one predicate node: {predicate:?}");
    };
    assert_eq!(
        canonical_text(&document, predicate).as_deref(),
        Some("Ordered.greater(x 0i32)")
    );
}

#[test]
fn an_atom_with_value_parts() {
    assert_eq!(
        text_of("fn h returns r: Atom do return @a.( 1 ).(@b) endfn"),
        "fn h returns r: Atom do return @a.(1).(@b) endfn"
    );
}

#[test]
fn an_atom_with_an_escape() {
    let escaped =
        text_of(r#"fn h returns r: Str do return f(@a."\u{41}" "\u{41}") endfn"#);
    let plain = text_of(r#"fn h returns r: Str do return f(@a."A" "\u{41}") endfn"#);
    assert_eq!(
        escaped,
        r#"fn h returns r: Str do return f(@a."A" "\u{41}") endfn"#
    );
    assert_eq!(escaped, plain);
}

/// The ordinal of every surviving token, with the canonical spelling of the
/// token it is, in ordinal order.
fn surviving(
    document: &Document,
    ordinals: &[(ByteSpan, Option<u64>)],
) -> Vec<(u64, String)> {
    let text = document.text().expect("a text");
    let root = document.root().expect("a tree");
    let leaves = root.leaves();
    let mut found: Vec<(u64, String)> = ordinals
        .iter()
        .filter_map(|(span, ordinal)| {
            let leaf = leaves.iter().find(|leaf| leaf.span() == *span)?;
            Some(((*ordinal)?, canonical_tokens(text, &[leaf])))
        })
        .collect();
    found.sort();
    found
}

#[test]
fn origin_to_ordinal() {
    let written =
        "proc p performs {} returns r: Atom do return f(@a.\"\\u{41}\" x) endproc";
    let document = read(written);
    let node = declaration(&document);
    let ordinals = canonical_ordinals(&document, node).expect("ordinals");
    let text = document.text().expect("a text");
    let dropped: Vec<&str> = ordinals
        .iter()
        .filter(|(_, ordinal)| ordinal.is_none())
        .map(|(span, _)| span.text(text).unwrap_or_default())
        .collect();
    assert_eq!(dropped, ["performs", "{", "}"]);
    let formatted = read(&format_document(&document).expect("a formatted text"));
    let formatted_node = declaration(&formatted);
    let formatted_ordinals =
        canonical_ordinals(&formatted, formatted_node).expect("ordinals");
    // In the formatted source every token survives, at its own position.
    let positions: Vec<Option<u64>> = formatted_ordinals
        .iter()
        .map(|(_, ordinal)| *ordinal)
        .collect();
    let expected: Vec<Option<u64>> = (0..positions.len() as u64).map(Some).collect();
    assert_eq!(positions, expected);
    let before = surviving(&document, &ordinals);
    assert_eq!(before, surviving(&formatted, &formatted_ordinals));
    // `x`, after the respelled atom, keeps the ordinal it has formatted.
    let name = before
        .iter()
        .find(|(_, token)| token == "x")
        .expect("the name token");
    let canonical = canonical_text(&document, node).expect("a text");
    assert_eq!(
        canonical,
        "proc p returns r: Atom do return f(@a.\"A\" x) endproc"
    );
    assert_eq!(name.0, 11, "{before:?}");
}

#[test]
fn a_recovered_document() {
    let document = parse_source(None, b"fn f returns r: I32 do return g(1i32 endfn");
    assert!(!document.diagnostics().is_empty());
    let node = declaration(&document);
    assert_eq!(canonical_text(&document, node), None);
    assert_eq!(canonical_ordinals(&document, node), None);
    assert!(CanonicalDocument::of(&document).is_none());
}

#[test]
fn deep_nesting() {
    const DEPTH: usize = 1_024;
    let source = format!(
        "let x: I32 be {}1i32{} endlet",
        "[ ".repeat(DEPTH),
        " ]".repeat(DEPTH)
    );
    let expected = format!(
        "let x: I32 be {}1i32{} endlet",
        "[".repeat(DEPTH),
        "]".repeat(DEPTH)
    );
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || assert_eq!(text_of(&source), expected))
        .expect("a thread")
        .join()
        .expect("no stack overflow");
}

/// Every `.vib` file below `directory`.
fn sources_below(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(directory).expect("a readable corpus directory") {
        let path = entry.expect("a readable entry").path();
        if path.is_dir() {
            sources_below(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "vib") {
            found.push(path);
        }
    }
}

/// The `impl` targets `fragment` is checked against beside the corpus: a
/// comment inside a target, odd layout, and an escaped atom part.
const TARGETS: [&str; 5] = [
    "type T of U8\n  impl (Feed // c\n U8)\n  endimpl\nendtype\n",
    "type T of U8\n  impl (Feed U8 )\n  endimpl\nendtype\n",
    "type T of U8\n  impl (Feed @\"\\u{41}\")\n  endimpl\nendtype\n",
    "type T of U8\n  impl (Feed @\"a  b\")\n  endimpl\n  impl (Feed @\"a b\")\n  endimpl\nendtype\n",
    "type T of U8\n  impl (From {a : I32  b : U8} )\n  endimpl\nendtype\n",
];

/// The canonical text of a type-expression node equals the one rule over the
/// reader's tokens of that node, for every `impl` target of the corpus.
#[test]
fn every_impl_target_has_one_text_from_the_formatter_and_the_reader() {
    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases");
    let mut paths = Vec::new();
    sources_below(&cases, &mut paths);
    paths.sort();
    let mut sources: Vec<(String, Vec<u8>)> = paths
        .iter()
        .map(|path| {
            (
                path.display().to_string(),
                std::fs::read(path).expect("a readable source"),
            )
        })
        .collect();
    sources.extend(
        TARGETS
            .iter()
            .map(|source| ((*source).to_owned(), source.as_bytes().to_vec())),
    );
    let mut compared = 0;
    let mut escaped = 0;
    for (name, bytes) in &sources {
        let document = parse_source(None, bytes);
        let (Some(text), Some(root)) = (document.text(), document.root()) else {
            continue;
        };
        let canonical = CanonicalDocument::of(&document);
        assert_eq!(
            canonical.is_some(),
            document.diagnostics().is_empty(),
            "{name}: every document the reader accepts has a canonical form"
        );
        let Some(canonical) = canonical else {
            continue;
        };
        for node in all_of(root, SyntaxKind::Impl) {
            let Some(target) = Impl::new(node, text).and_then(|block| block.target())
            else {
                continue;
            };
            let reader = canonical_tokens(text, &type_expr_nodes(&target));
            assert_eq!(canonical.text_at(target.span()), reader, "{name}");
            compared += 1;
            escaped += usize::from(
                target
                    .span()
                    .text(text)
                    .is_some_and(|written| written.contains('\\')),
            );
        }
    }
    assert!(
        compared >= 300 && escaped >= 1,
        "{compared} targets, {escaped} escaped"
    );
}
