//! The routine table: generated code and the stepper perform each kind through
//! the same methods of the context.
//!
//! Three lists meet here. The stepper's `METHODS` names the methods of the
//! context its arm of each kind calls. The generator's `CALLS` names the
//! routines of the bridge its arm of each kind calls. The bridge's `ROUTINES`
//! names the methods each routine calls. `CALLS` through `ROUTINES` is
//! therefore the methods generated code performs a kind through, and it is
//! held equal to `METHODS`, kind by kind.
//!
//! Each list is held to its source by its own crate: the stepper's arms to
//! `METHODS` and the routines' bodies to `ROUTINES` by tests there, and the
//! generator's arms to `CALLS` by `routine!`, which compiles only for a
//! routine the table lists under the kind it names, and by the reading of the
//! arms below.

use std::collections::BTreeSet;

use vibra_codegen::{CALLS, GENERATED};
use vibra_exec::InstKind;
use vibra_nexus_bridge::{ROUTINES, Routine};
use vibra_nexus_eval::{METHODS, STEPPED};

type Table<'t> = &'t [(InstKind, &'t [&'t str])];

/// The row of `kind` in `table`, when the table has exactly one.
fn row<'t>(table: Table<'t>, kind: InstKind) -> Option<&'t [&'t str]> {
    let mut rows = table.iter().filter(|(listed, _)| *listed == kind);
    match (rows.next(), rows.next()) {
        (Some((_, row)), None) => Some(*row),
        _ => None,
    }
}

/// What is wrong between the generator's side (`calls` through `routines`)
/// and the stepper's (`methods`) over the kinds of `generated`: nothing, for
/// the three lists as they are.
fn disagreements(
    generated: &[InstKind],
    calls: Table<'_>,
    routines: &[Routine],
    methods: Table<'_>,
) -> Vec<String> {
    let mut found = Vec::new();
    let kinds: Vec<InstKind> = calls.iter().map(|(kind, _)| *kind).collect();
    if kinds != generated {
        found.push(format!(
            "the table's kinds are {kinds:?} and the generated kinds are {generated:?}"
        ));
    }
    let mut called = BTreeSet::new();
    for kind in generated {
        let name = kind.name();
        let (Some(names), Some(stepped)) = (row(calls, *kind), row(methods, *kind))
        else {
            found.push(format!("`{name}` has no row of its own on both sides"));
            continue;
        };
        let mut through = BTreeSet::new();
        for routine in names {
            if !called.insert(*routine) {
                found.push(format!("`{routine}` is called for two kinds"));
            }
            match routines.iter().find(|listed| listed.name == *routine) {
                Some(listed) => through.extend(listed.methods.iter().copied()),
                None => found.push(format!(
                    "`{name}` calls `{routine}`, which is no routine of the bridge"
                )),
            }
        }
        let stepped: BTreeSet<&str> = stepped.iter().copied().collect();
        if through != stepped {
            found.push(format!(
                "`{name}` is generated through {through:?} and stepped through {stepped:?}"
            ));
        }
    }
    for routine in routines {
        if !called.contains(routine.name) {
            found.push(format!("no kind calls `{}`", routine.name));
        }
    }
    found
}

/// `ROUTINES` with the methods of `name` replaced.
fn renamed(name: &str, methods: &'static [&'static str]) -> Vec<Routine> {
    let mut copy = ROUTINES.to_vec();
    let routine = copy
        .iter_mut()
        .find(|routine| routine.name == name)
        .expect("a routine of the bridge");
    routine.methods = methods;
    copy
}

