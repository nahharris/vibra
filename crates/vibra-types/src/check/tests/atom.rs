//! Atoms carried by their one canonical text: `docs/spec/01-source-language.md`,
//! "Atoms" (two atoms are equal when their parts are, a string by its value,
//! a value by its canonical form; `@a.b` and `@a."b"` are two atoms), the
//! type chapter's atom singletons, and question Q62 of the v0.0.2 M3 plan
//! (the literal, the constant pattern, the inferred singleton, and the
//! written singleton read one canonical value). Every expectation is written
//! from those sentences by hand.

use vibra_diagnostics::DiagnosticCode;

use super::{at, faults, run, value};

/// The canonical result of an `Atom` result.
fn atom(text: &str) -> String {
    value("atom", text)
}

#[test]
fn a_word_and_a_string_part_are_two_constant_patterns() {
    let f = "fn f takes {x: Atom} returns r: I32 do match x case @a.b return 1i32 \
             case @a.\"b\" return 2i32 case _ return 3i32 endmatch endfn\n";
    assert_eq!(faults(f), []);
    for (argument, expected) in
        [("@a.b", "1i32"), ("@a.\"b\"", "2i32"), ("@a.c", "3i32")]
    {
        let source =
            format!("{f}fn main returns r: I32 do return (f {argument}) endfn\n");
        assert_eq!(run(&source), Ok(value("i32", expected)), "{argument}");
    }
}

#[test]
fn two_spellings_of_one_atom_are_one_constant_pattern() {
    let source = "fn f takes {x: Atom} returns r: I32 do match x case @a.\"A\" return 1i32 \
                  case @a.\"\\u{41}\" return 2i32 case _ return 3i32 endmatch endfn\n";
    let second = at(source, "@a.\"\\u{41}\"", 0);
    let found = faults(source);
    assert!(
        found.iter().any(
            |(code, span)| *code == DiagnosticCode::PatternUnreachableArm
                && *span == second
        ),
        "{found:?}"
    );
}

#[test]
fn a_value_part_matches_by_its_canonical_value() {
    let f = "fn f takes {x: Atom} returns r: I32 do match x case @k.(1) return 1i32 \
             case _ return 2i32 endmatch endfn\n";
    for (argument, expected) in [
        ("@k.(1)", "1i32"),
        ("@k.( 1 )", "1i32"),
        ("@k.(2)", "2i32"),
        ("@k.(1u8)", "2i32"),
        ("@k.\"1\"", "2i32"),
    ] {
        let source =
            format!("{f}fn main returns r: I32 do return (f {argument}) endfn\n");
        assert_eq!(run(&source), Ok(value("i32", expected)), "{argument}");
    }
}

#[test]
fn a_written_singleton_reads_the_canonical_value() {
    assert_eq!(
        faults("let a: @tests.main.\"counts\" be @tests.main.\"counts\" endlet\n"),
        []
    );
    assert_eq!(faults("let a: @a.\"A\" be @a.\"\\u{41}\" endlet\n"), []);
    assert_eq!(faults("let a: @a.\"\\u{41}\" be @a.\"A\" endlet\n"), []);
    assert_eq!(faults("let a: @k.(1) be @k.( 1 ) endlet\n"), []);
    let source = "let a: @a.\"b\" be @a.b endlet\n";
    let found = faults(source);
    assert_eq!(
        found.iter().map(|(_, span)| *span).collect::<Vec<_>>(),
        [at(source, "@a.b", 0)],
        "{found:?}"
    );
    let g = "fn g takes {x: @a.\"\\u{41}\"} returns r: I32 do match x case @a.\"A\" \
             return 1i32 endmatch endfn\n";
    let source = format!("{g}fn main returns r: I32 do return (g @a.\"A\") endfn\n");
    assert_eq!(run(&source), Ok(value("i32", "1i32")));
}

#[test]
fn an_inferred_singleton_is_the_canonical_text() {
    let source = "fn g takes {x: @k.\"x y\"} returns r: I32 do match x case @k.\"x y\" \
                  return 1i32 endmatch endfn\n\
                  fn main returns r: I32 do let a be @k.\"x y\" endlet return (g a) endfn\n";
    assert_eq!(run(source), Ok(value("i32", "1i32")));
    let source = "fn g takes {x: @k.(1)} returns r: I32 do return 1i32 endfn\n\
                  fn main returns r: I32 do let a be @k.( 01 ) endlet return (g a) endfn\n";
    assert_eq!(run(source), Ok(value("i32", "1i32")));
}

#[test]
fn an_atom_is_encoded_as_its_canonical_text() {
    for written in ["@a.\"A\"", "@a.\"\\u{41}\""] {
        let source = format!("fn main returns r: Atom do return {written} endfn\n");
        assert_eq!(run(&source), Ok(atom("@a.\"A\"")), "{written}");
    }
    let source =
        "fn main returns r: Atom do return @x.({b: [2 1] a: \"s\"}).(@y) endfn\n";
    assert_eq!(run(source), Ok(atom("@x.({a: \"s\" b: [2 1]}).(@y)")));
}

#[test]
fn a_paren_after_a_word_is_an_application_of_the_atom() {
    let source = "let x: Atom be (@thing 0).foo endlet\n";
    let found = faults(source);
    assert!(
        found
            .iter()
            .all(|(code, _)| *code == DiagnosticCode::TypeNotApplicable),
        "{found:?}"
    );
    // The callee is the atom `@thing` alone: the `(` after a word is no part.
    assert_eq!(
        found.first().map(|(_, span)| *span),
        Some(at(source, "@thing", 0)),
        "{found:?}"
    );
}
