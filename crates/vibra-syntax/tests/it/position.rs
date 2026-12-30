//! The structural record of a position (`docs/spec/05-tooling.md`,
//! "Structural position and semantic envelope"; Q32 of the M3 questions):
//! the node at an offset with its tie rules, its category, its status, and
//! the forms and labels its place admits.

use vibra_syntax::position::{Category, PositionError, Status, Structural, at};
use vibra_syntax::{Document, DocumentMode, parse_data, parse_source};

fn source(text: &str) -> Document {
    parse_source(Some("src/app/main.vib"), text.as_bytes())
}

/// The offset of the `nth` (from zero) occurrence of `needle` in `text`,
/// plus `delta`.
fn offset_of(text: &str, needle: &str, nth: usize, delta: usize) -> usize {
    text.match_indices(needle)
        .nth(nth)
        .map(|(at, _)| at + delta)
        .expect("the needle")
}

fn record(document: &Document, offset: usize) -> Structural<'_> {
    at(document, offset).expect("a record")
}

/// `(syntaxKind, category, status, text)` at `offset`.
fn summary(
    document: &Document,
    offset: usize,
) -> (&'static str, Category, Status, String) {
    let structural = record(document, offset);
    let text = document.text().expect("text");
    (
        structural.syntax_kind().expect("a node kind"),
        structural.category(),
        structural.status(),
        structural.node().text(text).to_owned(),
    )
}

const DOUBLE: &str = "fn twice takes {n: I32} returns r: I32 do\n  // note\n  return (double n)\nendfn\n";

#[test]
fn inside_a_token_the_leaf_is_selected() {
    let document = source(DOUBLE);
    let d = offset_of(DOUBLE, "double", 0, 0);
    assert_eq!(
        summary(&document, d),
        (
            "@identifier",
            Category::Expression,
            Status::Exact,
            "double".to_owned()
        )
    );
    // Inside the token, not at its start.
    assert_eq!(summary(&document, d + 3).3, "double");
}

#[test]
fn at_a_boundary_the_later_token_wins() {
    let document = source(DOUBLE);
    let open = offset_of(DOUBLE, "double(", 0, "double".len());
    let structural = record(&document, open);
    assert_eq!(structural.syntax_kind(), Some("@punctuation"));
    assert_eq!(structural.span().start(), open);
    assert_eq!(structural.category(), Category::Expression);
}

#[test]
fn at_the_end_the_deepest_node_ending_there_wins() {
    let document = source(DOUBLE);
    let structural = record(&document, DOUBLE.len());
    assert_eq!(structural.span().end(), DOUBLE.len());
    assert_eq!(structural.syntax_kind(), Some("@whitespace"));
    assert_eq!(structural.category(), Category::Trivia);
    // Without a trailing newline the closer is the last leaf.
    let text = DOUBLE.trim_end();
    let document = source(text);
    let structural = record(&document, text.len());
    assert_eq!(structural.syntax_kind(), Some("@reservedWord"));
    assert_eq!(structural.node().text(text), "endfn");
    assert_eq!(structural.category(), Category::Declaration);
}

#[test]
fn an_empty_document_answers_its_document_node() {
    let document = source("");
    let structural = record(&document, 0);
    assert_eq!(structural.syntax_kind(), Some("@source"));
    assert_eq!(structural.category(), Category::Module);
    assert_eq!(structural.status(), Status::Exact);
    let data = parse_data(Some("project.vibon"), b"");
    let structural = record(&data, 0);
    assert_eq!(structural.syntax_kind(), Some("@data"));
    assert_eq!(structural.mode(), DocumentMode::Data);
}

#[test]
fn in_a_comment_the_comment_leaf_is_trivia() {
    let document = source(DOUBLE);
    let note = offset_of(DOUBLE, "note", 0, 0);
    assert_eq!(
        summary(&document, note),
        (
            "@comment",
            Category::Trivia,
            Status::Exact,
            "// note".to_owned()
        )
    );
    let space = offset_of(DOUBLE, " takes", 0, 0);
    assert_eq!(summary(&document, space).1, Category::Trivia);
}

