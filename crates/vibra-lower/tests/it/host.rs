//! Host-bound members and an entry that takes grant leaves.

use std::collections::BTreeSet;

use vibra_diagnostics::{Diagnostic, DiagnosticCode};
use vibra_exec::{
    Callee, EntryParam, FuncId, HOST_ROWS, Inst, ObjectKind, Program, ReplyShape, Slot,
    Terminator, verified,
};
use vibra_host::startup::EntryShape;
use vibra_ir::external::CompilerIntrinsic;
use vibra_ir::external::host::{HostOp, TestWorldOp};
use vibra_ir::{
    Case, CheckedProgram, HostBinding, Library, Type, TypeBody, TypeDefinition,
};
use vibra_lower::{LowerError, Refusal, lower, lower_with_leaves};
use vibra_workspace::identity::build::reachable_symbols;
use vibra_workspace::run::PreparedTarget;

use crate::support::checked_test_with;
use crate::targets::{
    SLICE_CASES, UNCOVERED, directories, leaves, prepared, project, slice_case, target,
    with_cases,
};

const USES: &str = "
use @std.env.EnvReadArgs enduse
use @std.fs.DirReadText enduse
use @std.fs.FsError enduse
use @std.fs.RelativePath enduse
use @std.process.ExitCode enduse
";

const EFFECTS: &str = "@std.env.EnvReadArgs @std.fs.DirReadText";

/// Reads `a.txt` of `@notes` once, by the one call `read`.
fn reading(read: &str) -> PreparedTarget {
    target(
        &project(EFFECTS, &directories(&["notes"], "")),
        &format!(
            "{USES}
            proc main takes {{args: EnvReadArgs notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
                {read}
                return ExitCode(0u8)
              endproc"
        ),
    )
}

#[track_caller]
fn lowered(target: &PreparedTarget) -> Program {
    let program = lower_with_leaves(&target.program, &leaves(target))
        .unwrap_or_else(|error| panic!("{error}"));
    verified(&program).unwrap_or_else(|error| panic!("{error}\n{program}"));
    program
}

/// The shapes of the transfers of `program`, with the operation of each.
fn shapes(program: &Program) -> Vec<(HostOp, &ReplyShape)> {
    program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .filter_map(|block| match &block.term {
            Terminator::Host { op, shape, .. } => Some((*op, shape)),
            _ => None,
        })
        .collect()
}

/// The definition of the declared type at `path`.
fn definition<'a>(program: &'a CheckedProgram, path: &str) -> &'a TypeDefinition {
    program
        .module_set()
        .types()
        .types()
        .values()
        .find(|definition| definition.id().path() == path)
        .unwrap()
}

/// The name of the case at `index` of the variant type at `path`.
fn case_name<'a>(program: &'a CheckedProgram, path: &str, index: u32) -> &'a str {
    let TypeBody::Variant(cases) = definition(program, path).body() else {
        panic!("{path} is no variant type")
    };
    &cases[index as usize].name
}

#[test]
fn the_fixture_lowers_whole() {
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME");
    let cases = std::fs::read_dir(corpus)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.starts_with("V2-RUNTIME-slice-"))
        .collect::<BTreeSet<_>>();
    assert_eq!(cases, SLICE_CASES.map(str::to_owned).into());
    for name in SLICE_CASES {
        let target = slice_case(name);
        let program = lowered(&target);
        assert_eq!(
            program.functions.len(),
            target.program.reachable().len(),
            "{name}"
        );
    }
}

#[test]
fn the_symbols_are_the_reachable_operations() {
    for name in SLICE_CASES {
        let target = slice_case(name);
        let symbols = lowered(&target).host_symbols();
        assert_eq!(
            symbols.into_iter().collect::<Vec<_>>(),
            reachable_symbols(&target.program),
            "{name}"
        );
    }
    // The ceiling and the leaf name the read, and no path performs it.
    let unread = reading("");
    assert!(lowered(&unread).host_symbols().is_empty());
    assert!(reachable_symbols(&unread.program).is_empty());
}

