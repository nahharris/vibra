//! `vibra_syntax::slot`: the parse of a text as exactly one node of a slot's
//! kind, consuming the whole text, and the composition of the parsed nodes
//! into a document's tree (`docs/roadmap/v0.0.2/m3/spec-questions.md`, Q1).

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_syntax::position::{Owner, admitted_sections, rank};
use vibra_syntax::slot::{
    Canonical, Change, DataTokens, SlotKind, compose, enclosing, holds_place, parse,
    same_shape, section_spans,
};
use vibra_syntax::source::Construct;
use vibra_syntax::source::keyword::{
    ADMISSIBLE_SECTIONS, CONSTRUCTS, SECTIONS, is_section,
};
use vibra_syntax::{CstNode, Document, SyntaxKind, parse_source};

const MATH: &str = "use @std.str\n\nfn double takes {n: I32} returns twice: I32 do\n  return (I32.add n n)\nendfn\n";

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
    let fragment = parse(fn_section("do"), "return (I32.mul n 2i32)").unwrap();
    let host = fragment.host().text().unwrap();
    let words = fragment
        .nodes()
        .iter()
        .map(|node| node.text(host))
        .collect::<Vec<_>>();
    assert_eq!(words, ["do", " ", "return (I32.mul n 2i32)"]);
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
    let text = "requires (Ordered.greater n 0i32) do return n";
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
fn atk_edit_slot_parse_consumes_all() {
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
        (declaration("use", Owner::Module), "use @std.str"),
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
        (fn_section("requires"), "(Ordered.greater n 0i32) else n"),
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
            "use @std.str",
        ),
        (SlotKind::DataValue, "{kind = @path path = \"money\"}"),
        (
            SlotKind::DataItems { record: false },
            "@std.fs.DirWriteText",
        ),
        (SlotKind::DataItems { record: true }, "name = \"a\""),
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
    let fragment = parse(fn_section("do"), "return (I32.mul n 2i32)").unwrap();
    let span = span_of(MATH, "do\n  return (I32.add n n)");
    let text = composed_text(
        &document,
        &[Change::Replace {
            span,
            fragment: &fragment,
        }],
    );
    assert_eq!(
        text,
        "use @std.str\n\nfn double takes {n: I32} returns twice: I32 do return (I32.mul n 2i32)\nendfn\n"
    );
    assert!(parse_source(None, text.as_bytes()).diagnostics().is_empty());
}

/// A body that ends in a line comment does not comment out the closer.
#[test]
fn a_body_ending_in_a_line_comment_keeps_its_closer() {
    let document = parse_source(None, MATH.as_bytes());
    let fragment = parse(fn_section("do"), "return n // done").unwrap();
    let span = span_of(MATH, "do\n  return (I32.add n n)");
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
    let requires = parse(fn_section("requires"), "(Ordered.greater n 0i32)").unwrap();
    let at = MATH.find(" do\n").unwrap();
    let text = composed_text(
        &document,
        &[Change::Replace {
            span: ByteSpan::empty_at(at),
            fragment: &requires,
        }],
    );
    assert!(
        text.contains("twice: I32 requires (Ordered.greater n 0i32) do"),
        "{text:?}"
    );
    assert!(parse_source(None, text.as_bytes()).diagnostics().is_empty());
}

/// `ATK-edit-slot-places-section`: a section placed at the end of its
/// construct, instead of where 01's canonical order puts it, is refused by
/// the composition, which knows no such place; a printed text holding the
/// section there rereads to another tree, so `same_shape` fails; composed
/// at its place, the reread is the composed tree.
#[test]
fn atk_edit_slot_places_section() {
    let document = parse_source(None, MATH.as_bytes());
    let requires = parse(fn_section("requires"), "(Ordered.greater n 0i32)").unwrap();
    let expected = DataTokens(requires.host()).text_at(requires.span());
    let at_end = compose(
        &document,
        &[Change::Replace {
            span: ByteSpan::empty_at(MATH.find("endfn").unwrap()),
            fragment: &requires,
        }],
    );
    assert!(at_end.is_err(), "the end of the construct is no place");
    let composed = compose(
        &document,
        &[Change::Replace {
            span: ByteSpan::empty_at(MATH.find(" do\n").unwrap()),
            fragment: &requires,
        }],
    )
    .unwrap();
    let placed = composed.placed()[0].unwrap();
    let shape = |printed: &Document| {
        same_shape(
            composed.document(),
            printed,
            &[(placed, expected.clone())],
            &DataTokens(composed.document()),
            &DataTokens(printed),
        )
    };
    let text = composed.document().text().unwrap();
    assert_eq!(shape(&parse_source(None, text.as_bytes())), Ok(()));
    let misplaced = "use @std.str\n\nfn double takes {n: I32} returns twice: I32 do\n  return (I32.add n n)\nrequires (Ordered.greater n 0i32)\nendfn\n";
    assert!(shape(&parse_source(None, misplaced.as_bytes())).is_err());
}

