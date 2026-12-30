//! The one derivation of an `impl` block's name (Q46 of the M3
//! specification questions; `docs/spec/02-type-system.md`, "Declared types"
//! and "Implementations"): the resolver's anchor, the checker's block name
//! and its members' identities, and the canonical text of the target node
//! agree.

use vibra_fmt::format_document;
use vibra_fmt::fragment::CanonicalDocument;
use vibra_resolve::{PackageId, ResolveInput, SourceModule, SourceUnit, UnitKind};
use vibra_syntax::canonical::type_expr_nodes;
use vibra_syntax::source::Impl;
use vibra_syntax::{CstNode, SyntaxKind, parse_source};

use super::super::interfaces::block_name;
use super::super::{SOURCE_MODULE, SOURCE_PACKAGE, SOURCE_UNIT, SOURCE_VERSION};
use super::SOURCE;
use crate::check::check_source;
use crate::stdlib::{Stdlib, load_stdlib};

/// The interface every fixture implements.
const FEED: &str = "interface Feed(S)\n  fn feed\n    takes {x: Self item: S}\n    returns r: U8\n  endfn\nendinterface\n\n";

/// A module whose type `Box` holds one `impl Feed(…)` per `(target, item)`
/// of `blocks`, each with the member `feed` taking `item`.
fn module(blocks: &[(&str, &str)]) -> String {
    let mut text = format!("{FEED}type Box of U8\n");
    for (target, item) in blocks {
        text.push_str(&format!(
            "  impl {target}\n    fn feed takes {{x: Self item: {item}}} returns r: U8 do return 1u8 endfn\n  endimpl\n"
        ));
    }
    text.push_str("endtype\n");
    text
}

/// The identity of the block named `name` nested in `Box` of the checked
/// source's module.
fn block(name: &str) -> String {
    vibra_resolve::implementation_identity(
        SOURCE_PACKAGE,
        SOURCE_VERSION,
        SOURCE_MODULE,
        "Box",
        name,
    )
    .as_str()
    .to_owned()
}

/// Every `impl` node below `root`, in source order.
fn impls(root: &CstNode) -> Vec<&CstNode> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.kind() == SyntaxKind::Impl {
            found.push(node);
        }
        stack.extend(node.children().iter().rev());
    }
    found
}

/// The checker's name of every `impl` of `source`, in source order.
fn checker_names(source: &str) -> Vec<String> {
    let document = parse_source(None, source.as_bytes());
    let text = document.text().unwrap_or_default();
    document
        .root()
        .map(|root| {
            impls(root)
                .into_iter()
                .filter_map(|node| Impl::new(node, text))
                .map(|block| block_name(&block, text))
                .collect()
        })
        .unwrap_or_default()
}

/// The member identities the checker gives `source`'s declarations, read
/// from the `@types.v2` document it writes; `source` MUST check clean.
fn checked_identities(source: &str) -> String {
    let result = check_source(SOURCE, source);
    assert!(
        result.diagnostics().is_empty(),
        "{source}\n{:#?}",
        result.diagnostics()
    );
    result.types_document().unwrap_or_default().to_owned()
}