#[test]
fn a_zero_width_recovery_node_at_the_offset_wins() {
    // The `endfn` is missing: a `@missing` leaf stands at the end of the
    // `fn`, before the trailing newline, which also starts there.
    let text = "fn f returns r: I32 do\n  return 1i32\n";
    let document = source(text);
    let at_end_of_fn = text.len() - 1;
    let structural = record(&document, at_end_of_fn);
    assert_eq!(structural.syntax_kind(), Some("@missing"));
    assert!(structural.span().is_empty());
    assert_eq!(structural.span().start(), at_end_of_fn);
    assert_eq!(structural.category(), Category::Recovery);
    assert_eq!(structural.status(), Status::Recovered);
    // One byte before, the containing leaf wins: no recovery node is there.
    let before = record(&document, at_end_of_fn - 1);
    assert_eq!(before.syntax_kind(), Some("@integer"));
    // Inside the `fn` with the missing closer the structure is recovered.
    assert_eq!(before.status(), Status::Recovered);
}

#[test]
fn a_closer_that_closes_nothing_is_recovery() {
    let text = "fn f returns r: I32 do return 1i32 endfn\n}\n";
    let document = source(text);
    let brace = offset_of(text, "}", 0, 0);
    assert_eq!(
        summary(&document, brace),
        (
            "@punctuation",
            Category::Recovery,
            Status::Recovered,
            "}".to_owned()
        )
    );
    // The `fn` beside it is exact.
    let one = offset_of(text, "1i32", 0, 0);
    assert_eq!(summary(&document, one).2, Status::Exact);
}

#[test]
fn an_offset_past_the_end_or_inside_a_character_is_refused() {
    let text = "let s: Str be \"é\" endlet\n";
    let document = source(text);
    let e = offset_of(text, "é", 0, 0);
    assert_eq!(
        at(&document, e + 1).err(),
        Some(PositionError::InsideCharacter)
    );
    assert!(at(&document, e).is_ok());
    assert!(at(&document, text.len()).is_ok());
    assert_eq!(
        at(&document, text.len() + 1).err(),
        Some(PositionError::PastEnd)
    );
    let invalid = parse_source(None, b"\xff");
    assert_eq!(at(&invalid, 0).err(), Some(PositionError::NoTree));
}

#[test]
fn a_takes_brace_holds_patterns_before_each_colon_and_types_after() {
    let text = "fn pick takes {(Pair a b): (Pair I32 I32) c: {I32 Str}} labelled {k: (Fn {I32} Bool) be f} returns r: (Proc {Str} Void {DirWrite}) do return r endfn\n";
    let document = source(text);
    let category = |needle: &str, nth: usize| {
        record(&document, offset_of(text, needle, nth, 0)).category()
    };
    assert_eq!(category("Pair", 0), Category::Pattern);
    assert_eq!(category("a b", 0), Category::Pattern);
    assert_eq!(category("Pair", 1), Category::Type);
    assert_eq!(category("I32 I32", 0), Category::Type);
    assert_eq!(category("c:", 0), Category::Pattern);
    assert_eq!(category("Str}}", 0), Category::Type);
    assert_eq!(category("k:", 0), Category::Declaration);
    assert_eq!(category("Fn(", 0), Category::Type);
    assert_eq!(category("Bool", 0), Category::Type);
    assert_eq!(category("f}", 0), Category::Expression);
    assert_eq!(category("returns", 0), Category::Declaration);
    assert_eq!(category("r:", 0), Category::Declaration);
    assert_eq!(category("Proc", 0), Category::Type);
    assert_eq!(category("DirWrite", 0), Category::EffectRow);
    assert_eq!(category("takes", 0), Category::Declaration);
    assert_eq!(category("{Pair", 0), Category::Declaration);
}

#[test]
fn a_body_holds_expressions_and_its_let_and_case_patterns() {
    let text = "fn f takes {x: (Option I32)} returns r: I32 do\n  let (Some v): I32 be (g k = x) else return 0i32 endlet\n  match x case (Some y) return y endmatch\nendfn\n";
    let document = source(text);
    let category = |needle: &str, nth: usize| {
        record(&document, offset_of(text, needle, nth, 0)).category()
    };
    assert_eq!(category("let", 0), Category::Expression);
    assert_eq!(category("Some(v)", 0), Category::Pattern);
    assert_eq!(category("v)", 0), Category::Pattern);
    assert_eq!(category("I32 be", 0), Category::Type);
    assert_eq!(category("g(", 0), Category::Expression);
    assert_eq!(category("k =", 0), Category::Expression);
    assert_eq!(category("0i32", 0), Category::Expression);
    assert_eq!(category("match", 0), Category::Expression);
    assert_eq!(category("Some(y)", 0), Category::Pattern);
    assert_eq!(category("y)", 0), Category::Pattern);
    assert_eq!(category("return y", 0), Category::Expression);
}