/// A `use` goes into the import block in sorted position, before the
/// own-line comment of the form after it; a declaration after the last
/// form; a removal leaves the rest.
#[test]
fn items_are_inserted_in_their_place() {
    let source =
        "// imports\nuse @std.text\n\nfn f returns r: I32 do return 1i32 endfn\n";
    let document = parse_source(None, source.as_bytes());
    let root = document.root().unwrap().span();
    let first = parse(
        SlotKind::Items {
            container: "module",
        },
        "use @std.str",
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
        text.starts_with("use @std.str\n// imports\nuse @std.text"),
        "{text:?}"
    );
    let last = parse(
        SlotKind::Items {
            container: "module",
        },
        "use @std.zip",
    )
    .unwrap();
    let text = composed_text(
        &document,
        &[Change::Insert {
            container: root,
            fragment: &last,
        }],
    );
    assert!(text.contains("use @std.text use @std.zip"), "{text:?}");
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
            span: span_of(source, "use @std.text"),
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

// ---------------------------------------------------------------------------
// The place of an absent section.

/// A canonical tree with one declaration of every kind a slot subject
/// reaches: a type with a `case` list and one with `of`, members, an `impl`
/// block with a choice and a member, an interface with an associated type,
/// a `fn` with some sections written, a `proc`, a module value, and a test.
const EVERY: &str = "use @std.str as text enduse\n\nuse @std.fs\n\n\
type Shape\n  case circle {radius: I32}\n  case square {side: I32}\n  visibility @public\nendtype\n\n\
type Reading of I32\n  visibility @public\nendtype\n\n\
type User of {name: Str}\n  fn nameLength takes {user: Self} returns n: I32 do\n    return 0i32\n  endfn\n  \
impl Printable\n    type Item of U16 endtype\n    fn render takes {value: Self} returns text: Str do\n      return value.name\n    endfn\n  endimpl\nendtype\n\n\
interface Printable\n  type Item endtype\n  fn render takes {value: Self} returns text: Str endfn\nendinterface\n\n\
fn half\n  takes {n: I32}\n  returns h: I32\n  requires (Ordered.greater n 0i32)\n  do\n    return n\nendfn\n\n\
proc copy returns r: I32 performs {DirReadText} do\n  return 0i32\nendproc\n\n\
let limit: I32 be 10i32 endlet\n\n\
test \"counts\" do endtest\n";

/// The same `Shape` written with its `visibility` before its cases, a
/// layout the reader reads and the formatter reorders.
const VISIBILITY_FIRST: &str = "type Shape\n  visibility @public\n  case circle {radius: I32}\n  case square {side: I32}\nendtype\n";

/// The row name of a declaration a slot subject reaches; an anonymous
/// callable has no subject (Q48), and a case, an associated type, and a
/// choice admit no section.
const fn row(kind: SyntaxKind) -> Option<&'static str> {
    Some(match kind {
        SyntaxKind::Use => "use",
        SyntaxKind::TypeDecl => "type",
        SyntaxKind::InterfaceDecl => "interface",
        SyntaxKind::Impl => "impl",
        SyntaxKind::FnDecl => "fn",
        SyntaxKind::ProcDecl => "proc",
        SyntaxKind::ModuleLet => "let",
        SyntaxKind::Test => "test",
        _ => return None,
    })
}

