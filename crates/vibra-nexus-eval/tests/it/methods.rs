//! `METHODS` against the stepper's arms, read from the stepper's source.
//!
//! The arms call the context through `via!`, which does not compile unless
//! `METHODS` lists the method under the kind the call names. What that leaves
//! open is checked here: an arm that names another arm's kind, an arm that
//! calls the context without `via!`, and an entry of the table no arm uses.

use std::collections::BTreeSet;

use vibra_exec::InstKind;
use vibra_nexus_eval::{METHODS, STEPPED};

const SOURCE: &str = include_str!("../../src/lib.rs");

/// The text of the method of the stepper that starts at `header`, up to the
/// next method or the end of the `impl`, without comment lines and without
/// white space.
fn body(source: &str, header: &str) -> String {
    let start = source.find(header).expect("the stepper has the method");
    let rest = &source[start + header.len()..];
    let ends = [rest.find("\n    fn "), rest.find("\n}\n")];
    let end = ends.into_iter().flatten().min().unwrap_or(rest.len());
    rest[..end]
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .flat_map(str::chars)
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// The identifier `text` starts with.
fn identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(text.len());
    &text[..end]
}

/// One call of `via!`: the arm it is in, the kind it names, and the method.
#[derive(Debug, PartialEq, Eq)]
struct Call {
    arm: String,
    kind: String,
    method: String,
}

/// The arms of `family` (`Inst` or `Terminator`) in `text`, in order, and the
/// calls of `via!` in them.
fn arms(text: &str, family: &str) -> (Vec<String>, Vec<Call>) {
    let pattern = format!("{family}::");
    let (mut arms, mut calls) = (Vec::<String>::new(), Vec::new());
    let mut plan_callee = false;
    for (at, _) in text.char_indices() {
        let rest = &text[at..];
        let after_identifier = text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if let Some(name) = rest.strip_prefix(&pattern)
            && !after_identifier
        {
            arms.push(identifier(name).to_owned());
            plan_callee = false;
        }
        if rest.starts_with("Callee::") {
            plan_callee = rest.starts_with("Callee::Plan{");
        }
        if let Some(call) = rest.strip_prefix("via!(ctx,") {
            let kind = identifier(call);
            let method = identifier(&call[kind.len() + 1..]);
            let arm = arms.last().map_or("", String::as_str);
            // Only these two nested arms implement Await. Swapping
            // the two methods must not preserve the audit.
            let arm = match (plan_callee, arm, method) {
                (true, "Call", "await_plan") | (true, "TailCall", "tail_await") => {
                    "Await"
                }
                (true, _, _) => "invalid plan callee",
                (false, _, _) => arm,
            };
            calls.push(Call {
                arm: arm.to_owned(),
                kind: kind.to_owned(),
                method: method.to_owned(),
            });
        }
    }
    (arms, calls)
}

/// What is wrong between the arms of the stepper in `source` and `METHODS`:
/// nothing, for the stepper as it is.
fn audit(source: &str) -> Vec<String> {
    let source = source.replace("\r\n", "\n");
    let mut found = Vec::new();
    let mut seen_arms = Vec::new();
    let mut used = BTreeSet::new();
    for (header, family) in [
        ("    fn inst(", "Inst"),
        ("    fn terminator(", "Terminator"),
    ] {
        let text = body(&source, header);
        if text.contains("ctx.") {
            found.push(format!("an arm of `{family}` calls the context directly"));
        }
        let (arms, calls) = arms(&text, family);
        for call in calls {
            if call.arm != call.kind {
                found.push(format!(
                    "the arm of `{}` calls `{}` as `{}`",
                    call.arm, call.method, call.kind
                ));
            }
            used.insert((call.kind, call.method));
        }
        seen_arms.extend(arms);
    }
    // Entry parameters and the two tables have no arm. Await has two nested
    // callee arms, checked above and against the methods of their own row
    // below.
    let stepped: Vec<&str> = STEPPED
        .iter()
        .filter(|kind| {
            !matches!(
                kind,
                InstKind::EntryParams
                    | InstKind::Await
                    | InstKind::Types
                    | InstKind::Implementations
            )
        })
        .map(|kind| kind.name())
        .collect();
    if seen_arms != stepped {
        found.push(format!(
            "the arms are {seen_arms:?} and `STEPPED` is {stepped:?}"
        ));
    }
    let listed: BTreeSet<(String, String)> = METHODS
        .iter()
        .flat_map(|(kind, methods)| {
            methods
                .iter()
                .map(|method| (kind.name().to_owned(), (*method).to_owned()))
        })
        .collect();
    for (kind, method) in listed.difference(&used) {
        found.push(format!(
            "`METHODS` lists `{method}` under `{kind}` and no arm calls it"
        ));
    }
    for (kind, method) in used.difference(&listed) {
        found.push(format!(
            "an arm of `{kind}` calls `{method}`, which `METHODS` lacks"
        ));
    }
    found
}

