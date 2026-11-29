//! The test runner: selectors, discovery order, the check before any test
//! runs, a fresh interpreter per test, isolation of an exhausted test, and
//! the `@testRun.v2` observation. Expectations come from the programs
//! chapter, "Tests" and "Assertions", and the tooling chapter, "Tests and
//! selection".

use vibra_interp::MemoryBudget;
use vibra_syntax::{DataNode, DataValue};
use vibra_workspace::{
    InvalidSelection, SuiteResult, TestOutcome, TestRun, TestSelector, run_tests,
};

use crate::support::{LIBRARY, TempDir, capture};

const MATH: &str = "fn add\n  takes {left: I32 right: I32}\n  returns sum: I32\n  \
                    visibility @public\n  do\n    return I32.add(left right)\nendfn\n";

/// Runs the tests of a library project holding `src/app/math.vib` and
/// `files`.
fn run(
    files: &[(&str, &str)],
    selector: Option<&str>,
) -> Result<TestRun, InvalidSelection> {
    run_with(files, selector, MemoryBudget::DEFAULT)
}

fn run_with(
    files: &[(&str, &str)],
    selector: Option<&str>,
    budget: MemoryBudget,
) -> Result<TestRun, InvalidSelection> {
    let mut all = vec![("src/app/math.vib", MATH)];
    all.extend_from_slice(files);
    let tree = TempDir::project("tests", LIBRARY, &all);
    let snapshot = capture(tree.path()).expect("the project captures");
    let selector = selector.map(|text| TestSelector::parse(text).expect("a selector"));
    run_tests(
        &snapshot,
        selector.as_ref(),
        budget,
        &vibra_workspace::Expectations::default(),
    )
}

fn names(run: &TestRun) -> Vec<String> {
    run.items()
        .iter()
        .map(|item| item.selector().to_string())
        .collect()
}

/// 05 "Tests and selection": a selector is one atom, the test module's atom
/// followed by the test's name as a string part.
#[test]
fn a_selector_is_one_atom_whose_last_part_is_a_string() {
    let selector = TestSelector::parse("@tests.math.\"adds one\"").expect("a selector");
    assert_eq!(selector.module(), "@tests.math");
    assert_eq!(selector.name(), "adds one");
    assert_eq!(selector.to_string(), "@tests.math.\"adds one\"");
    let nested = TestSelector::parse("@tests.a.b.\"x\"").expect("a nested module");
    assert_eq!((nested.module(), nested.name()), ("@tests.a.b", "x"));
}

/// `V2-TOOL-selector-atom-round-trip`: a selector is printed as the atom's
/// one canonical text, which is read back as the same selector, whatever
/// spelling of the atom was read.
#[test]
fn a_selector_prints_its_canonical_text_and_reads_it_back() {
    for (written, canonical) in [
        ("@tests.main.\"counts\"", "@tests.main.\"counts\""),
        ("@tests.math.\"\\u{61}dds\"", "@tests.math.\"adds\""),
        ("@tests.math.\"a \\\"b\\\"\"", "@tests.math.\"a \\\"b\\\"\""),
        ("@tests.math.\"tab\\there\"", "@tests.math.\"tab\\there\""),
        ("@tests.math.\"\"", "@tests.math.\"\""),
    ] {
        let selector = TestSelector::parse(written).expect("a selector");
        assert_eq!(selector.to_string(), canonical, "{written}");
        let atom = vibra_syntax::parse_data(None, written.as_bytes());
        let node = &atom.root().expect("a root").children()[0];
        assert_eq!(
            vibra_syntax::source::Atom::of(node, written)
                .and_then(|atom| atom.canonical())
                .as_deref(),
            Some(canonical),
            "the reader's canonical text of {written}"
        );
        assert_eq!(
            TestSelector::parse(canonical).as_ref(),
            Ok(&selector),
            "{canonical}"
        );
    }
}

/// 05 "Tests and selection": a malformed selector is invalid input. The old
/// form `@tests.math::"adds"`, a last part that is a word or a value, a
/// first part other than `tests`, a string before the last part, and any
/// text around the one atom are each malformed.
#[test]
fn a_selector_that_is_no_such_atom_is_malformed() {
    for malformed in [
        r#"@tests.math::"adds""#,
        "@tests.math:\"adds\"",
        "@tests.math.adds",
        "@tests.math.(1)",
        "@app.math.\"adds\"",
        "@Tests.math.\"adds\"",
        "@\"tests\".math.\"adds\"",
        "@tests.\"math\".\"adds\"",
        "@tests.math. \"adds\"",
        " @tests.math.\"adds\"",
        "@tests.math.\"adds\" ",
        "@tests.math.\"adds\" @tests.math.\"adds\"",
        "@tests.math.\"adds",
        "@tests.math.\"\\q\"",
        "tests.math.\"adds\"",
        "\"adds\"",
        "@tests.math",
        "@tests.Math-x.\"adds\"",
        "",
    ] {
        assert_eq!(
            TestSelector::parse(malformed),
            Err(InvalidSelection::Malformed(malformed.to_owned())),
            "{malformed}"
        );
    }
}

