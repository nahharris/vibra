//! The one layout rule of canonical source text over the reader's tokens:
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity", and
//! `docs/spec/02-type-system.md`, "Declared types" (the anchor of an `impl`).

use vibra_syntax::canonical::{canonical_tokens, type_expr_nodes};
use vibra_syntax::source::Impl;
use vibra_syntax::{CstNode, SyntaxKind, parse_source};

/// The first node of `kind` below `root`, in source order.
fn first_of(root: &CstNode, kind: SyntaxKind) -> Option<&CstNode> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == kind {
            return Some(node);
        }
        stack.extend(node.children().iter().rev());
    }
    None
}

/// The canonical text of the target of the one `impl` of `type A … endtype`
/// written with the target `target`, read without a diagnostic.
fn target_text(target: &str) -> String {
    let source = format!("type A of U8\n  impl {target}\n  endimpl\nendtype\n");
    let document = parse_source(None, source.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{source:?}: {:?}",
        document.diagnostics()
    );
    let text = document.text().expect("a text");
    let root = document.root().expect("a tree");
    let block = first_of(root, SyntaxKind::Impl)
        .and_then(|node| Impl::new(node, text))
        .expect("an impl");
    let written = block.target().expect("a target");
    canonical_tokens(text, &type_expr_nodes(&written))
}

/// The canonical text of every token of the source `source`.
fn whole(source: &str) -> String {
    let document = parse_source(None, source.as_bytes());
    let text = document.text().expect("a text");
    canonical_tokens(text, &[document.root().expect("a tree")])
}

#[test]
fn layout_and_comments_between_tokens_are_dropped() {
    for written in [
        "(Iter U8)",
        "(Iter  U8 )",
        "(Iter \n  U8\n)",
        "(Iter // c\n U8)",
    ] {
        assert_eq!(target_text(written), "(Iter U8)", "{written:?}");
    }
    assert_eq!(target_text("(Iter   U8\n  Str )"), "(Iter U8 Str)");
}

#[test]
fn brackets_and_colons_follow_the_one_rule() {
    assert_eq!(
        target_text("(From  {a : I32  b : U8} )"),
        "(From {a: I32 b: U8})"
    );
    assert_eq!(target_text("(From { I32 I32 })"), "(From {I32 I32})");
    assert_eq!(
        whole("let d: (Dict Str I32) be [ = ] endlet"),
        "let d: (Dict Str I32) be [=] endlet"
    );
    assert_eq!(
        whole("let x: (List I32) be [ 1i32 2i32 ] endlet"),
        "let x: (List I32) be [1i32 2i32] endlet"
    );
}

#[test]
fn a_call_separates_arguments_and_a_projection_touches_its_operand() {
    assert_eq!(
        whole("fn h returns r: I32 do return (f  (g  x ) y ) endfn"),
        "fn h returns r: I32 do return (f (g x) y) endfn"
    );
    assert_eq!(
        whole("fn h returns r: Str do return user . name endfn"),
        "fn h returns r: Str do return user.name endfn"
    );
}

#[test]
fn an_atom_is_its_canonical_text_and_counts_as_one_token() {
    assert_eq!(target_text(r#"(Feed @"\u{41}")"#), r#"(Feed @"A")"#);
    assert_eq!(target_text(r#"(Feed @"A")"#), r#"(Feed @"A")"#);
    assert_eq!(target_text("(Feed @a.( 1 ).(@b))"), "(Feed @a.(1).(@b))");
    assert_ne!(
        target_text(r#"(Feed @"a  b")"#),
        target_text(r#"(Feed @"a b")"#)
    );
    assert_eq!(target_text(r#"(Feed @"a  b")"#), r#"(Feed @"a  b")"#);
}

#[test]
fn every_other_token_keeps_its_spelling() {
    assert_eq!(
        whole(
            r#"fn h returns r: Str do return (f "\u{41}" "A" 'a' 1i32 2.5f64) endfn"#
        ),
        r#"fn h returns r: Str do return (f "\u{41}" "A" 'a' 1i32 2.5f64) endfn"#
    );
    assert_eq!(
        whole("fn h returns r: Str do return \"a\r\nb\" endfn"),
        "fn h returns r: Str do return \"a\r\nb\" endfn"
    );
}

#[test]
fn deep_nesting_needs_no_deep_stack() {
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
        .spawn(move || assert_eq!(whole(&source), expected))
        .expect("a thread")
        .join()
        .expect("no stack overflow");
}