/// 06 Native execution: "The stepper and generated code share these
/// transfers." Row I1: every generated kind maps to the same set of methods of
/// the context on both sides, be it one method, several, or none, and a copy
/// of the bridge's list in which one routine names another method is seen.
#[test]
fn atk_native_routine_table() {
    assert_eq!(
        disagreements(GENERATED, CALLS, ROUTINES, METHODS),
        Vec::<String>::new()
    );

    // The three lists are over the same kinds: each generated kind is stepped,
    // and the stepper's table has its rows in the order of its kinds.
    let stepped: Vec<InstKind> = METHODS.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(stepped, STEPPED);
    for kind in GENERATED {
        assert!(STEPPED.contains(kind), "{kind:?}");
    }

    // A kind of one method, kinds of several, and the kind of none, as the
    // stepper's table has them.
    let through = |kind: InstKind| {
        row(CALLS, kind)
            .expect("a row")
            .iter()
            .flat_map(|name| {
                let routine = ROUTINES.iter().find(|routine| routine.name == *name);
                routine.expect("a routine").methods.iter().copied()
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(through(InstKind::Intrinsic), ["intrinsic"]);
    assert_eq!(
        through(InstKind::Constant),
        ["constant_text", "constant_bytes"]
    );
    assert_eq!(through(InstKind::Call), ["call", "call_value"]);
    assert_eq!(
        through(InstKind::TailCall),
        ["tail_call", "tail_call_value"]
    );
    assert_eq!(through(InstKind::Host), ["host"]);
    assert_eq!(through(InstKind::Plan), ["plan"]);
    assert_eq!(through(InstKind::Type), ["type_descriptor"]);
    assert_eq!(through(InstKind::Instantiate), ["instantiate"]);
    assert_eq!(through(InstKind::Await), ["await_plan", "tail_await"]);
    assert_eq!(through(InstKind::Jump), [""; 0]);
    assert_eq!(through(InstKind::EntryParams), [""; 0]);

    // The protection: a copy of the bridge's list in which one routine names
    // another method.
    assert_eq!(
        disagreements(
            GENERATED,
            CALLS,
            &renamed("nexus_copy", &["move_slot"]),
            METHODS
        ),
        ["`Copy` is generated through {\"move_slot\"} and stepped through {\"copy\"}"]
    );
    assert_eq!(
        disagreements(
            GENERATED,
            CALLS,
            &renamed("nexus_intrinsic", &["scalar_op"]),
            METHODS
        ),
        [
            "`Intrinsic` is generated through {\"scalar_op\"} and stepped through \
             {\"intrinsic\"}"
        ]
    );
    // And so for every routine: with the methods of the routine after it in
    // the list, or with none.
    for (index, routine) in ROUTINES.iter().enumerate() {
        let next = &ROUTINES[(index + 1) % ROUTINES.len()];
        for methods in [next.methods, &[]] {
            let copy = renamed(routine.name, methods);
            assert_ne!(
                disagreements(GENERATED, CALLS, &copy, METHODS),
                Vec::<String>::new(),
                "`{}` naming {methods:?}",
                routine.name
            );
        }
    }
}

/// The comparison sees each way the generator's side can leave the stepper's:
/// a kind that calls another kind's routine, a routine the bridge lacks, a
/// kind without a row, and a routine no kind calls.
#[test]
fn a_table_that_leaves_the_stepper_is_reported() {
    let with = |kind: InstKind, names: &'static [&'static str]| {
        CALLS
            .iter()
            .map(|(listed, row)| (*listed, if *listed == kind { names } else { *row }))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        disagreements(
            GENERATED,
            &with(InstKind::Copy, &["nexus_move"]),
            ROUTINES,
            METHODS
        ),
        [
            "`Copy` is generated through {\"move_slot\"} and stepped through {\"copy\"}",
            "`nexus_move` is called for two kinds",
            "no kind calls `nexus_copy`",
        ]
    );
    assert_eq!(
        disagreements(
            GENERATED,
            &with(InstKind::Intrinsic, &["nexus_row"]),
            ROUTINES,
            METHODS
        ),
        [
            "`Intrinsic` calls `nexus_row`, which is no routine of the bridge",
            "`Intrinsic` is generated through {} and stepped through {\"intrinsic\"}",
            "no kind calls `nexus_intrinsic`",
        ]
    );
    assert_eq!(
        disagreements(
            GENERATED,
            &with(InstKind::Jump, &["nexus_ret"]),
            ROUTINES,
            METHODS
        ),
        [
            "`Jump` is generated through {\"ret\"} and stepped through {}",
            "`nexus_ret` is called for two kinds",
        ]
    );
    let without: Vec<_> = CALLS
        .iter()
        .filter(|(kind, _)| *kind != InstKind::Drop)
        .copied()
        .collect();
    let report = disagreements(GENERATED, &without, ROUTINES, METHODS);
    assert_eq!(report.len(), 3, "{report:?}");
    assert!(
        report[0].starts_with("the table's kinds are "),
        "{report:?}"
    );
    assert_eq!(
        report[1..],
        [
            "`Drop` has no row of its own on both sides",
            "no kind calls `nexus_drop`",
        ]
    );
}

/// The table has one row for each generated kind, in the order of `GENERATED`,
/// and names no routine twice.
#[test]
fn the_table_has_one_row_for_each_generated_kind() {
    let kinds: Vec<InstKind> = CALLS.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, GENERATED);
    let names: Vec<&str> = CALLS
        .iter()
        .flat_map(|(_, names)| names.iter().copied())
        .collect();
    let distinct: BTreeSet<&str> = names.iter().copied().collect();
    assert_eq!(distinct.len(), names.len());
    // Every routine of the bridge is the routine of a kind.
    let routines: BTreeSet<&str> =
        ROUTINES.iter().map(|routine| routine.name).collect();
    assert_eq!(distinct, routines);
    // The three kinds that are no call: a jump inside the step function, the
    // parameters of the entry, which the run of the entry fills, and the
    // type table, which the context holds before the first step.
    let silent: Vec<InstKind> = CALLS
        .iter()
        .filter(|(_, names)| names.is_empty())
        .map(|(kind, _)| *kind)
        .collect();
    assert_eq!(
        silent,
        [
            InstKind::Jump,
            InstKind::EntryParams,
            InstKind::Types,
            InstKind::Implementations
        ]
    );
}

/// The generator's source names the parameters of the entry in its table and
/// in the rows of the descriptor, which are data, and nowhere else: no arm,
/// and no other source, emits code for them.
#[test]
fn no_code_is_emitted_for_the_parameters_of_the_entry() {
    let named: Vec<&str> = SOURCE
        .lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .filter(|line| line.contains("EntryParams") || line.contains("entry_params"))
        .map(str::trim)
        .collect();
    assert_eq!(named, ["(InstKind::EntryParams, &[]),"]);
    for (name, source) in [
        ("emit.rs", include_str!("../../src/emit.rs")),
        ("descriptor.rs", include_str!("../../src/descriptor.rs")),
        ("services.rs", include_str!("../../src/services.rs")),
    ] {
        let named: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .filter(|line| {
                line.contains("EntryParams") || line.contains("entry_params")
            })
            .map(str::trim)
            .collect();
        let expected: &[&str] = match name {
            "emit.rs" => &["InstKind::EntryParams,"],
            "descriptor.rs" => &[
                // The bound of the table, and its length.
                "program.entry_params.len(),",
                "program.entry_params.len(),",
                // Its rows.
                "if program.entry_params.is_empty() {",
                "let mut blob = Blob::zeroed(row * program.entry_params.len(), 8);",
                "for (position, param) in program.entry_params.iter().enumerate() {",
            ],
            _ => &[],
        };
        assert_eq!(named, expected, "{name}");
    }
    // The descriptor is data: its source calls no routine and builds no code.
    let descriptor = include_str!("../../src/descriptor.rs");
    for code in [
        "routine!",
        "FunctionBuilder",
        "translate",
        "define_function(",
    ] {
        assert!(!descriptor.contains(code), "descriptor.rs has `{code}`");
    }
}

// -- the arms, read from the generator's source ---------------------------------

const SOURCE: &str = include_str!("../../src/function.rs");

/// The text of the method of the translator that starts at `header`, up to
/// the next method or the end of the `impl`, without comment lines and
/// without white space.
fn body(source: &str, header: &str) -> String {
    let start = source.find(header).expect("the translator has the method");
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

/// One use of `routine!`: the arm it is in, the kind it names, and the
/// routine.
#[derive(Debug, PartialEq, Eq)]
struct Named {
    arm: String,
    kind: String,
    routine: String,
}

/// The arms of `family` (`Inst` or `Terminator`) in `text`, in order, and the
/// uses of `routine!` in them.
fn arms(text: &str, family: &str) -> (Vec<String>, Vec<Named>) {
    let pattern = format!("{family}::");
    let (mut arms, mut named) = (Vec::<String>::new(), Vec::new());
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
        if let Some(call) = rest.strip_prefix("routine!(") {
            let kind = identifier(call);
            let routine = identifier(&call[kind.len() + 2..]);
            let arm = arms.last().map_or("", String::as_str);
            // `Await` has no arm of its own: it is the plan callee of these
            // two, each with its own routine.
            let arm = match (plan_callee, arm, routine) {
                (true, "Call", "nexus_await")
                | (true, "TailCall", "nexus_tail_await") => "Await",
                (true, _, _) => "a misplaced plan callee",
                (false, _, _) => arm,
            };
            named.push(Named {
                arm: arm.to_owned(),
                kind: kind.to_owned(),
                routine: routine.to_owned(),
            });
        }
    }
    (arms, named)
}

/// What is wrong between the arms of the generator in `source` and `CALLS`:
/// nothing, for the generator as it is.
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
        let (arms, named) = arms(&text, family);
        if text.matches("\"nexus_").count() != named.len() {
            found.push(format!(
                "an arm of `{family}` names a routine without `routine!`"
            ));
        }
        for name in named {
            if name.arm != name.kind {
                found.push(format!(
                    "the arm of `{}` calls `{}` as `{}`",
                    name.arm, name.routine, name.kind
                ));
            }
            used.insert((name.kind, name.routine));
        }
        seen_arms.extend(arms);
    }
    // The parameters of the entry and the two tables are no instruction: no
    // arm emits them. An `await` is the plan callee of two arms, read above.
    let generated: Vec<&str> = GENERATED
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
    if seen_arms != generated {
        found.push(format!(
            "the arms are {seen_arms:?} and `GENERATED` is {generated:?}"
        ));
    }
    let listed: BTreeSet<(String, String)> = CALLS
        .iter()
        .flat_map(|(kind, names)| {
            names
                .iter()
                .map(|name| (kind.name().to_owned(), (*name).to_owned()))
        })
        .collect();
    for (kind, routine) in listed.difference(&used) {
        found.push(format!(
            "`CALLS` lists `{routine}` under `{kind}` and no arm calls it"
        ));
    }
    for (kind, routine) in used.difference(&listed) {
        found.push(format!(
            "an arm of `{kind}` calls `{routine}`, which `CALLS` lacks"
        ));
    }
    found
}