/// 06 Host calls: one member, one transfer. A plan awaited twice enters the
/// same function twice.
#[test]
fn a_host_member_is_one_transfer_on_its_receiver() {
    for read in [
        "let _ be await DirReadText.read(notes at) endlet",
        "let plan be DirReadText.read(notes at) endlet
         let _ be await plan endlet
         let _ be await plan endlet",
    ] {
        let program = lowered(&reading(read));
        let members = program
            .functions
            .iter()
            .filter(|function| {
                function
                    .blocks
                    .iter()
                    .any(|block| matches!(block.term, Terminator::Host { .. }))
            })
            .collect::<Vec<_>>();
        let [member] = members.as_slice() else {
            panic!("{program}")
        };
        assert_eq!(member.name, "std.fs.DirReadText.read");
        // A default member of an interface takes the descriptor of its
        // receiver type first, then the receiver and the path.
        assert_eq!(member.params, 3);
        let [call, resumed] = member.blocks.as_slice() else {
            panic!("{program}")
        };
        assert!(call.insts.is_empty() && resumed.insts.is_empty());
        let Terminator::Host {
            op,
            grant,
            args,
            dst,
            resume,
            ..
        } = &call.term
        else {
            panic!("{program}")
        };
        assert_eq!(*op, HostOp::FsReadText);
        assert_eq!((grant.0, args.as_slice()), (1, &[vibra_exec::Slot(2)][..]));
        assert_eq!(resume.0, 1);
        assert_eq!(resumed.term, Terminator::Return { value: *dst });
    }
}

/// The indices of a shape are those of the checked error type: the same
/// program over `FsError` as the library declares it, and over a copy whose
/// cases stand in the reverse order.
#[test]
fn the_shape_follows_the_checked_type() {
    let target = reading("let _ be await DirReadText.read(notes at) endlet");
    let reversed = with_cases(&target.program, "std.fs.FsError", |cases| {
        cases.reverse();
    })
    .unwrap();
    let mut indices = Vec::new();
    for program in [&target.program, &reversed] {
        let lowered = lower_with_leaves(program, &leaves(&target)).unwrap();
        verified(&lowered).unwrap();
        let shapes = shapes(&lowered);
        let [(HostOp::FsReadText, shape)] = shapes.as_slice() else {
            panic!("{lowered}")
        };
        assert_eq!(case_name(program, "std.result.Result", shape.ok), "ok");
        assert_eq!(case_name(program, "std.result.Result", shape.err), "err");
        let named = shape.cases.iter().map(|(name, _)| *name);
        assert!(named.eq(HostOp::FsReadText.row().error.cases()));
        for (name, index) in &shape.cases {
            assert_eq!(case_name(program, "std.fs.FsError", *index), *name);
        }
        indices.push(shape.cases.iter().map(|(_, i)| *i).collect::<Vec<_>>());
    }
    indices[1].reverse();
    assert_eq!(indices[0], indices[1]);
}

/// An error type that is not the registry's: a registered case is absent,
/// one more is declared, or one carries a field.
#[test]
fn an_error_type_without_the_registered_cases_is_refused() {
    let target = reading("let _ be await DirReadText.read(notes at) endlet");
    let refused = Refusal::UnsupportedHost(HostBinding::Operation(HostOp::FsReadText));
    let edits: [fn(&mut Vec<Case>); 3] = [
        |cases| cases.retain(|case| case.name != "denied"),
        |cases| cases.push(Case::new("extra", Vec::new())),
        |cases| cases[0].fields.push(("at".to_owned(), Type::U8)),
    ];
    for edit in edits {
        let program = with_cases(&target.program, "std.fs.FsError", edit).unwrap();
        assert_eq!(
            lower_with_leaves(&program, &leaves(&target)).map_err(crate::reason),
            Err(refused.clone())
        );
    }
    assert!(refused.to_string().ends_with("fs.readText"));
}

#[test]
fn an_uncovered_operation_is_refused_under_its_symbol() {
    let missing = HostOp::ALL
        .into_iter()
        .filter(|op| !HOST_ROWS.contains(op))
        .map(HostOp::symbol)
        .collect::<BTreeSet<_>>();
    assert_eq!(missing, UNCOVERED.iter().map(|case| case.symbol).collect());
    for case in &UNCOVERED {
        let target = case.target();
        let error = lower_with_leaves(&target.program, &leaves(&target)).unwrap_err();
        let LowerError::Refused(
            Refusal::UnsupportedHost(HostBinding::Operation(op)),
            _,
        ) = error
        else {
            panic!("{}: {error}", case.symbol)
        };
        assert_eq!(op.symbol(), case.symbol);
    }
}

