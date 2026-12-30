//! Checking sessions: a check in a session is the check with no session,
//! whatever it takes from the session's last check, and it takes the bodies
//! an edit leaves alone.
//!
//! Every test checks a sequence of workspaces twice, each alone and all in
//! one session, and compares every part of the two results of each step:
//! the diagnostics, the notes, the module set with its origins, the types
//! document, the tests, the obligations, the targets, and the facts, which
//! hold the checked edges and the declared records.

use vibra_diagnostics::ByteSpan;
use vibra_resolve::{ResolveInput, UnitKind};

use super::Module;
use crate::check::{
    CheckFallback, CheckResult, CheckReuse, CheckSession, DataReference, TargetEntry,
    check_targets, without_facts,
};

/// A library with a module value, an interface with a default member, two
/// implementations of it, a generic function bounded by it, and plain
/// functions that call each other.
const APP: &str = "let limit: I32 be 10i32 endlet\n\n\
    interface Sized\n  fn size takes {value: Self} returns r: I32 endfn\n  \
    fn more takes {value: Self} returns r: I32 do\n    \
    return (I32.add (Sized.size value) 100i32)\n  endfn\nendinterface\n\n\
    type Small of I32\n  impl Sized\n    fn size takes {value: Self} returns r: I32 \
    do return 1i32 endfn\n  endimpl\nendtype\n\n\
    type Large of I32\n  impl Sized\n    fn size takes {value: Self} returns r: I32 \
    do return 9i32 endfn\n  endimpl\nendtype\n\n\
    fn show(T) takes {x: T} returns r: I32 given {T: Sized} do\n  \
    return (Sized.more x)\nendfn\n\n\
    fn leaf\n  takes {x: I32}\n  returns r: I32\n  visibility @public\n  do\n    \
    return (I32.add x 511i32)\nendfn\n\n\
    fn twig\n  takes {x: I32}\n  returns r: I32\n  visibility @public\n  do\n    \
    return (I32.add x 222i32)\nendfn\n\n\
    fn main\n  returns r: I32\n  visibility @public\n  do\n    \
    return (I32.add (leaf limit) (I32.add (show (Small 1i32)) (show (Large 2i32))))\nendfn\n";

/// A test module over [`APP`].
const TESTS: &str = "use @std.assert\n\nuse @app.main\n\n\
    test \"leaf\" do (assert.equal 512i32 (main.leaf 1i32)) endtest\n\n\
    test \"twig\" do (assert.equal 223i32 (main.twig 1i32)) endtest\n";

/// The units every step covers.
const UNITS: [&str; 2] = ["@app", "@tests"];

/// The workspace of the library modules `app` and the test modules `tests`.
fn graph(app: &[Module<'_>], tests: &[Module<'_>]) -> Result<ResolveInput, String> {
    super::input(&[
        ("@app", UnitKind::Lib, app),
        ("@tests", UnitKind::Tests, tests),
    ])
}

/// The workspace whose one module is `main`.
fn alone(main: &str) -> Result<ResolveInput, String> {
    graph(&[("@app.main", main)], &[])
}

/// `source` with its one `from` written as `to`.
fn edit(source: &str, from: &str, to: &str) -> Result<String, String> {
    if source.matches(from).count() == 1 {
        Ok(source.replacen(from, to, 1))
    } else {
        Err(format!("`{from}` is not written once"))
    }
}

/// Checks `input` as every command but `query` does, recording no facts.
fn check(input: &ResolveInput) -> CheckResult {
    let units = UNITS.map(str::to_owned);
    without_facts(|| check_targets(input, &units, &[]))
}

/// Every part of `result`, as text.
fn picture(result: &CheckResult) -> String {
    format!("{result:?}")
}

/// Where `left` and `right` first differ, with the text around it.
fn difference(left: &str, right: &str) -> String {
    let at = left
        .bytes()
        .zip(right.bytes())
        .position(|(left, right)| left != right)
        .unwrap_or_else(|| left.len().min(right.len()));
    let around = |text: &str| {
        text.chars()
            .skip(at.saturating_sub(200))
            .take(400)
            .collect::<String>()
    };
    format!(
        "at {at}:\n  in the session: {}\n  alone:          {}",
        around(left),
        around(right)
    )
}

