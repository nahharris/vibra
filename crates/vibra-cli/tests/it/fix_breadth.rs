//! The fixes of the breadth review, part a (M3 step 38): the edits. Each row
//! is a probe of `docs/roadmap/v0.0.2/m3/evidence/review-breadth.md` run
//! through the built tool on a tree the test writes, expected as the
//! chapters and the integrator's rulings state it
//! (`docs/spec/05-tooling.md`, "Transactional edit plans" and "Versioned
//! envelope and results"; `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q45).

use serde_json::Value;

use crate::support::{LIBRARY, TempDir, envelope_in};

/// The one envelope of `arguments` in `tree`, in JSON format, which must
/// validate, and the exit code.
fn json_line(tree: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json"];
    line.extend_from_slice(arguments);
    envelope_in(tree.path(), &line)
}

/// The plan's resulting diagnostics of `document`.
fn resulting(document: &Value) -> Vec<Value> {
    document["payload"]["plan"]["resultingDiagnostics"]
        .as_array()
        .unwrap_or_else(|| panic!("no plan in {document}"))
        .clone()
}

/// The diagnostics `check` renders for `tree`, with its exit code.
fn checked(tree: &TempDir) -> (i32, Vec<Value>) {
    let (code, document) = json_line(tree, &["check"]);
    let diagnostics = document["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .clone();
    (code, diagnostics)
}

/// A module whose `other` returns a sound value.
const SOUND: &str =
    "fn other\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n";

/// A module whose `other` names a member a builtin type does not have, so
/// its diagnostic is related to a source of the standard library, and a
/// sound `two`.
const MISTAKE: &str = "fn other\n  returns n: I32\n  visibility @public\n  do\n    return I32.first(5i32)\nendfn\n\nfn two\n  returns n: I32\n  visibility @public\n  do\n    return 2i32\nendfn\n";

/// A module whose row names one interface twice: `@effect.duplicateRoot`,
/// with its safe fix.
const DUPLICATE: &str = "use @std.fs.DirReadText enduse\n\nuse @std.fs.FsError enduse\n\nuse @std.fs.RelativePath enduse\n\nproc read\n  takes {reader: DirReadText}\n  returns text: Result(Str FsError)\n  performs {DirReadText DirReadText}\n  do\n    let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet\n    return await DirReadText.read(reader at)\nendproc\n";

/// A module that reads the private representation of a type of `@std.iter`:
/// `@name.inaccessibleRepresentation`, related to the type's name there.
const PRIVATE: &str = "use @std.iter.MappedIter enduse\n\nfn f\n  takes {m: MappedIter(I32 I32)}\n  returns r: I32\n  visibility @public\n  do\n    let MappedIter(source: s f: g) be m endlet\n    return 1i32\nendfn\n";

/// Asserts that `document` answers a plan whose result has `expected`, the
/// diagnostics `check` renders for that result, and no trap.
fn answers_the_check(label: &str, code: i32, document: &Value, expected: &[Value]) {
    assert_eq!(code, 1, "{label}: {document}");
    assert_eq!(document["result"], "@command.diagnostics", "{label}");
    assert_eq!(document["status"], "refuted", "{label}");
    let resulting = resulting(document);
    assert_eq!(resulting, expected, "{label}");
    assert!(
        resulting.iter().any(|diagnostic| {
            diagnostic["related"].as_array().is_some_and(|related| {
                related.iter().any(|entry| {
                    entry["span"]["sourceId"]
                        .as_str()
                        .is_some_and(|source| source.starts_with("@std."))
                })
            })
        }),
        "{label}: a related span in the standard library: {document}"
    );
}

/// `ATK-fix-breadth-render-std-related` (RB-01): a `replace` whose result
/// names a member `I32` does not have answers `@command.diagnostics` with
/// the plan, its resulting diagnostic rendered as `check` renders it for the
/// written tree, its related span in `@std.builtin` included.
#[test]
fn atk_fix_breadth_render_std_related() {
    let tree = TempDir::project("rb01-replace", LIBRARY, &[("src/app/m.vib", SOUND)]);
    let (code, preview) = json_line(
        &tree,
        &[
            "edit",
            "replace",
            "@app.m.other.do",
            "\"return I32.first(5i32)\"",
        ],
    );
    let (written_code, written) = json_line(
        &tree,
        &[
            "edit",
            "replace",
            "@app.m.other.do",
            "\"return I32.first(5i32)\"",
            "--write",
        ],
    );
    let (check_code, expected) = checked(&tree);
    assert_eq!(check_code, 1);
    answers_the_check("preview", code, &preview, &expected);
    answers_the_check("write", written_code, &written, &expected);
    assert_eq!(written["payload"]["applied"], true);
    assert_eq!(written["diagnostics"].as_array(), Some(&expected));
}

/// `ATK-fix-breadth-render-std-related-tree` (RB-01): in a tree that holds
/// that mistake, `rename`, `imports`, a `@format` plan, and a written
/// `replace` of a sound declaration each answer `@command.diagnostics` with
/// the plan and the diagnostic `check` renders; the write states `applied:
/// true` and writes.
#[test]
fn atk_fix_breadth_render_std_related_tree() {
    let lines: [&[&str]; 4] = [
        &["edit", "rename", "@app.m.two", "second"],
        &["edit", "imports", "src/app/m.vib"],
        &["edit", "plan", "[{kind: @format path: \"src/app/m.vib\"}]"],
        &[
            "edit",
            "replace",
            "@app.m.two.do",
            "\"return 3i32\"",
            "--write",
        ],
    ];
    for line in lines {
        let tree =
            TempDir::project("rb01-tree", LIBRARY, &[("src/app/m.vib", MISTAKE)]);
        let (check_code, expected) = checked(&tree);
        assert_eq!(check_code, 1);
        let (code, document) = json_line(&tree, line);
        answers_the_check(&line.join(" "), code, &document, &expected);
        if line.contains(&"--write") {
            assert_eq!(document["payload"]["applied"], true, "{document}");
            assert!(tree.read("src/app/m.vib").contains("return 3i32"));
            assert_eq!(checked(&tree).1, expected);
        }
    }
}

/// `ATK-fix-breadth-render-std-related-lint` (RB-01): `lint` renders its
/// plan through the same function; beside that mistake the plan of the
/// repeated root's fix is answered, previewed and written, with the
/// diagnostic `check` renders for the result.
#[test]
fn atk_fix_breadth_render_std_related_lint() {
    let tree = TempDir::project(
        "rb01-lint",
        LIBRARY,
        &[("src/app/m.vib", PRIVATE), ("src/app/r.vib", DUPLICATE)],
    );
    let (code, preview) = json_line(&tree, &["lint"]);
    let (written_code, written) = json_line(&tree, &["lint", "--write"]);
    let (check_code, expected) = checked(&tree);
    assert_eq!(check_code, 1);
    answers_the_check("lint", code, &preview, &expected);
    answers_the_check("lint --write", written_code, &written, &expected);
    assert_eq!(written["payload"]["applied"], true);
    assert!(
        tree.read("src/app/r.vib")
            .contains("performs {DirReadText}\n")
    );
}

/// The codes and sources of the plan's resulting diagnostics of `document`.
fn resulting_codes(document: &Value) -> Vec<(String, String)> {
    resulting(document)
        .iter()
        .map(|diagnostic| {
            (
                diagnostic["code"].as_str().expect("a code").to_owned(),
                diagnostic["primarySpan"]["sourceId"]
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            )
        })
        .collect()
}

/// `V2-TOOL-fix-rename-guard-shapes` (RB-02): the three renames that rebind
/// a name, through the command line with no test seam: onto a type
/// parameter beside a name error of another module, onto a parameter the
/// body calls, and onto a function of a `@tests` module. Each answers
/// `@command.diagnostics` with the plan and the `@name.redeclaration` that
/// states the binding it changes; nothing is refused.
#[test]
fn v2_tool_fix_rename_guard_shapes() {
    let shapes: [(&str, &[(&str, &str)], &str, &str, &str); 3] = [
        (
            "type-parameter",
            &[
                (
                    "src/app/box.vib",
                    "type Thing of I32\n  visibility @public\nendtype\n\nfn keep(T)\n  takes {value: T other: Thing}\n  returns same: T\n  visibility @public\n  do\n    return value\nendfn\n\nfn make\n  returns thing: Thing\n  visibility @public\n  do\n    return Thing(1i32)\nendfn\n",
                ),
                (
                    "src/app/other.vib",
                    "fn broken\n  returns n: I32\n  visibility @public\n  do\n    return missing(1i32)\nendfn\n",
                ),
            ],
            "@app.box.Thing",
            "T",
            "src/app/box.vib",
        ),
        (
            "local-capture",
            &[(
                "src/app/m.vib",
                "fn helper\n  takes {n: I32}\n  returns r: I32\n  visibility @public\n  do\n    return n\nendfn\n\nfn user\n  takes {x: Fn({I32} I32)}\n  returns r: I32\n  visibility @public\n  do\n    return helper(x(1i32))\nendfn\n",
            )],
            "@app.m.helper",
            "x",
            "src/app/m.vib",
        ),
        (
            "tests-only",
            &[
                (
                    "src/app/m.vib",
                    "fn one\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n",
                ),
                (
                    "tests/t.vib",
                    "use @std.assert enduse\n\nuse @app.m.one enduse\n\nfn two\n  returns n: I32\n  do\n    return 2i32\nendfn\n\ntest \"t\"\n  do\n    assert.equal(I32.add(one() 1i32) two())\nendtest\n",
                ),
            ],
            "@app.m.one",
            "two",
            "tests/t.vib",
        ),
    ];
    for (label, files, subject, name, source) in shapes {
        let tree = TempDir::project(label, LIBRARY, files);
        let (code, document) = json_line(&tree, &["edit", "rename", subject, name]);
        assert_eq!(code, 1, "{label}: {document}");
        assert_eq!(document["result"], "@command.diagnostics", "{label}");
        assert_eq!(document["diagnostics"], serde_json::json!([]), "{label}");
        assert!(
            resulting_codes(&document)
                .contains(&("@name.redeclaration".to_owned(), source.to_owned())),
            "{label}: {document}"
        );
    }
}

/// The cases of the tooling commands.
fn cases() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/TOOL")
}