/// Every declaration of `document` with a row, with its owner, in source
/// order.
fn declarations(document: &Document) -> Vec<(&CstNode, Owner)> {
    let mut found = Vec::new();
    let mut stack = vec![(document.root().unwrap(), Owner::Module)];
    while let Some((node, owner)) = stack.pop() {
        if row(node.kind()).is_some() {
            found.push((node, owner));
        }
        let inner = match node.kind() {
            SyntaxKind::TypeDecl => Owner::Type,
            SyntaxKind::InterfaceDecl => Owner::Interface,
            SyntaxKind::Impl => Owner::Impl,
            kind if row(kind).is_some() => Owner::Module,
            _ => owner,
        };
        stack.extend(node.children().iter().rev().map(|child| (child, inner)));
    }
    found.sort_by_key(|(node, _)| node.span().start());
    found
}

/// The written parts of the construct `node`, each with its rank in 01's
/// canonical order and its span: a section by its word (a signature's parts
/// each), a `case` where `of` stands, any other nested declaration after
/// every section but `do`.
fn parts(node: &CstNode, text: &str) -> Vec<(usize, ByteSpan)> {
    let children = node.children();
    let mut found = Vec::new();
    let mut stack = vec![children[1..children.len() - 1].iter()];
    while let Some(level) = stack.last_mut() {
        let Some(child) = level.next() else {
            stack.pop();
            continue;
        };
        match child.kind() {
            SyntaxKind::Signature => stack.push(child.children().iter()),
            SyntaxKind::Case => found.push((rank("case"), child.span())),
            _ if Construct::new(child, text).is_some() => {
                found.push((SECTIONS.len(), child.span()));
            }
            _ => {
                let first = if child.kind().is_leaf() {
                    Some(child)
                } else {
                    child
                        .children()
                        .iter()
                        .find(|part| part.kind() != SyntaxKind::Whitespace)
                };
                if let Some(first) = first
                    && first.kind() == SyntaxKind::ReservedWord
                    && (first.text(text) == "do" || is_section(first.text(text)))
                {
                    found.push((rank(first.text(text)), child.span()));
                }
            }
        }
    }
    found
}