/// Checks each of `steps` alone and then all of them in one session, and
/// answers what the session reused at each, when each check in the session
/// found what the check alone found.
fn replay(steps: &[ResolveInput]) -> Result<Vec<CheckReuse>, String> {
    let alone = steps
        .iter()
        .map(|input| picture(&check(input)))
        .collect::<Vec<_>>();
    let session = CheckSession::open();
    let mut reports = Vec::new();
    for (index, (input, alone)) in steps.iter().zip(&alone).enumerate() {
        let found = picture(&check(input));
        if found != *alone {
            return Err(format!(
                "step {index} differs {}",
                difference(&found, alone)
            ));
        }
        reports.push(session.last().ok_or("the session has no report")?);
    }
    Ok(reports)
}

/// Asserts that `report` is of a check that answered every unit but
/// `checked` of them from the session's last check.
fn assert_units(report: &CheckReuse, checked: usize, resolution: bool) {
    assert_eq!(report.fallback(), None, "{report:?}");
    assert_eq!(report.units_checked(), checked, "{report:?}");
    assert!(report.units_reused() > 4, "{report:?}");
    assert!(report.settled_reused(), "{report:?}");
    assert_eq!(report.resolution_reused(), resolution, "{report:?}");
    assert!(report.kept(), "{report:?}");
}

/// Asserts that `report` is of a check checked whole for `fallback`.
fn assert_whole(report: &CheckReuse, fallback: CheckFallback) {
    assert_eq!(report.fallback(), Some(fallback), "{report:?}");
    assert_eq!(report.units_reused(), 0, "{report:?}");
    assert!(!report.settled_reused(), "{report:?}");
    // The same input resolves alike whatever it is checked for.
    assert_eq!(
        report.resolution_reused(),
        fallback == CheckFallback::Context,
        "{report:?}"
    );
}

#[test]
fn the_base_program_is_accepted() -> Result<(), String> {
    let result = check(&graph(&[("@app.main", APP)], &[("@tests.main", TESTS)])?);
    assert!(!result.has_errors(), "{:#?}", result.diagnostics());
    assert_eq!(result.tests().len(), 2);
    Ok(())
}

#[test]
fn a_literal_edit_checks_one_body_and_does_not_resolve() -> Result<(), String> {
    let edited = edit(APP, "511i32", "510i32")?;
    let reports = replay(&[alone(APP)?, alone(&edited)?, alone(APP)?, alone(APP)?])?;
    let [first, there, back, same] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_whole(first, CheckFallback::First);
    assert!(first.kept());
    assert_units(there, 1, true);
    assert_units(back, 1, true);
    // The same text again checks nothing.
    assert_units(same, 0, true);
    Ok(())
}

#[test]
fn a_body_edit_that_is_no_literal_resolves_and_checks_one_body() -> Result<(), String> {
    // The call names another function of the same length.
    let edited = edit(APP, "leaf(limit)", "twig(limit)")?;
    // A name that resolves to nothing is the resolution's to report.
    let unknown = edit(APP, "leaf(limit)", "loaf(limit)")?;
    let reports =
        replay(&[alone(APP)?, alone(&edited)?, alone(&unknown)?, alone(APP)?])?;
    let [_, there, unknown, back] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_units(there, 1, false);
    assert_units(unknown, 1, false);
    assert_units(back, 1, false);
    Ok(())
}

#[test]
fn an_edit_of_a_length_or_of_a_header_is_checked_whole() -> Result<(), String> {
    let longer = edit(APP, "511i32", "5110i32")?;
    let literal = edit(&longer, "222i32", "223i32")?;
    // The parameter of `leaf` has another name, of the same length.
    let header = edit(
        &literal,
        "fn leaf\n  takes {x: I32}",
        "fn leaf\n  takes {y: I32}",
    )?;
    // The module value is no body.
    let value = edit(&literal, "be 10i32 endlet", "be 20i32 endlet")?;
    let reports = replay(&[
        alone(APP)?,
        alone(&longer)?,
        alone(&literal)?,
        alone(&header)?,
        alone(&literal)?,
        alone(&value)?,
        alone(&literal)?,
    ])?;
    let [_, longer, literal, header, restored, value, again] = reports.as_slice()
    else {
        return Err(format!("{reports:?}"));
    };
    assert_whole(longer, CheckFallback::Edit);
    // The whole check is what the next edit is compared with.
    assert!(longer.kept());
    assert_units(literal, 1, true);
    assert_whole(header, CheckFallback::Edit);
    assert_whole(restored, CheckFallback::Edit);
    assert_whole(value, CheckFallback::Edit);
    assert_whole(again, CheckFallback::Edit);
    Ok(())
}

