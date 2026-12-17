//! The list of form names is closed over the checked IR's own declarations:
//! every variant of `Expr`, `Construction`, `CallTarget`, and `FunctionBody`
//! has one name, and no name stands for a variant the IR does not declare.
//!
//! The variants are read from the source of `vibra-ir`, so a variant added
//! there without a name here fails this test.

use vibra_lower::form;

const EXPR_SOURCE: &str = include_str!("../../../vibra-ir/src/expr.rs");
const MODULE_SET_SOURCE: &str = include_str!("../../../vibra-ir/src/module_set.rs");

/// The enums whose variants are forms, each with the number of variants the
/// checked IR declares for it.
const ENUMS: [(&str, usize); 4] = [
    ("Expr", 23),
    ("Construction", 6),
    ("CallTarget", 3),
    ("FunctionBody", 3),
];

/// The variants of the enum `name` declared in `source`, in order, each as
/// `name::Variant`.
fn variants(source: &str, name: &str) -> Vec<String> {
    let header = format!("pub enum {name} {{");
    source
        .lines()
        .skip_while(|line| *line != header)
        .skip(1)
        .take_while(|line| *line != "}")
        .filter_map(|line| {
            let declaration = line.strip_prefix("    ")?;
            let end = declaration.find(|c: char| !c.is_ascii_alphanumeric())?;
            let (word, rest) = declaration.split_at(end);
            (word.starts_with(|c: char| c.is_ascii_uppercase())
                && rest.starts_with(['(', ' ', ',']))
            .then(|| format!("{name}::{word}"))
        })
        .collect()
}

/// The names the declarations of the checked IR give, in their order: the
/// variants of `Expr`, of `Construction`, of `CallTarget`, the two guards,
/// the variants of `FunctionBody`, the entry that takes parameters, and the
/// one-arm irrefutable `match`.
fn declared(expr: &str, module_set: &str) -> Vec<String> {
    let mut names = variants(expr, "Expr");
    names.extend(variants(expr, "Construction"));
    names.extend(variants(expr, "CallTarget"));
    names.extend([form::ENTRY_GUARD, form::EXIT_GUARD].map(str::to_owned));
    names.extend(variants(module_set, "FunctionBody"));
    names.push(form::ENTRY_WITH_PARAMETERS.to_owned());
    names.push(form::MATCH_ONE_ARM.to_owned());
    names.extend(super::SUBFORMS.map(str::to_owned));
    names
}

fn listed() -> Vec<&'static str> {
    form::SLICE.iter().chain(form::REFUSED).copied().collect()
}

fn partition(declared: &[String], names: &[&str]) -> bool {
    let mut expected = declared.iter().map(String::as_str).collect::<Vec<_>>();
    expected.sort_unstable();
    let mut actual = names.to_vec();
    actual.sort_unstable();
    actual.dedup();
    actual.len() == names.len() && actual == expected
}

/// The declared names the partition lacks.
fn unnamed(declared: &[String]) -> Vec<&str> {
    declared
        .iter()
        .map(String::as_str)
        .filter(|name| !listed().contains(name))
        .collect()
}

/// The source that declares the enum `name`.
fn source_of(name: &str) -> &'static str {
    if name == "FunctionBody" {
        MODULE_SET_SOURCE
    } else {
        EXPR_SOURCE
    }
}

/// One name per variant, no name without one, in the order of the IR's
/// declarations.
#[test]
fn the_list_is_closed() {
    for (name, count) in ENUMS {
        assert_eq!(
            variants(source_of(name), name).len(),
            count,
            "the variants of `{name}`"
        );
    }
    let declared = declared(EXPR_SOURCE, MODULE_SET_SOURCE);
    assert!(partition(&declared, &listed()));
    for list in [form::SLICE, form::REFUSED] {
        let ordered = declared
            .iter()
            .map(String::as_str)
            .filter(|n| list.contains(n))
            .collect::<Vec<_>>();
        assert_eq!(ordered, list);
    }
    assert_eq!(unnamed(&declared), Vec::<&str>::new());
}

/// A variant added to a copy of the IR's source has no name, and the check
/// of [`the_list_is_closed`] reports it: once for each of the four enums.
#[test]
fn a_variant_without_a_name_is_reported() {
    for (name, _) in ENUMS {
        let header = format!("pub enum {name} {{");
        let grown = source_of(name).replacen(
            &header,
            &format!("{header}\n    Extra(Type),"),
            1,
        );
        let declared = if name == "FunctionBody" {
            declared(EXPR_SOURCE, &grown)
        } else {
            declared(&grown, MODULE_SET_SOURCE)
        };
        assert!(
            !partition(&declared, &listed()),
            "`{name}` with a variant more"
        );
        assert_eq!(unnamed(&declared), [format!("{name}::Extra")]);
    }
}

/// ATK-native-form-list-closed
#[test]
fn atk_native_form_list_closed() {
    let expected = declared(EXPR_SOURCE, MODULE_SET_SOURCE);
    let names = listed();
    assert!(partition(&expected, &names));
    for index in 0..names.len() {
        let mut missing = names.clone();
        missing.remove(index);
        assert!(!partition(&expected, &missing), "omitted {}", names[index]);
    }
}

#[test]
fn checked_function_is_read_whole() {
    let source = include_str!("../../src/lib.rs")
        .split("#[cfg(test)]")
        .next()
        .unwrap();
    let mut patterns = source.match_indices("let CheckedFunction {");
    let (start, _) = patterns.next().unwrap();
    assert!(patterns.next().is_none());
    let (_, pattern) = source[start..].split_once('{').unwrap();
    let (fields, _) = pattern.split_once('}').unwrap();
    assert!(!fields.contains(".."));
    let names = fields
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.split(':').next().unwrap())
        .collect::<Vec<_>>();
    let declared = MODULE_SET_SOURCE
        .split_once("pub struct CheckedFunction {")
        .unwrap()
        .1
        .lines()
        .take_while(|line| *line != "}")
        .filter_map(|line| {
            line.trim()
                .strip_prefix("pub ")?
                .split_once(':')
                .map(|(name, _)| name)
        })
        .collect::<Vec<_>>();
    assert_eq!(names, declared);
}