/// The faults of the absent places of every section every declaration of
/// `text` admits, as `place` gives them: each place must lie strictly
/// inside its declaration and inside none of its children (the parts of a
/// signature counted as its children), be the
/// declaration's for `enclosing`, and stand after every written part of a
/// lower rank and before every part of its own rank or a higher one.
fn place_faults(
    text: &str,
    place: impl Fn(Construct<'_>, &str, &str) -> Vec<ByteSpan>,
) -> Vec<String> {
    let document = parse_source(None, text.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let mut faults = Vec::new();
    let mut checked = 0;
    for (node, owner) in declarations(&document) {
        let kind = row(node.kind()).unwrap();
        let construct = Construct::new(node, text).unwrap();
        let name = format!("{kind} at {}", node.span().start());
        let parts = parts(node, text);
        for keyword in admitted_sections(kind, owner) {
            if keyword != "do" && !is_section(keyword) {
                continue;
            }
            let spans = place(construct, keyword, text);
            let [span] = spans.as_slice() else {
                continue;
            };
            if !span.is_empty() {
                continue;
            }
            checked += 1;
            let at = span.start();
            let fault =
                |what: &str| format!("{name}: the place {at} of `{keyword}` {what}");
            let span = node.span();
            if kind == "use" && keyword == "as" {
                assert_eq!(at, span.end());
            } else if !(span.start() < at && at < span.end()) {
                faults.push(fault("is not inside the declaration"));
            }
            // A signature groups sections of the declaration's own: its parts
            // are the declaration's children.
            if let Some(child) = node
                .children()
                .iter()
                .flat_map(|child| {
                    if child.kind() == SyntaxKind::Signature {
                        child.children().iter().collect::<Vec<_>>()
                    } else {
                        vec![child]
                    }
                })
                .find(|child| child.span().start() < at && at < child.span().end())
            {
                faults.push(fault(&format!("is inside the child {:?}", child.kind())));
            }
            let opener = construct.keyword();
            match enclosing(&document, ByteSpan::empty_at(at)) {
                Some(found) if found.opener == opener && found.owner == owner => {}
                other => faults.push(fault(&format!("is enclosed by {other:?}"))),
            }
            for (part, part_span) in &parts {
                let before = *part < rank(keyword);
                if before && part_span.start() >= at
                    || !before && part_span.start() < at
                {
                    faults.push(fault(&format!(
                        "is on the wrong side of the part at {}",
                        part_span.start()
                    )));
                }
            }
        }
    }
    assert!(checked >= 40, "only {checked} absent places checked");
    faults
}

/// `V2-TOOL-edit-plan-representation-switch`, as a property of the table:
/// for each declaration of a canonical tree and each section it admits and
/// does not write, the absent place lies inside the declaration and inside
/// no child, `enclosing` names the declaration, and the place stands where
/// 01's canonical order puts the section among the written parts, the
/// absent `of` of a type before its `case` list and an absent section of a
/// higher rank after it.
#[test]
fn atk_every_absent_section_is_a_place_of_its_declaration() {
    let faults = place_faults(EVERY, section_spans);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The property fails for a placement that reads a neighbour as the head:
/// a place taken after the last `case`, as when the head ran through the
/// cases, is on the wrong side of the case list for `of`.
#[test]
fn a_place_after_the_cases_breaks_the_property() {
    let after_cases = |construct: Construct<'_>, keyword: &str, text: &str| {
        let spans = section_spans(construct, keyword, text);
        let last_case = construct
            .contents()
            .iter()
            .filter(|child| child.kind() == SyntaxKind::Case)
            .map(|case| case.span().end())
            .max();
        match (keyword, last_case, spans.as_slice()) {
            ("of", Some(end), [span]) if span.is_empty() => {
                vec![ByteSpan::empty_at(end)]
            }
            _ => spans,
        }
    };
    let faults = place_faults(EVERY, after_cases);
    assert!(
        faults
            .iter()
            .any(|fault| fault.contains("`of` is on the wrong side")),
        "{faults:?}"
    );
}

/// An empty place at the boundary of a child lies in its parent and in no
/// child; a written span lies in every node that holds it.
#[test]
fn an_empty_place_at_a_boundary_is_the_parent_s() {
    let node = ByteSpan::new(10, 20);
    assert!(holds_place(node, ByteSpan::empty_at(15)));
    assert!(!holds_place(node, ByteSpan::empty_at(10)));
    assert!(!holds_place(node, ByteSpan::empty_at(20)));
    assert!(holds_place(node, ByteSpan::new(10, 20)));
    assert!(holds_place(node, ByteSpan::new(12, 14)));
    assert!(!holds_place(node, ByteSpan::new(18, 22)));
}

/// The absent `of` of a type with cases stands after the head, before the
/// first case, whether `visibility` is written after the cases or before
/// them, and `enclosing` names the type; an absent section of a higher rank
/// stands after the last case and is the type's, not the case's.
#[test]
fn the_absent_of_of_a_type_with_cases_is_before_the_cases() {
    for text in [EVERY, VISIBILITY_FIRST] {
        let document = parse_source(None, text.as_bytes());
        let node = document
            .root()
            .unwrap()
            .children()
            .iter()
            .find(|child| child.kind() == SyntaxKind::TypeDecl)
            .unwrap();
        let construct = Construct::new(node, text).unwrap();
        let name = text.find("type Shape").unwrap() + "type Shape".len();
        assert_eq!(
            section_spans(construct, "of", text),
            [ByteSpan::empty_at(name)],
            "{text}"
        );
        let found = enclosing(&document, ByteSpan::empty_at(name)).unwrap();
        assert_eq!((found.opener, found.owner), ("type", Owner::Module));
        let last_case = text.find("{side: I32}").unwrap() + "{side: I32}".len();
        assert_eq!(
            section_spans(construct, "doc", text),
            [ByteSpan::empty_at(if text == EVERY {
                text.find("@public").unwrap() + "@public".len()
            } else {
                last_case
            })],
            "{text}"
        );
        assert_eq!(
            section_spans(construct, "given", text),
            [ByteSpan::empty_at(last_case)],
            "{text}"
        );
        let found = enclosing(&document, ByteSpan::empty_at(last_case)).unwrap();
        assert_eq!((found.opener, found.owner), ("type", Owner::Module));
    }
}

/// The composition of a representation switch: removing every case and
/// writing `.of` at its place composes a type the reader reads, in either
/// layout; writing `.of` beside the cases, or removing the cases alone,
/// composes one the reader rejects. The opposite switch (removing `.of`,
/// inserting cases) composes too.
#[test]
fn a_representation_switch_composes_as_one_change() {
    let of = parse(
        SlotKind::Section {
            construct: "type",
            keyword: "of",
        },
        "F64",
    )
    .unwrap();
    for text in [EVERY, VISIBILITY_FIRST] {
        let document = parse_source(None, text.as_bytes());
        let at = text.find("type Shape").unwrap() + "type Shape".len();
        let write = Change::Replace {
            span: ByteSpan::empty_at(at),
            fragment: &of,
        };
        let circle = Change::Remove {
            span: span_of(text, "case circle {radius: I32}"),
        };
        let square = Change::Remove {
            span: span_of(text, "case square {side: I32}"),
        };
        let switched = composed_text(&document, &[circle, square, write]);
        let reread = parse_source(None, switched.as_bytes());
        assert!(reread.diagnostics().is_empty(), "{switched:?}");
        assert!(switched.contains("type Shape of F64"), "{switched:?}");
        for alone in [&[write][..], &[circle, square][..]] {
            let composed = composed_text(&document, alone);
            assert!(
                !parse_source(None, composed.as_bytes())
                    .diagnostics()
                    .is_empty(),
                "{composed:?}"
            );
        }
    }
    let document = parse_source(None, EVERY.as_bytes());
    let reading = span_of(EVERY, "type Reading of I32\n  visibility @public\nendtype");
    let cases = parse(
        SlotKind::Items { container: "type" },
        "case celsius {value: I32}\ncase kelvin {value: I32}",
    )
    .unwrap();
    let insert = Change::Insert {
        container: reading,
        fragment: &cases,
    };
    let remove = Change::Remove {
        span: span_of(EVERY, "of I32"),
    };
    let switched = composed_text(&document, &[remove, insert]);
    let reread = parse_source(None, switched.as_bytes());
    assert!(reread.diagnostics().is_empty(), "{switched:?}");
    assert!(!switched.contains("of I32"), "{switched:?}");
    for alone in [&[remove][..], &[insert][..]] {
        let composed = composed_text(&document, alone);
        assert!(
            !parse_source(None, composed.as_bytes())
                .diagnostics()
                .is_empty(),
            "{composed:?}"
        );
    }
}

/// The operand each section takes in the rows of step 26 (RE-07): a section
/// a declaration admits that this table lacks fails the row, so a section
/// added to the grammar later is covered.
const OPERANDS: &[(&str, &str)] = &[
    ("of", "{v: I32}"),
    ("takes", "{n: I32}"),
    ("labelled", "{n: I32 be 1i32}"),
    ("returns", "r: I32"),
    ("given", "{T: Ordered}"),
    ("where", "valid else zero"),
    ("requires", "(Ordered.greater n 0i32)"),
    ("ensures", "(Ordered.greater n 0i32)"),
    ("performs", "{TestWorld}"),
    ("visibility", "@public"),
    ("representation", "@private"),
    ("doc", "\"\"\"Doc.\"\"\""),
    ("be", "3u8"),
    ("do", "return 1i32"),
];

/// What a text may carry after a section's operand in the rows of RE-07:
/// a member `fn`, a member `proc`, an `impl` block, and a `case`.
const AFTER_OPERAND: &[&str] = &[
    "fn evil returns n: I32 do return 2i32 endfn",
    "proc evil returns n: I32 do return 2i32 endproc",
    "impl Printable fn render takes {value: Self} returns text: Str do return \"\" endfn endimpl",
    "case evil {n: I32}",
];

/// `V2-TOOL-fix-edit-section-then-member-syntax` (RE-07): the text of a
/// section is its operand and nothing after it. For every declaration of
/// [`CONSTRUCTS`] that has sections and every section it admits (its row of
/// [`ADMISSIBLE_SECTIONS`], its signature, and its structure), the operand
/// alone is one node of the slot, and the operand followed by a member, an
/// `impl`, or a `case` is a syntax rejection.
#[test]
fn fix_edit_nothing_follows_the_operand_of_a_section() {
    let mut rows = 0;
    for (construct, _) in CONSTRUCTS {
        if vibra_syntax::source::keyword::admissible_sections(construct).is_none() {
            continue;
        }
        for keyword in admitted_sections(construct, Owner::Module) {
            if keyword == "case" {
                // The `case` list is the items of a type, no section.
                continue;
            }
            let operand = OPERANDS
                .iter()
                .find(|(section, _)| *section == keyword)
                .map(|(_, operand)| *operand)
                .unwrap_or_else(|| panic!("no operand for `{construct}.{keyword}`"));
            let kind = SlotKind::Section { construct, keyword };
            assert!(
                parse(kind, operand).is_ok(),
                "{construct}.{keyword}: {operand:?} is one operand: {:?}",
                parse(kind, operand).err()
            );
            for after in AFTER_OPERAND {
                let text = format!("{operand} {after}");
                let answer = parse(kind, &text);
                assert!(
                    answer.is_err(),
                    "{construct}.{keyword}: {text:?} parsed as {:?}",
                    answer.map(|fragment| fragment.nodes().len())
                );
                rows += 1;
            }
        }
    }
    assert!(rows > 0, "the tables name sections");
}

/// A name and a locator are one token each: a rename composes the token in
/// the place of the one it replaces, and nothing else of the tree moves.
#[test]
fn a_name_and_a_locator_are_one_token_composed_in_place() {
    let name = parse(SlotKind::Name, "twice").unwrap();
    let host = name.host().text().unwrap();
    assert_eq!(
        name.nodes()
            .iter()
            .map(|node| (node.kind(), node.text(host)))
            .collect::<Vec<_>>(),
        [(SyntaxKind::Identifier, "twice")]
    );
    let locator = parse(SlotKind::Locator, "@app.math.twice").unwrap();
    let host = locator.host().text().unwrap();
    assert_eq!(
        locator
            .nodes()
            .iter()
            .map(|node| (node.kind(), node.text(host)))
            .collect::<Vec<_>>(),
        [(SyntaxKind::Atom, "@app.math.twice")]
    );
    let document = parse_source(None, MATH.as_bytes());
    let composed = composed_text(
        &document,
        &[
            Change::Replace {
                span: span_of(MATH, "double"),
                fragment: &name,
            },
            Change::Replace {
                span: span_of(MATH, "@std.str"),
                fragment: &locator,
            },
        ],
    );
    assert_eq!(
        composed,
        MATH.replace("double", "twice")
            .replace("@std.str", "@app.math.twice")
    );
}

#[test]
fn editing_an_import_alias_updates_its_closer() {
    let plain = "use @a";
    let doc = parse_source(None, plain.as_bytes());
    let alias = parse(
        SlotKind::Section {
            construct: "use",
            keyword: "as",
        },
        "local",
    )
    .unwrap();
    let extended = composed_text(
        &doc,
        &[Change::Replace {
            span: ByteSpan::empty_at(plain.len()),
            fragment: &alias,
        }],
    );
    assert_eq!(
        extended.split_whitespace().collect::<Vec<_>>(),
        ["use", "@a", "as", "local", "enduse"]
    );
    let doc = parse_source(None, extended.as_bytes());
    assert!(doc.diagnostics().is_empty());
    let import = Construct::new(&doc.root().unwrap().children()[0], &extended).unwrap();
    let span = section_spans(import, "as", &extended)[0];
    let short = composed_text(&doc, &[Change::Remove { span }]);
    assert_eq!(short.trim(), plain);
    assert!(
        parse_source(None, short.as_bytes())
            .diagnostics()
            .is_empty()
    );
}

/// Anything but one token of the kind is rejected.
#[test]
fn a_name_is_one_identifier_and_nothing_more() {
    for (kind, text) in [
        (SlotKind::Name, ""),
        (SlotKind::Name, "endfn"),
        (SlotKind::Name, "a b"),
        (SlotKind::Name, "a.b"),
        (SlotKind::Name, "@a"),
        (SlotKind::Locator, "a"),
        (SlotKind::Locator, "@a @b"),
    ] {
        assert!(parse(kind, text).is_err(), "{kind:?} {text:?}");
    }
}
