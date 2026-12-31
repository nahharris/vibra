//! The type grammar: type expressions, `type`, `interface`, `impl`, their
//! sections, and recovery.

use vibra_diagnostics::DiagnosticCode::{
    self, NameReservedDeclaration, NameReservedLabel, SyntaxDuplicateSection,
    SyntaxInvalidForm, SyntaxInvalidSection, SyntaxUnmatchedDelimiter,
};
use vibra_syntax::source::keyword::{
    ADMISSIBLE_SECTIONS, SECTIONS, TAG_SETS, TYPE_HEADS,
};
use vibra_syntax::source::{
    Declaration, ExprForm, Inputs, InterfaceDecl, Primary, Row, SourceOptions,
    TypeBody, TypeDecl, TypeExpr, TypeForm,
};
use vibra_syntax::{
    Document, SyntaxKind, module, parse_source, parse_source_with, tree_document,
};

use crate::support::{Random, codes};

fn source(text: &str) -> Document {
    parse_source(None, text.as_bytes())
}

fn library(text: &str) -> Document {
    parse_source_with(
        None,
        text.as_bytes(),
        SourceOptions {
            standard_library: true,
        },
    )
}

fn diagnostics(text: &str) -> Vec<(DiagnosticCode, usize, usize)> {
    codes(source(text).diagnostics())
}

/// The type declarations of a document.
fn types(document: &Document) -> Vec<TypeDecl<'_>> {
    module(document)
        .unwrap()
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Type(view) => Some(view),
            _ => None,
        })
        .collect()
}

fn interfaces(document: &Document) -> Vec<InterfaceDecl<'_>> {
    module(document)
        .unwrap()
        .declarations()
        .into_iter()
        .filter_map(|declaration| match declaration {
            Declaration::Interface(view) => Some(view),
            _ => None,
        })
        .collect()
}

fn show_inputs(inputs: Inputs<'_>) -> String {
    let mut parts: Vec<String> = inputs.positional().into_iter().map(show).collect();
    parts.extend(
        inputs
            .labelled()
            .into_iter()
            .map(|(label, entry)| format!("{}: {}", label.text(), show(entry))),
    );
    format!("{{{}}}", parts.join(" "))
}

fn show_row(row: Option<Row<'_>>) -> String {
    row.map_or_else(String::new, |row| {
        let paths: Vec<String> = row.paths().iter().map(|path| path.dotted()).collect();
        format!(" {{{}}}", paths.join(" "))
    })
}