#[test]
fn an_edit_that_moves_the_end_of_a_body_is_checked_whole() -> Result<(), String> {
    // The module is as long as it was, and the body of `twig` ends a byte
    // earlier.
    let shorter = edit(APP, "I32.add(x 222i32)\nendfn", "I32.add(x 22i32) \nendfn")?;
    let reports = replay(&[alone(APP)?, alone(&shorter)?, alone(APP)?])?;
    let [_, shorter, back] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_whole(shorter, CheckFallback::Edit);
    assert_whole(back, CheckFallback::Edit);
    Ok(())
}

#[test]
fn a_declaration_added_moves_every_index_after_it() -> Result<(), String> {
    // A function before the others moves the program index of each.
    let added = format!(
        "fn first returns r: I32 do return 7i32 endfn\n\n{}",
        edit(APP, "leaf(limit)", "leaf(first())")?
    );
    let edited = edit(&added, "511i32", "510i32")?;
    let removed = edit(APP, "222i32", "221i32")?;
    let reports = replay(&[
        alone(APP)?,
        alone(&added)?,
        alone(&edited)?,
        alone(&removed)?,
        alone(APP)?,
    ])?;
    let [_, added, edited, removed, last] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_whole(added, CheckFallback::Edit);
    assert_units(edited, 1, true);
    assert_whole(removed, CheckFallback::Edit);
    assert_units(last, 1, true);
    Ok(())
}

#[test]
fn an_edit_that_fails_to_type_is_reported_and_restored() -> Result<(), String> {
    let wrong = edit(APP, "511i32", "511i64")?;
    assert!(check(&alone(&wrong)?).has_errors());
    let reports = replay(&[alone(APP)?, alone(&wrong)?, alone(APP)?])?;
    let [_, wrong, restored] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_units(wrong, 1, true);
    assert_units(restored, 1, true);
    Ok(())
}

#[test]
fn an_edit_that_does_not_parse_keeps_the_check_before_it() -> Result<(), String> {
    // Of the same length, and of another.
    let unbalanced = edit(APP, "I32.add(x 511i32)", "I32.add(x 511i32(")?;
    let cut = edit(APP, "return I32.add(x 511i32)\nendfn", "return I32.add(x")?;
    for broken in [unbalanced, cut] {
        assert!(check(&alone(&broken)?).has_errors());
        let edited = edit(APP, "222i32", "221i32")?;
        let reports = replay(&[
            alone(APP)?,
            alone(&broken)?,
            alone(&broken)?,
            alone(APP)?,
            alone(&edited)?,
        ])?;
        let [_, first, second, restored, edited] = reports.as_slice() else {
            return Err(format!("{reports:?}"));
        };
        for report in [first, second] {
            assert_whole(report, CheckFallback::Edit);
            assert!(!report.kept(), "{report:?}");
        }
        // The repair is the text the session still holds.
        assert_units(restored, 0, true);
        assert_units(edited, 1, true);
    }
    Ok(())
}

#[test]
fn the_members_of_an_interface_and_its_implementations_are_bodies() -> Result<(), String>
{
    // One implementation of two, the default member, and the generic
    // function that selects among them.
    let member = edit(APP, "do return 9i32 endfn", "do return 8i32 endfn")?;
    let default = edit(&member, "100i32", "200i32")?;
    let generic = edit(&default, "return Sized.more(x)", "return Sized.size(x)")?;
    let reports = replay(&[
        alone(APP)?,
        alone(&member)?,
        alone(&default)?,
        alone(&generic)?,
        alone(APP)?,
    ])?;
    let [_, member, default, generic, back] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_units(member, 1, true);
    assert_units(default, 1, true);
    assert_units(generic, 1, false);
    assert_units(back, 3, false);
    Ok(())
}

#[test]
fn a_cycle_through_a_body_comes_and_goes_with_the_body() -> Result<(), String> {
    // The initializer of `seed` calls `grow`, whose body names `seed` or
    // does not.
    let cyclic = "let seed: I32 be (grow 1i32) endlet\n\n\
        fn grow takes {x: I32} returns r: I32 do return (I32.add x seed) endfn\n\n\
        fn step takes {x: I32} returns r: I32 do return (grow x) endfn\n";
    let acyclic = edit(cyclic, "I32.add(x seed)", "I32.add(x 4i32)")?;
    let before = check(&alone(cyclic)?);
    let after = check(&alone(&acyclic)?);
    assert_ne!(
        super::faults_of(&before),
        super::faults_of(&after),
        "{:#?}",
        before.diagnostics()
    );
    let reports = replay(&[
        alone(cyclic)?,
        alone(&acyclic)?,
        alone(cyclic)?,
        alone(&acyclic)?,
    ])?;
    for report in reports.iter().skip(1) {
        assert_eq!(report.fallback(), None, "{report:?}");
        assert_eq!(report.units_checked(), 1, "{report:?}");
    }
    Ok(())
}

