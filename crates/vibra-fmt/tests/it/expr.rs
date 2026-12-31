//! The layout of module values, expressions, statements, and patterns.

use vibra_fmt::format_document;
use vibra_syntax::{CstNode, SyntaxKind, parse_source};

/// Formats `text`, which must be accepted, and checks that formatting the
/// output again changes nothing.
fn format(text: &str) -> String {
    let document = parse_source(None, text.as_bytes());
    assert!(document.diagnostics().is_empty(), "{text:?} is accepted");
    let output = format_document(&document).expect("a text");
    let again = format_document(&parse_source(None, output.as_bytes()));
    assert_eq!(
        again.as_deref(),
        Some(output.as_str()),
        "idempotent for {text:?}"
    );
    output
}

/// The tokens of a source text in order, without whitespace and comments.
fn tokens(text: &str) -> Vec<String> {
    let document = parse_source(None, text.as_bytes());
    let root: &CstNode = document.root().expect("a tree");
    root.leaves()
        .into_iter()
        .filter(|leaf| {
            !matches!(leaf.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
        })
        .map(|leaf| leaf.text(text).to_owned())
        .collect()
}

#[test]
fn elseif_chain_round_trips() {
    assert_eq!(
        format("let n: I32 = if p do 1i32 elseif q do 2i32 else 3i32 endif"),
        "let n: I32 = if p do 1i32 elseif q do 2i32 else 3i32 endif\n"
    );
}

#[test]
fn a_value_that_fits_is_one_line() {
    for text in [
        "let defaultRetries: U8 = 3u8",
        "let a: I32 = ((choose c) x)",
        "let u: User = (User id = (UserId 1u64) name = \"Ada\")",
        "let n: U64 = (Str.length user.name)",
        "let t: {Str U64} = {\"Ada\" 42u64}",
        "let r: {name: Str id: U64} = {name = \"Ada\" id = 42u64}",
        "let d: (Dict Str Str) = [\"name\" = \"Ada\" \"role\" = \"dev\"]",
        "let e: (Dict Str Str) = [=]",
        "let z: (List I32) = []",
        "let label: Str = if ready do \"go\" else \"wait\" endif",
        "let n: I32 = block return try await (f) endblock",
        "let n: U8 = match v case _ do 0u8 endcase endmatch",
    ] {
        assert_eq!(format(text), format!("{text}\n"));
    }
    // Spacing is canonical whatever was written.
    assert_eq!(
        format("let  a:I32  =\n  (f  x\n y )"),
        "let a: I32 = (f x y)\n"
    );
}

#[test]
fn a_module_value_with_sections_is_one_line_when_it_fits() {
    assert_eq!(
        format("let limit: U8 = 3u8\n  visibility @public\nendlet"),
        "let limit: U8 = 3u8 visibility @public endlet\n"
    );
    // A section after the initializer is rejected, so the document is
    // returned byte for byte.
    let late = "let limit: U8 visibility @public = 3u8 endlet";
    let document = parse_source(None, late.as_bytes());
    assert!(!document.diagnostics().is_empty());
    assert_eq!(format_document(&document).as_deref(), Some(late));
}

#[test]
fn a_multiline_if_keeps_then_on_the_condition_line_and_else_alone() {
    assert_eq!(
        format(
            "let label: Str = if ready do (log \"starting the request now\") \"go\" else (log \"waiting for the request now\") \"wait\" endif"
        ),
        "let label: Str =\n  if ready do\n    (log \"starting the request now\")\n    \"go\"\n  else\n    (log \"waiting for the request now\")\n    \"wait\"\n  endif\n"
    );
}

#[test]
fn a_multiline_match_has_each_case_one_step_in() {
    assert_eq!(
        format(
            "let n: U64 = match value\n  case (Option.some value = text) do\n    (Str.length text) endcase\n  case (Option.none) do\n    0u64 endcase\nendmatch"
        ),
        "let n: U64 =\n  match value\n    case (Option.some value = text) do\n      (Str.length text)\n    endcase\n    case (Option.none) do\n      0u64\n    endcase\n  endmatch\n"
    );
}

#[test]
fn a_nested_let_breaks_every_construct_around_it() {
    assert_eq!(
        format("let n: I32 = block let a = 1i32 (I32.add a a) endblock"),
        "let n: I32 =\n  block\n    let a = 1i32\n    (I32.add a a)\n  endblock\n"
    );
}

#[test]
fn a_let_keeps_else_at_the_end_of_the_initializer_line() {
    assert_eq!(
        format(
            "let n: I32 = block\n  let (Option.some value = head) = (items 0u64) otherwise\n    return 0i32\n  endlet\n  head\nendblock"
        ),
        "let n: I32 =\n  block\n    let (Option.some value = head) = (items 0u64) otherwise return 0i32 endlet\n    head\n  endblock\n"
    );
    assert_eq!(
        format(
            "let n: I32 = block let (Option.some value = head) = (lookupTheValueWithAVeryLongName items 0u64 otherArgument) otherwise return 0i32 endlet head endblock"
        ),
        "let n: I32 =\n  block\n    let (Option.some value = head) =\n      (lookupTheValueWithAVeryLongName items 0u64 otherArgument) otherwise\n      return 0i32\n    endlet\n    head\n  endblock\n"
    );
}

#[test]
fn overflowing_arguments_are_one_per_line() {
    let call = "(Report.build customerName = \"Ada Lovelace\" accountNumber = 12345678u64 region = \"emea\" active = enabled)";
    assert_eq!(call.len(), 105);
    assert_eq!(
        format(&format!("let r: Report = {call}")),
        "let r: Report =\n  (\n    Report.build\n    customerName = \"Ada Lovelace\"\n    accountNumber = 12345678u64\n    region = \"emea\"\n    active = enabled\n  )\n"
    );
    let entries = (0..12)
        .map(|index| format!("\"entry{index}\""))
        .collect::<Vec<_>>()
        .join(" ");
    let expected = (0..12)
        .map(|index| format!("    \"entry{index}\"\n"))
        .collect::<String>();
    assert_eq!(
        format(&format!("let l: (List Str) = [{entries}]")),
        format!("let l: (List Str) =\n  [\n{expected}  ]\n")
    );
}

#[test]
fn comments_between_statements_are_kept() {
    assert_eq!(
        format(
            "let n: I32 = if c do // why\n  a\n  // between\n  b // end\nelse\n  // only\n  d\nendif"
        ),
        "let n: I32 =\n  if c do // why\n    a\n    // between\n    b // end\n  else\n    // only\n    d\n  endif\n"
    );
    assert_eq!(
        format(
            "let n: I32 = match v\n  // first arm\n  case _ do // any\n    a\n  // tail\nendcase endmatch"
        ),
        "let n: I32 =\n  match v\n    // first arm\n    case _ do // any\n      a\n      // tail\n    endcase\n  endmatch\n"
    );
}

/// The layouts of a comment in every kind of group: a comment on a token's
/// line at the end of that line, any other on its own line before what
/// follows it, one step in before a closing token; a group that holds a
/// comment is multi-line, and a comment after a group's last token does not
/// break that group.
#[test]
fn a_comment_inside_any_group_is_laid_out() {
    for (text, expected) in [
        (
            "let a: I32 = (f x // c\n y)",
            "let a: I32 =\n  (\n    f\n    x // c\n    y\n  )\n",
        ),
        (
            "let a: I32 = (f\n  // first\n  x\n  y\n  // last\n)",
            "let a: I32 =\n  (\n    f\n    // first\n    x\n    y\n    // last\n  )\n",
        ),
        (
            "let a: I32 = (f // args\n x)",
            "let a: I32 =\n  (\n    f // args\n    x\n  )\n",
        ),
        // The spaces written before a comment at the end of a line are kept,
        // and a comment written against its token gets one.
        (
            "let r: R = {a = 1u8     // one\n b = 2u8}",
            "let r: R =\n  {\n    a = 1u8     // one\n    b = 2u8\n  }\n",
        ),
        (
            "let a: I32 = (f x// c\n y)",
            "let a: I32 =\n  (\n    f\n    x // c\n    y\n  )\n",
        ),
        // A comment before `endmatch` is in the last arm's body.
        (
            "let n: U8 = match v case _ do a\n// nothing more\nendcase endmatch",
            "let n: U8 =\n  match v\n    case _ do\n      a\n      // nothing more\n    endcase\n  endmatch\n",
        ),
        (
            "let a: I32 = (f x = // c\n y)",
            "let a: I32 =\n  (\n    f\n    x = // c\n    y\n  )\n",
        ),
        (
            "let r: R = {a = 1u8 // one\n b = 2u8}",
            "let r: R =\n  {\n    a = 1u8 // one\n    b = 2u8\n  }\n",
        ),
        (
            "let l: (List U8) = [1u8\n // two\n 2u8]",
            "let l: (List U8) =\n  [\n    1u8\n    // two\n    2u8\n  ]\n",
        ),
        (
            "let d: (Dict Str U8) = [\"a\" = // v\n 1u8]",
            "let d: (Dict Str U8) =\n  [\n    \"a\" = // v\n    1u8\n  ]\n",
        ),
        (
            "let n: I32 = block return // why\n x endblock",
            "let n: I32 =\n  block\n    return // why\n    x\n  endblock\n",
        ),
        (
            "let n: I32 = if // test\n c do a else b endif",
            "let n: I32 =\n  if // test\n  c do\n    a\n  else\n    b\n  endif\n",
        ),
        (
            "let n: U8 = user // c\n .name",
            "let n: U8 =\n  user // c\n  .name\n",
        ),
        (
            "let n: U8 = match v case (Pair a // first\n b) do a endcase endmatch",
            "let n: U8 =\n  match v\n    case (\n      Pair\n      a // first\n      b\n    ) do\n      a\n    endcase\n  endmatch\n",
        ),
        (
            "let f: F = lambda // anon\n {} r: I32 do return x endlambda",
            "let f: F =\n  lambda // anon\n    {} r: I32\n    do\n      return x\n  endlambda\n",
        ),
        ("let n: I32 = 1i32 // one", "let n: I32 = 1i32 // one\n"),
        (
            "let a: I32 = (f x) // after",
            "let a: I32 = (f x) // after\n",
        ),
        (
            "let limit: U8 = 3u8 // three\n  visibility @public // public\nendlet",
            "let limit: U8 = 3u8 // three\n  visibility @public // public\nendlet\n",
        ),
    ] {
        assert_eq!(format(text), expected, "{text:?}");
    }
}

/// The only document returned unchanged is one with a diagnostic: a valid
/// document goes through the layout, even when it holds comments the old
/// layout could not place.
#[test]
fn only_a_document_with_a_diagnostic_is_returned_unchanged() {
    for text in [
        "let a: I32 = (f x // c\n y)",
        "let a: I32 = (f x // c\n  y\n)\n",
        "type A = {x: U8 // c\n  y: U8}",
        "fn f\n  {} r: // c\n  I32\n  do\n    return 1i32\nendfn",
    ] {
        let output = format(text);
        assert_ne!(output, text, "{text:?} is laid out");
        // A valid document already in its canonical layout comes back equal,
        // because it went through the layout.
        assert_eq!(format(&output), output);
    }
    let late = "let a: I32 visibility @public = 1i32 // c\nendlet";
    let document = parse_source(None, late.as_bytes());
    assert!(!document.diagnostics().is_empty());
    assert_eq!(format_document(&document).as_deref(), Some(late));
}

#[test]
fn the_formatter_never_reorders_arguments_fields_entries_or_statements() {
    for text in [
        "let u: User = (User id = (UserId 1u64) name = \"Ada\" role2 = x)",
        "let r: R = {zeta = 1u8 alpha = 2u8 mid = {b a}}",
        "let d: (Dict Str Str) = [\"z\" = \"1\" \"a\" = \"2\"]",
        "let n: I32 = block\n  let b = (second)\n  let a = (first)\n  (f b a)\nendblock",
        "let n: U8 = match v case (Pair b a) do a endcase case {y x} do x endcase case [q p] do p endcase endmatch",
        &format!(
            "let r: Report = (Report.build {})",
            (0..30)
                .map(|index| format!("a{index} = v{index}"))
                .collect::<Vec<_>>()
                .join(" ")
        ),
    ] {
        let output = format(text);
        assert_eq!(tokens(&output), tokens(text), "{text}");
    }
}

#[test]
fn nested_anonymous_callables_and_types_are_formatted_on_a_small_stack() {
    const DEPTH: usize = 400;
    let callables = format!(
        "let f: F = {}x{}",
        "lambda {} r: I32 do return ".repeat(DEPTH),
        " endlambda".repeat(DEPTH)
    );
    let types = format!(
        "let f: {}I32{} = x",
        "(List ".repeat(DEPTH),
        ")".repeat(DEPTH)
    );
    let guards = format!(
        "let f: F = {}x{}",
        "lambda {} r: I32 requires ".repeat(DEPTH),
        " do return x endlambda".repeat(DEPTH)
    );
    // The reader reads these on this stack too; the formatter must not
    // recurse through a callable, its sections, or its body.
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(move || {
            for text in [callables, types, guards] {
                let output = format(&text);
                assert_eq!(tokens(&output), tokens(&text));
            }
        })
        .expect("a thread")
        .join()
        .expect("no stack overflow");
}

#[test]
fn deep_nesting_is_formatted_without_recursion() {
    const DEPTH: usize = 2_000;
    for (open, close) in [
        ("(f ", ")"),
        ("{", "}"),
        ("[", "]"),
        ("block ", " endblock"),
        ("if c do ", " endif"),
        ("match v case _ do ", " endcase endmatch"),
    ] {
        let text = format!(
            "let a: I32 = {}x{}",
            open.repeat(DEPTH),
            close.repeat(DEPTH)
        );
        let output = format(&text);
        assert_eq!(tokens(&output), tokens(&text), "{open}");
    }
}