/// A type expression written back from its views, one canonical spelling.
fn show(expr: TypeExpr<'_>) -> String {
    match expr.form().expect("a shaped type") {
        TypeForm::Path {
            path,
            positional,
            labelled,
        } => {
            if positional.is_empty() && labelled.is_empty() && expr.applied().is_none()
            {
                return path.dotted();
            }
            let mut parts: Vec<String> = positional.into_iter().map(show).collect();
            parts.extend(
                labelled
                    .into_iter()
                    .map(|(label, entry)| format!("{}: {}", label.text(), show(entry))),
            );
            format!("{}({})", path.dotted(), parts.join(" "))
        }
        TypeForm::Atom(atom) => atom.text().to_owned(),
        TypeForm::Tuple(components) => format!(
            "{{{}}}",
            components
                .into_iter()
                .map(show)
                .collect::<Vec<_>>()
                .join(" ")
        ),
        TypeForm::Enum(cases) => format!(
            "enum {{{}}}",
            cases
                .into_iter()
                .map(|(name, ty)| format!("{}: {}", name.text(), show(ty)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        TypeForm::Record(fields) => format!(
            "{{{}}}",
            fields
                .into_iter()
                .map(|(name, entry)| format!("{}: {}", name.text(), show(entry)))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        TypeForm::Fn { inputs, result } => {
            format!("Fn({} {})", show_inputs(inputs), show(result))
        }
        TypeForm::Proc {
            inputs,
            result,
            row,
        } => format!(
            "Proc({} {}{})",
            show_inputs(inputs),
            show(result),
            show_row(row)
        ),
        TypeForm::Intent { result, row } => {
            format!("Intent({}{})", show(result), show_row(row))
        }
    }
}

fn body(view: TypeDecl<'_>) -> String {
    match view.body().expect("a body") {
        TypeBody::Of(expr) => show(expr),
        TypeBody::Intrinsic(atom) => format!("Intrinsic({})", atom.text()),
        TypeBody::Cases(cases) => cases
            .iter()
            .map(|case| {
                let name = case.name().unwrap().text().to_owned();
                match case.fields() {
                    Some(fields) => format!(
                        "case {name} {{{}}}",
                        fields
                            .into_iter()
                            .map(|(field, entry)| format!(
                                "{}: {}",
                                field.text(),
                                show(entry)
                            ))
                            .collect::<Vec<_>>()
                            .join(" ")
                    ),
                    None => format!("case {name}"),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// The one type declaration of `text`, which has no diagnostic, written back.
fn accepted(text: &str) -> String {
    let document = source(text);
    assert!(
        document.diagnostics().is_empty(),
        "{text:?}: {:?}",
        codes(document.diagnostics())
    );
    let declarations = types(&document);
    assert_eq!(declarations.len(), 1, "{text:?}");
    body(declarations[0])
}

#[test]
fn type_wrapper() {
    let document = source("type Celsius = F64");
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    assert_eq!(view.name().unwrap().text(), "Celsius");
    assert!(view.params().is_empty());
    assert_eq!(body(view), "F64");
    assert!(matches!(
        view.body(),
        Some(TypeBody::Of(expr)) if expr.head().kind() == SyntaxKind::Path
    ));
}

#[test]
fn type_record() {
    let text = "type User = {name: Str id: UserId}\n  visibility @public\nendtype";
    assert_eq!(accepted(text), "{name: Str id: UserId}");
    let document = source(text);
    let view = types(&document)[0];
    assert_eq!(view.visibility().unwrap().tag().unwrap().text(), "@public");
    assert!(matches!(
        view.body(),
        Some(TypeBody::Of(expr)) if expr.head().kind() == SyntaxKind::RecordType
    ));
}

#[test]
fn type_tuple() {
    let document = source("type Pair = {I32 Str}");
    assert!(document.diagnostics().is_empty());
    let Some(TypeBody::Of(expr)) = types(&document)[0].body() else {
        panic!("a type body");
    };
    let Some(TypeForm::Tuple(components)) = expr.form() else {
        panic!("a tuple type");
    };
    assert_eq!(components.len(), 2);
    assert_eq!(show(components[0]), "I32");
    assert_eq!(show(components[1]), "Str");
    // The empty tuple type is a tuple with no component.
    assert_eq!(accepted("type Unit = {}"), "{}");
}

#[test]
fn type_variant() {
    let text = "type Lookup\n  = enum {found: {value: T}\n  missing: {}} generic {T}\n  visibility @public\nendtype";
    assert_eq!(accepted(text), "case found {value: T} case missing");
    let document = source(text);
    let view = types(&document)[0];
    let params: Vec<&str> = view.params().iter().map(|param| param.text()).collect();
    assert_eq!(params, ["T"]);
    // Cases keep their written order, wherever the sections are written.
    assert_eq!(
        accepted("type V = enum {b: {} a: {} c: {}} visibility @public endtype"),
        "case b case a case c"
    );
}

#[test]
fn type_generic_given() {
    let document =
        source("type Box\n  = {item: T} generic {T}\n  where T: Printable\nendtype");
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    let entries = view.given().unwrap().entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].0.text(), "T");
    assert_eq!(show(entries[0].1), "Printable");
}

#[test]
fn given_bound_forms() {
    let document = source(
        "type Sorted\n  = {items: I} generic {T I}\n  where T: Ordered where I: (Iter Item = T)\nendtype",
    );
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    let entries = view.given().unwrap().entries();
    let shown: Vec<(&str, String)> = entries
        .iter()
        .map(|(name, bound)| (name.text(), show(*bound)))
        .collect();
    assert_eq!(
        shown,
        [
            ("T", "Ordered".to_owned()),
            ("I", "Iter(Item: T)".to_owned())
        ]
    );
    let Some(TypeForm::Path {
        positional,
        labelled,
        ..
    }) = entries[1].1.form()
    else {
        panic!("an applied path");
    };
    assert!(positional.is_empty());
    assert_eq!(labelled.len(), 1);
}

#[test]
fn type_reserved_name() {
    let document = source("type await = U8");
    assert_eq!(
        codes(document.diagnostics()),
        [(NameReservedDeclaration, 5, 10)]
    );
    let view = types(&document)[0];
    let name = view.name().unwrap();
    assert_eq!(name.text(), "await");
    assert!(name.is_reserved());
    assert_eq!(body(view), "U8");
    // A reserved word as a type parameter, and a reserved type head declared.
    assert_eq!(
        diagnostics("type A = U8 generic {await} endtype"),
        [(NameReservedDeclaration, 21, 26)]
    );
    assert_eq!(
        diagnostics("type Fn = U8"),
        [(NameReservedDeclaration, 5, 7)]
    );
    assert_eq!(
        diagnostics("interface Intent"),
        [(NameReservedDeclaration, 10, 16)]
    );
    assert_eq!(
        diagnostics("type A = enum {else: {} Proc: {}}"),
        [
            (NameReservedDeclaration, 15, 19),
            (NameReservedDeclaration, 24, 28)
        ]
    );
}

#[test]
fn type_reserved_field() {
    assert_eq!(
        diagnostics("type A = {void: U8}"),
        [(NameReservedLabel, 10, 14)]
    );
    let document = source("type A = {void: U8}");
    assert_eq!(body(types(&document)[0]), "{void: U8}");
    // A case field and a type-application label are label positions too.
    assert_eq!(
        diagnostics("type A = enum {x: {else: U8}}"),
        [(NameReservedLabel, 19, 23)]
    );
    assert_eq!(
        diagnostics("type A = (Iter else = U8)"),
        [(NameReservedLabel, 15, 19)]
    );
}

#[test]
fn type_head_application() {
    let document = source("type H = (Fn {I32} Bool)");
    assert!(document.diagnostics().is_empty());
    let Some(TypeBody::Of(expr)) = types(&document)[0].body() else {
        panic!("a type body");
    };
    assert_eq!(expr.head().kind(), SyntaxKind::Identifier);
    assert!(matches!(expr.form(), Some(TypeForm::Fn { .. })));
    assert_eq!(show(expr), "Fn({I32} Bool)");
    // A reserved head never becomes a path, even where a path would parse.
    assert!(
        !tree_document(&document)
            .unwrap()
            .contains("@path children: [{kind: @identifier text: \"Fn\"}")
    );
}

#[test]
fn type_section_order() {
    let document = source("type A = {x: T} where T: Any visibility @public endtype");
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    assert_eq!(body(view), "{x: T}");
    assert_eq!(view.given().unwrap().entries().len(), 1);
}

#[test]
fn type_callable_types() {
    let text = "type Handler = (Fn {I32 verbose: Bool} Bool)\n\n\
                type Job = (Proc {Str} Void {DirWrite})\n\n\
                type Plan = (Intent Void {DirWrite})";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let shown: Vec<String> = types(&document).into_iter().map(body).collect();
    assert_eq!(
        shown,
        [
            "Fn({I32 verbose: Bool} Bool)",
            "Proc({Str} Void {DirWrite})",
            "Intent(Void {DirWrite})"
        ]
    );
    // The row is the last operand: without it, `{DirWrite}` is the result.
    assert_eq!(
        accepted("type P = (Proc {Str} {DirWrite})"),
        "Proc({Str} {DirWrite})"
    );
    let document = source("type P = (Proc {Str} {DirWrite})");
    let Some(TypeBody::Of(expr)) = types(&document)[0].body() else {
        panic!("a type body");
    };
    let Some(TypeForm::Proc { result, row, .. }) = expr.form() else {
        panic!("a procedure type");
    };
    assert!(row.is_none());
    assert!(matches!(result.form(), Some(TypeForm::Tuple(_))));
    assert_eq!(accepted("type P = (Intent Void)"), "Intent(Void)");
}

#[test]
fn type_assoc_label() {
    assert_eq!(accepted("type Items = (Iter Item = U8)"), "Iter(Item: U8)");
    assert_eq!(
        accepted("type T = (TryFrom Str Error = ParseError)"),
        "TryFrom(Str Error: ParseError)"
    );
    assert_eq!(accepted("type A = io.Stdout"), "io.Stdout");
    assert_eq!(accepted("type A = @red"), "@red");
    assert_eq!(
        accepted("type A = (List (Option {K V}))"),
        "List(Option({K V}))"
    );
}

#[test]
fn type_missing_body() {
    assert_eq!(diagnostics("type A"), [(SyntaxInvalidForm, 0, 6)]);
    assert_eq!(diagnostics("type A ="), [(SyntaxUnmatchedDelimiter, 0, 4)]);
    assert!(!diagnostics("type A = U8 visibility @public").is_empty());
}

#[test]
fn type_cannot_have_two_bodies() {
    for text in ["type A = U8 = enum {x: {}}", "type A = enum {x: {}} = U8"] {
        assert!(diagnostics(text).iter().any(|d| d.0 == SyntaxInvalidForm));
    }
}

#[test]
fn type_paren_type() {
    assert_eq!(diagnostics("type A = (U8)"), [(SyntaxInvalidForm, 9, 13)]);
    let document = source("type A = (U8)");
    let tree = tree_document(&document).unwrap();
    assert!(
        tree.contains("{kind = @error children = [{kind = @punctuation text = \"(\"}")
    );
}

#[test]
fn applied_types_require_a_head_and_use_equals_for_choices() {
    for written in [
        "List(U8)",
        "(List)",
        "(Iter Item: U8)",
        "(Iter Item = U8 Str)",
        "()",
    ] {
        let text = format!("type A = {written}");
        assert!(
            diagnostics(&text).iter().any(|d| d.0 == SyntaxInvalidForm),
            "{written}"
        );
    }
    let document = source("type A = (Iter Item = (List U8))");
    assert!(document.diagnostics().is_empty());
    let Some(TypeBody::Of(expr)) = types(&document)[0].body() else {
        panic!("type body")
    };
    let Some(TypeForm::Path { labelled, .. }) = expr.form() else {
        panic!("applied path")
    };
    assert_eq!(labelled[0].0.text(), "Item");
    assert_eq!(
        labelled[0].1.span(),
        vibra_diagnostics::ByteSpan::new(22, 31)
    );
}

#[test]
fn positional_and_labelled_order() {
    // A labelled type argument or input comes after the positional ones.
    assert_eq!(
        diagnostics("type A = (Iter Item = U8 T)"),
        [(SyntaxInvalidForm, 9, 27)]
    );
    assert_eq!(
        diagnostics("type A = (Fn {v: Bool I32} Bool)"),
        [(SyntaxInvalidForm, 13, 26)]
    );
    // A tuple payload is a single positional slot.
    assert!(diagnostics("type A = enum {x: {U8 U8}}").is_empty());
    // A given entry names its parameter.
    assert_eq!(
        diagnostics("type A = U8 where Any endtype"),
        [(SyntaxInvalidForm, 12, 21)]
    );
}

#[test]
fn malformed_type_expressions() {
    for (text, start, end) in [
        // A reserved type head is applied to its own operands.
        ("type A = Fn", 9, 11),
        ("type A = (Fn {I32})", 9, 19),
        ("type A = (Proc I32 Bool)", 9, 24),
        ("type A = (Intent {} Void {X})", 9, 29),
        // `Intrinsic` is a type body only.
        ("type A = (List (Intrinsic @x))", 15, 29),
        // A row is a brace of paths.
        ("type A = (Proc {} Void {(Io X)})", 23, 31),
        // Not types.
        ("type A = [U8]", 9, 13),
        ("type A = 1u8", 9, 12),
        ("type A = io. endtype", 9, 12),
        ("type A = {x:}", 10, 12),
    ] {
        assert_eq!(
            diagnostics(text),
            [(SyntaxInvalidForm, start, end)],
            "{text}"
        );
    }
}

#[test]
fn type_invalid_section() {
    assert_eq!(
        diagnostics("type A = U8 performs {X} endtype"),
        [(SyntaxInvalidSection, 12, 24)]
    );
    assert_eq!(
        diagnostics("interface I performs {X} endinterface"),
        [(SyntaxInvalidSection, 12, 24)]
    );
    assert_eq!(
        diagnostics("interface I representation @public endinterface"),
        [(SyntaxInvalidSection, 12, 34)]
    );
    // A repeated section is reported once, as a duplicate.
    assert_eq!(
        diagnostics("type A = U8 doc \"\"\"a\"\"\" doc \"\"\"b\"\"\" endtype"),
        [(SyntaxDuplicateSection, 24, 27)]
    );
}

#[test]
fn type_role_outside_stdlib() {
    assert_eq!(
        diagnostics("type A = U8 role @bool endtype"),
        [(SyntaxInvalidSection, 12, 22)]
    );
    let document = library("type A = U8 role @bool endtype");
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        types(&document)[0].role().unwrap().tag().unwrap().text(),
        "@bool"
    );
    // In the standard library the role is one of the closed set.
    assert_eq!(
        codes(library("type A = U8 role @boolean endtype").diagnostics()),
        [(SyntaxInvalidForm, 12, 25)]
    );
    let document = library("interface Iter role @iter do type Item endinterface");
    assert!(document.diagnostics().is_empty());
}

#[test]
fn type_intrinsic_outside_stdlib() {
    assert_eq!(
        diagnostics("type A = (Intrinsic @i32)"),
        [(SyntaxInvalidSection, 9, 25)]
    );
    let document = library("type I32 = (Intrinsic @i32) visibility @public endtype");
    assert!(document.diagnostics().is_empty());
    assert_eq!(body(types(&document)[0]), "Intrinsic(@i32)");
    assert_eq!(
        codes(library("type A = (Intrinsic I32)").diagnostics()),
        [(SyntaxInvalidForm, 9, 24)]
    );
}

#[test]
fn type_bad_tag() {
    assert_eq!(
        diagnostics("type A = U8 visibility @friends endtype"),
        [(SyntaxInvalidForm, 12, 31)]
    );
    assert_eq!(
        diagnostics("type A = U8 representation public endtype"),
        [(SyntaxInvalidForm, 12, 33)]
    );
    let document =
        source("type A = U8 representation @private visibility @public endtype");
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    assert_eq!(
        view.representation().unwrap().tag().unwrap().text(),
        "@private"
    );
    assert_eq!(view.visibility().unwrap().keyword(), "visibility");
}

#[test]
fn type_doc_and_where() {
    let document = source("type A = U8\n  doc \"\"\"An A.\"\"\"\nendtype");
    assert!(document.diagnostics().is_empty());
    assert_eq!(
        types(&document)[0].doc().unwrap().doc_string(),
        Some("\"\"\"An A.\"\"\"")
    );
    assert_eq!(
        diagnostics("type A = U8 doc \"text\" endtype"),
        [(SyntaxInvalidForm, 12, 22)]
    );
    // The operand of `where` runs to the next section and holds the
    // expression constructs written in it: a predicate expression and an
    // `else` expression, here an anonymous `fn`.
    let text = "type Percent = U8\n  invariant lambda {value: U8} valid: Bool do\n    return (Ordered.lessOrEqual value 100u8)\n  endlambda else zero endinvariant\n  visibility @public\nendtype";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    let invariant = view.invariant().unwrap();
    let ExprForm::Postfix(predicate) = invariant.predicate().unwrap().form() else {
        panic!("the predicate is a postfix form");
    };
    let Some(Primary::Callable(callable)) = predicate.primary() else {
        panic!("the predicate is the anonymous `fn`");
    };
    assert_eq!(callable.keyword(), "lambda");
    assert!(callable.is_anonymous());
    assert_eq!(callable.result().unwrap().0.text(), "valid");
    let ExprForm::Postfix(consequence) = invariant.consequence().unwrap().form() else {
        panic!("the consequence is a postfix form");
    };
    assert_eq!(consequence.dotted().as_deref(), Some("zero"));
    assert!(view.visibility().is_some());
    assert_eq!(
        diagnostics("type A = U8 invariant ready else endinvariant endtype"),
        [(SyntaxInvalidForm, 12, 45)]
    );
    assert_eq!(
        diagnostics("type A = U8 invariant visibility @public endtype"),
        [(SyntaxInvalidForm, 12, 40)]
    );
}

#[test]
fn interface_basic() {
    let text = "interface Printable\n  visibility @public\n  do fn render\n    {value: Self} text: Str\nendinterface";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = interfaces(&document)[0];
    assert_eq!(view.name().unwrap().text(), "Printable");
    let members = view.members();
    assert_eq!(members.len(), 1);
    assert_eq!(members[0].name().unwrap().text(), "render");
    // An abstract member has no body.
    assert!(members[0].body().is_none());
    assert_eq!(view.visibility().unwrap().tag().unwrap().text(), "@public");
    // An interface with no items is complete.
    assert!(diagnostics("interface I").is_empty());
}

#[test]
fn interface_assoc() {
    let document = source("interface Iter\n  do type Item\nendinterface");
    assert!(document.diagnostics().is_empty());
    let view = interfaces(&document)[0];
    let names: Vec<&str> = view
        .assoc_types()
        .iter()
        .map(|assoc| assoc.name().unwrap().text())
        .collect();
    assert_eq!(names, ["Item"]);
    let document = source(
        "interface Pair generic {T} where T: Any doc \"\"\"x\"\"\" do type First type Second endinterface",
    );
    assert!(document.diagnostics().is_empty());
    let view = interfaces(&document)[0];
    assert_eq!(view.assoc_types().len(), 2);
    assert_eq!(view.params().len(), 1);
    assert!(view.given().is_some() && view.doc().is_some());
}

#[test]
fn interface_assoc_with_body() {
    assert_eq!(
        diagnostics("interface I do type Item = U8 endinterface"),
        [(SyntaxInvalidForm, 15, 29)]
    );
    for text in [
        "interface I do type Item generic {T} endtype endinterface",
        "interface I do type Item visibility @public endtype endinterface",
        "interface I do type Item = enum {a: {}} endinterface",
    ] {
        assert_eq!(
            diagnostics(text),
            [(SyntaxInvalidForm, 15, text.len() - 13)],
            "{text}"
        );
    }
}

#[test]
fn impl_in_type() {
    let text = "type Once = (Option U8)\n  do impl Iter\n    do type Item = U8\n  endimpl\nendtype";
    let document = source(text);
    assert!(document.diagnostics().is_empty());
    let view = types(&document)[0];
    let impls = view.impls();
    assert_eq!(impls.len(), 1);
    assert_eq!(show(impls[0].target().unwrap()), "Iter");
    let choices = impls[0].choices();
    assert_eq!(choices.len(), 1);
    assert_eq!(choices[0].name().unwrap().text(), "Item");
    assert_eq!(show(choices[0].chosen().unwrap()), "U8");
    // An interface's `impl` names the type; a choice names one type.
    let document = source(
        "interface Show do impl (List T) do type Item = {T U8} endimpl endinterface",
    );
    assert!(document.diagnostics().is_empty());
    let view = interfaces(&document)[0];
    assert_eq!(show(view.impls()[0].target().unwrap()), "List(T)");
    assert_eq!(
        diagnostics("type A = U8 do impl P do type Item endimpl endtype"),
        [(SyntaxInvalidForm, 25, 34)]
    );
    assert_eq!(
        diagnostics("type A = U8 do impl endimpl endtype"),
        [(SyntaxInvalidForm, 15, 27)]
    );
}

#[test]
fn impl_top_level() {
    assert_eq!(diagnostics("impl Printable"), [(SyntaxInvalidForm, 0, 14)]);
    // Inside anything but a `type` or an `interface`, too.
    assert_eq!(
        diagnostics("fn f {} r: I32 do impl P return 1i32 endfn"),
        [(SyntaxInvalidForm, 18, 24)]
    );
    assert_eq!(
        diagnostics("type A = U8 do impl P do impl Q endimpl endtype"),
        [(SyntaxInvalidForm, 25, 31)]
    );
}

#[test]
fn nested_constructs_a_type_does_not_admit() {
    assert_eq!(
        diagnostics("type A = U8 do type B = U8 endtype"),
        [(SyntaxInvalidForm, 15, 26)]
    );
    assert_eq!(
        diagnostics("type A = U8 if c do x endif"),
        [(SyntaxInvalidForm, 12, 27)]
    );
    // A named member is read in the callable grammar: one without `do` is
    // invalid at its closer.
    assert_eq!(
        diagnostics("type A = U8 do fn f {} r: U8 endtype"),
        [(SyntaxInvalidForm, 15, 28)]
    );
    assert!(
        diagnostics("type A = U8 do fn f {} r: U8 do return 1u8 endfn endtype")
            .is_empty()
    );
}

#[test]
fn type_recovery() {
    let text = "type A = {x: endtype\ntype B = U8";
    let document = source(text);
    assert_eq!(
        codes(document.diagnostics()),
        [(SyntaxUnmatchedDelimiter, 13, 20)]
    );
    let related = document.diagnostics()[0].related();
    assert_eq!(related.len(), 1);
    assert_eq!((related[0].span.start(), related[0].span.end()), (9, 10));
    let declarations = types(&document);
    assert_eq!(declarations.len(), 2);
    assert_eq!(declarations[1].name().unwrap().text(), "B");
    assert_eq!(body(declarations[1]), "U8");
}

/// The section words of the alternatives of a grammar repetition, read from
/// the chapter text.
fn section_alternatives(grammar: &str, production: &str) -> Vec<String> {
    let start = grammar
        .find(&format!("\n{production}"))
        .unwrap_or_else(|| panic!("the production {production}"));
    let rest = &grammar[start..];
    let end = rest.find(" ;").unwrap();
    let body = &rest[..end];
    let mut seen = Vec::new();
    body.split_once('=')
        .unwrap()
        .1
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .map(str::trim)
        .filter(|word| {
            SECTIONS.contains(word) && !seen.contains(word) && {
                seen.push(*word);
                true
            }
        })
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_admissibility_table_is_the_chapters_grammar() {
    let chapter = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/spec/01-source-language.md"),
    )
    .unwrap();
    let grammar = chapter
        .split("```ebnf")
        .nth(2)
        .and_then(|block| block.split("```").next())
        .unwrap();
    // Each admissible section is the production named after its keyword.
    for section in ADMISSIBLE_SECTIONS
        .iter()
        .flat_map(|(_, sections)| *sections)
    {
        assert!(
            grammar.contains(&format!("\n{section:<12}= \"{section}\""))
                || grammar.contains(&format!("\n{section} = \"{section}\"")),
            "{section}"
        );
    }
    let expected = [
        ("type", section_alternatives(grammar, "type-clause")),
        ("interface", section_alternatives(grammar, "interface-decl")),
        ("impl", section_alternatives(grammar, "impl")),
        ("fn", section_alternatives(grammar, "fn-clause")),
        ("proc", section_alternatives(grammar, "proc-clause")),
        ("anonFn", section_alternatives(grammar, "anon-fn")),
        ("anonProc", section_alternatives(grammar, "anon-proc")),
        ("test", section_alternatives(grammar, "test")),
        ("let", section_alternatives(grammar, "module-let")),
    ];
    assert_eq!(ADMISSIBLE_SECTIONS.len(), expected.len());
    for ((kind, sections), (expected_kind, expected_sections)) in
        ADMISSIBLE_SECTIONS.iter().zip(&expected)
    {
        assert_eq!(kind, expected_kind);
        assert_eq!(
            sections
                .iter()
                .map(|word| (*word).to_owned())
                .collect::<Vec<_>>(),
            *expected_sections,
            "{kind}"
        );
    }
    // The tag sets are the chapter's closed sets.
    let roles = [
        "@bool", "@str", "@bytes", "@option", "@result", "@dict", "@iter",
    ];
    for (section, tags) in TAG_SETS {
        match *section {
            "role" => {
                for role in
                    roles
                        .iter()
                        .chain(&["@equatable", "@ordered", "@encodable"])
                {
                    assert!(tags.contains(role), "{role}");
                }
                assert_eq!(tags.len(), 10);
            }
            "external" => assert_eq!(*tags, ["@compiler", "@host"]),
            _ => assert_eq!(*tags, ["@public", "@private"], "{section}"),
        }
    }
    assert_eq!(TYPE_HEADS, ["Fn", "Proc", "Intent", "Intrinsic"]);
}

#[test]
fn every_admitted_section_is_accepted_and_every_other_is_invalid() {
    let operands = [
        ("generic", "{T}"),
        ("where", "T: Any"),
        ("invariant", "valid"),
        ("role", "@bool"),
        ("visibility", "@public"),
        ("representation", "@public"),
        ("doc", "\"\"\"d\"\"\""),
        ("requires", "c"),
        ("ensures", "c"),
        ("performs", "{X}"),
        ("external", "@compiler"),
        ("symbol", "\"s\""),
        ("native", "\"n\""),
    ];
    for (kind, rest) in [
        ("type", ("type A = U8 ", " endtype")),
        ("interface", ("interface I ", " endinterface")),
        ("impl", ("type A = U8 do impl P ", " endimpl endtype")),
    ] {
        let admitted = ADMISSIBLE_SECTIONS
            .iter()
            .find(|(row, _)| *row == kind)
            .unwrap()
            .1;
        for (section, operand) in operands {
            let text = format!("{}{section} {operand}{}", rest.0, rest.1);
            let document = library(&text);
            let start = rest.0.len();
            let expected = if admitted.contains(&section) {
                vec![]
            } else {
                vec![(
                    SyntaxInvalidSection,
                    start,
                    start + section.len() + 1 + operand.len(),
                )]
            };
            assert_eq!(codes(document.diagnostics()), expected, "{text}");
        }
    }
}

#[test]
fn deep_type_nesting_is_shaped_and_dropped_without_recursion() {
    const DEPTH: usize = 100_000;
    let text = format!("type A = {}U8{}", "(List ".repeat(DEPTH), ")".repeat(DEPTH));
    let document = source(&text);
    assert!(document.diagnostics().is_empty());
    assert!(tree_document(&document).unwrap().len() > DEPTH);
    let text = format!("type A = {}U8{}", "{".repeat(DEPTH), "}".repeat(DEPTH));
    assert!(source(&text).diagnostics().is_empty());
    let text = format!("type A = {}U8 endtype", "{x: ".repeat(DEPTH));
    let recovered = source(&text);
    assert_eq!(recovered.diagnostics().len(), 1);
}

/// Checks the tree invariant, the diagnostic spans, and every view of one
/// source text.
fn check_invariants(text: &str) {
    let document = source(text);
    let root = document.root().expect("valid UTF-8 has a tree");
    let mut at = 0;
    for leaf in root.leaves() {
        assert_eq!(leaf.span().start(), at, "leaves are contiguous in {text:?}");
        assert_eq!(
            leaf.kind() == SyntaxKind::Missing,
            leaf.span().is_empty(),
            "{text:?}"
        );
        at = leaf.span().end();
    }
    assert_eq!(at, text.len(), "the leaves cover {text:?}");
    for diagnostic in document.diagnostics() {
        let span = diagnostic.primary_span();
        assert!(span.end() <= text.len(), "{text:?}");
    }
    let _ = tree_document(&document);
    for view in types(&document) {
        let _ = (view.name(), view.params(), view.given(), view.invariant());
        if let Some(TypeBody::Of(expr)) = view.body() {
            let _ = expr.form();
        }
        for case in view.cases() {
            let _ = (case.name(), case.fields());
        }
        for block in view.impls() {
            let _ = (block.target().map(|target| target.form()), block.choices());
        }
    }
    for view in interfaces(&document) {
        let _ = (view.name(), view.assoc_types(), view.impls());
    }
}

#[test]
fn random_type_declarations_never_panic_and_keep_every_byte_in_one_leaf() {
    const PIECES: &[&str] = &[
        "type",
        "endtype",
        "interface",
        "endinterface",
        "impl",
        "endimpl",
        "of",
        "case",
        "given",
        "where",
        "visibility",
        "role",
        "doc",
        "fn",
        "endfn",
        "else",
        "A",
        "T",
        "Fn",
        "Proc",
        "Intent",
        "Intrinsic",
        "@public",
        "@i32",
        "{",
        "}",
        "(",
        ")",
        "[",
        "]",
        ":",
        ".",
        "x",
        "\"\"\"d\"\"\"",
        "// c\n",
    ];
    const GAPS: &[&str] = &[" ", "\n", "", "  "];
    let mut random = Random::new(0x7E5_0005);
    for _ in 0..4000 {
        let len = random.below(28);
        let mut text = String::new();
        for _ in 0..len {
            text.push_str(PIECES[random.below(PIECES.len())]);
            text.push_str(GAPS[random.below(GAPS.len())]);
        }
        check_invariants(&text);
        check_invariants(&format!("type A = {text}"));
    }
}

#[test]
fn generic_bound_clauses_are_ordered_and_contextual() {
    let text = "fn generic {where: T invariant: I} result: T generic {T I} where T: Ordered where I: (Iter Item = T) do return where endfn";
    let document = source(text);
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let Declaration::Fn(view) = module(&document).unwrap().declarations()[0] else {
        panic!("expected fn")
    };
    assert_eq!(view.params().len(), 2);
    assert_eq!(view.given().unwrap().entries().len(), 2);
}