#[test]
fn what_a_body_hands_the_program_is_handed_again() -> Result<(), String> {
    // Each body writes a row that repeats a root and an application of a
    // bounded interface, which the program keeps once whoever writes it
    // first; the body edited comes before, between, and after the others.
    let source = "interface Log proc append takes {log: Self entry: Str} returns d: Void \
        endproc endinterface\n\
        type Memory of I32 impl Log proc append takes {log: Self entry: Str} \
        returns d: Void do return void endproc endimpl endtype\n\
        interface Feed(S) given {S: Ordered} \
        fn feed takes {x: Self item: S} returns r: U8 endfn endinterface\n\
        type Plain of U8 endtype\n\
        fn one returns r: I32 do let _: (Proc {Memory Str} Void {Log Log}) be \
        Log.append endlet return 1i32 endfn\n\
        fn two takes {f: (Option I32)} returns r: I32 do \
        let g: (Option (Feed Plain)) be (Option.none) endlet return 2i32 endfn\n\
        fn three returns r: I32 do let _: (Proc {Memory Str} Void {Log Log}) be \
        Log.append endlet return 3i32 endfn\n\
        fn four returns r: I32 do \
        let g: (Option (Feed Plain)) be (Option.none) endlet return 4i32 endfn\n";
    let mut steps = vec![alone(source)?];
    for (from, to) in [
        ("return 1i32", "return 5i32"),
        ("return 2i32", "return 6i32"),
        ("return 3i32", "return 7i32"),
        ("return 4i32", "return 8i32"),
    ] {
        steps.push(alone(&edit(source, from, to)?)?);
    }
    // A body that no longer writes the row leaves it to the next one.
    let unrepeated = edit(
        source,
        "{Log Log}) be Log.append endlet return 1i32",
        "{Log    }) be Log.append endlet return 1i32",
    )?;
    steps.push(alone(&unrepeated)?);
    steps.push(alone(source)?);
    let reports = replay(&steps)?;
    for report in reports.iter().skip(1) {
        assert_eq!(report.fallback(), None, "{report:?}");
        assert!(report.units_checked() <= 2, "{report:?}");
    }
    Ok(())
}

#[test]
fn a_test_and_the_function_it_calls_are_bodies() -> Result<(), String> {
    let step = |app: &str, tests: &str| {
        graph(&[("@app.main", app)], &[("@tests.main", tests)])
    };
    let expected = edit(TESTS, "512i32", "513i32")?;
    let called = edit(APP, "511i32", "512i32")?;
    let reports = replay(&[
        step(APP, TESTS)?,
        step(APP, &expected)?,
        step(&called, &expected)?,
        step(APP, TESTS)?,
    ])?;
    let [_, expected, called, back] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_units(expected, 1, true);
    assert_units(called, 1, true);
    assert_units(back, 2, true);
    Ok(())
}

#[test]
fn a_module_beside_the_one_edited_is_not_parsed_or_checked() -> Result<(), String> {
    let user = "use @app.main\n\n\
        fn more takes {x: I32} returns r: I32 do return (main.leaf (I32.add x 3i32)) endfn\n";
    let step = |main: &str, user: &str| {
        graph(&[("@app.main", main), ("@app.user", user)], &[])
    };
    let edited = edit(APP, "511i32", "510i32")?;
    let other = edit(user, "3i32", "4i32")?;
    let reports = replay(&[
        step(APP, user)?,
        step(&edited, user)?,
        step(&edited, &other)?,
        step(APP, user)?,
    ])?;
    let [_, main, user, both] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_units(main, 1, true);
    assert_units(user, 1, true);
    assert_units(both, 2, true);
    Ok(())
}

