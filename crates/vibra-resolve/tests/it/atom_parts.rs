//! A locator's parts: `docs/spec/01-source-language.md`, "Atoms" (`@a.b`
//! and `@a."b"` are two atoms) and `docs/spec/04-programs-and-packages.md`,
//! "Modules and imports" (an entity path is words only, and a walk that
//! reaches no module is `@module.unknownPath` at the locator). Written by
//! hand from those sentences.

use vibra_diagnostics::DiagnosticCode as C;

use crate::support::{assert_clean, flat, resolve_modules};

const MATH: &str = "type Cents of U64\n  visibility @public\nendtype\n";

#[test]
fn a_string_part_names_no_entity() {
    let words = resolve_modules(&[
        ("@app.main", "use @app.math enduse\n"),
        ("@app.math", MATH),
    ]);
    assert_clean(&words);
    for (main, locator) in [
        ("use @app.\"math\" enduse\n", "@app.\"math\""),
        ("use @\"app\".math enduse\n", "@\"app\".math"),
        ("use @app.math.\"Cents\" enduse\n", "@app.math.\"Cents\""),
        ("use @app.(1) enduse\n", "@app.(1)"),
    ] {
        let resolution = resolve_modules(&[("@app.main", main), ("@app.math", MATH)]);
        let start = main.find(locator).unwrap_or(usize::MAX);
        assert_eq!(
            flat(&resolution),
            [(
                C::ModuleUnknownPath,
                "src/app/main.vib".to_owned(),
                start,
                start + locator.len(),
                Vec::new()
            )],
            "{main}"
        );
    }
}