#[test]
fn declarations_attributes_guards_and_rows() {
    let text = "let limit: (Option I32) visibility @public be (Some 3i32) endlet\n\ntype Box of {n: I32}\n  doc \"A box.\"\n  impl Show\n    fn show takes {b: Self} returns t: Str do return \"\" endfn\n  endimpl\nendtype\n\nproc p(T) takes {line: Str} returns r: Void given {T: Show} requires (ok line) performs {DirReadText} do return void endproc\n";
    let document = source(text);
    let category = |needle: &str, nth: usize| {
        record(&document, offset_of(text, needle, nth, 0)).category()
    };
    assert_eq!(category("limit", 0), Category::Declaration);
    assert_eq!(category("Option", 0), Category::Type);
    assert_eq!(category("@public", 0), Category::DeclarationAttribute);
    assert_eq!(category("visibility", 0), Category::DeclarationAttribute);
    assert_eq!(category("Some(3", 0), Category::Expression);
    assert_eq!(category("endlet", 0), Category::Declaration);
    assert_eq!(category("Box", 0), Category::Declaration);
    assert_eq!(category("{n", 0), Category::Type);
    assert_eq!(category("\"A box.\"", 0), Category::DeclarationAttribute);
    assert_eq!(category("Show\n", 0), Category::Type);
    assert_eq!(category("show", 0), Category::Declaration);
    assert_eq!(category("T)", 0), Category::Declaration);
    assert_eq!(category("T:", 0), Category::Declaration);
    assert_eq!(category("Show}", 0), Category::Type);
    assert_eq!(category("requires", 0), Category::Declaration);
    assert_eq!(category("ok(", 0), Category::Expression);
    assert_eq!(category("performs", 0), Category::Declaration);
    assert_eq!(category("{DirReadText", 0), Category::EffectRow);
    assert_eq!(category("DirReadText", 0), Category::EffectRow);
}

#[test]
fn a_declaration_lists_the_sections_it_still_admits_in_order() {
    let text = "fn double takes {n: I32} endfn\n";
    let document = source(text);
    let closer = offset_of(text, "endfn", 0, 0);
    let structural = record(&document, closer);
    assert_eq!(structural.category(), Category::Declaration);
    assert_eq!(
        structural.permitted_forms(),
        Some(
            &[
                "labelled",
                "returns",
                "given",
                "requires",
                "ensures",
                "visibility",
                "doc",
                "do"
            ][..]
        )
    );
    // The trivia between the sections admits the same.
    let space = offset_of(text, " endfn", 0, 0);
    assert_eq!(
        record(&document, space).permitted_forms(),
        structural.permitted_forms()
    );
    // On the head no section is admitted; inside a section's operand the
    // record computes no forms.
    assert_eq!(record(&document, 0).permitted_forms(), Some(&[][..]));
    let name = offset_of(text, "double", 0, 0);
    assert_eq!(record(&document, name).permitted_forms(), Some(&[][..]));
    let n = offset_of(text, "n:", 0, 0);
    assert_eq!(record(&document, n).permitted_forms(), None);
}

/// `V2-TOOL-query-position-type-body-forms`: a type admits both
/// alternatives of its body whichever it writes, since the switch from one
/// to the other is one plan (Q1): beside its cases `of` and more cases,
/// beside its `of` the `case` list, each where 01's canonical order puts it.
#[test]
fn a_type_admits_both_alternatives_of_its_body() {
    let text = "type Shape\n  case circle {radius: I32}\nendtype\n\ntype Reading of I32\n  visibility @public\nendtype\n";
    let document = source(text);
    let shape = offset_of(text, "endtype", 0, 0);
    assert_eq!(
        record(&document, shape).permitted_forms(),
        Some(
            &[
                "of",
                "case",
                "given",
                "where",
                "visibility",
                "representation",
                "doc"
            ][..]
        )
    );
    let reading = offset_of(text, "endtype", 1, 0);
    assert_eq!(
        record(&document, reading).permitted_forms(),
        Some(&["case", "given", "where", "representation", "doc"][..])
    );
}