#[test]
fn another_graph_or_other_units_are_checked_whole() -> Result<(), String> {
    let with_tests = graph(&[("@app.main", APP)], &[("@tests.main", TESTS)])?;
    let reports = replay(&[alone(APP)?, with_tests.clone(), alone(APP)?])?;
    let [_, grown, shrunk] = reports.as_slice() else {
        return Err(format!("{reports:?}"));
    };
    assert_whole(grown, CheckFallback::Graph);
    assert_whole(shrunk, CheckFallback::Graph);
    // The same graph, checked for one unit and then for two.
    let session = CheckSession::open();
    let both = picture(&check(&with_tests));
    let one = without_facts(|| check_targets(&with_tests, &["@app".to_owned()], &[]));
    let report = session.last().ok_or("the session has no report")?;
    assert_whole(&report, CheckFallback::Context);
    drop(session);
    assert_eq!(
        picture(&one),
        picture(&without_facts(|| check_targets(
            &with_tests,
            &["@app".to_owned()],
            &[]
        )))
    );
    assert_eq!(both, picture(&check(&with_tests)));
    Ok(())
}

#[test]
fn a_check_that_records_facts_takes_nothing_from_a_session() -> Result<(), String> {
    let input = alone(APP)?;
    let units = UNITS.map(str::to_owned);
    let recorded = picture(&check_targets(&input, &units, &[]));
    let session = CheckSession::open();
    let first = check(&input);
    assert_eq!(picture(&check_targets(&input, &units, &[])), recorded);
    let report = session.last().ok_or("the session has no report")?;
    assert_eq!(report.fallback(), Some(CheckFallback::Facts));
    assert!(!report.kept());
    // The session still holds the check before it.
    let again = check(&input);
    assert_eq!(picture(&again), picture(&first));
    let report = session.last().ok_or("the session has no report")?;
    assert_units(&report, 0, true);
    Ok(())
}

#[test]
fn sessions_nest_and_end() -> Result<(), String> {
    let input = alone(APP)?;
    let edited = alone(&edit(APP, "511i32", "510i32")?)?;
    let outer = CheckSession::open();
    assert_eq!(outer.last(), None);
    let _ = check(&input);
    {
        let inner = CheckSession::open();
        assert_eq!(inner.last(), None);
        let _ = check(&edited);
        let report = inner.last().ok_or("the session has no report")?;
        assert_whole(&report, CheckFallback::First);
    }
    // The outer session goes on from the check it held.
    let _ = check(&edited);
    let report = outer.last().ok_or("the session has no report")?;
    assert_units(&report, 1, true);
    outer.forget();
    let _ = check(&edited);
    let report = outer.last().ok_or("the session has no report")?;
    assert_whole(&report, CheckFallback::First);
    drop(outer);
    // No session: nothing is kept, and nothing is reported.
    let _ = check(&input);
    let closed = CheckSession::open();
    assert_eq!(closed.last(), None);
    Ok(())
}

#[test]
fn a_target_is_resolved_against_the_program_of_each_check() -> Result<(), String> {
    let program = |code: &str| {
        format!(
            "use @std.process.ExitCode\n\n\
             fn pick takes {{x: U64}} returns r: U64 do return {code} endfn\n\n\
             proc main\n  returns code: ExitCode\n  visibility @public\n  do\n    \
             if (Equatable.equal (pick 0u64) 7u64) then\n      return (ExitCode 0u8)\n    \
             else\n      return (ExitCode 1u8)\n    endif\nendproc\n"
        )
    };
    let entry = "@app.main.main";
    let target = TargetEntry::new(
        "project.vibon",
        Some(DataReference::new(entry, ByteSpan::new(0, entry.len()))),
        Vec::new(),
    );
    let run = |source: &str| -> Result<CheckResult, String> {
        let input = super::input(&[("@app", UnitKind::Bin, &[("@app.main", source)])])?;
        Ok(without_facts(|| {
            check_targets(&input, &["@app".to_owned()], std::slice::from_ref(&target))
        }))
    };
    let steps = [program("7u64"), program("9u64"), program("7u64")];
    let alone = steps
        .iter()
        .map(|source| run(source).map(|result| picture(&result)))
        .collect::<Result<Vec<_>, _>>()?;
    let session = CheckSession::open();
    for (index, (source, alone)) in steps.iter().zip(&alone).enumerate() {
        let result = run(source)?;
        assert!(!result.has_errors(), "{:#?}", result.diagnostics());
        assert_eq!(result.targets().len(), 1);
        let found = picture(&result);
        assert!(
            found == *alone,
            "step {index} differs {}",
            difference(&found, alone)
        );
        let report = session.last().ok_or("the session has no report")?;
        if index > 0 {
            assert_eq!(report.fallback(), None, "{report:?}");
            assert_eq!(report.units_checked(), 1, "{report:?}");
        }
    }
    Ok(())
}