#[test]
fn every_arm_calls_exactly_the_routines_the_table_lists_for_its_kind() {
    assert_eq!(audit(SOURCE), Vec::<String>::new());
}

/// Replaces the one occurrence of `from` in the generator's source.
fn changed(from: &str, to: &str) -> String {
    let source = SOURCE.replace("\r\n", "\n");
    assert_eq!(source.matches(from).count(), 1, "`{from}`");
    source.replace(from, to)
}

/// The reading of the arms reports each way an arm can leave the table: the
/// generator's source with one arm changed is not clean.
#[test]
fn an_arm_that_leaves_the_table_is_reported() {
    let direct = changed(
        "self.checked(routine!(Copy, \"nexus_copy\"), &[ctx, dst, src])",
        "self.checked(\"nexus_copy\", &[ctx, dst, src])",
    );
    assert_eq!(
        audit(&direct),
        [
            "an arm of `Inst` names a routine without `routine!`",
            "`CALLS` lists `nexus_copy` under `Copy` and no arm calls it",
        ]
    );

    let another_kind = changed(
        "self.checked(routine!(Move, \"nexus_move\"), &[ctx, dst, src])",
        "self.checked(routine!(Drop, \"nexus_drop\"), &[ctx, dst])",
    );
    assert_eq!(
        audit(&another_kind),
        [
            "the arm of `Move` calls `nexus_drop` as `Drop`",
            "`CALLS` lists `nexus_move` under `Move` and no arm calls it",
        ]
    );

    let unlisted = changed(
        "routine!(Intrinsic, \"nexus_intrinsic\"),",
        "routine!(Intrinsic, \"nexus_op\"),",
    );
    assert_eq!(
        audit(&unlisted),
        [
            "`CALLS` lists `nexus_intrinsic` under `Intrinsic` and no arm calls it",
            "an arm of `Intrinsic` calls `nexus_op`, which `CALLS` lacks",
        ]
    );

    // The two routines of `Await` are one each for its two transfers.
    let misplaced = changed(
        "routine!(Await, \"nexus_tail_await\"),",
        "routine!(Await, \"nexus_await\"),",
    );
    assert_eq!(
        audit(&misplaced),
        [
            "the arm of `a misplaced plan callee` calls `nexus_await` as `Await`",
            "`CALLS` lists `nexus_tail_await` under `Await` and no arm calls it",
        ]
    );

    let missing_arm = changed(
        "            Inst::Drop { slot } => {\n                let slot = \
         self.imm32(slot.0);\n                self.checked(routine!(Drop, \
         \"nexus_drop\"), &[ctx, slot])\n            }\n",
        "",
    );
    let report = audit(&missing_arm);
    assert_eq!(report.len(), 2, "{report:?}");
    assert!(report[0].starts_with("the arms are "), "{report:?}");
    assert_eq!(
        report[1],
        "`CALLS` lists `nexus_drop` under `Drop` and no arm calls it"
    );
}