/// A member of `TestWorld` and a narrowing are the implementation of a grant
/// too, so each is refused for its own row.
#[test]
fn a_test_world_member_and_a_narrowing_are_refused_under_their_symbols() {
    let test = checked_test_with(
        "fn unused returns r: Void do return void endfn",
        "use @std.assert enduse
        use @std.test.TestWorld enduse
        test \"sample\" takes {world: TestWorld} performs {TestWorld}
          do let _ be await TestWorld.clocks(world) endlet endtest",
    );
    assert_eq!(
        lower_with_leaves(&test, &["@world"]).map_err(crate::reason),
        Err(Refusal::UnsupportedHost(HostBinding::TestWorld(
            TestWorldOp::Clocks
        )))
    );
    let narrowed = reading("let _ be DirReadText.sub(notes at) endlet");
    assert_eq!(
        lower_with_leaves(&narrowed.program, &leaves(&narrowed)).map_err(crate::reason),
        Err(Refusal::UnsupportedIntrinsic(CompilerIntrinsic::GrantSub))
    );
}

#[test]
fn constants_cannot_smuggle_a_model_through_a_wrapper() {
    use vibra_ir::{
        CheckedModuleSet, Constant, Expr, FunctionBody, IrError, ModuleSetParts, Node,
        Value,
    };

    let target = target(
        &project(EFFECTS, &directories(&["notes"], "")),
        &format!(
            r#"{USES}
            use @std.fs.FsPolicy enduse
            use @std.policy.GrantLimits enduse
            use @std.policy.ScopeError enduse
            type Model of U8 {} endtype
            type Envelope of DirReadText endtype
            fn fetch takes {{v: DirReadText}} returns r: Envelope do return Envelope(v) endfn
            proc main takes {{args: EnvReadArgs notes: DirReadText}} returns code: ExitCode performs {{DirReadText}}
              do
                let Envelope(held) be fetch(notes) endlet
                let Result.ok(value: at) be RelativePath(["a.txt"]) endlet
                let Result.ok(value: _) be await DirReadText.read(held at) else return ExitCode(7u8) endlet
                return ExitCode(0u8)
              endproc"#,
            crate::targets::MODEL_IMPL
        ),
    );
    let set = target.program.module_set();
    let declared = |name: &str| {
        Type::Declared(
            set.types()
                .types()
                .keys()
                .find(|id| id.path().ends_with(name))
                .unwrap()
                .clone(),
            vec![],
        )
    };
    let envelope = declared(".Envelope");
    let model = declared(".Model");
    let constant = Constant::new(
        envelope.clone(),
        Value::Wrapper(Box::new(Value::Interface {
            held_type: model.clone(),
            held: Box::new(Value::Wrapper(Box::new(Value::U8(1)))),
        })),
    )
    .unwrap();
    let mut functions = set.functions().to_vec();
    let fetch = functions
        .iter_mut()
        .find(|f| f.name.ends_with(".fetch"))
        .unwrap();
    let value = Node::new(Expr::Literal(constant), fetch.origin.clone());
    fetch.body = FunctionBody::Expr(Box::new(Node::new(
        Expr::Return(Box::new(value)),
        fetch.origin.clone(),
    )));
    let results = [true, false].map(|implemented| {
        let parts = ModuleSetParts {
            library: set.library().clone(),
            types: set.types().types().values().cloned().collect(),
            interfaces: set.interfaces().values().cloned().collect(),
            globals: set.globals().to_vec(),
            functions: functions.clone(),
            implementations: set
                .implementations()
                .iter()
                .filter(|imp| implemented || imp.receiver() != &model)
                .cloned()
                .collect(),
        };
        CheckedModuleSet::try_new(parts)
            .and_then(|set| CheckedProgram::for_entry(set, target.program.entry()))
            .map(drop)
    });
    assert_eq!(
        results,
        [(); 2].map(|()| Err(IrError::NoEncoding {
            what: "a constant",
            ty: Box::new(envelope.clone()),
        }))
    );
}

