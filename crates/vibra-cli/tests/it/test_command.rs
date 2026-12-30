//! `vibra test [TEST]` through the command line, each on a confined project
//! tree. Expectations come from the tooling chapter, "Tests and selection",
//! "Versioned envelope and results", and "Command payloads"; spans are byte
//! offsets counted by hand in the sources below.

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, codes, envelope_in, run_in};

/// `src/app/math.vib`: the library function the tests call.
const MATH: &str = "fn add\n  takes {left: I32 right: I32}\n  returns sum: I32\n  \
                    visibility @public\n  do\n    return I32.add(left right)\nendfn\n";

/// The imports of every test module that calls `math.add`: 46 bytes, so its
/// first test starts at byte 46, on line 5.
const PREAMBLE: &str = "use @std.assert enduse\n\nuse @app.math enduse\n\n";

const ADDS: &str = "test \"adds\" do assert.equal(3i32 math.add(1i32 2i32)) endtest\n";

const ADDS_WRONG: &str =
    "test \"adds\" do assert.equal(4i32 math.add(1i32 2i32)) endtest\n";

/// A test whose declaration closure reaches a form this checker does not
/// support: `pick`'s contract call on `T`, whose bound leaves `Item` open.
/// The call `Iter.next(source)` is 128 bytes into the text.
const UNAVAILABLE: &str = "interface Holder(T)\n  given {T: Iter}\n  fn pick\n    \
                           takes {holder: Self source: T}\n    returns found: I32\n    \
                           do\n      let _ be Iter.next(source) endlet\n      \
                           return 1i32\n  endfn\nendinterface\n\n\
                           type Box of I32\n  impl Holder(List(I32))\n  endimpl\nendtype\n\n\
                           test \"open\" do assert.equal(1i32 Holder.pick(Box(1i32) [1i32])) \
                           endtest\n";

/// A test that names the module `math` as a value: `math` is 26 bytes into
/// the test.
const MODULE_VALUE: &str = "test \"static\" do let _ be math endlet endtest\n";

/// A library project with `src/app/math.vib` and `files`.
fn project(label: &str, files: &[(&str, &str)]) -> TempDir {
    let mut all = vec![("src/app/math.vib", MATH)];
    all.extend_from_slice(files);
    TempDir::project(label, LIBRARY, &all)
}

/// The module `tests/math.vib` holding the preamble and `tests`.
fn math_tests(tests: &[&str]) -> String {
    let mut text = PREAMBLE.to_owned();
    text.push_str(&tests.join("\n"));
    text
}

fn test(root: &TempDir, arguments: &[&str]) -> (i32, Value) {
    let mut line = vec!["--format", "json", "test"];
    line.extend_from_slice(arguments);
    envelope_in(root.path(), &line)
}

fn counts(document: &Value) -> (u64, u64, u64) {
    let payload = &document["payload"];
    let count = |field: &str| payload[field].as_u64().expect("a count");
    (count("selected"), count("passed"), count("failed"))
}

fn names(document: &Value) -> Vec<String> {
    document["payload"]["tests"]
        .as_array()
        .expect("tests")
        .iter()
        .map(|item| item["name"].as_str().expect("name").to_owned())
        .collect()
}

fn results(document: &Value) -> Vec<Value> {
    document["payload"]["tests"]
        .as_array()
        .expect("tests")
        .iter()
        .map(|item| item["result"].clone())
        .collect()
}

#[test]
fn test_all_pass() {
    let root = project("test-pass", &[("tests/math.vib", &math_tests(&[ADDS]))]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["command"], "test");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(
        document["limits"],
        json!({"profile": "m1Default", "reached": [], "complete": true})
    );
    assert!(document["workspaceRevision"].is_string());
    assert_eq!(counts(&document), (1, 1, 0));
    assert_eq!(
        document["payload"]["tests"],
        json!([{
            "name": "@tests.math.\"adds\"",
            "result": "@test.passed",
            "failure": null,
            "trap": null,
            "auditTrace": [],
            "diagnostics": [],
            "status": "passed"
        }])
    );
}