#[test]
fn every_test_initializes_the_module_values_it_reads_afresh() {
    let tests = "use @std.assert enduse\n\nlet base: I32 be I32.add(1i32 2i32) endlet\n\n\
                 test \"once\" do assert.equal(3i32 base) endtest\n\n\
                 test \"again\" do assert.equal(3i32 base) endtest\n";
    let run = run(&[("tests/state.vib", tests)], None).expect("a run");
    assert_eq!(run.result(), SuiteResult::Ok);
    let initializations = run
        .items()
        .iter()
        .map(|item| {
            assert_eq!(item.outcome(), &TestOutcome::Passed);
            item.instrumentation()
                .map(|measured| measured.module_value_initializations)
        })
        .collect::<Vec<_>>();
    assert_eq!(initializations, [Some(1), Some(1)]);
}

#[test]
fn a_selector_selects_one_test() {
    let tests = "use @std.assert enduse\n\nuse @app.math enduse\n\n\
                 test \"adds\" do assert.equal(3i32 math.add(1i32 2i32)) endtest\n\n\
                 test \"other\" do assert.true(false) endtest\n";
    let files = [("tests/math.vib", tests)];
    let run = run(&files, Some("@tests.math.\"adds\"")).expect("a run");
    assert_eq!(names(&run), ["@tests.math.\"adds\""]);
    assert_eq!(run.result(), SuiteResult::Ok);
    for unknown in ["@tests.math.\"missing\"", "@tests.other.\"adds\""] {
        assert_eq!(
            self::run(&files, Some(unknown)),
            Err(InvalidSelection::Unknown(unknown.to_owned()))
        );
    }
}

/// 07 "Persistent observations": a test record's `name` is the selector, an
/// atom (Q59), never a string that spells one.
#[test]
fn the_observation_names_each_test_by_its_atom() {
    let tests = "use @std.assert enduse\n\n\
                 test \"counts\" do assert.true(true) endtest\n\n\
                 test \"a \\\"b\\\"\" do assert.true(true) endtest\n";
    let run = run(&[("tests/main.vib", tests)], None).expect("a run");
    let document = run.document();
    let parsed = vibra_syntax::parse_data(None, document.as_bytes());
    let Some(DataValue::Record(fields)) = parsed.value().map(DataNode::value) else {
        panic!("a record: {document}");
    };
    let Some(DataValue::List(records)) = fields
        .iter()
        .find(|field| field.name() == "tests")
        .map(|field| field.value().value())
    else {
        panic!("a list of tests: {document}");
    };
    let names = records
        .iter()
        .map(|record| match record.value() {
            DataValue::Record(fields) => fields
                .iter()
                .find(|field| field.name() == "name")
                .map(|field| field.value().value()),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(names.len(), 2, "{document}");
    let expected = ["@tests.main.\"counts\"", "@tests.main.\"a \\\"b\\\"\""];
    for (name, expected) in names.into_iter().zip(expected) {
        match name {
            Some(DataValue::Atom(atom)) => assert_eq!(atom, expected, "{document}"),
            other => panic!("the name {other:?} is no atom: {document}"),
        }
    }
    assert!(!document.contains("::"), "{document}");
}

#[test]
fn a_selector_parses_its_module_and_the_test_modules_it_imports() {
    let helpers = "fn three\n  returns r: I32\n  visibility @public\n  do\n    return 3i32\nendfn\n";
    let uses = "use @std.assert enduse\n\nuse @tests.helpers enduse\n\n\
                test \"uses\" do assert.equal(3i32 helpers.three()) endtest\n";
    let broken = "test \"x\" do endfn";
    let files = [
        ("tests/helpers.vib", helpers),
        ("tests/uses.vib", uses),
        ("tests/broken.vib", broken),
    ];
    let run = run(&files, Some("@tests.uses.\"uses\"")).expect("a run");
    assert_eq!(names(&run), ["@tests.uses.\"uses\""]);
    assert_eq!(run.result(), SuiteResult::Ok);
    assert!(run.diagnostics().is_empty(), "{:?}", run.diagnostics());
    // An imported test module is required: its parse errors come first.
    let files = [("tests/helpers.vib", broken), ("tests/uses.vib", uses)];
    let run = self::run(&files, Some("@tests.uses.\"uses\"")).expect("a run");
    assert_eq!(run.result(), SuiteResult::Diagnostics);
    assert!(run.items().is_empty());
    assert!(
        run.diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.source_id() == Some("tests/helpers.vib"))
    );
}

/// ATK-test-runner-no-system-driver: the runner builds each test's world
/// from the fake world's driver only, so its source names no real driver.
#[test]
fn atk_test_runner_no_system_driver() {
    let source = include_str!("../../src/test_runner.rs");
    for forbidden in ["SystemDriver", "Launch::System", "vibra_host::system"] {
        assert!(
            !source.contains(forbidden),
            "the test runner names `{forbidden}`"
        );
    }
    assert!(
        source.contains("WorldDriver::new"),
        "the runner builds a fake world"
    );
}