/// Copies the directory `from` and everything below it to `to`.
fn copy_directory(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// A temporary copy of the tree of the case `case`.
fn case_tree(case: &str) -> TempDir {
    let directory = TempDir::new(&format!("fix-breadth-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// `V2-TOOL-fix-rename-alias-and-bare`, `V2-TOOL-fix-rename-alias-alone`,
/// `V2-TOOL-fix-rename-two-aliases`, `V2-TOOL-fix-rename-alias-and-path`
/// (RB-03): a token is rewritten exactly when it is bound to the renamed
/// type through a name the rename changes. A reference through an import
/// with no alias and a path reference are renamed; an alias stays, and the
/// locator of its import is renamed. Each write is `@command.ok`, and
/// `check` of the result accepts.
#[test]
fn v2_tool_fix_rename_aliases() {
    let expected = [
        (
            "V2-TOOL-fix-rename-alias-and-bare",
            "use @app.model.Person enduse\n\nuse @app.model.Person as U enduse\n\nfn one\n  takes {u: Person}\n  returns v: U\n  visibility @public\n  do\n    return u\nendfn\n",
        ),
        (
            "V2-TOOL-fix-rename-alias-alone",
            "use @app.model.Person as U enduse\n\nfn one\n  takes {u: U}\n  returns v: U\n  visibility @public\n  do\n    return u\nendfn\n",
        ),
        (
            "V2-TOOL-fix-rename-two-aliases",
            "use @app.model.Person as U enduse\n\nuse @app.model.Person as W enduse\n\nfn one\n  takes {u: U}\n  returns v: W\n  visibility @public\n  do\n    return u\nendfn\n",
        ),
        (
            "V2-TOOL-fix-rename-alias-and-path",
            "use @app.model enduse\n\nuse @app.model.Person as U enduse\n\nfn one\n  takes {u: U}\n  returns v: model.Person\n  visibility @public\n  do\n    return u\nendfn\n",
        ),
    ];
    for (case, text) in expected {
        let tree = case_tree(case);
        let (code, document) = json_line(
            &tree,
            &["edit", "rename", "@app.model.User", "Person", "--write"],
        );
        assert_eq!(code, 0, "{case}: {document}");
        assert_eq!(document["result"], "@command.ok", "{case}");
        assert_eq!(document["payload"]["applied"], true, "{case}");
        assert_eq!(tree.read("src/app/a.vib"), text, "{case}");
        assert_eq!(
            tree.read("src/app/model.vib"),
            "type Person of I32\n  visibility @public\nendtype\n",
            "{case}"
        );
        assert_eq!(checked(&tree), (0, Vec::new()), "{case}");
    }
}