/// 03 Operation interfaces: a type of the package implements `DirReadText`,
/// so an interface value may hold it, and a call on one is dispatched by what
/// it holds: the call tests which of the two its receiver is. Without the
/// `impl` the receiver is a sealed grant and the call tests nothing.
#[test]
fn a_call_a_model_could_receive_tests_its_receiver() {
    let source = |model: &str| {
        format!(
            "{USES}
            type Model of U8 {model} endtype
            proc main takes {{args: EnvReadArgs notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
                let _ be await DirReadText.read(notes at) endlet
                return ExitCode(0u8)
              endproc"
        )
    };
    let project = project(EFFECTS, &directories(&["notes"], ""));
    let sealed = |program: &vibra_exec::Program| {
        program
            .functions
            .iter()
            .flat_map(|function| &function.blocks)
            .flat_map(|block| &block.insts)
            .filter(|inst| matches!(inst, vibra_exec::Inst::Sealed { .. }))
            .count()
    };
    let plain = target(&project, &source(""));
    let plain = lower_with_leaves(&plain.program, &leaves(&plain)).unwrap();
    assert_eq!(sealed(&plain), 0, "{plain}");
    let modelled = target(
        &project,
        &source(crate::targets::MODEL_IMPL)
            .replace(
                "return ExitCode(0u8)",
                "let held: DirReadText be Model(1u8) endlet return ExitCode(0u8)",
            )
            .replacen(
                USES,
                &format!(
                    "{USES}
                use @std.fs.FsPolicy enduse
                use @std.policy.GrantLimits enduse
                use @std.policy.ScopeError enduse"
                ),
                1,
            ),
    );
    let modelled = lower_with_leaves(&modelled.program, &leaves(&modelled))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(sealed(&modelled), 1, "{modelled}");
    vibra_exec::verified(&modelled).unwrap();
}

/// 03 Cold plans and performed rows: a plan built through an interface value
/// that a model could hold keeps whichever receiver it was given. On the
/// sealed edge the plan is over the host member itself, so its await submits
/// to the broker with the grant; on the other edge it is over the member the
/// held descriptor selects, which runs as package code. Building either
/// enters nothing.
#[test]
fn a_held_plan_keeps_a_grant_on_the_sealed_edge_only() {
    let main = format!(
        "{USES}
        use @std.fs.FsPolicy enduse
        use @std.policy.GrantLimits enduse
        use @std.policy.ScopeError enduse
        type Model of U8 {} endtype
        proc main takes {{args: EnvReadArgs notes: DirReadText}}
          returns code: ExitCode performs {{DirReadText}}
          do
            let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
            let plan be DirReadText.read(notes at) endlet
            let _ be await plan endlet
            let _ be await plan endlet
            // A model is widened, so the call could receive one.
            let held: DirReadText be Model(1u8) endlet
            return ExitCode(0u8)
          endproc",
        crate::targets::MODEL_IMPL
    );
    let prepared = target(&project(EFFECTS, &directories(&["notes"], "")), &main);
    let program = lowered(&prepared);
    let main = program
        .functions
        .iter()
        .find(|function| function.name == "app.main.main")
        .unwrap();
    let insts = main.blocks.iter().flat_map(|block| &block.insts);
    assert_eq!(
        insts
            .clone()
            .filter(|inst| matches!(inst, Inst::Sealed { .. }))
            .count(),
        1,
        "{program}"
    );
    let planned = insts
        .filter_map(|inst| match inst {
            Inst::Plan { function, .. } => Some(&program.functions[function.index()]),
            _ => None,
        })
        .collect::<Vec<_>>();
    let [sealed, held] = planned.as_slice() else {
        panic!("two plans, one on each edge\n{program}")
    };
    let hosts = |function: &vibra_exec::Function| {
        function
            .blocks
            .iter()
            .any(|block| matches!(block.term, Terminator::Host { .. }))
    };
    assert!(hosts(sealed), "{program}");
    assert!(!hosts(held), "{program}");
    assert!(
        held.name.starts_with("apply a procedure value"),
        "{program}"
    );
    // Building is no transfer: the two awaits are the only calls of a plan,
    // and both borrow the one slot.
    let awaited = main
        .blocks
        .iter()
        .filter_map(|block| match block.term {
            Terminator::Call {
                callee: Callee::Plan { plan, .. },
                ..
            } => Some(plan),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(awaited.len(), 2, "{program}");
    assert_eq!(awaited[0], awaited[1], "{program}");
}

/// A target whose entry takes `parameters` and returns at once.
fn entry(parameters: &str, effects: &str, grants: &str) -> PreparedTarget {
    let takes = if parameters.is_empty() {
        String::new()
    } else {
        format!("takes {{{parameters}}}")
    };
    target(
        &project(effects, grants),
        &format!(
            "{USES}
            proc main {takes} returns code: ExitCode
              do return ExitCode(0u8) endproc"
        ),
    )
}

/// `params` against `shape`, name by name; an optional leaf has the indices
/// of `some` and `none` in the checked `Option`.
fn assert_shape(program: &CheckedProgram, params: &[EntryParam], shape: &EntryShape) {
    assert_eq!(params.len(), shape.leaves.len());
    let option = program.module_set().library().get(Library::Option).unwrap();
    for (param, leaf) in params.iter().zip(&shape.leaves) {
        assert_eq!(param.leaf, leaf.name.as_str());
        assert_eq!(param.optional.is_some(), leaf.optional, "{}", param.leaf);
        if let Some((some, none)) = param.optional {
            assert_eq!(case_name(program, option.path(), some), "some");
            assert_eq!(case_name(program, option.path(), none), "none");
        }
    }
}

#[test]
fn the_entry_parameters_equal_the_shape() {
    let args = "@std.env.EnvReadArgs";
    for (parameters, effects, grants, expected) in [
        ("", "", "[:]".to_owned(), vec![]),
        (
            "args: EnvReadArgs",
            args,
            directories(&[], ""),
            vec![("@args", false)],
        ),
        (
            "args: Option(EnvReadArgs)",
            args,
            directories(&[], ""),
            vec![("@args", true)],
        ),
        (
            "args: EnvReadArgs notes: Option(DirReadText)",
            args,
            directories(&["notes"], ""),
            vec![("@args", false), ("@notes", true)],
        ),
        // The order is the entry's, not that of the names.
        (
            "notes: Option(DirReadText) args: EnvReadArgs",
            args,
            directories(&["notes"], ""),
            vec![("@notes", true), ("@args", false)],
        ),
    ] {
        let target = entry(parameters, effects, &grants);
        let program = lowered(&target);
        let found = program
            .entry_params
            .iter()
            .map(|param| (param.leaf.as_str(), param.optional.is_some()))
            .collect::<Vec<_>>();
        assert_eq!(found, expected, "{parameters}");
        assert_shape(&target.program, &program.entry_params, &target.shape);
    }
    for name in SLICE_CASES {
        let target = slice_case(name);
        let program = lowered(&target);
        assert_shape(&target.program, &program.entry_params, &target.shape);
    }
}

/// The names come from the caller, one for each parameter.
#[test]
fn another_number_of_leaves_is_an_error() {
    let target = entry(
        "args: EnvReadArgs notes: Option(DirReadText)",
        "@std.env.EnvReadArgs",
        &directories(&["notes"], ""),
    );
    for names in [&[][..], &["@args"], &["@args", "@notes", "@more"]] {
        assert_eq!(
            lower_with_leaves(&target.program, names),
            Err(LowerError::LeafCount {
                parameters: 2,
                leaves: names.len()
            })
        );
    }
    assert_eq!(
        lower(&target.program),
        lower_with_leaves(&target.program, &[])
    );
}

/// 04 Targets: "every parameter type is a grant shape". A parameter that is
/// none has no checked program.
#[test]
fn an_entry_parameter_that_is_no_grant_shape_has_no_program() {
    let ended = prepared(
        &project("", "[:]"),
        &format!(
            "{USES}
            proc main takes {{n: U8}} returns code: ExitCode
              do return ExitCode(0u8) endproc"
        ),
    )
    .unwrap_err();
    let codes = ended
        .diagnostics
        .iter()
        .map(Diagnostic::code)
        .collect::<Vec<_>>();
    assert_eq!(codes, [DiagnosticCode::ProjectInvalidEntrySignature]);
}

/// An entry with a record parameter of nested required and optional leaves:
/// `logs` has the fields `reader` and `deep`, and `deep` the fields `list`
/// and `write`. Canonical field order puts `deep` before `reader`.
fn nested() -> PreparedTarget {
    entry(
        "args: EnvReadArgs
         logs: {reader: DirReadText deep: {write: DirReadText list: Option(DirReadText)}}
         out: Option(DirReadText)",
        "@std.env.EnvReadArgs",
        &directories(&["logs.deep.list", "logs.deep.write", "logs.reader", "out"], ""),
    )
}

/// 04 Targets: "A parameter of a record type has one leaf for each field,
/// named by the parameter and the field, and so on through nested records."
/// The program starts in a function the lowering adds. It takes the leaves in
/// the order of the shape and builds each record from them, innermost first,
/// each in storage order. It then calls the entry in tail position with one
/// argument for each parameter. Every leaf moves into exactly one cell or
/// argument.
#[test]
fn a_record_parameter_is_built_from_its_leaves() {
    let target = nested();
    assert_eq!(
        leaves(&target),
        [
            "@args",
            "@logs.deep.list",
            "@logs.deep.write",
            "@logs.reader",
            "@out"
        ]
    );
    let program = lowered(&target);
    assert_shape(&target.program, &program.entry_params, &target.shape);
    let optional = program
        .entry_params
        .iter()
        .map(|param| param.optional.is_some())
        .collect::<Vec<_>>();
    assert_eq!(optional, [false, true, false, false, true]);

    assert_eq!(
        program.functions.len(),
        target.program.reachable().len() + 1
    );
    assert_eq!(program.entry.index(), program.functions.len() - 1);
    let start = &program.functions[program.entry.index()];
    assert_eq!((start.params, start.env, start.slots), (5, false, 7));
    let [block] = &start.blocks[..] else {
        panic!("one block: {start:?}")
    };
    assert_eq!(
        block.insts,
        [
            Inst::Build {
                dst: Slot(5),
                kind: ObjectKind::Record,
                variant: 0,
                cells: vec![Slot(1), Slot(2)],
            },
            Inst::Build {
                dst: Slot(6),
                kind: ObjectKind::Record,
                variant: 0,
                cells: vec![Slot(5), Slot(3)],
            },
        ]
    );
    assert_eq!(
        block.term,
        Terminator::TailCall {
            callee: Callee::Direct(FuncId(0)),
            args: vec![Slot(0), Slot(6), Slot(4)],
        }
    );
    // The entry itself takes one slot for each parameter.
    assert_eq!(program.functions[0].params, 3);
}

/// An entry whose parameters are all leaves starts in itself, as before.
#[test]
fn an_entry_of_leaves_adds_no_function() {
    let target = entry(
        "args: EnvReadArgs notes: Option(DirReadText)",
        "@std.env.EnvReadArgs",
        &directories(&["notes"], ""),
    );
    let program = lowered(&target);
    assert_eq!(program.functions.len(), target.program.reachable().len());
    assert_eq!(program.entry, FuncId(0));
}

/// Each name is held to the leaf at its position: the checked field names of
/// the leaf, in canonical order, after a first part that names the same
/// parameter for each leaf of a record and another for each parameter. A name
/// out of that order, with another field, or with a field where the
/// parameter is a leaf is no mapping, and nothing is lowered.
#[test]
fn a_malformed_leaf_mapping_is_an_error() {
    let target = nested();
    let names = leaves(&target);
    let with = |position: usize, name: &'static str| {
        let mut names = names.clone();
        names[position] = name;
        names
    };
    let swapped = {
        let mut names = names.clone();
        names.swap(1, 3);
        names
    };
    for (given, position) in [
        (swapped, 1),
        (with(1, "@logs.deep.lists"), 1),
        (with(2, "@logs.write"), 2),
        (with(3, "@other.reader"), 3),
        (with(3, "@logs.reader.more"), 3),
        (with(0, "@args.field"), 0),
        (with(0, "args"), 0),
        (with(0, "@"), 0),
        (with(4, "@args"), 4),
        (with(4, "@logs"), 4),
    ] {
        assert_eq!(
            lower_with_leaves(&target.program, &given),
            Err(LowerError::LeafName {
                position,
                leaf: given[position].to_owned(),
            }),
            "{given:?}"
        );
    }
    for count in [0, 4, 6] {
        let mut given = names.clone();
        given.resize(count, "@more");
        assert_eq!(
            lower_with_leaves(&target.program, &given),
            Err(LowerError::LeafCount {
                parameters: 5,
                leaves: count,
            })
        );
    }
}
