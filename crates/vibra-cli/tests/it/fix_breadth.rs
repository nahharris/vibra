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
const DUPLICATE: &str = "use @std.fs.DirReadText enduse\n\nuse @std.fs.FsError enduse\n\nuse @std.fs.RelativePath enduse\n\nproc read\n  takes {reader: DirReadText}\n  returns text: Result(Str FsError)\n  performs {DirReadText DirReadText}\n  do\n    let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet\n    return await DirReadText.read(reader at)\nendproc\n";

/// A module that reads the private representation of a type of `@std.iter`:
/// `@name.inaccessibleRepresentation`, related to the type's name there.
const PRIVATE: &str = "use @std.iter.MappedIter enduse\n\nfn f\n  takes {m: MappedIter(I32 I32)}\n  returns r: I32\n  visibility @public\n  do\n    let MappedIter(source = s f = g) be m endlet\n    return 1i32\nendfn\n";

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
        &[
            "edit",
            "plan",
            "[{kind = @format path = \"src/app/m.vib\"}]",
        ],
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

/// One rename of the guard's shapes: a label, the tree's modules, the
/// subject, the new name, and the module of the redeclaration it causes.
type Shape = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
    &'static str,
    &'static str,
);

/// `V2-TOOL-fix-rename-guard-shapes` (RB-02): the three renames that rebind
/// a name, through the command line with no test seam: onto a type
/// parameter beside a name error of another module, onto a parameter the
/// body calls, and onto a function of a `@tests` module. Each answers
/// `@command.diagnostics` with the plan and the `@name.redeclaration` that
/// states the binding it changes; nothing is refused.
#[test]
fn v2_tool_fix_rename_guard_shapes() {
    let shapes: [Shape; 3] = [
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

/// A module of `@app` whose `one` returns a sound value.
const ONE: &str =
    "fn one\n  returns n: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n";

/// The trees beside which a fact of one module is decided: no other module,
/// and another module with a name error, a type error, or a syntax error.
const ELSEWHERE: [(&str, Option<&str>); 4] = [
    ("clean", None),
    (
        "name-error",
        Some(
            "fn bad\n  returns n: I32\n  visibility @public\n  do\n    return missing()\nendfn\n",
        ),
    ),
    (
        "type-error",
        Some(
            "fn bad\n  returns n: I32\n  visibility @public\n  do\n    return \"x\"\nendfn\n",
        ),
    ),
    (
        "syntax-error",
        Some(
            "fn bad\n  returns n: I32\n  visibility @public\n  do\n    return (1i32\nendfn\n",
        ),
    ),
];

/// A tree of `files`, with `src/app/bad.vib` holding `other` when given.
fn beside(label: &str, files: &[(&str, &str)], other: Option<&str>) -> TempDir {
    let mut all = files.to_vec();
    if let Some(text) = other {
        all.push(("src/app/bad.vib", text));
    }
    TempDir::project(label, LIBRARY, &all)
}

/// The diagnostics of `diagnostics` of `code` whose primary span is
/// `start..end` of `source`.
fn at<'a>(
    diagnostics: &'a [Value],
    code: &str,
    source: &str,
    (start, end): (u64, u64),
) -> Vec<&'a Value> {
    diagnostics
        .iter()
        .filter(|diagnostic| {
            diagnostic["code"] == code
                && diagnostic["primarySpan"]["sourceId"] == source
                && diagnostic["primarySpan"]["start"] == start
                && diagnostic["primarySpan"]["end"] == end
        })
        .collect()
}

/// `ATK-fix-breadth-missing-import-beside-errors` (RB-13): a test module with
/// no import of `@std.assert` is `@module.missingRequiredImport` at its first
/// test's name, with its one safe fix, whatever another module holds: a
/// fact of the module's own forms and of what its imports resolve to.
#[test]
fn atk_fix_breadth_missing_import_beside_errors() {
    for (label, other) in ELSEWHERE {
        let tree = beside(
            label,
            &[
                ("src/app/m.vib", ONE),
                ("tests/t.vib", "test \"t\" do endtest\n"),
            ],
            other,
        );
        let (code, diagnostics) = checked(&tree);
        assert_eq!(code, 1, "{label}");
        let found = at(
            &diagnostics,
            "@module.missingRequiredImport",
            "tests/t.vib",
            (5, 8),
        );
        assert_eq!(found.len(), 1, "{label}: {diagnostics:?}");
        assert_eq!(
            found[0]["fixes"].as_array().map(Vec::len),
            Some(1),
            "{label}: {diagnostics:?}"
        );
    }
}

