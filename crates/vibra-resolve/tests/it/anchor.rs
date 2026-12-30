//! The anchor of an `impl` block: `docs/spec/02-type-system.md`, "Declared
//! types" (its name is the canonical text of its target's tokens) and the
//! ruling Q46 of the M3 specification questions (one derivation of the
//! anchor name, the checker's key, and the subject key).

use vibra_resolve::{Resolution, implementation_identity, implementation_name};
use vibra_syntax::canonical::type_expr_nodes;
use vibra_syntax::source::Impl;
use vibra_syntax::{CstNode, SyntaxKind, parse_source};

use crate::support::{assert_clean, resolve_modules};

/// The interface every fixture implements.
const FEED: &str = "interface Feed generic {S}\n  do fn feed\n    {x: Self item: S} r: U8\nendinterface\n\n";

/// A module whose type `Box` holds one `impl` per target of `targets`, each
/// with the member `feed`.
fn module(targets: &[&str]) -> String {
    let mut text = format!("{FEED}type Box = U8 do\n");
    for target in targets {
        text.push_str(&format!(
            "  impl {target}\n    do fn feed {{x: Self item: U8}} r: U8 do return 1u8 endfn\n  endimpl\n"
        ));
    }
    text.push_str("endtype\n");
    text
}

/// Each `impl` member's record of `resolution`, in source order: the
/// block's name, the member's identity.
fn members(resolution: &Resolution) -> Vec<(String, String)> {
    let mut found: Vec<_> = resolution
        .declarations()
        .iter()
        .filter_map(|declaration| {
            Some((
                declaration.span().start(),
                declaration.implementation()?.to_owned(),
                declaration.identity().as_str().to_owned(),
            ))
        })
        .collect();
    found.sort();
    found
        .into_iter()
        .map(|(_, name, identity)| (name, identity))
        .collect()
}

/// The identity of the block named `name` nested in `Box` of `@app.main`.
fn block(name: &str) -> String {
    implementation_identity("hello", "0.1.0", "@app.main", "Box", name)
        .as_str()
        .to_owned()
}

/// The resolver's records of the module of `targets`, which resolves clean.
fn resolved(targets: &[&str]) -> Vec<(String, String)> {
    let resolution = resolve_modules(&[("@app.main", &module(targets))]);
    assert_clean(&resolution);
    members(&resolution)
}

#[test]
fn atk_impl_anchor_two_singleton_targets() {
    let found = resolved(&[r#"(Feed @"a  b")"#, r#"(Feed @"a b")"#]);
    assert_eq!(
        found,
        [
            (
                r#"(Feed @"a  b")"#.to_owned(),
                format!("{}.feed", block(r#"(Feed @"a  b")"#))
            ),
            (
                r#"(Feed @"a b")"#.to_owned(),
                format!("{}.feed", block(r#"(Feed @"a b")"#))
            ),
        ]
    );
    assert_ne!(block(r#"(Feed @"a  b")"#), block(r#"(Feed @"a b")"#));
}

#[test]
fn atk_impl_anchor_comment_same() {
    let expected = [(
        "(Feed U8)".to_owned(),
        format!("{}.feed", block("(Feed U8)")),
    )];
    for target in ["(Feed U8)", "(Feed // c\n U8)", "(Feed  U8 )"] {
        assert_eq!(resolved(&[target]), expected, "{target:?}");
    }
}

#[test]
fn atk_impl_anchor_atom_respelled_same() {
    let expected = [(
        r#"(Feed @"A")"#.to_owned(),
        format!("{}.feed", block(r#"(Feed @"A")"#)),
    )];
    // As written, and as the formatter prints it.
    for target in [r#"(Feed @"\u{41}")"#, r#"(Feed @"A")"#] {
        assert_eq!(resolved(&[target]), expected, "{target:?}");
    }
}

/// The name of the first `impl` below `root` of the document `text`.
fn first_name(root: &CstNode, text: &str) -> Option<String> {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if let Some(target) = Impl::new(node, text).and_then(|block| block.target()) {
            return Some(implementation_name(text, &type_expr_nodes(&target)));
        }
        stack.extend(node.children().iter().rev());
    }
    None
}

#[test]
fn the_name_is_the_canonical_text_of_the_targets_tokens() {
    for (target, expected) in [
        ("(Iter   U8\n  Str )", "(Iter U8 Str)"),
        ("(From  {a: I32  b: U8} )", "(From {a: I32 b: U8})"),
        ("(From // c\n {I32 I32})", "(From {I32 I32})"),
        ("(Feed @a.( 1 ))", "(Feed @a.(1))"),
    ] {
        let text = format!("type A = U8 do\n  impl {target}\nendtype\n");
        let document = parse_source(None, text.as_bytes());
        assert!(document.diagnostics().is_empty(), "{target:?}");
        let root = document.root().expect("a tree");
        assert_eq!(root.kind(), SyntaxKind::Source);
        assert_eq!(
            first_name(root, document.text().expect("a text")).as_deref(),
            Some(expected),
            "{target:?}"
        );
    }
}
