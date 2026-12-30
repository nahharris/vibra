//! Interfaces and implementations: overlap is decided per module, the
//! integer types carry their comparisons and conversions, an implementation
//! is bounded only as its enclosing declaration is, and a `proc` member is
//! outside this checker.

use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_resolve::{PackageId, ResolveInput, SourceModule, SourceUnit, UnitKind};

use super::{at, faults, run, value};
use crate::check::check_workspace;
use crate::stdlib::load_stdlib;

#[test]
fn grouped_receivers_keep_conflict_order() {
    let source = "interface Walk do fn step {x: Self} r: U8 do return 0u8 endfn endinterface\ntype Left = U8 do impl Walk endtype\ntype Right = U8 do impl Walk impl Walk impl Walk endtype\n";
    assert_eq!(
        faults(source),
        [2, 3].map(|ordinal| (
            DiagnosticCode::TypeOverlappingImplementation,
            at(source, "impl Walk", ordinal)
        ))
    );
}

/// The module whose verdict is compared.
const MAIN: &str = "main.vib";

/// The code and span of every diagnostic `MAIN` gets when it is checked in
/// the unit `@app` beside the modules of `others` (`(path, source)`), then
/// those of every other module.
fn verdicts(main: &str, others: &[(&str, &str)]) -> (Faults, Faults) {
    let Ok(stdlib) = load_stdlib() else {
        let defect = vec![(DiagnosticCode::ToolUnavailable, ByteSpan::new(0, 0))];
        return (defect.clone(), defect);
    };
    let modules = std::iter::once(SourceModule::new(
        "@app.main",
        MAIN,
        main.as_bytes().to_vec(),
    ))
    .chain(others.iter().map(|(path, source)| {
        SourceModule::new(*path, format!("{path}.vib"), source.as_bytes().to_vec())
    }))
    .collect();
    let input = ResolveInput::new(
        PackageId::new("hello", "0.1.0"),
        vec![SourceUnit::new("@app", UnitKind::Lib, modules)],
        stdlib.overlay().embedded_unit(),
    );
    let result = check_workspace(&input, &["@app".to_owned()]);
    let (main, others): (Vec<_>, Vec<_>) = result
        .diagnostics()
        .iter()
        .partition(|diagnostic| diagnostic.source_id() == Some(MAIN));
    let faults = |found: Vec<&vibra_diagnostics::Diagnostic>| {
        found
            .iter()
            .map(|diagnostic| (diagnostic.code(), diagnostic.primary_span()))
            .collect()
    };
    (faults(main), faults(others))
}

/// Codes and primary spans.
type Faults = Vec<(DiagnosticCode, ByteSpan)>;
#[test]
fn overlap_is_decided_without_implementations_elsewhere() {
    let disjoint = "type Celsius = I32\nvisibility @public\ndo impl (From I8) do fn convert {value: I8} converted: Self do return (Celsius (From.convert value)) endfn endimpl\nimpl (From I16) do fn convert {value: I16} converted: Self do return (Celsius (From.convert value)) endfn endimpl\nendtype\n";
    let overlapping = "type Tag\n= enum {only: {}} generic {T}\nvisibility @public\ndo impl (From T) do fn convert {value: T} converted: Self do return (Tag.only) endfn endimpl\nimpl (From I8) do fn convert {value: I8} converted: Self do return (Tag.only) endfn endimpl\nendtype\n";
    for (main, receiver, applied) in [
        (disjoint, "Celsius", "Celsius"),
        (overlapping, "Tag", "(Tag I8)"),
    ] {
        // Another module of the package implements its own interface for
        // the same receiver, and `From` for a type of its own.
        let elsewhere = format!(
            "use @app.main.{receiver}\ninterface Shout\ndo fn shout {{value: Self}} text: Str\nimpl {applied} do fn shout {{value: Self}} text: Str do return \"loud\" endfn endimpl\nendinterface\ntype Kelvin = I32\ndo impl (From I8) do fn convert {{value: I8}} converted: Self do return (Kelvin (From.convert value)) endfn endimpl\nimpl (From {applied}) do fn convert {{value: {applied}}} converted: Self do return (Kelvin 0i32) endfn endimpl\nendtype\n"
        );
        let (alone, _) = verdicts(main, &[]);
        let (beside, others) = verdicts(main, &[("@app.extra", &elsewhere)]);
        assert!(others.is_empty(), "{others:?}");
        assert_eq!(beside, alone);
        if main == overlapping {
            let later = main.find("impl (From I8)").map_or(0, |start| start);
            assert_eq!(
                alone,
                [(
                    DiagnosticCode::TypeOverlappingImplementation,
                    ByteSpan::new(later, later + "impl (From I8)".len())
                )]
            );
        } else {
            assert!(alone.is_empty(), "{alone:?}");
        }
    }
}
/// The eight integer types, each with whether it is signed and its width.
const INTEGERS: [(&str, bool, u32); 8] = [
    ("I8", true, 8),
    ("I16", true, 16),
    ("I32", true, 32),
    ("I64", true, 64),
    ("U8", false, 8),
    ("U16", false, 16),
    ("U32", false, 32),
    ("U64", false, 64),
];