#[test]
fn past_the_body_and_in_members_the_forms_follow_the_owner() {
    let text = "interface Show\n  fn show takes {v: Self} returns t: Str endfn\nendinterface\n\nfn f returns r: I32 do return 1i32 endfn\n";
    let document = source(text);
    // An interface member declares no visibility.
    let member = offset_of(text, "endfn", 0, 0);
    assert_eq!(
        record(&document, member).permitted_forms(),
        Some(&["labelled", "given", "requires", "ensures", "doc", "do"][..])
    );
    // Past `do` the place is the body, whose statement forms the record
    // does not compute.
    let closer = offset_of(text, "endfn", 1, 0);
    assert_eq!(record(&document, closer).permitted_forms(), None);
    // At `do` a section may still be written before it.
    let body = offset_of(text, "do return", 0, 0);
    assert_eq!(
        record(&document, body).permitted_forms(),
        Some(
            &[
                "takes",
                "labelled",
                "given",
                "requires",
                "ensures",
                "visibility",
                "doc"
            ][..]
        )
    );
}

#[test]
fn a_tag_section_admits_its_tag_set() {
    let text = "type Id of U64\n  visibility @public\n  doc \"An id.\"\nendtype\n";
    let document = source(text);
    let public = offset_of(text, "@public", 0, 2);
    let structural = record(&document, public);
    assert_eq!(structural.category(), Category::DeclarationAttribute);
    assert_eq!(
        structural.permitted_labels(),
        Some(&["@public", "@private"][..])
    );
    let keyword = offset_of(text, "visibility", 0, 0);
    assert_eq!(
        record(&document, keyword).permitted_labels(),
        Some(&["@public", "@private"][..])
    );
    let doc = offset_of(text, "An id", 0, 0);
    assert_eq!(record(&document, doc).permitted_labels(), Some(&[][..]));
    let name = offset_of(text, "Id", 0, 0);
    assert_eq!(record(&document, name).permitted_labels(), None);
}

#[test]
fn a_data_document_is_data_fields() {
    let text = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"}}\n";
    let document = parse_data(Some("project.vibon"), text.as_bytes());
    let name = offset_of(text, "name", 0, 1);
    let structural = record(&document, name);
    assert_eq!(structural.mode(), DocumentMode::Data);
    assert_eq!(structural.category(), Category::DataField);
    assert_eq!(structural.syntax_kind(), Some("@identifier"));
    assert_eq!(structural.permitted_forms(), None);
    assert_eq!(structural.permitted_labels(), None);
    let value = offset_of(text, "\"t\"", 0, 0);
    assert_eq!(record(&document, value).category(), Category::DataField);
    let space = offset_of(text, " package", 0, 0);
    assert_eq!(record(&document, space).category(), Category::Trivia);
}

#[test]
fn a_type_error_leaves_the_structure_exact() {
    let text = "fn f returns r: I32 do return \"not a number\" endfn\n";
    let document = source(text);
    assert!(!document.has_errors());
    let string = offset_of(text, "\"not", 0, 0);
    assert_eq!(
        summary(&document, string),
        (
            "@string",
            Category::Expression,
            Status::Exact,
            "\"not a number\"".to_owned()
        )
    );
}

/// The standing rule on host recursion: an offset inside 1,024 nested
/// lists answers on a 256 KiB thread.
#[test]
fn a_deeply_nested_position_answers_on_a_small_stack() {
    let depth = 1024;
    let text = format!("{}1u8{}", "[".repeat(depth), "]".repeat(depth));
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            let document = parse_data(None, text.as_bytes());
            let structural = at(&document, depth).expect("a record");
            (
                structural.syntax_kind(),
                structural.span().start(),
                structural.status(),
            )
        })
        .expect("a thread");
    assert_eq!(
        handle.join().expect("no overflow"),
        (Some("@integer"), depth, Status::Exact)
    );
}

/// Every offset of a recovered document answers, with a span that contains
/// it or, for a zero-width node or at the end, starts or ends at it.
#[test]
fn every_offset_answers_with_a_span_at_it() {
    let text = "fn f takes {x: I32 returns r: I32 do\n  match x case 1 return [1, 2\nendfn\n}\n// é\n";
    let document = source(text);
    for offset in 0..=text.len() {
        let result = at(&document, offset);
        if !text.is_char_boundary(offset) {
            assert_eq!(result.err(), Some(PositionError::InsideCharacter));
            continue;
        }
        let span = result.expect("a record").span();
        assert!(
            span.contains(offset)
                || (span.is_empty() && span.start() == offset)
                || (offset == text.len() && span.end() == offset),
            "{offset}: {span:?}"
        );
    }
}