#[test]
fn every_arm_calls_exactly_the_methods_the_table_lists_for_its_kind() {
    assert_eq!(audit(SOURCE), Vec::<String>::new());
}

/// The table has one row for each kind of `STEPPED`, in its order, and names
/// no method twice under a kind.
#[test]
fn the_table_has_one_row_for_each_stepped_kind() {
    let kinds: Vec<InstKind> = METHODS.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, STEPPED);
    for (kind, methods) in METHODS {
        let distinct: BTreeSet<&str> = methods.iter().copied().collect();
        assert_eq!(distinct.len(), methods.len(), "{kind:?}");
        // Only a jump, and the parameters of the entry and the type table,
        // which have no arm, are no call of the context.
        let no_call = matches!(
            kind,
            InstKind::Jump
                | InstKind::EntryParams
                | InstKind::Types
                | InstKind::Implementations
        );
        assert_eq!(methods.is_empty(), no_call, "{kind:?}");
    }
    let intrinsic = METHODS
        .iter()
        .find(|(kind, _)| *kind == InstKind::Intrinsic)
        .map(|(_, methods)| *methods);
    assert_eq!(intrinsic, Some(&["intrinsic"][..]));
    assert!(METHODS.contains(&(InstKind::Plan, &["plan"][..])));
    assert!(METHODS.contains(&(InstKind::Type, &["type_descriptor"][..])));
    assert!(METHODS.contains(&(InstKind::Instantiate, &["instantiate"][..])));
    assert!(METHODS.contains(&(InstKind::Select, &["select"][..])));
    assert!(METHODS.contains(&(InstKind::Await, &["await_plan", "tail_await"][..])));
}

/// Replaces the one occurrence of `from` in the stepper's source.
fn changed(from: &str, to: &str) -> String {
    let source = SOURCE.replace("\r\n", "\n");
    assert_eq!(source.matches(from).count(), 1, "`{from}`");
    source.replace(from, to)
}

/// The reading of the arms reports each way an arm can leave the table: the
/// stepper's source with one arm changed is not clean.
#[test]
fn an_arm_that_leaves_the_table_is_reported() {
    let direct = changed(
        "via!(ctx, Copy, copy(dst.0, src.0))",
        "ctx.copy(dst.0, src.0)",
    );
    assert_eq!(
        audit(&direct),
        [
            "an arm of `Inst` calls the context directly",
            "`METHODS` lists `copy` under `Copy` and no arm calls it",
        ]
    );

    let another_kind = changed(
        "via!(ctx, Move, move_slot(dst.0, src.0))",
        "via!(ctx, Drop, drop_slot(src.0))",
    );
    assert_eq!(
        audit(&another_kind),
        [
            "the arm of `Move` calls `drop_slot` as `Drop`",
            "`METHODS` lists `move_slot` under `Move` and no arm calls it",
        ]
    );

    let unlisted = changed(
        "via!(
                ctx,
                Intrinsic,
                intrinsic(*intrinsic, &slots(args), dst.0, origin.0)
            )",
        "via!(ctx, Intrinsic, copy(dst.0, dst.0))",
    );
    assert_eq!(
        audit(&unlisted),
        [
            "`METHODS` lists `intrinsic` under `Intrinsic` and no arm calls it",
            "an arm of `Intrinsic` calls `copy`, which `METHODS` lacks",
        ]
    );

    let misplaced = changed(
        "tail_await(plan.0, origin.0)",
        "await_plan(plan.0, origin.0)",
    );
    assert!(
        audit(&misplaced)
            .iter()
            .any(|message| message.contains("invalid plan callee"))
    );

    let missing_arm = changed(
        "            Inst::Drop { slot } => via!(ctx, Drop, drop_slot(slot.0)),\n",
        "",
    );
    let report = audit(&missing_arm);
    assert_eq!(report.len(), 2, "{report:?}");
    assert!(report[0].starts_with("the arms are "), "{report:?}");
    assert_eq!(
        report[1],
        "`METHODS` lists `drop_slot` under `Drop` and no arm calls it"
    );
}