/// `ATK-fix-breadth-missing-import-lint` (RB-13): the test that uses
/// `assert` with no import of `@std.assert` has the diagnostic and its fix,
/// and one `lint --write` inserts the import, after which the module is
/// accepted.
#[test]
fn atk_fix_breadth_missing_import_lint() {
    let tree = TempDir::project(
        "rb13-lint",
        LIBRARY,
        &[
            ("src/app/m.vib", ONE),
            (
                "tests/t.vib",
                "use @app.m enduse\n\ntest \"t\"\n  do\n    assert.equal(1i32 m.one())\nendtest\n",
            ),
        ],
    );
    let (code, document) = json_line(&tree, &["lint", "--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(
        tree.read("tests/t.vib"),
        "use @app.m enduse\n\nuse @std.assert enduse\n\ntest \"t\"\n  do\n    assert.equal(1i32 m.one())\nendtest\n"
    );
    assert_eq!(checked(&tree), (0, Vec::new()));
}

/// The test module of the review's `edit imports` probe.
const IMPORTS_TEST: &str = "use @std.assert enduse\n\nuse @app.ok enduse\n\ntest \"only here\"\n  do\n    let k be ok.one() endlet\nendtest\n";

/// `V2-TOOL-fix-imports-beside-errors` (RB-04): the plan of `edit imports
/// tests/t.vib` is the same in a clean tree and beside a name error, a type
/// error, or a syntax error of another module: the import of `@std.assert`,
/// whose removal the check reports, is kept, and the block is sorted. Each
/// write leaves that block.
#[test]
fn v2_tool_fix_imports_beside_errors() {
    let sorted = "use @app.ok enduse\n\nuse @std.assert enduse\n\ntest \"only here\"\n  do\n    let k be ok.one() endlet\nendtest\n";
    let mut plans = Vec::new();
    for (label, other) in ELSEWHERE {
        let tree = beside(
            label,
            &[("src/app/ok.vib", ONE), ("tests/t.vib", IMPORTS_TEST)],
            other,
        );
        let (_, document) = json_line(&tree, &["edit", "imports", "tests/t.vib"]);
        let edits = document["payload"]["plan"]["edits"].clone();
        assert_eq!(
            edits.as_array().map(Vec::len),
            Some(1),
            "{label}: {document}"
        );
        assert_eq!(edits[0]["path"], "tests/t.vib", "{label}");
        assert_eq!(edits[0]["replacement"], sorted, "{label}");
        plans.push((label, edits));
        json_line(&tree, &["edit", "imports", "tests/t.vib", "--write"]);
        assert_eq!(tree.read("tests/t.vib"), sorted, "{label}");
    }
    for (label, edits) in &plans {
        assert_eq!(edits, &plans[0].1, "{label}");
    }
}

/// `ATK-fix-breadth-missing-import-assert-bound` (RB-12): where the test
/// module already binds `assert`, the import the fix would write binds a
/// name the module binds, so the diagnostic offers no fix: `check` reports
/// it with `fixes` empty, `lint` answers `plan: null`, and `lint --write`
/// leaves the tree unchanged.
#[test]
fn atk_fix_breadth_missing_import_assert_bound() {
    let test = "use @app.ok enduse\n\nfn assert\n  returns n: I32\n  do\n    return ok.one()\nendfn\n\ntest \"t\"\n  do\n    let k be assert() endlet\nendtest\n";
    let tree = TempDir::project(
        "rb12-bound",
        LIBRARY,
        &[("src/app/ok.vib", ONE), ("tests/t.vib", test)],
    );
    let (code, diagnostics) = checked(&tree);
    assert_eq!(code, 1);
    assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
    assert_eq!(
        at(
            &diagnostics,
            "@module.missingRequiredImport",
            "tests/t.vib",
            (84, 87)
        )
        .len(),
        1,
        "{diagnostics:?}"
    );
    assert!(
        diagnostics[0]["fixes"].as_array().is_none_or(Vec::is_empty),
        "{diagnostics:?}"
    );
    let (lint_code, linted) = json_line(&tree, &["lint"]);
    assert_eq!(lint_code, 1, "{linted}");
    assert_eq!(linted["payload"]["plan"], Value::Null, "{linted}");
    json_line(&tree, &["lint", "--write"]);
    assert_eq!(tree.read("tests/t.vib"), test);
}

/// The project file of the package `util`, a library `@util`.
const UTIL_PROJECT: &str = "{format = @project.v2 package = {name = \"util\" version = \"0.1.0\"} targets = [{name = @util kind = @lib root = \"src/util\"}] dependencies = [=]}\n";

/// The module `@util.n`, whose `one` the rename renames.
const UTIL_N: &str =
    "fn one\n  returns r: I32\n  visibility @public\n  do\n    return 1i32\nendfn\n";

/// A module that calls `n.one` of `@util`, named `name`.
fn caller(name: &str) -> String {
    format!(
        "use @util.n enduse\n\nfn {name}\n  returns r: I32\n  visibility @public\n  do\n    return n.one()\nendfn\n"
    )
}

/// `V2-TOOL-fix-rename-path-dependency` (RB-06): a declaration of the
/// library of a `@path` dependency beneath the root is a declaration of a
/// local unit: its rename edits the dependency's module and every token of
/// the local units bound to it, and `check` of the result accepts.
#[test]
fn v2_tool_fix_rename_path_dependency() {
    let app = caller("two");
    let tree = TempDir::project(
        "rb06-path",
        "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [\"util\" = {kind = @path path = \"util\"}]}",
        &[
            ("util/project.vibon", UTIL_PROJECT),
            ("util/src/util/n.vib", UTIL_N),
            ("src/app/m.vib", &app),
        ],
    );
    let (code, document) =
        json_line(&tree, &["edit", "rename", "@util.n.one", "uno", "--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["payload"]["applied"], true);
    assert_eq!(
        tree.read("util/src/util/n.vib"),
        UTIL_N.replace("fn one", "fn uno")
    );
    assert_eq!(
        tree.read("src/app/m.vib"),
        app.replace("n.one()", "n.uno()")
    );
    assert_eq!(checked(&tree), (0, Vec::new()));
}

/// `V2-TOOL-fix-rename-path-dependency-chain` (RB-06): a second `@path`
/// dependency that imports the first is a local unit too: the rename edits
/// its module with the first's and the root's, and `check` accepts.
#[test]
fn v2_tool_fix_rename_path_dependency_chain() {
    let app = caller("two");
    let more = caller("three");
    let tree = TempDir::project(
        "rb06-chain",
        "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"}] dependencies = [\"more\" = {kind = @path path = \"more\"} \"util\" = {kind = @path path = \"util\"}]}",
        &[
            ("util/project.vibon", UTIL_PROJECT),
            ("util/src/util/n.vib", UTIL_N),
            (
                "more/project.vibon",
                "{format = @project.v2 package = {name = \"more\" version = \"0.1.0\"} targets = [{name = @more kind = @lib root = \"src/more\"}] dependencies = [\"util\" = {kind = @path path = \"../util\"}]}\n",
            ),
            ("more/src/more/k.vib", &more),
            ("src/app/m.vib", &app),
        ],
    );
    let (code, document) =
        json_line(&tree, &["edit", "rename", "@util.n.one", "uno", "--write"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        tree.read("util/src/util/n.vib"),
        UTIL_N.replace("fn one", "fn uno")
    );
    assert_eq!(
        tree.read("more/src/more/k.vib"),
        more.replace("n.one()", "n.uno()")
    );
    assert_eq!(
        tree.read("src/app/m.vib"),
        app.replace("n.one()", "n.uno()")
    );
    assert_eq!(checked(&tree), (0, Vec::new()));
}

/// `V2-TOOL-fix-rename-path-dependency-voids` (RB-06): an approval pins
/// every source of a dependency unit, so the rename of a declaration of a
/// `@path` dependency voids it, and the plan's `voids` names it with the
/// changed file as its cause.
#[test]
fn v2_tool_fix_rename_path_dependency_voids() {
    let tree = TempDir::project(
        "rb06-voids",
        "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @lib root = \"src/app\"} {name = @hello kind = @bin root = \"src/hello\" entry = @hello.main.main effects = [] grants = [=]}] dependencies = [\"util\" = {kind = @path path = \"util\"}]}",
        &[
            ("util/project.vibon", UTIL_PROJECT),
            ("util/src/util/n.vib", UTIL_N),
            ("src/app/m.vib", &caller("two")),
            (
                "src/hello/main.vib",
                "use @std.process.ExitCode enduse\n\nproc main returns code: ExitCode do return ExitCode(0u8) endproc\n",
            ),
        ],
    );
    let (approved, approval) =
        crate::approve::approve_in(tree.path(), &["@hello", "--write"]);
    assert_eq!(approved, 0, "{approval}");
    // The tree holds an approval: the envelope is read with this reader.
    let outcome = crate::support::run_in(
        tree.path(),
        &["--format", "json", "edit", "rename", "@util.n.one", "uno"],
    );
    let document = crate::support::single_document(&outcome.stdout);
    assert_eq!(outcome.code, 0, "{document}");
    let voids = document["payload"]["plan"]["voids"]
        .as_array()
        .unwrap_or_else(|| panic!("no voids in {document}"));
    assert_eq!(voids.len(), 1, "{document}");
    assert_eq!(voids[0]["target"], "@hello");
    assert_eq!(
        voids[0]["causes"],
        serde_json::json!([{"kind": "@file", "subject": "util/src/util/n.vib"}])
    );
}

/// The project file of a package `t` with one binary target `@app` whose
/// `entry` and `effects` are `entry` and `effects`, in canonical form.
fn canonical_project(entry: &str, effects: &str) -> String {
    format!(
        "{{\n  format = @project.v2\n  package = {{name = \"t\" version = \"0.1.0\"}}\n  targets = [\n    {{\n      name = @app\n      kind = @bin\n      root = \"src/app\"\n      entry = {entry}\n      effects = {effects}\n      grants = [=]\n    }}\n  ]\n  dependencies = [=]\n}}\n"
    )
}

/// The review's project file of that target, on one line: not canonical.
const ONE_LINE_PROJECT: &str = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main effects = [] grants = [=]}] dependencies = [=]}";

