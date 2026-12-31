//! Paths in type positions and section operands.

use vibra_diagnostics::DiagnosticCode as C;

use crate::support::{
    assert_clean, assert_one, codes, flat, resolve_main, resolve_modules, span_of,
};

#[test]
fn every_type_position_of_a_declaration_is_resolved() {
    for (text, name) in [
        ("type A = {x: Nope}\n", "Nope"),
        ("type A\n  = enum {one: {x: Nope}}\n", "Nope"),
        ("type A = (List Nope)\n", "Nope"),
        ("type A = (Fn {Nope} U8)\n", "Nope"),
        ("type A = (Fn {U8} Nope)\n", "Nope"),
        ("type A = {U8 Nope}\n", "Nope"),
        ("fn f {x: Nope} r: U8 do return 1u8 endfn\n", "Nope"),
        ("fn f {x: Nope = 1u8} r: U8 do return 1u8 endfn\n", "Nope"),
        ("fn f {} r: Nope do return 1u8 endfn\n", "Nope"),
        ("let limit: Nope = 1u8\n", "Nope"),
        ("type A = (Iter Item = Nope)\n", "Nope"),
    ] {
        assert_one(
            &resolve_main(text),
            C::NameUnknownSymbol,
            span_of(text, name, 0),
            &[],
        );
    }
}

/// A row entry that names nothing is the effect checker's
/// `@effect.invalidReference` (`docs/spec/03-effects.md`, "Effect
/// ceilings"; `docs/spec/07-diagnostics-and-conformance.md`, "one that
/// resolves to nothing included"), so resolution reports none of them; a
/// type written beside the row is still resolved.
#[test]
fn resolution_leaves_a_row_entry_that_names_nothing_to_the_checker() {
    for text in [
        "proc p {} r: U8 performs {Nope} do return 1u8 endproc\n",
        "proc p {} r: U8 performs {Nope.Deeper} do return 1u8 endproc\n",
        "use @std.option\n\
         proc p {} r: U8 performs {option.Nope} do return 1u8 endproc\n",
        "test \"t\" {} performs {Nope} do endtest\n",
    ] {
        assert_clean(&resolve_main(text));
    }
    let text = "proc p {x: Nope} r: U8 performs {Gone} do return 1u8 endproc\n";
    assert_one(
        &resolve_main(text),
        C::NameUnknownSymbol,
        span_of(text, "Nope", 0),
        &[],
    );
}

#[test]
fn a_bound_that_is_not_an_interface() {
    let text = "type Box = {item: T} generic {T} where T: U8 endtype\n";
    assert_one(
        &resolve_main(text),
        C::NameWrongEntityKind,
        span_of(text, "U8", 0),
        &[],
    );
    let parameter = "fn f {x: T} r: U8 generic {T U} where T: U do return 1u8 endfn\n";
    assert_one(
        &resolve_main(parameter),
        C::NameWrongEntityKind,
        span_of(parameter, "U", 2),
        &[],
    );
    let interface =
        "interface Shown\ntype Box = {item: T} generic {T} where T: Shown endtype\n";
    assert_clean(&resolve_main(interface));
}

#[test]
fn an_impl_target_in_a_type_is_an_interface() {
    let text = "type A = U8 do impl U16 endtype\n";
    assert_one(
        &resolve_main(text),
        C::NameWrongEntityKind,
        span_of(text, "U16", 0),
        &[],
    );
    assert_clean(&resolve_main("type A = U8\n  do impl Equatable\nendtype\n"));
}

#[test]
fn an_impl_target_in_an_interface_is_a_type() {
    let text = "interface Shown\n  do impl Ordered\nendinterface\n";
    assert_one(
        &resolve_main(text),
        C::NameWrongEntityKind,
        span_of(text, "Ordered", 0),
        &[],
    );
}

#[test]
fn a_value_or_a_module_in_a_type_position() {
    let text = "let limit: U8 = 1u8\ntype A = limit\n";
    assert_one(
        &resolve_main(text),
        C::NameWrongEntityKind,
        span_of(text, "limit", 1),
        &[],
    );
    let module = resolve_modules(&[
        ("@app.main", "use @app.model\n\ntype A = model\n"),
        ("@app.model", ""),
    ]);
    assert_eq!(codes(&module), [C::NameWrongEntityKind]);
}