/// Whether every value of `source` is a value of `target`.
const fn total(source: (bool, u32), target: (bool, u32)) -> bool {
    match (source.0, target.0) {
        (true, false) => false,
        (false, true) => target.1 > source.1,
        _ => target.1 >= source.1,
    }
}

/// Every ordered pair of distinct integer types, with whether the
/// conversion is total.
fn pairs() -> Vec<(&'static str, &'static str, bool)> {
    INTEGERS
        .iter()
        .flat_map(|&(source, signed, width)| {
            INTEGERS
                .iter()
                .filter(move |&&(target, _, _)| target != source)
                .map(move |&(target, target_signed, target_width)| {
                    (
                        source,
                        target,
                        total((signed, width), (target_signed, target_width)),
                    )
                })
        })
        .collect()
}

#[test]
fn every_integer_pair_converts_by_from_or_try_from() {
    let pairs = pairs();
    assert_eq!(pairs.len(), 56);
    let mut source = String::from("use @std.core.ConversionError\n");
    for (from, to, total) in &pairs {
        if *total {
            source.push_str(&format!(
                "fn c{from}{to} {{v: {from}}} r: {to} do return (From.convert v) endfn\n"
            ));
        } else {
            source.push_str(&format!(
                "fn c{from}{to} {{v: {from}}} r: (Result {to} ConversionError) do return (TryFrom.convert v) endfn\n"
            ));
        }
    }
    let found = faults(&source);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn no_partial_integer_pair_has_from() {
    let partial = pairs()
        .into_iter()
        .filter(|(_, _, total)| !total)
        .collect::<Vec<_>>();
    assert_eq!(partial.len(), 38);
    let mut source = String::new();
    for (from, to, _) in &partial {
        source.push_str(&format!(
            "fn c{from}{to} {{v: {from}}} r: {to} do return (From.convert v) endfn\n"
        ));
    }
    let found = faults(&source);
    assert_eq!(found.len(), partial.len(), "{found:?}");
    assert!(
        found
            .iter()
            .all(|(code, _)| *code == DiagnosticCode::TypeUnsatisfiedBound),
        "{found:?}"
    );
}

#[test]
fn no_total_integer_pair_has_try_from() {
    let mut source = String::from("use @std.core.ConversionError\n");
    let total = pairs()
        .into_iter()
        .filter(|(_, _, total)| *total)
        .collect::<Vec<_>>();
    assert_eq!(total.len(), 18);
    for (from, to, _) in &total {
        source.push_str(&format!(
            "fn c{from}{to} {{v: {from}}} r: (Result {to} ConversionError) do return (TryFrom.convert v) endfn\n"
        ));
    }
    let found = faults(&source);
    assert_eq!(found.len(), total.len(), "{found:?}");
    assert!(
        found
            .iter()
            .all(|(code, _)| *code == DiagnosticCode::TypeUnsatisfiedBound),
        "{found:?}"
    );
}

#[test]
fn every_integer_and_char_is_equatable_and_ordered() {
    let mut source = String::new();
    for name in INTEGERS.iter().map(|(name, _, _)| *name).chain(["Char"]) {
        source.push_str(&format!(
            "fn e{name} {{a: {name} b: {name}}} r: Bool do return (Equatable.equal a b) endfn\nfn o{name} {{a: {name} b: {name}}} r: Ordering do return (Ordered.compare a b) endfn\nfn l{name} {{a: {name} b: {name}}} r: Bool do return (Ordered.less a b) endfn\n"
        ));
    }
    let found = faults(&source);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn an_implementation_is_bounded_only_as_its_enclosing_type() {
    // An `impl` has no `given`: a parameter of a generic type has no bound
    // inside its implementation, so a member it lacks is refuted there.
    let source = "type Box = {item: T} generic {T} do impl Equatable do fn equal {left: Self right: Self} r: Bool do return (Equatable.equal left.item right.item) endfn endimpl endtype\n";
    assert_eq!(
        faults(source),
        vec![(
            DiagnosticCode::TypeUnsatisfiedBound,
            at(source, "left.item", 0)
        )]
    );
    let source = "type Box = {item: T} generic {T} do impl Equatable do fn equal {left: Self right: Self} r: Bool do return (Bool.true) endfn endimpl endtype\nfn f {} r: Bool do return (Equatable.equal (Box item = 1u8) (Box item = 2u8)) endfn\n";
    assert_eq!(faults(source), Vec::new());
    // The bound an implementation needs is written on its type, and the
    // implementation passes the parameter through with that bound.
    let source = "fn main {} r: U8 do match (Equatable.equal (Box item = 1u8) (Box item = 1u8)) case (Bool.true) do return 1u8 endcase case (Bool.false) do return 0u8 endcase endmatch endfn\ntype Box = {item: T} generic {T} where T: Equatable do impl Equatable do fn equal {left: Self right: Self} r: Bool do return (Equatable.equal left.item right.item) endfn endimpl endtype\n";
    assert_eq!(faults(source), Vec::new());
    assert_eq!(run(source).as_deref(), Ok(value("u8", "1u8").as_str()));
}

#[test]
fn an_implementation_member_keeps_the_kind_of_its_contract_member() {
    // `docs/spec/03-effects.md`, "Operation interfaces": an implementation
    // keeps each member's row, so a `proc` member is implemented by a
    // `proc` and a `fn` member by a `fn`; the other kind is `@type.mismatch`
    // at the member's name (`tests::rows` has the rows themselves).
    let log =
        "interface Log do proc append {log: Self entry: Str} r: U8 endinterface\n";
    let pick = "interface Pick do fn pick {x: Self} r: U8 endinterface\n";
    let source = format!(
        "{log}type Mem = U8 do impl Log do proc append {{log: Self entry: Str}} r: U8 do return 1u8 endproc endimpl endtype\n"
    );
    assert_eq!(faults(&source), [], "{source}");
    for source in [
        format!(
            "{log}type Mem = U8 do impl Log do fn append {{log: Self entry: Str}} r: U8 do return 1u8 endfn endimpl endtype\n"
        ),
        format!(
            "{pick}type Box = U8 do impl Pick do proc pick {{x: Self}} r: U8 \
             do return 1u8 endproc endimpl endtype\n"
        ),
    ] {
        let name = if source.contains("Pick") {
            "pick"
        } else {
            "append"
        };
        assert_eq!(
            faults(&source),
            [(DiagnosticCode::TypeMismatch, at(&source, name, 1))],
            "{source}"
        );
    }
}
