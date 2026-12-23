//! Refutable let (01 Patterns, 06 Evaluation). The shared agrees helper
//! checks reclamation at both quotas after releasing the result.

use crate::source::agrees;
use crate::support::{checked, refused_by_checker};
use vibra_exec::Terminator;
use vibra_ir::Value;
use vibra_lower::form;

const SOURCE: &str = r#"
    fn subject returns r: Option({Str Option(U8)}) do
      return Option.some(value: {"child" Option.none()})
    endfn
    fn sample returns r: Str do
      let outer be "outer" endlet
      let Option.some(value: {child Option.some(value: _)}) be subject() else
        return outer
      endlet
      return child
    endfn"#;

#[test]
fn fallback_releases_full_and_empty_projections_and_reads_outer_scope() {
    for (input, expected) in [
        ("Option.none()", "outer"),
        (r#"Option.some(value: {"child" Option.none()})"#, "outer"),
        (
            r#"Option.some(value: {"child" Option.some(value: 1u8)})"#,
            "child",
        ),
    ] {
        let source =
            SOURCE.replace(r#"Option.some(value: {"child" Option.none()})"#, input);
        let program = agrees(&source, Value::Str(expected.into()));
        let calls = program
            .functions
            .iter()
            .flat_map(|f| &f.blocks)
            .filter(|b| {
                matches!(
                    b.term,
                    Terminator::Call { .. } | Terminator::TailCall { .. }
                )
            })
            .count();
        assert_eq!(calls, 1, "{program}");
    }
}

#[test]
fn fallback_return_is_an_exit_candidate() {
    let guarded = SOURCE.replace(
        "returns r: Str do",
        r#"returns r: Str ensures false else "replacement" do"#,
    );
    agrees(&guarded, Value::Str("replacement".into()));
}

#[test]
fn fallback_cannot_read_a_partial_binding_or_shadow_an_outer_name() {
    for (source, code) in [
        (
            SOURCE.replace("return outer", "return child"),
            "unknownsymbol",
        ),
        (SOURCE.replace("child", "outer"), "redeclaration"),
    ] {
        let errors = refused_by_checker(&source);
        assert!(errors.to_lowercase().contains(code), "{errors}");
    }
}

#[test]
fn fallback_preflight_checks_even_a_dead_nested_pattern() {
    let source = SOURCE
        .replace("Option.none()", "Option.some(value: 1u8)")
        .replace(
            "return outer",
            "let _ be fn labelled {d: Dict(U8 U8) be [1u8: 2u8]} returns r: Dict(U8 U8) do return d endfn endlet return outer",
        );
    assert_eq!(crate::refusal(&checked(&source).1), form::OTHER_LITERAL);
}
