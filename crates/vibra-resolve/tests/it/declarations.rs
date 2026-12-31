//! The flat module scope, member namespaces, headers, prelude reservations,
//! and casing.

use vibra_diagnostics::DiagnosticCode as C;

use crate::support::{assert_one, codes, resolve_main, span_of};

#[test]
fn names_collide_across_namespaces() {
    let text = "type limit = U8\nlet limit: U8 = 1u8\n";
    let resolution = resolve_main(text);
    assert_eq!(codes(&resolution), [C::StyleCasing, C::NameRedeclaration]);
}

#[test]
fn two_imports_with_one_name_collide() {
    let text = "use @std.core\nuse @std.bool as core enduse\n";
    assert_one(
        &resolve_main(text),
        C::NameRedeclaration,
        span_of(text, "core", 1),
        &[span_of(text, "core", 0)],
    );
}

#[test]
fn a_repeated_test_name_is_a_redeclaration() {
    let text =
        "test \"one\" {} do\n  void\nendtest\n\ntest \"one\" {} do\n  void\nendtest\n";
    let resolution = crate::support::resolve_modules(&[("@tests.t", text)]);
    let found = crate::support::flat(&resolution);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!(found[0].0, C::NameRedeclaration);
    assert_eq!((found[0].2, found[0].3), span_of(text, "\"one\"", 1));
}

#[test]
fn fields_cases_and_members_share_one_namespace() {
    let text = "type U = {name: Str}\n  do fn name {u: Self} s: Str do return u.name endfn\nendtype\n";
    assert_one(
        &resolve_main(text),
        C::NameMemberCollision,
        span_of(text, "name", 1),
        &[span_of(text, "name", 0)],
    );
    let cases = "type Shape\n  = enum {empty: {}\n  empty: {}}\n";
    assert_one(
        &resolve_main(cases),
        C::NameMemberCollision,
        span_of(cases, "empty", 1),
        &[span_of(cases, "empty", 0)],
    );
    let fields = "type Point = {x: I32 x: I32}\n";
    assert_one(
        &resolve_main(fields),
        C::NameMemberCollision,
        span_of(fields, "x", 1),
        &[span_of(fields, "x", 0)],
    );
}

#[test]
fn an_associated_type_and_a_member_of_one_interface_collide() {
    let text =
        "interface Source\n  do type item\n  fn item {s: Self} r: U8\nendinterface\n";
    let resolution = resolve_main(text);
    assert!(
        codes(&resolution).contains(&C::NameMemberCollision),
        "{:#?}",
        crate::support::flat(&resolution)
    );
}

#[test]
fn an_impl_member_redeclaring_the_types_parameter() {
    let text = "type Box = {item: T} generic {T}\n  do impl Equatable\n    do fn equal {left: Self right: Self} same: Bool generic {T} do return true endfn\n  endimpl\nendtype\n";
    assert_one(
        &resolve_main(text),
        C::NameGenericRedeclaration,
        span_of(text, "T", 2),
        &[],
    );
}

#[test]
fn a_repeated_type_parameter() {
    let text = "type Pair = {left: A right: A} generic {A A} endtype\n";
    assert_one(
        &resolve_main(text),
        C::NameGenericRedeclaration,
        span_of(text, "A", 3),
        &[],
    );
}

#[test]
fn given_keys_name_the_headers_own_parameters_once() {
    let unknown = "type Box = {item: T} generic {T} where U: Any endtype\n";
    assert_one(
        &resolve_main(unknown),
        C::NameUnknownSymbol,
        span_of(unknown, "U", 0),
        &[],
    );
    let repeated =
        "type Box = {item: T} generic {T} where T: Any where T: Ordered endtype\n";
    assert_one(
        &resolve_main(repeated),
        C::NameRedeclaration,
        span_of(repeated, "T", 3),
        &[span_of(repeated, "T", 2)],
    );
    let inherited = "type Box = {item: T} generic {T}\n  do fn f {} r: U8 where T: Any do return 1u8 endfn\nendtype\n";
    assert_one(
        &resolve_main(inherited),
        C::NameUnknownSymbol,
        span_of(inherited, "T", 2),
        &[],
    );
}

#[test]
fn prelude_names_are_reserved() {
    let ty = "type Option = U8\n";
    assert_one(
        &resolve_main(ty),
        C::NameReservedDeclaration,
        span_of(ty, "Option", 0),
        &[],
    );
    let interface = "interface Any\n";
    assert_one(
        &resolve_main(interface),
        C::NameReservedDeclaration,
        span_of(interface, "Any", 0),
        &[],
    );
    let parameter = "type Box = {item: U8} generic {Option} endtype\n";
    assert_one(
        &resolve_main(parameter),
        C::NameReservedDeclaration,
        span_of(parameter, "Option", 0),
        &[],
    );
    let value = "let true: U8 = 1u8\n";
    assert_one(
        &resolve_main(value),
        C::NameReservedValueSpelling,
        span_of(value, "true", 0),
        &[],
    );
    let function = "fn false {} r: U8 do return 1u8 endfn\n";
    assert_one(
        &resolve_main(function),
        C::NameReservedValueSpelling,
        span_of(function, "false", 0),
        &[],
    );
    let self_type = "type Self = U8\n";
    assert_one(
        &resolve_main(self_type),
        C::NameReservedDeclaration,
        span_of(self_type, "Self", 0),
        &[],
    );
}

#[test]
fn a_reserved_declaration_still_binds() {
    let text = "type Option = U8\ntype A = Option\n";
    let resolution = resolve_main(text);
    assert_eq!(codes(&resolution), [C::NameReservedDeclaration]);
    let local = vibra_resolve::Anchor::new(
        "hello",
        "0.1.0",
        "@app.main",
        "",
        vibra_resolve::DeclarationKind::Type,
        "Option",
    )
    .identity();
    let (start, end) = span_of(text, "Option", 1);
    let reference = resolution
        .references()
        .iter()
        .find(|reference| reference.span().start() == start)
        .expect("the use of `Option`");
    assert_eq!(reference.span().end(), end);
    assert_eq!(reference.to(), &local, "the local declaration binds");
}

#[test]
fn casing_covers_members_fields_cases_parameters_and_aliases() {
    let text = "use @app.model as Model enduse\n\ntype Shape\n  = enum {Circle: {Radius: F64}} generic {item}\n  do fn Area {s: Self} a: F64 do return 0.0f64 endfn\nendtype\n\nlet Limit: U8 = 1u8\n";
    let resolution = crate::support::resolve_modules(&[
        ("@app.main", text),
        (
            "@app.model",
            "type User = U8\n  visibility @public\nendtype\n",
        ),
    ]);
    let spans = crate::support::flat(&resolution)
        .into_iter()
        .map(|(code, _, start, end, _)| (code, start, end))
        .collect::<Vec<_>>();
    let expected = ["Model", "Circle", "Radius", "item", "Area", "Limit"]
        .iter()
        .map(|name| {
            let (start, end) = span_of(text, name, 0);
            (C::StyleCasing, start, end)
        })
        .collect::<Vec<_>>();
    assert_eq!(spans, expected);
    let alias = crate::support::resolve_modules(&[
        ("@app.main", "use @app.model.User as person enduse\n"),
        (
            "@app.model",
            "type User = U8\n  visibility @public\nendtype\n",
        ),
    ]);
    assert_eq!(codes(&alias), [C::StyleCasing]);
}