/// The review's entry module.
const ENTRY: &str = "use @std.process.ExitCode enduse\n\nproc main\n  returns code: ExitCode\n  visibility @public\n  do\n    return ExitCode(0u8)\nendproc\n";

/// The paths of the documents of the plan of `document`.
fn planned_paths(document: &Value) -> Vec<String> {
    document["payload"]["plan"]["documents"]
        .as_array()
        .unwrap_or_else(|| panic!("no plan in {document}"))
        .iter()
        .map(|planned| planned["path"].as_str().expect("a path").to_owned())
        .collect()
}

/// `V2-TOOL-fix-rename-entry` (RB-18): the `entry` atom of a target resolves
/// to the declaration it names, so it is a token bound to the renamed
/// identity: the rename rewrites it in the project file with the
/// declaration's name, the plan holds both documents with no resulting
/// diagnostic, and `check` of the result accepts.
#[test]
fn v2_tool_fix_rename_entry() {
    let project = canonical_project("@app.main.main", "[]");
    let tree = TempDir::project(
        "rb18-entry",
        project.trim_end(),
        &[("src/app/main.vib", ENTRY)],
    );
    let (code, document) =
        json_line(&tree, &["edit", "rename", "@app.main.main", "start"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(resulting(&document), Vec::<Value>::new());
    assert_eq!(
        planned_paths(&document),
        ["project.vibon", "src/app/main.vib"]
    );
    let (written, _) = json_line(
        &tree,
        &["edit", "rename", "@app.main.main", "start", "--write"],
    );
    assert_eq!(written, 0);
    assert_eq!(
        tree.read("project.vibon"),
        canonical_project("@app.main.start", "[]")
    );
    assert_eq!(
        tree.read("src/app/main.vib"),
        ENTRY.replace("proc main", "proc start")
    );
    assert_eq!(checked(&tree), (0, Vec::new()));
}

/// `V2-TOOL-fix-rename-entry-whole-document` (RB-18): in the review's
/// project file, which is not in canonical form, the plan states the whole
/// document as changed, as an `edit fix` there does: one edit from offset 0
/// whose replacement is the canonical file with the renamed entry.
#[test]
fn v2_tool_fix_rename_entry_whole_document() {
    let tree = TempDir::project(
        "rb18-whole",
        ONE_LINE_PROJECT,
        &[("src/app/main.vib", ENTRY)],
    );
    let (code, document) =
        json_line(&tree, &["edit", "rename", "@app.main.main", "start"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(resulting(&document), Vec::<Value>::new());
    let edits = document["payload"]["plan"]["edits"]
        .as_array()
        .expect("edits")
        .iter()
        .filter(|edit| edit["path"] == "project.vibon")
        .collect::<Vec<_>>();
    assert_eq!(edits.len(), 1, "{document}");
    assert_eq!(edits[0]["span"]["start"], 0);
    assert_eq!(edits[0]["span"]["end"], ONE_LINE_PROJECT.len());
    assert_eq!(
        edits[0]["replacement"],
        canonical_project("@app.main.start", "[]")
    );
}

/// `V2-TOOL-fix-rename-entry-voids` (RB-18): with a current approval of the
/// target, the rename's `voids` names it with the causes a fresh `check` of
/// the written tree states.
#[test]
fn v2_tool_fix_rename_entry_voids() {
    let project = canonical_project("@app.main.main", "[]");
    let tree = TempDir::project(
        "rb18-voids",
        project.trim_end(),
        &[("src/app/main.vib", ENTRY)],
    );
    let (approved, approval) =
        crate::approve::approve_in(tree.path(), &["@app", "--write"]);
    assert_eq!(approved, 0, "{approval}");
    // The tree holds an approval: each envelope is read with this reader.
    let run = |arguments: &[&str]| {
        let mut line = vec!["--format", "json"];
        line.extend_from_slice(arguments);
        let outcome = crate::support::run_in(tree.path(), &line);
        (
            outcome.code,
            crate::support::single_document(&outcome.stdout),
        )
    };
    let (code, document) =
        run(&["edit", "rename", "@app.main.main", "start", "--write"]);
    assert_eq!(code, 0, "{document}");
    let voids = document["payload"]["plan"]["voids"].clone();
    assert_eq!(voids.as_array().map(Vec::len), Some(1), "{document}");
    let (_, fresh) = run(&["check"]);
    let stated = fresh["approvals"]
        .as_array()
        .expect("approvals")
        .iter()
        .find(|state| state["target"] == "@app")
        .unwrap_or_else(|| panic!("no state of @app in {fresh}"))
        .clone();
    assert_eq!(stated["state"], "@stale", "{fresh}");
    assert_eq!(voids[0]["identity"], stated["identity"]);
    assert_eq!(voids[0]["causes"], stated["causes"], "{document}\n{fresh}");
}

/// The entry module of a target whose ceiling names a local operation
/// interface `Log`.
const LOGGING: &str = "use @std.process.ExitCode enduse\n\ninterface Log\n  proc append takes {log: Self entry: Str} returns done: Void endproc\nendinterface\n\ntype Memory of {lines: List(Str)}\n  impl Log\n    proc append takes {log: Self entry: Str} returns done: Void do return void endproc\n  endimpl\nendtype\n\nlet memory: Memory be Memory(lines = []) endlet\nproc main returns code: ExitCode performs {Log} do\n  await Log.append(memory \"start\")\n  return ExitCode(0u8)\nendproc\n";

/// `V2-TOOL-fix-rename-effects-entry` (RB-18): an entry of a target's
/// `effects` list resolves to the operation interface it names, so the
/// rename of that interface rewrites it, and `check` of the result accepts.
#[test]
fn v2_tool_fix_rename_effects_entry() {
    let project = canonical_project("@app.main.main", "[@app.main.Log]");
    let tree = TempDir::project(
        "rb18-effects",
        project.trim_end(),
        &[("src/app/main.vib", LOGGING)],
    );
    let (code, document) = json_line(
        &tree,
        &["edit", "rename", "@app.main.Log", "Journal", "--write"],
    );
    assert_eq!(code, 0, "{document}");
    assert_eq!(resulting(&document), Vec::<Value>::new());
    assert_eq!(
        tree.read("project.vibon"),
        canonical_project("@app.main.main", "[@app.main.Journal]")
    );
    assert_eq!(checked(&tree), (0, Vec::new()));
}

/// A module of the review's `edit plan` probe whose imports are out of order
/// and one unused.
const UNSORTED: &str = "use @std.fs.DirList enduse\n\nuse @app.ok enduse\n\nfn two\n  returns n: I32\n  visibility @public\n  do\n    return ok.one()\nendfn\n";

/// A module of that probe whose imports need no change.
const SORTED: &str = "use @app.ok enduse\n\nfn two\n  returns n: I32\n  visibility @public\n  do\n    return ok.one()\nendfn\n";

/// The review's three-module tree of the `edit plan` probe.
fn slots_tree(label: &str) -> TempDir {
    TempDir::project(
        label,
        LIBRARY,
        &[
            ("src/app/ok.vib", ONE),
            ("src/app/m.vib", UNSORTED),
            ("src/app/s.vib", SORTED),
        ],
    )
}

/// The plan of `first` and `second`, in that order, as `edit plan` reads it.
fn pair(first: &str, second: &str) -> String {
    format!("[{first} {second}]")
}

/// `V2-TOOL-fix-imports-insert-composed` (RB-20): an insert of a function
/// into a module and `imports` of that module name different slots, the
/// place of the module's items and its import block, whatever the block
/// holds: each plan of the two, in either order, is valid and its write
/// holds the new function and the organized block. An insert beside a
/// `replace` of a body of the same module is valid too.
#[test]
fn v2_tool_fix_imports_insert_composed() {
    let four = "fn four\n  returns n: I32\n  do\n    return 4i32\nendfn\n";
    let organized = format!(
        "use @app.ok enduse\n\nfn two\n  returns n: I32\n  visibility @public\n  do\n    return ok.one()\nendfn\n\n{four}"
    );
    for (module, path) in [("@app.m", "src/app/m.vib"), ("@app.s", "src/app/s.vib")] {
        let insert = format!(
            "{{kind: @insert subject: {module} text: \"fn four returns n: I32 do return 4i32 endfn\"}}"
        );
        let imports = format!("{{kind = @imports path = \"{path}\"}}");
        for (order, plan) in [
            ("insert first", pair(&insert, &imports)),
            ("imports first", pair(&imports, &insert)),
        ] {
            let tree = slots_tree("rb20-composed");
            let (code, document) =
                json_line(&tree, &["edit", "plan", &plan, "--write"]);
            assert_eq!(code, 0, "{path}, {order}: {document}");
            assert_eq!(document["result"], "@command.ok", "{path}, {order}");
            assert_eq!(tree.read(path), organized, "{path}, {order}");
        }
    }
    let tree = slots_tree("rb20-replace");
    let plan = pair(
        "{kind: @insert subject: @app.m text: \"fn four returns n: I32 do return 4i32 endfn\"}",
        "{kind = @replace subject = @app.m.two.do text = \"return 2i32\"}",
    );
    let (code, document) = json_line(&tree, &["edit", "plan", &plan]);
    assert_eq!(code, 0, "{document}");
}

/// `V2-TOOL-fix-imports-insert-use-invalid` (RB-20): an insert whose text
/// holds a `use` writes into the import block, the slot `imports` names, so
/// the two overlap: `@tool.invalidPlan` beside a block that changes and
/// beside one that does not, in either order, with nothing written.
#[test]
fn v2_tool_fix_imports_insert_use_invalid() {
    for (module, path, text) in [
        ("@app.m", "src/app/m.vib", UNSORTED),
        ("@app.s", "src/app/s.vib", SORTED),
    ] {
        let insert = format!(
            "{{kind = @insert subject = {module} text = \"use @std.fs.FsError enduse\"}}"
        );
        let imports = format!("{{kind = @imports path = \"{path}\"}}");
        for (order, plan) in [
            ("insert first", pair(&insert, &imports)),
            ("imports first", pair(&imports, &insert)),
        ] {
            let tree = slots_tree("rb20-use");
            let (code, document) =
                json_line(&tree, &["edit", "plan", &plan, "--write"]);
            assert_eq!(code, 1, "{path}, {order}: {document}");
            let codes = document["diagnostics"]
                .as_array()
                .expect("diagnostics")
                .iter()
                .map(|diagnostic| {
                    diagnostic["code"].as_str().unwrap_or_default().to_owned()
                })
                .collect::<Vec<_>>();
            assert_eq!(codes, ["@tool.invalidPlan"], "{path}, {order}: {document}");
            assert_eq!(tree.read(path), text, "{path}, {order}");
        }
    }
}