#[test]
fn there_is_no_projection_path_through_a_type() {
    let text = "interface Source\n  do type Item\nendinterface\ntype Once = U8\ntype A = Once.Item\ntype B = Source.Item\n";
    let resolution = resolve_main(text);
    let found = flat(&resolution);
    let once = span_of(text, "Once", 0);
    let source = span_of(text, "Source", 0);
    let main = "src/app/main.vib".to_owned();
    let first = span_of(text, "Item", 1);
    let second = span_of(text, "Item", 2);
    assert_eq!(
        found,
        [
            (
                C::NameUnknownSymbol,
                main.clone(),
                first.0,
                first.1,
                vec![(main.clone(), once.0, once.1)]
            ),
            (
                C::NameUnknownSymbol,
                main.clone(),
                second.0,
                second.1,
                vec![(main, source.0, source.1)]
            ),
        ]
    );
}

#[test]
fn a_member_in_a_type_position_is_the_wrong_kind() {
    let text = "type Shape\n  = enum {empty: {}}\ntype A = Shape.empty\n";
    assert_one(
        &resolve_main(text),
        C::NameWrongEntityKind,
        span_of(text, "Shape.empty", 0),
        &[],
    );
}

#[test]
fn an_associated_type_is_named_bare_inside_its_interface_and_impl() {
    let text = "interface Source\n  do type Item\n  fn next {s: Self} r: Item\nendinterface\ntype Once = U8\n  do impl Source\n    do type Item = U8\n    fn next {s: Self} r: Item do return 1u8 endfn\n  endimpl\nendtype\n";
    let resolution = resolve_main(text);
    assert_clean(&resolution);
    let named = |in_impl: bool| {
        resolution
            .declarations()
            .iter()
            .find(|declaration| {
                declaration.anchor().name() == "Item"
                    && declaration.implementation().is_some() == in_impl
            })
            .unwrap()
            .identity()
            .clone()
    };
    let (item, choice) = (named(false), named(true));
    let to_item = resolution
        .references()
        .iter()
        .filter(|reference| reference.to() == &item)
        .count();
    assert_eq!(to_item, 2, "the interface's and the impl's bare `Item`");
    assert_eq!(resolution.chooses(choice.as_str()), Some(&item));
}

#[test]
fn a_choice_does_not_see_its_own_impls_associated_names() {
    let text = "interface Source\n  do type Item\nendinterface\ntype Once = U8\n  do impl Source\n    do type Item = (Option Item)\n  endimpl\nendtype\n";
    assert_one(
        &resolve_main(text),
        C::NameUnknownSymbol,
        span_of(text, "Item", 2),
        &[],
    );
}

#[test]
fn self_is_visible_only_inside_a_type_an_interface_and_an_impl() {
    assert_clean(&resolve_main(
        "type U = U8\n  do fn f {u: Self} r: Self do return u endfn\nendtype\n",
    ));
    let text = "fn f {s: Self} r: U8 do return 1u8 endfn\n";
    assert_one(
        &resolve_main(text),
        C::NameUnknownSymbol,
        span_of(text, "Self", 0),
        &[],
    );
}

#[test]
fn a_prelude_path_reaches_its_members() {
    let text = "type A = Option.some\n";
    let resolution = resolve_main(text);
    let (start, end) = span_of(text, "Option.some", 0);
    assert_eq!(
        flat(&resolution),
        [(
            C::NameWrongEntityKind,
            "src/app/main.vib".to_owned(),
            start,
            end,
            Vec::new()
        )]
    );
    let text = "type A = Option.nothere\n";
    let resolution = resolve_main(text);
    let (start, end) = span_of(text, "nothere", 0);
    let (_, option) = crate::support::STD_MODULES
        .iter()
        .find(|(path, _)| *path == "@std.option")
        .unwrap();
    let option = std::str::from_utf8(option).unwrap();
    let (name, name_end) = span_of(option, "Option", 0);
    assert_eq!(
        flat(&resolution),
        [(
            C::NameUnknownSymbol,
            "src/app/main.vib".to_owned(),
            start,
            end,
            vec![("@std.option".to_owned(), name, name_end)]
        )]
    );
}

#[test]
fn a_failed_import_reports_nothing_more_at_its_uses() {
    let resolution = resolve_modules(&[(
        "@app.main",
        "use @app.nothere\n\ntype A = nothere.User\n",
    )]);
    assert_eq!(codes(&resolution), [C::ModuleUnknownPath]);
}