#[test]
fn test_failure() {
    let root = project(
        "test-failure",
        &[("tests/math.vib", &math_tests(&[ADDS_WRONG]))],
    );
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.testFailed");
    assert_eq!(document["status"], "refuted");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(counts(&document), (1, 0, 1));
    let item = &document["payload"]["tests"][0];
    assert_eq!(item["result"], "@test.assertionFailed");
    assert_eq!(item["status"], "refuted");
    assert_eq!(item["trap"], Value::Null);
    assert_eq!(item["diagnostics"], json!([]));
    // The call `assert.equal(4i32 math.add(1i32 2i32))` is bytes 61..99, on
    // line 5 from column 16 to column 54.
    assert_eq!(
        item["failure"],
        json!({
            "kind": "assertion",
            "assertion": "assert.equal",
            "expected": "4i32",
            "actual": "3i32",
            "primarySpan": {
                "sourceId": "tests/math.vib", "start": 61, "end": 99,
                "startPosition": {"line": 5, "column": 16},
                "endPosition": {"line": 5, "column": 54}
            },
            "observationError": null
        })
    );
}

/// `tests/observe.vib`: `assert.equal` on two `Any` values holding closures.
/// Its imports take 24 bytes, so the test is line 3 from byte 24.
const OBSERVE: &str = "use @std.assert enduse\n\n\
                       test \"closures\" do \
                       let a: Any be fn takes {n: I32} returns m: I32 do return n endfn endlet \
                       let b: Any be fn takes {n: I32} returns m: I32 do return n endfn endlet \
                       assert.equal(a b) endtest\n";

#[test]
fn test_observation_error() {
    let root = project("test-observation", &[("tests/observe.vib", OBSERVE)]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.testFailed");
    assert_eq!(document["status"], "refuted");
    assert_eq!(counts(&document), (1, 0, 1));
    // The call `assert.equal(a b)` is bytes 187..204, on line 3 from column
    // 164 to column 181. Its operands are observed at `Any`, encoded `@any`.
    assert_eq!(codes(&document), ["@tool.unsupportedValue"]);
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "tests/observe.vib");
    assert_eq!((&span["start"], &span["end"]), (&json!(187), &json!(204)));
    let item = &document["payload"]["tests"][0];
    assert_eq!(item["name"], "@tests.observe.\"closures\"");
    assert_eq!(item["result"], "@test.assertionFailed");
    assert_eq!(item["status"], "refuted");
    assert_eq!(item["trap"], Value::Null);
    assert_eq!(item["diagnostics"], json!(["@tool.unsupportedValue"]));
    assert_eq!(
        item["failure"],
        json!({
            "kind": "observation",
            "assertion": "assert.equal",
            "expected": null,
            "actual": null,
            "primarySpan": {
                "sourceId": "tests/observe.vib", "start": 187, "end": 204,
                "startPosition": {"line": 3, "column": 164},
                "endPosition": {"line": 3, "column": 181}
            },
            "observationError": {
                "code": "@tool.unsupportedValue",
                "type": "@any",
                "origin": null
            }
        })
    );
}

