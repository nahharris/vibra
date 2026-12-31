//! The canonical layout of `type`, `interface`, `impl`, and type
//! expressions.

use vibra_fmt::format_document;
use vibra_syntax::{parse_source, parse_source_with, source::SourceOptions};

/// Formats `text`, which has no diagnostic, and checks that formatting the
/// output again changes nothing.
fn format(text: &str) -> String {
    let document = parse_source(None, text.as_bytes());
    assert!(document.diagnostics().is_empty(), "{text:?}");
    let output = format_document(&document).expect("a text");
    let again = format_document(&parse_source(None, output.as_bytes()));
    assert_eq!(
        again.as_deref(),
        Some(output.as_str()),
        "idempotent for {text:?}"
    );
    output
}

#[test]
fn a_type_that_fits_is_one_line() {
    assert_eq!(format("type   Celsius\n  =   F64"), "type Celsius = F64\n");
}

#[test]
fn short_enums_preserve_case_order() {
    assert_eq!(
        format("type Color=enum{red:{} green:{}}"),
        "type Color = enum {red: {} green: {}}\n"
    );
    assert_eq!(
        format("type Unit = enum {only:{}}"),
        "type Unit = enum {only: {}}\n"
    );
}

#[test]
fn a_type_with_a_clause_keeps_its_assignment() {
    for head in [
        "type User = {name: Str id: UserId}",
        "type Lookup = enum {found: {value: U8} missing: {}}",
        "type A = U8",
    ] {
        assert_eq!(
            format(&format!("{head} visibility @public endtype")),
            format!("{head}\n  visibility @public\nendtype\n")
        );
    }
}

#[test]
fn sections_take_the_canonical_order_and_cases_keep_theirs() {
    assert_eq!(
        format("type A = {x: T} visibility @public where T: Any generic {T} endtype"),
        "type A = {x: T}\n  generic {T}\n  where T: Any\n  visibility @public\nendtype\n"
    );
    assert_eq!(
        format(
            "type V = enum {b: {} a: {} c: {}} doc \"\"\"v\"\"\" visibility @public endtype"
        ),
        "type V = enum {b: {} a: {} c: {}}\n  visibility @public\n  doc \"\"\"v\"\"\"\nendtype\n"
    );
}

#[test]
fn empty_generic_is_invalid() {
    for text in [
        "type A = U8 generic {} endtype",
        "interface I generic {} endinterface",
    ] {
        assert!(parse_source(None, text.as_bytes()).has_errors());
    }
}

#[test]
fn type_expressions_are_spaced_canonically() {
    assert_eq!(
        format("type Box = {a :T   b: U} generic { T  U } endtype"),
        "type Box = {a: T b: U}\n  generic {T U}\nendtype\n"
    );
    assert_eq!(
        format("type T = (TryFrom Str  Error  =ParseError )"),
        "type T = (TryFrom Str Error = ParseError)\n"
    );
    assert_eq!(
        format("type H = (Fn {I32   verbose: Bool}   Bool )"),
        "type H = (Fn {I32 verbose: Bool} Bool)\n"
    );
    assert_eq!(
        format("type J = (Proc {Str} Void { DirWrite  io.Stdout })"),
        "type J = (Proc {Str} Void {DirWrite io.Stdout})\n"
    );
    assert_eq!(format("type U = { }"), "type U = {}\n");
}

#[test]
fn a_type_that_does_not_fit_has_one_part_per_line() {
    assert_eq!(
        format(
            "type Config = {name: Str path: Str retries: U32 timeout: U64 verbose: Bool owner: UserId}"
        ),
        "type Config = {\n  name: Str\n  path: Str\n  retries: U32\n  timeout: U64\n  verbose: Bool\n  owner: UserId\n}\n"
    );
    assert_eq!(
        format(
            "type Wide = {alpha: Str beta: Str gamma: Str delta: Str epsilon: Str zeta: Str eta: Str theta: Str}"
        ),
        "type Wide = {\n  alpha: Str\n  beta: Str\n  gamma: Str\n  delta: Str\n  epsilon: Str\n  zeta: Str\n  eta: Str\n  theta: Str\n}\n"
    );
}

#[test]
fn impl_blocks_and_associated_types_are_members() {
    assert_eq!(
        format(
            "type Once = (Option U8)\n  do impl Iter\n    do type Item = U8\n  endimpl\nendtype"
        ),
        "type Once = (Option U8)\n  do\n    impl Iter\n      do\n        type Item = U8\n    endimpl\nendtype\n"
    );
    assert_eq!(
        format("interface Iter\n  do type Item\nendinterface"),
        "interface Iter\n  do\n    type Item\nendinterface\n"
    );
    assert_eq!(
        format("type A = U8 visibility @public do impl P endtype"),
        "type A = U8\n  visibility @public\n  do\n    impl P\nendtype\n"
    );
}

#[test]
fn a_comment_breaks_the_type_and_stays_with_its_part() {
    assert_eq!(format("type A // head\n   = U8"), "type A // head\n= U8\n");
    assert_eq!(
        format("type V = enum {a: {} // first\n  // then\n  b: {}}"),
        "type V = enum {\n  a: {} // first\n  // then\n  b: {}\n}\n"
    );
    assert_eq!(
        format(
            "type A = U8 // the body\n  // the visibility\n  visibility @public\nendtype"
        ),
        "type A = U8 // the body\n  // the visibility\n  visibility @public\nendtype\n"
    );
}

#[test]
fn a_comment_inside_a_type_expression_breaks_its_bracket_form() {
    // The form holds a comment, so it is multi-line, and so is the `of`
    // that carries it.
    assert_eq!(
        format("type A = {x: U8 // c\n  y: U8}"),
        "type A = {\n  x: U8 // c\n  y: U8\n}\n"
    );
    assert_eq!(
        format("type A = {\n  // first\n  x: U8\n  // last\n}"),
        "type A = {\n  // first\n  x: U8\n  // last\n}\n"
    );
    assert_eq!(
        format("type A = (List // element\n U8)"),
        "type A = (\n  List // element\n  U8\n)\n"
    );
}

#[test]
fn a_standard_library_type_is_formatted_too() {
    let text =
        "type I32 = (Intrinsic @i32 )\n  role @ordered visibility @public\nendtype";
    let document = parse_source_with(
        None,
        text.as_bytes(),
        SourceOptions {
            standard_library: true,
        },
    );
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        format_document(&document).as_deref(),
        Some(
            "type I32 = (Intrinsic @i32)\n  role @ordered\n  visibility @public\nendtype\n"
        )
    );
}

#[test]
fn a_type_with_a_fault_is_returned_byte_for_byte() {
    for input in [
        "type  A endtype",
        "type A = (U8) ",
        "type  A of {x: endtype",
        "interface I type Item = U8 endtype  endinterface",
    ] {
        assert_eq!(
            format_document(&parse_source(None, input.as_bytes())).as_deref(),
            Some(input)
        );
    }
}

#[test]
fn deep_type_nesting_is_laid_out_without_recursion() {
    const DEPTH: usize = 2000;
    let text = format!("type A = {}U8{}", "(List ".repeat(DEPTH), ")".repeat(DEPTH));
    let output = format_document(&parse_source(None, text.as_bytes())).unwrap();
    assert!(output.starts_with("type A = (\n  List\n  (\n"));
    assert!(output.ends_with("\n)\n"));
}