#[test]
fn atk_impl_anchor_two_singleton_targets() {
    let source = format!(
        "{}fn f returns r: U8 do return (Feed.feed (Box 0u8) @\"a b\") endfn\n",
        module(&[
            (r#"Feed(@"a  b")"#, r#"@"a  b""#),
            (r#"Feed(@"a b")"#, r#"@"a b""#)
        ])
    );
    assert_eq!(
        checker_names(&source),
        [r#"Feed(@"a  b")"#, r#"Feed(@"a b")"#]
    );
    let wide = block(r#"Feed(@"a  b")"#);
    let narrow = block(r#"Feed(@"a b")"#);
    assert_ne!(wide, narrow);
    // Two keys, so no overlap: the module checks clean, and each member has
    // its own block's identity.
    let document = checked_identities(&source);
    for identity in [&wide, &narrow] {
        assert!(
            document.contains(&format!("\"{identity}.feed\"")),
            "{identity}: {document}"
        );
    }
}

#[test]
fn atk_impl_anchor_comment_same() {
    let member = format!("\"{}.feed\"", block("Feed(U8)"));
    for target in ["Feed(U8)", "Feed(// c\n U8)", "Feed( U8 )"] {
        let source = format!(
            "{}fn f returns r: U8 do return (Feed.feed (Box 0u8) 1u8) endfn\n",
            module(&[(target, "U8")])
        );
        assert_eq!(checker_names(&source), ["Feed(U8)"], "{target:?}");
        let document = checked_identities(&source);
        assert!(document.contains(&member), "{target:?}: {document}");
    }
}

#[test]
fn atk_impl_anchor_atom_respelled_same() {
    let written = format!(
        "{}fn f returns r: U8 do return (Feed.feed (Box 0u8) @\"A\") endfn\n",
        module(&[(r#"Feed(@"\u{41}")"#, r#"@"\u{41}""#)])
    );
    let written_document = parse_source(None, written.as_bytes());
    let formatted = format_document(&written_document).unwrap_or_default();
    assert!(formatted.contains(r#"impl Feed(@"A")"#), "{formatted}");
    // The reader's tokens of the unformatted target, and the canonical text
    // of the formatted one.
    let text = written_document.text().unwrap_or_default();
    let reader = written_document
        .root()
        .and_then(|root| impls(root).into_iter().next())
        .and_then(|node| Impl::new(node, text))
        .and_then(|block| block.target())
        .map(|target| {
            vibra_resolve::implementation_name(text, &type_expr_nodes(&target))
        });
    let formatted_document = parse_source(None, formatted.as_bytes());
    let formatted_text = formatted_document.text().unwrap_or_default();
    let fragment = CanonicalDocument::of(&formatted_document).and_then(|canonical| {
        let node = impls(formatted_document.root()?).into_iter().next()?;
        let target = Impl::new(node, formatted_text)?.target()?;
        Some(canonical.text_at(target.span()))
    });
    assert_eq!(reader.as_deref(), Some(r#"Feed(@"A")"#));
    assert_eq!(fragment, reader);
    // One block identity and one member identity before and after
    // formatting.
    let member = format!("\"{}.feed\"", block(r#"Feed(@"A")"#));
    for source in [&written, &formatted] {
        assert_eq!(checker_names(source), [r#"Feed(@"A")"#]);
        let document = checked_identities(source);
        assert!(document.contains(&member), "{source}: {document}");
    }
}

/// The block name the resolver records for each `impl` member of `source`,
/// resolved as the one module of a library, by the member's start.
fn resolver_names(stdlib: &Stdlib, source: &[u8]) -> Vec<(usize, String)> {
    let input = ResolveInput::new(
        PackageId::new(SOURCE_PACKAGE, SOURCE_VERSION),
        vec![SourceUnit::new(
            SOURCE_UNIT,
            UnitKind::Lib,
            vec![SourceModule::new(SOURCE_MODULE, SOURCE, source.to_vec())],
        )],
        stdlib.overlay().embedded_unit(),
    );
    vibra_resolve::resolve(&input)
        .declarations()
        .iter()
        .filter(|declaration| declaration.source_id() == SOURCE)
        .filter_map(|declaration| {
            Some((
                declaration.span().start(),
                declaration.implementation()?.to_owned(),
            ))
        })
        .collect()
}

/// The targets the three derivations are compared over: the rows' targets
/// (a comment inside a target, odd layout, an escaped atom part, two
/// singleton targets) and every other shape a target takes in the corpus
/// (an application, a nested application, a tuple, a record, a value part).
fn fixtures() -> Vec<String> {
    vec![
        module(&[("Feed(U8)", "U8")]),
        module(&[("Feed(// c\n U8)", "U8")]),
        module(&[("Feed( U8 )", "U8")]),
        module(&[("Feed(\n    U8\n  )", "U8")]),
        module(&[(r#"Feed(@"\u{41}")"#, r#"@"A""#)]),
        module(&[(r#"Feed(@"a  b")"#, "U8"), (r#"Feed(@"a b")"#, "U8")]),
        module(&[("Feed(List( U8 ))", "U8")]),
        module(&[("Feed({ U8  U8 })", "U8")]),
        module(&[("Feed({a : U8  b : U8})", "U8")]),
        module(&[("Feed(@k.( 1 ))", "U8")]),
    ]
}

/// The resolver's anchor name, the checker's block name, and the canonical
/// text of the target node agree for every block. The checker's name is
/// crate-private and the checker's sources may not read a file (the
/// architecture test `semantic_crates_do_not_touch_the_filesystem`), so this
/// comparison runs over the fixtures; the formatter's test
/// `every_impl_target_has_one_text_from_the_formatter_and_the_reader` runs
/// the corpus half.
#[test]
fn atk_impl_anchor_one_derivation() {
    let stdlib = load_stdlib();
    assert!(stdlib.is_ok(), "the embedded library loads");
    let Ok(stdlib) = stdlib else {
        return;
    };
    let mut blocks = 0;
    let mut resolved = 0;
    for source in fixtures() {
        let document = parse_source(None, source.as_bytes());
        let canonical = CanonicalDocument::of(&document);
        assert!(canonical.is_some(), "{source}: a canonical form");
        let (Some(canonical), Some(text), Some(root)) =
            (canonical, document.text(), document.root())
        else {
            continue;
        };
        let recorded = resolver_names(&stdlib, source.as_bytes());
        for node in impls(root) {
            let Some(view) = Impl::new(node, text) else {
                continue;
            };
            let Some(target) = view.target() else {
                continue;
            };
            let fragment = canonical.text_at(target.span());
            assert_eq!(block_name(&view, text), fragment, "{source}: the checker");
            blocks += 1;
            for member in view.members() {
                let start = member.construct().span().start();
                let anchor = recorded.iter().find(|(at, _)| *at == start);
                assert_eq!(
                    anchor.map(|(_, anchor)| anchor),
                    Some(&fragment),
                    "{source}: the resolver"
                );
                resolved += 1;
            }
        }
    }
    assert_eq!((blocks, resolved), (11, 11));
}