#[test]
fn test_selector() {
    let other = "test \"other\" do assert.true(false) endtest\n";
    let root = project(
        "test-selector",
        &[("tests/math.vib", &math_tests(&[ADDS, other]))],
    );
    let (code, document) = test(&root, &["@tests.math.\"adds\""]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(counts(&document), (1, 1, 0));
    assert_eq!(names(&document), ["@tests.math.\"adds\""]);
    let (code, all) = test(&root, &[]);
    assert_eq!(code, 1);
    assert_eq!(counts(&all), (2, 1, 1));
}

#[test]
fn test_selector_escaped_name() {
    let escaped = "test \"a \\\"b\\\"\" do assert.true(true) endtest\n";
    let root = project(
        "test-escaped",
        &[("tests/math.vib", &math_tests(&[ADDS, escaped]))],
    );
    let selector = "@tests.math.\"a \\\"b\\\"\"";
    let (code, document) = test(&root, &[selector]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(counts(&document), (1, 1, 0));
    assert_eq!(names(&document), [selector]);
}

/// Invalid input: no snapshot, no diagnostics, the empty payload.
fn assert_invalid_input(code: i32, document: &Value) {
    assert_eq!(code, 2, "{document}");
    assert_eq!(document["result"], "@command.invalidInput");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(document["workspaceRevision"], Value::Null);
    assert_eq!(document["payload"], json!({}));
}

#[test]
fn test_selector_malformed() {
    let root = project(
        "test-malformed",
        &[("tests/math.vib", &math_tests(&[ADDS]))],
    );
    for selector in [
        "@tests.math:\"adds\"",
        "@tests.math:: \"adds\"",
        "@tests.math::adds",
        "@tests.math. \"adds\"",
        "@tests.math.(1)",
        "@tests.\"math\".\"adds\"",
        "@tests.math.\"adds\" ",
        "tests.math.\"adds\"",
    ] {
        let (code, document) = test(&root, &[selector]);
        assert_invalid_input(code, &document);
    }
}

/// `tests/main.vib` of the selector rows: two tests, `counts` first.
const MAIN_TESTS: &str = "use @std.assert enduse\n\n\
                          test \"counts\" do assert.true(true) endtest\n\n\
                          test \"other\" do assert.true(false) endtest\n";

/// `V2-TOOL-selector-atom-accepted`, through the command line: 05 "Tests
/// and selection", "A test selector is one atom". The operand
/// `@tests.main."counts"` selects the one test, and the item's `name` is the
/// same atom.
#[test]
fn test_selector_atom_accepted() {
    let root = project("selector-atom", &[("tests/main.vib", MAIN_TESTS)]);
    let (code, document) = test(&root, &["@tests.main.\"counts\""]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(counts(&document), (1, 1, 0));
    assert_eq!(names(&document), ["@tests.main.\"counts\""]);
    // Another spelling of the same atom selects the same test, named by the
    // canonical text.
    let (code, document) = test(&root, &["@tests.main.\"\\u{63}ounts\""]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(names(&document), ["@tests.main.\"counts\""]);
}

/// `V2-TOOL-selector-atom-old-form-invalid`: 05 "A malformed selector is
/// invalid input". The old form `@tests.main::"counts"` is no atom.
#[test]
fn test_selector_atom_old_form_invalid() {
    let root = project("selector-old-form", &[("tests/main.vib", MAIN_TESTS)]);
    let (code, document) = test(&root, &[r#"@tests.main::"counts""#]);
    assert_invalid_input(code, &document);
}

/// `V2-TOOL-selector-atom-word-last-invalid`: 05, "the test's name as a
/// string part". `@tests.main.counts` is an atom whose last part is a word.
#[test]
fn test_selector_atom_word_last_invalid() {
    let root = project("selector-word-last", &[("tests/main.vib", MAIN_TESTS)]);
    let (code, document) = test(&root, &["@tests.main.counts"]);
    assert_invalid_input(code, &document);
}

/// `V2-TOOL-selector-atom-not-tests-invalid`: 05, "the first is `tests`".
/// `@app.main."counts"` is an atom whose first part is not `tests`.
#[test]
fn test_selector_atom_not_tests_invalid() {
    let root = project("selector-not-tests", &[("tests/main.vib", MAIN_TESTS)]);
    let (code, document) = test(&root, &["@app.main.\"counts\""]);
    assert_invalid_input(code, &document);
}

/// `tests/main.vib` whose source writes atoms with a string part and with a
/// value part, in patterns and in arguments.
const ATOM_PARTS: &str = "use @std.assert enduse\n\n\
                          fn pick takes {key: Atom} returns r: I32 do match key \
                          case @key.\"a b\" return 1i32 case @key.(2) return 2i32 \
                          case _ return 0i32 endmatch endfn\n\n\
                          test \"parts\" do \
                          assert.equal(3i32 I32.add(pick(@key.\"a b\") pick(@key.(2)))) \
                          endtest\n\n\
                          test \"other\" do assert.equal(0i32 pick(@key.\"a\".(2))) endtest\n";

/// 01 "Atoms" through the JSON output: `check`, and `test` with a selector,
/// over a tree whose source writes atoms with a string part and a value
/// part. Every envelope validates against its schema (`envelope_in`).
#[test]
fn check_and_test_over_atom_parts_validate() {
    let root = project("atom-parts-json", &[("tests/main.vib", ATOM_PARTS)]);
    let (code, check) = envelope_in(root.path(), &["--format", "json", "check"]);
    assert_eq!(code, 0, "{check}");
    assert_eq!(check["result"], "@command.ok");
    assert_eq!(check["diagnostics"], json!([]));
    for selector in ["@tests.main.\"parts\"", "@tests.main.\"other\""] {
        let (code, document) = test(&root, &[selector]);
        assert_eq!(code, 0, "{document}");
        assert_eq!(names(&document), [selector]);
        assert_eq!(results(&document), [json!("@test.passed")]);
    }
    let (code, all) = test(&root, &[]);
    assert_eq!(code, 0, "{all}");
    assert_eq!(
        names(&all),
        ["@tests.main.\"parts\"", "@tests.main.\"other\""]
    );
}

#[test]
fn test_selector_no_module() {
    let root = project(
        "test-no-module",
        &[("tests/math.vib", &math_tests(&[ADDS]))],
    );
    let (code, document) = test(&root, &["@tests.none.\"x\""]);
    assert_invalid_input(code, &document);
}

#[test]
fn test_selector_no_test() {
    let root = project("test-no-test", &[("tests/math.vib", &math_tests(&[ADDS]))]);
    let (code, document) = test(&root, &["@tests.math.\"missing\""]);
    assert_invalid_input(code, &document);
}

#[test]
fn test_parse_error_first() {
    // Chapter 07, "Recovery": no `fn` is open, so the `endfn` at bytes
    // 12..17 closes nothing and is reported at itself; the `test` opened at
    // bytes 0..4 is never closed and is reported at its opener.
    let root = project("test-parse", &[("tests/math.vib", "test \"x\" do endfn")]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "refuted");
    assert_eq!(
        codes(&document),
        ["@syntax.unmatchedDelimiter", "@syntax.unmatchedDelimiter"]
    );
    let spans = document["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .iter()
        .map(|diagnostic| {
            let span = &diagnostic["primarySpan"];
            (
                span["sourceId"].clone(),
                span["start"].clone(),
                span["end"].clone(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        spans,
        [
            (json!("tests/math.vib"), json!(0), json!(4)),
            (json!("tests/math.vib"), json!(12), json!(17)),
        ]
    );
    assert_eq!(counts(&document), (0, 0, 0));
    assert_eq!(document["payload"]["tests"], json!([]));
}

#[test]
fn test_selector_parses_one_module() {
    let one = "use @std.assert enduse\n\ntest \"one\" do assert.true(true) endtest\n";
    let root = project(
        "test-one-module",
        &[("tests/a.vib", one), ("tests/b.vib", "test \"x\" do endfn")],
    );
    let (code, document) = test(&root, &["@tests.a.\"one\""]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["diagnostics"], json!([]));
    assert_eq!(counts(&document), (1, 1, 0));
    assert_eq!(names(&document), ["@tests.a.\"one\""]);
    let (code, all) = test(&root, &[]);
    assert_eq!(code, 1, "without a selector every test module is parsed");
    assert_eq!(
        codes(&all),
        ["@syntax.unmatchedDelimiter", "@syntax.unmatchedDelimiter"]
    );
    assert!(names(&all).is_empty());
}

#[test]
fn test_invalid_selection() {
    let tests = "use @std.assert enduse\n\n\
                 test \"bad\" do let x: I32 be \"a\" endlet endtest\n\n\
                 test \"good\" do assert.true(true) endtest\n";
    let root = project("test-invalid", &[("tests/math.vib", tests)]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "refuted");
    // `"a"` at bytes 52..55, on line 3 from column 29: reported once.
    assert_eq!(codes(&document), ["@type.mismatch"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"],
        json!({"sourceId": "tests/math.vib", "start": 52, "end": 55,
            "startPosition": {"line": 3, "column": 29},
            "endPosition": {"line": 3, "column": 32}})
    );
    assert_eq!(counts(&document), (2, 0, 2));
    for item in document["payload"]["tests"].as_array().expect("tests") {
        assert_eq!(item["result"], "@test.invalid");
        assert_eq!(item["status"], "refuted");
        assert_eq!(item["diagnostics"], json!(["@type.mismatch"]));
    }
}

#[test]
fn test_unavailable_item() {
    let root = project(
        "test-unavailable",
        &[("tests/math.vib", &math_tests(&[UNAVAILABLE, ADDS]))],
    );
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 4, "{document}");
    assert_eq!(document["result"], "@command.unavailable");
    assert_eq!(document["status"], "unsupported");
    // `Iter.next(source)` in `pick`, bytes 174..191.
    assert_eq!(codes(&document), ["@tool.unavailable"]);
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "tests/math.vib");
    assert_eq!((&span["start"], &span["end"]), (&json!(174), &json!(191)));
    assert_eq!(counts(&document), (2, 1, 1));
    let items = &document["payload"]["tests"];
    assert_eq!(items[0]["name"], "@tests.math.\"open\"");
    assert_eq!(items[0]["result"], "@test.unavailable");
    assert_eq!(items[0]["status"], "unsupported");
    assert_eq!(items[0]["diagnostics"], json!(["@tool.unavailable"]));
    assert_eq!(items[1]["result"], "@test.passed");
    assert_eq!(items[1]["diagnostics"], json!([]));
}

#[test]
fn test_module_as_value_invalid() {
    // 02 "Namespaces and resolution": a module in value position is the wrong
    // kind of entity, an ordinary error, so the whole selection is invalid.
    let root = project(
        "test-module-value",
        &[("tests/math.vib", &math_tests(&[MODULE_VALUE, ADDS]))],
    );
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.diagnostics");
    // `math` in the first test, bytes 72..76.
    assert_eq!(codes(&document), ["@name.wrongEntityKind"]);
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "tests/math.vib");
    assert_eq!((&span["start"], &span["end"]), (&json!(72), &json!(76)));
    assert_eq!(
        results(&document),
        [json!("@test.invalid"), json!("@test.invalid")]
    );
}

#[test]
fn test_precedence_unavailable_over_failed() {
    let root = project(
        "test-precedence",
        &[("tests/math.vib", &math_tests(&[UNAVAILABLE, ADDS_WRONG]))],
    );
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 4, "{document}");
    assert_eq!(document["result"], "@command.unavailable");
    assert_eq!(document["status"], "unsupported");
    assert_eq!(
        results(&document),
        [json!("@test.unavailable"), json!("@test.assertionFailed")]
    );
}

#[test]
fn test_memory_exhausted() {
    // `grow` doubles its list until the published budget is exhausted.
    let tests = "use @std.assert enduse\n\n\
                 fn grow\n  takes {items: List(I32)}\n  returns count: U64\n  do\n    \
                 return grow(List.concat(items items))\nendfn\n\n\
                 test \"a exhausts\" do assert.equal(0u64 grow([1i32])) endtest\n\n\
                 test \"b passes\" do assert.true(true) endtest\n";
    let root = project("test-memory", &[("tests/memory.vib", tests)]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(document["status"], "unknown");
    assert_eq!(
        document["limits"],
        json!({"profile": "m1Default", "reached": ["memory"], "complete": false})
    );
    assert_eq!(codes(&document), ["@runtime.memoryExhausted"]);
    assert_eq!(
        document["diagnostics"][0]["primarySpan"],
        json!({"sourceId": null, "start": 0, "end": 0,
            "startPosition": {"line": 1, "column": 1},
            "endPosition": {"line": 1, "column": 1}})
    );
    assert_eq!(counts(&document), (2, 1, 1));
    let items = &document["payload"]["tests"];
    assert_eq!(items[0]["name"], "@tests.memory.\"a exhausts\"");
    assert_eq!(items[0]["result"], "@test.exhausted");
    assert_eq!(items[0]["status"], "unknown");
    assert_eq!(items[0]["trap"], Value::Null);
    assert_eq!(items[0]["diagnostics"], json!(["@runtime.memoryExhausted"]));
    assert_eq!(items[1]["result"], "@test.passed");
}

#[test]
fn test_empty_suite() {
    let root = project("test-empty", &[]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert_eq!(counts(&document), (0, 0, 0));
    assert_eq!(document["payload"]["tests"], json!([]));
}

#[test]
fn test_order() {
    let b = "use @std.assert enduse\n\ntest \"second\" do assert.true(true) endtest\n\n\
             test \"first\" do assert.true(true) endtest\n";
    let a = "use @std.assert enduse\n\ntest \"z\" do assert.true(true) endtest\n\n\
             test \"y\" do assert.true(true) endtest\n";
    let root = project("test-order", &[("tests/b.vib", b), ("tests/a.vib", a)]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        names(&document),
        [
            "@tests.a.\"z\"",
            "@tests.a.\"y\"",
            "@tests.b.\"second\"",
            "@tests.b.\"first\"",
        ]
    );
}

#[test]
fn test_human_report() {
    let root = project(
        "test-human",
        &[("tests/math.vib", &math_tests(&[ADDS_WRONG]))],
    );
    let outcome = run_in(root.path(), &["test"]);
    assert_eq!(outcome.code, 1);
    let lines = outcome.stdout.lines().collect::<Vec<_>>();
    assert_eq!(
        lines.first(),
        Some(&"@tests.math.\"adds\" @test.assertionFailed"),
        "{}",
        outcome.stdout
    );
    assert!(
        lines.iter().any(|line| line.contains("assert.equal")
            && line.contains("4i32")
            && line.contains("3i32")
            && line.contains("tests/math.vib:5:16")),
        "{}",
        outcome.stdout
    );
    assert_eq!(lines.last(), Some(&"passed 0, failed 1, selected 1"));
    let passing = project(
        "test-human-pass",
        &[("tests/math.vib", &math_tests(&[ADDS]))],
    );
    let outcome = run_in(passing.path(), &["test"]);
    assert_eq!(outcome.code, 0);
    assert_eq!(
        outcome.stdout,
        "@tests.math.\"adds\" @test.passed\npassed 1, failed 0, selected 1\n"
    );
}

#[test]
fn test_without_a_project_is_not_found() {
    let missing = TempDir::new("test-json-no-project");
    let (code, document) = envelope_in(missing.path(), &["--format", "json", "test"]);
    assert_eq!(code, 1);
    assert_eq!(codes(&document), ["@project.notFound"]);
    assert_eq!(counts(&document), (0, 0, 0));
}

/// `tests/world.vib`: a test whose `TestWorld.directory` fixture holds `["a"]`
/// as a file and as the parent of `["a" "b"]`. The `await` of the call is
/// bytes 293 to 348, on line 13.
const CONFLICTING: &str = "use @std.assert enduse\n\nuse @std.test.TestWorld enduse\n\n\
    use @std.fs.RelativePath enduse\n\n\
    test \"conflict\"\n  takes {world: TestWorld}\n  performs {TestWorld}\n  do\n    \
    let Result.ok(value = a) be RelativePath([\"a\"]) endlet\n    \
    let Result.ok(value = b) be RelativePath([\"a\" \"b\"]) endlet\n    \
    let _ be await TestWorld.directory(world files = [a = \"1\" b = \"2\"]) endlet\nendtest\n";

/// 04 "Test worlds and grants" and 05 "Tests and selection": a conflicting
/// fixture ends its test `@test.invalid` with `@test.conflictingFixture` at
/// the `await`, attributed to that item; it counts as failed, so the suite is
/// `@command.testFailed` (exit 1), and the other test still passes.
#[test]
fn test_conflicting_fixture() {
    let root = project(
        "conflicting-fixture",
        &[
            ("tests/math.vib", &math_tests(&[ADDS])),
            ("tests/world.vib", CONFLICTING),
        ],
    );
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.testFailed");
    assert_eq!(document["status"], "refuted");
    assert_eq!(counts(&document), (2, 1, 1));
    assert_eq!(
        results(&document),
        [json!("@test.passed"), json!("@test.invalid")]
    );
    let item = &document["payload"]["tests"][1];
    assert_eq!(item["name"], "@tests.world.\"conflict\"");
    assert_eq!(item["status"], "refuted");
    assert_eq!(item["diagnostics"], json!(["@test.conflictingFixture"]));
    assert_eq!(item["auditTrace"], json!([]));
    assert_eq!(codes(&document), ["@test.conflictingFixture"]);
    let span = &document["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], "tests/world.vib");
    assert_eq!(
        (span["start"].as_u64(), span["end"].as_u64()),
        (Some(293), Some(348))
    );
    assert_eq!(span["startPosition"]["line"], 13);
}
/// `tests/stdin.vib`: one test reading its stdin to the end through
/// `io.readAllText`, whose host calls are awaited inside `@std.io`.
const READ_ALL: &str = "use @std.assert enduse\n\nuse @std.test.TestWorld enduse\n\n\
                        use @std.io enduse\n\nuse @std.io.StdinText enduse\n\n\
                        test \"reads all\"\n  takes {world: TestWorld}\n  \
                        performs {TestWorld StdinText}\n  do\n    \
                        let {stdinText = input} be await TestWorld.streams(world stdin = \"hi\") endlet\n    \
                        assert.equal(Result.ok(value = \"hi\") await io.readAllText(input))\nendtest\n";

/// 06 "Audit trace": an event's origin is the `await` that ran the host
/// call, here `await StdinText.read(input 65536u64)` at bytes 3565 to 3601
/// of `stdlib/src/std/io.vib` (146:22 to 146:58), named by the module atom
/// `@std.io` (04 "Discovery and the source snapshot"); its positions come
/// from the library module's text. Two reads: "hi", then the empty end.
#[test]
fn test_trace_origin_in_a_library_module() {
    let root = TempDir::project(
        "test-library-origin",
        LIBRARY,
        &[("src/app/math.vib", MATH), ("tests/stdin.vib", READ_ALL)],
    );
    let (code, document) = envelope_in(root.path(), &["--format", "json", "test"]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["result"], "@command.ok");
    let trace = document["payload"]["tests"][0]["auditTrace"]
        .as_array()
        .expect("an audit trace");
    assert_eq!(trace.len(), 2);
    for event in trace {
        assert_eq!(event["op"], "io.stdinText");
        assert_eq!(
            event["origin"],
            json!({
                "sourceId": "@std.io",
                "start": 3565,
                "end": 3601,
                "startPosition": {"line": 146, "column": 22},
                "endPosition": {"line": 146, "column": 58},
            })
        );
    }
}

/// A copy of the tree at `source`, relative to this crate, with each
/// `(file, old, new)` edit applied; each `old` occurs once in its file.
fn copy_of(label: &str, source: &str, edits: &[(&str, &str, &str)]) -> TempDir {
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(source);
    let directory = TempDir::new(label);
    for file in crate::support::files(&source) {
        let text = std::fs::read_to_string(source.join(&file)).expect("a tree file");
        directory.write(&file, &text);
    }
    for (file, old, new) in edits {
        let text = directory.read(file);
        assert_eq!(
            text.matches(old).count(),
            1,
            "`{old}` occurs once in {file}"
        );
        directory.write(file, &text.replacen(old, new, 1));
    }
    directory
}

/// The 1-based line and column of byte `offset` of `text`, a column
/// counting characters.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |newline| newline + 1);
    (line, before[start..].chars().count() + 1)
}

/// The usage test of the release program, its selector.
const USAGE: &str = "@tests.main.\"more than one argument is a usage error\"";

/// A copy of the release program without its approval, which no row here
/// reads, with each edit applied.
fn gate_program(label: &str, edits: &[(&str, &str, &str)]) -> TempDir {
    let gate = copy_of(label, "../../examples/gate", edits);
    std::fs::remove_dir_all(gate.join("approvals")).expect("the approval");
    gate
}

/// Rows "structured failure" and "selector run" (05 `TestItem.failure`,
/// "Tests and selection"): the release program's usage test, its expected
/// exit code made wrong, selected alone, is the one item, failed, with the
/// failure's every field: `kind`, the assertion's symbol, the canonical
/// texts of the two operands, the call's span, and no observation error.
#[test]
fn test_gate_structured_failure() {
    let call = "assert.equal(3u8 code)";
    let gate = gate_program(
        "test-gate-failure",
        &[("tests/main.vib", "assert.equal(2u8 code)", call)],
    );
    let (code, document) = test(&gate, &[USAGE]);
    assert_eq!(code, 1, "{document}");
    assert_eq!(document["result"], "@command.testFailed");
    assert_eq!(names(&document), [USAGE]);
    assert_eq!(counts(&document), (1, 0, 1));
    let text = gate.read("tests/main.vib");
    let start = text.find(call).expect("the call");
    let end = start + call.len();
    let (start_line, start_column) = position(&text, start);
    let (end_line, end_column) = position(&text, end);
    let item = &document["payload"]["tests"][0];
    assert_eq!(item["result"], "@test.assertionFailed");
    assert_eq!(item["status"], "refuted");
    assert_eq!(item["trap"], Value::Null);
    assert_eq!(item["diagnostics"], json!([]));
    assert_eq!(
        item["failure"],
        json!({
            "kind": "assertion",
            "assertion": "assert.equal",
            "expected": "3u8",
            "actual": "2u8",
            "primarySpan": {
                "sourceId": "tests/main.vib",
                "start": start,
                "end": end,
                "startPosition": {"line": start_line, "column": start_column},
                "endPosition": {"line": end_line, "column": end_column}
            },
            "observationError": null
        })
    );
}

/// Row "selector run": the unchanged release program's usage test,
/// selected, is the one item, and passes.
#[test]
fn test_gate_selector_runs_one_item() {
    let gate = gate_program("test-gate-selector", &[]);
    let (code, document) = test(&gate, &[USAGE]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(names(&document), [USAGE]);
    assert_eq!(results(&document), [json!("@test.passed")]);
    assert_eq!(counts(&document), (1, 1, 0));
}

/// `tests/files.vib`: one test writing two files through its test world.
const TWO_WRITES: &str = "use @std.assert enduse\n\nuse @std.test.TestWorld enduse\n\n\
    use @std.fs.DirWriteText enduse\n\nuse @std.fs.RelativePath enduse\n\n\
    test \"writes two\"\n  takes {world: TestWorld}\n  performs {TestWorld DirWriteText}\n  do\n    \
    let Result.ok(value = a) be RelativePath([\"a.txt\"]) endlet\n    \
    let Result.ok(value = b) be RelativePath([\"b.txt\"]) endlet\n    \
    let {writeText = writer} be await TestWorld.directory(world) endlet\n    \
    assert.equal(Result.ok(value = void) await DirWriteText.write(writer a \"one\"))\n    \
    assert.equal(Result.ok(value = void) await DirWriteText.write(writer b \"two\"))\nendtest\n";

/// Row "trace per item" (05 `TestItem`, "the test's events in completion
/// order"): a test with two host calls has two `@host` events of phase
/// `@entry`, the first write's before the second's.
#[test]
fn test_trace_per_item() {
    let root = project("test-trace-two", &[("tests/files.vib", TWO_WRITES)]);
    let (code, document) = test(&root, &[]);
    assert_eq!(code, 0, "{document}");
    let trace = document["payload"]["tests"][0]["auditTrace"]
        .as_array()
        .expect("an audit trace");
    assert_eq!(trace.len(), 2, "{document}");
    for event in trace {
        assert_eq!(event["kind"], "@host");
        assert_eq!(event["phase"], "@entry");
        assert_eq!(event["op"], "fs.writeText");
    }
    assert!(
        trace[0]["args"][1]
            .as_str()
            .is_some_and(|text| text.contains("one"))
    );
    assert!(
        trace[1]["args"][1]
            .as_str()
            .is_some_and(|text| text.contains("two"))
    );
    assert!(trace[0]["invocation"].as_u64() < trace[1]["invocation"].as_u64());
    assert!(
        trace[0]["origin"]["start"].as_u64() < trace[1]["origin"]["start"].as_u64()
    );
}

/// The release program with the approval written for it, whose stored
/// selection is the one test below.
const APPROVED: &str = "../../conformance/cases/GRANT/V2-GRANT-approval-current/tree";

const APPROVED_TEST: &str =
    "@tests.main.\"the summary counts each note and the total\"";

/// Row "approvals rendered" (Q40, Q61): the payload's `approvals` states
/// the approval the snapshot holds, the envelope's same target, identity,
/// and state, with how the run's selection relates to the stored one:
/// `@equal` for the approved test alone, `@covers` for the whole suite, and
/// `@other` for another test alone.
#[test]
fn test_approvals_rendered() {
    let tree = copy_of("test-approvals", APPROVED, &[]);
    for (selector, selection) in [
        (Some(APPROVED_TEST), "@equal"),
        (None, "@covers"),
        (Some(USAGE), "@other"),
    ] {
        // `envelope_in` holds trees without an approval; this one has one.
        let mut line = vec!["--format", "json", "test"];
        line.extend(selector);
        let outcome = run_in(tree.path(), &line);
        let document = crate::support::single_document(&outcome.stdout);
        vibra_schema::validate_command_result(&document)
            .unwrap_or_else(|violation| panic!("{line:?}: {violation}"));
        assert_eq!(outcome.code, 0, "{selector:?}: {document}");
        let stated = &document["approvals"][0];
        assert_eq!(stated["state"], "@current", "{document}");
        assert_eq!(
            document["payload"]["approvals"],
            json!([{
                "target": "@gate",
                "identity": stated["identity"],
                "state": "@current",
                "selection": selection
            }]),
            "{selector:?}"
        );
    }
}
