//! `vibra_syntax::slot`: the parse of a text as exactly one node of a slot's
//! kind, consuming the whole text, and the composition of the parsed nodes
//! into a document's tree (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1).

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_syntax::position::Owner;
use vibra_syntax::slot::{
    Canonical, Change, DataTokens, SlotKind, compose, enclosing, parse, same_shape,
};
use vibra_syntax::source::keyword::{ADMISSIBLE_SECTIONS, CONSTRUCTS};
use vibra_syntax::{Document, parse_source};

const MATH: &str = "use @std.str enduse\n\nfn double takes {n: I32} returns twice: I32 do\n  return I32.add(n n)\nendfn\n";

fn fn_section(keyword: &'static str) -> SlotKind {
    SlotKind::Section {
        construct: "fn",
        keyword,
    }
}

/// The codes and spans of a rejection.
fn faults(kind: SlotKind, text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    match parse(kind, text) {
        Ok(fragment) => panic!("{text:?} parsed: {:?}", fragment.nodes()),
        Err(diagnostics) => diagnostics
            .iter()
            .map(|diagnostic| {
                (
                    diagnostic.code(),
                    diagnostic.primary_span().start(),
                    diagnostic.primary_span().end(),
                )
            })
            .collect(),
    }
}

fn composed_text(document: &Document, changes: &[Change<'_>]) -> String {
    let composed = compose(document, changes).expect("composes");
    composed.document().text().unwrap().to_owned()
}

/// The span of `needle` in `text`.
fn span_of(text: &str, needle: &str) -> ByteSpan {
    let start = text.find(needle).expect("present");
    ByteSpan::new(start, start + needle.len())
}

#[test]
fn a_body_is_the_section_with_its_keyword() {
    let fragment = parse(fn_section("do"), "return I32.mul(n 2i32)").unwrap();
    let host = fragment.host().text().unwrap();
    let words = fragment
        .nodes()
        .iter()
        .map(|node| node.text(host))
        .collect::<Vec<_>>();
    assert_eq!(words, ["do", " ", "return I32.mul(n 2i32)"]);
}

/// `V2-TOOL-edit-replace-text-closes-early-syntax`: the closer in the text
/// closes the host early; it is the token after the node.
#[test]
fn a_text_that_closes_early_is_rejected_at_the_closer() {
    let text = "return 1i32 endfn fn evil returns n: I32 do return 2i32";
    let at = text.find("endfn").unwrap();
    assert_eq!(
        faults(fn_section("do"), text),
        [(DiagnosticCode::SyntaxInvalidForm, at, at + 5)]
    );
}

/// `V2-TOOL-edit-replace-text-is-section-syntax`.
#[test]
fn a_section_where_a_statement_belongs_is_rejected() {
    let text = "requires Ordered.greater(n 0i32) do return n";
    let found = faults(fn_section("do"), text);
    assert_eq!(
        found.first().map(|fault| (fault.0, fault.1)),
        Some((DiagnosticCode::SyntaxInvalidForm, 0))
    );
}

/// `V2-TOOL-edit-replace-text-two-declarations-syntax`.
#[test]
fn two_declarations_are_rejected_at_the_second() {
    let text = "fn a returns r: I32 do return 1i32 endfn fn b returns r: I32 do return 2i32 endfn";
    let second = text.rfind("fn b").unwrap();
    assert_eq!(
        faults(
            SlotKind::Declaration {
                opener: "fn",
                owner: Owner::Module
            },
            text
        ),
        [(DiagnosticCode::SyntaxInvalidForm, second, second + 2)]
    );
}

/// `V2-TOOL-edit-replace-section-two-operands-syntax`.
#[test]
fn two_operands_are_rejected_at_the_second() {
    let text = "a: I32 b: I32";
    let found = faults(fn_section("returns"), text);
    assert!(
        found
            .iter()
            .any(|fault| fault.0 == DiagnosticCode::SyntaxInvalidForm && fault.1 == 7),
        "{found:?}"
    );
}

/// `V2-TOOL-edit-replace-text-unterminated-string-syntax`.
#[test]
fn unterminated_strings_are_unmatched_delimiters_in_the_text() {
    for (kind, text) in [
        (fn_section("do"), "return \"abc"),
        (fn_section("doc"), "\"\"\"abc"),
    ] {
        let found = faults(kind, text);
        assert!(
            found
                .iter()
                .all(|fault| fault.0 == DiagnosticCode::SyntaxUnmatchedDelimiter
                    && fault.2 <= text.len()),
            "{text:?}: {found:?}"
        );
        assert!(!found.is_empty());
    }
}

/// `V2-TOOL-edit-replace-parse-error`: the reader's own diagnostics, the
/// unmatched delimiter among them, every one located in the text.
#[test]
fn an_unmatched_parenthesis_is_located_in_the_text() {
    let text = "return (1i32";
    let found = faults(fn_section("do"), text);
    assert!(
        found
            .iter()
            .any(|fault| fault.0 == DiagnosticCode::SyntaxUnmatchedDelimiter),
        "{found:?}"
    );
    assert!(found.iter().all(|fault| fault.2 <= text.len()), "{found:?}");
}

#[test]
fn the_empty_text_is_an_empty_module_and_an_empty_body() {
    assert!(parse(SlotKind::Module, "").unwrap().nodes().is_empty());
    assert!(parse(fn_section("do"), "").is_ok());
}

/// `ATK-edit-slot-parse-consumes-all`: every kind, read from a valid text,
/// is rejected with one trailing token appended, located at that token.
#[test]
fn atk_every_kind_consumes_the_whole_text() {
    let declaration = |opener, owner| SlotKind::Declaration { opener, owner };
    let valid: &[(SlotKind, &str)] = &[
        (SlotKind::Module, "fn a returns r: I32 do return 1i32 endfn"),
        (
            declaration("fn", Owner::Module),
            "fn a returns r: I32 do return 1i32 endfn",
        ),
        (
            declaration("fn", Owner::Type),
            "fn a takes {u: Self} returns r: I32 do return 1i32 endfn",
        ),
        (
            declaration("proc", Owner::Impl),
            "proc a returns r: I32 do return 1i32 endproc",
        ),
        (declaration("type", Owner::Module), "type T of I32 endtype"),
        (declaration("type", Owner::Interface), "type Item endtype"),
        (declaration("type", Owner::Impl), "type Item of U16 endtype"),
        (declaration("impl", Owner::Type), "impl Printable endimpl"),
        (declaration("use", Owner::Module), "use @std.str enduse"),
        (
            declaration("let", Owner::Module),
            "let limit: I32 be 10i32 endlet",
        ),
        (declaration("test", Owner::Module), "test \"t\" do endtest"),
        (
            declaration("interface", Owner::Module),
            "interface I endinterface",
        ),
        (SlotKind::Case, "case square {side: F64}"),
        (fn_section("do"), "return 1i32"),
        (fn_section("returns"), "r: I32"),
        (fn_section("takes"), "{n: I32}"),
        (fn_section("requires"), "Ordered.greater(n 0i32) else n"),
        (
            SlotKind::Section {
                construct: "let",
                keyword: "be",
            },
            "10i32",
        ),
        (
            SlotKind::Section {
                construct: "type",
                keyword: "of",
            },
            "{name: Str}",
        ),
        (
            SlotKind::Section {
                construct: "proc",
                keyword: "performs",
            },
            "{DirReadText}",
        ),
        (
            SlotKind::Items { container: "type" },
            "case a fn f returns r: I32 do return 1i32 endfn",
        ),
        (
            SlotKind::Items {
                container: "interface",
            },
            "fn f returns r: I32 endfn",
        ),
        (
            SlotKind::Items {
                container: "module",
            },
            "use @std.str enduse",
        ),
        (SlotKind::DataValue, "{kind: @path path: \"money\"}"),
        (
            SlotKind::DataItems { record: false },
            "@std.fs.DirWriteText",
        ),
        (SlotKind::DataItems { record: true }, "name: \"a\""),
    ];
    for (kind, text) in valid {
        assert!(
            parse(*kind, text).is_ok(),
            "{kind:?} {text:?}: {:?}",
            parse(*kind, text).err()
        );
        let trailing = match kind {
            SlotKind::DataValue | SlotKind::DataItems { .. } => format!("{text} ]"),
            _ => format!("{text} endtype"),
        };
        let found = faults(*kind, &trailing);
        let at = text.len() + 1;
        assert!(
            found.iter().any(|fault| fault.1 == at),
            "{kind:?} {trailing:?}: {found:?}"
        );
    }
}

/// The composition of a body: the node replaces the section's run, and the
/// text of the composed tree is its leaves', which the reader reads back.
#[test]
fn a_body_is_composed_in_place() {
    let document = parse_source(Some("m.vib"), MATH.as_bytes());
    let fragment = parse(fn_section("do"), "return I32.mul(n 2i32)").unwrap();
    let span = span_of(MATH, "do\n  return I32.add(n n)");
    let text = composed_text(
        &document,
        &[Change::Replace {
            span,
            fragment: &fragment,
        }],
    );
    assert_eq!(
        text,
        "use @std.str enduse\n\nfn double takes {n: I32} returns twice: I32 do return I32.mul(n 2i32)\nendfn\n"
    );
    assert!(parse_source(None, text.as_bytes()).diagnostics().is_empty());
}

/// A body that ends in a line comment does not comment out the closer.
#[test]
fn a_body_ending_in_a_line_comment_keeps_its_closer() {
    let document = parse_source(None, MATH.as_bytes());
    let fragment = parse(fn_section("do"), "return n // done").unwrap();
    let span = span_of(MATH, "do\n  return I32.add(n n)");
    let text = composed_text(
        &document,
        &[Change::Replace {
            span,
            fragment: &fragment,
        }],
    );
    let reread = parse_source(None, text.as_bytes());
    assert!(reread.diagnostics().is_empty(), "{text:?}");
    assert!(text.contains("// done\nendfn"), "{text:?}");
}

/// An absent section is written in the construct, a signature part in the
/// signature.
#[test]
fn absent_sections_are_written_in_their_construct() {
    let document = parse_source(None, MATH.as_bytes());
    let requires = parse(fn_section("requires"), "Ordered.greater(n 0i32)").unwrap();
    let at = MATH.find(" do\n").unwrap();
    let text = composed_text(
        &document,
        &[Change::Replace {
            span: ByteSpan::empty_at(at),
            fragment: &requires,
        }],
    );
    assert!(
        text.contains("twice: I32 requires Ordered.greater(n 0i32) do"),
        "{text:?}"
    );
    assert!(parse_source(None, text.as_bytes()).diagnostics().is_empty());
}

/// A `use` goes into the import block in sorted position, before the
/// own-line comment of the form after it; a declaration after the last
/// form; a removal leaves the rest.
#[test]
fn items_are_inserted_in_their_place() {
    let source = "// imports\nuse @std.text enduse\n\nfn f returns r: I32 do return 1i32 endfn\n";
    let document = parse_source(None, source.as_bytes());
    let root = document.root().unwrap().span();
    let first = parse(
        SlotKind::Items {
            container: "module",
        },
        "use @std.str enduse",
    )
    .unwrap();
    let text = composed_text(
        &document,
        &[Change::Insert {
            container: root,
            fragment: &first,
        }],
    );
    assert!(
        text.starts_with("use @std.str enduse\n// imports\nuse @std.text"),
        "{text:?}"
    );
    let last = parse(
        SlotKind::Items {
            container: "module",
        },
        "use @std.zip enduse",
    )
    .unwrap();
    let text = composed_text(
        &document,
        &[Change::Insert {
            container: root,
            fragment: &last,
        }],
    );
    assert!(
        text.contains("use @std.text enduse use @std.zip enduse"),
        "{text:?}"
    );
    let declaration = parse(
        SlotKind::Items {
            container: "module",
        },
        "fn g returns r: I32 do return 2i32 endfn",
    )
    .unwrap();
    let two = parse(
        SlotKind::Items {
            container: "module",
        },
        "fn h returns r: I32 do return 3i32 endfn",
    )
    .unwrap();
    let text = composed_text(
        &document,
        &[
            Change::Insert {
                container: root,
                fragment: &declaration,
            },
            Change::Insert {
                container: root,
                fragment: &two,
            },
        ],
    );
    let g = text.find("fn g").unwrap();
    let h = text.find("fn h").unwrap();
    assert!(text.find("fn f").unwrap() < g && g < h, "{text:?}");
    let removed = composed_text(
        &document,
        &[Change::Remove {
            span: span_of(source, "use @std.text enduse"),
        }],
    );
    assert!(
        parse_source(None, removed.as_bytes())
            .diagnostics()
            .is_empty(),
        "{removed:?}"
    );
    assert!(!removed.contains("use"), "{removed:?}");
}

/// The construct that encloses a section, and the owner of a member.
#[test]
fn the_enclosing_construct_names_the_owner() {
    let source = "type User of {name: Str}\n  impl Printable\n    fn render takes {value: Self} returns text: Str do return value.name endfn\n  endimpl\nendtype\n";
    let document = parse_source(None, source.as_bytes());
    let body = span_of(source, "do return value.name");
    let found = enclosing(&document, body).unwrap();
    assert_eq!((found.opener, found.owner), ("fn", Owner::Impl));
    let member = span_of(
        source,
        "fn render takes {value: Self} returns text: Str do return value.name endfn",
    );
    let found = enclosing(&document, member).unwrap();
    assert_eq!((found.opener, found.owner), ("impl", Owner::Type));
}

/// The tables the slot kinds come from: every construct and every section a
/// construct admits has a host.
#[test]
fn every_construct_and_section_of_the_tables_has_a_host() {
    for (opener, _) in CONSTRUCTS {
        if matches!(*opener, "if" | "match" | "do") {
            continue;
        }
        let owner = if *opener == "impl" {
            Owner::Type
        } else {
            Owner::Module
        };
        let kind = SlotKind::Declaration { opener, owner };
        let probe = parse(kind, "");
        assert!(probe.is_err(), "{opener}: the empty text is no declaration");
    }
    for (construct, sections) in ADMISSIBLE_SECTIONS {
        if construct.starts_with("anon") || *construct == "impl" {
            continue;
        }
        for keyword in *sections {
            let kind = SlotKind::Section { construct, keyword };
            let probe = parse(kind, "x");
            assert!(
                !matches!(&probe, Err(diagnostics) if diagnostics.iter().any(|diagnostic| diagnostic.message() == "the grammar has no node of this kind")),
                "{construct}.{keyword}"
            );
        }
    }
}

/// Shape equality holds between a composed tree and the reader's tree of
/// its text; a comment moved to another token, or a slot whose text
/// changed, breaks it.
#[test]
fn the_shape_is_the_slots_and_the_comments() {
    let source = "fn f returns r: I32 do\n  // first\n  return 1i32\nendfn\n";
    let document = parse_source(None, source.as_bytes());
    let fragment = parse(fn_section("do"), "// first\nreturn 2i32").unwrap();
    let span = span_of(source, "do\n  // first\n  return 1i32");
    let composed = compose(
        &document,
        &[Change::Replace {
            span,
            fragment: &fragment,
        }],
    )
    .unwrap();
    let text = composed.document().text().unwrap();
    let placed = composed.placed()[0].unwrap();
    let expected = DataTokens(fragment.host()).text_at(fragment.span());
    let reread = parse_source(None, text.as_bytes());
    let shape = |printed: &Document| {
        same_shape(
            composed.document(),
            printed,
            &[(placed, expected.clone())],
            &DataTokens(composed.document()),
            &DataTokens(printed),
        )
    };
    assert_eq!(shape(&reread), Ok(()));
    let moved = parse_source(
        None,
        b"fn f returns r: I32 do\n  return 2i32\n  // first\nendfn\n",
    );
    assert!(shape(&moved).is_err());
    let changed = parse_source(
        None,
        b"fn f returns r: I32 do\n  // first\n  return 3i32\nendfn\n",
    );
    assert!(shape(&changed).is_err());
    let wrong = same_shape(
        composed.document(),
        &reread,
        &[(placed, "do return 9i32".to_owned())],
        &DataTokens(composed.document()),
        &DataTokens(&reread),
    );
    assert!(wrong.is_err());
}
