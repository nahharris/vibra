//! The object of a prepared target: what it depends on, the descriptor the
//! runtime admits, and the host symbols.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

use vibra_build::{BuildError, OBJECT_FILE, Object, Target, build_object, link_object};
use vibra_codegen::{Inputs, emit};
use vibra_diagnostics::ByteSpan;
use vibra_exec::{Program, verified};
use vibra_host::launch::LaunchInputs;
use vibra_host::launch_data::{LaunchRecord, encode, encode_origins, origins_digest};
use vibra_host::recipe::{BindingPlan, Leaf};
use vibra_ir::SourceOrigin;
use vibra_lower::lower_with_leaves;
use vibra_nexus_bridge::{ARCHIVE_BASELINE, ARCHIVE_TRIPLE, Fact, OwnedProgram};
use vibra_workspace::identity::build::required_symbols;
use vibra_workspace::run::{PreparedTarget, prepare_target};
use vibra_workspace::{Discovery, Expectations, Mode, RealTree, SourceSnapshot};

use crate::discovery::Tree;
use crate::image::descriptor;
use crate::targets::{SLICE_CASES, directories, leaves, project, slice_case, target};
use crate::unsupported::options;

const WINDOWS: &str = Target::WINDOWS_X64.triple();
/// The case whose program is the fixture.
const FIXTURE: &str = "V2-RUNTIME-slice-reads-twice";

/// The project tree of the runtime case `name`.
fn case_tree(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME")
        .join(name)
        .join("tree")
}

/// Copies the fixture's tree to `root`, with `edit` applied to its module.
fn copied(root: &Path, edit: impl Fn(String) -> String) {
    let tree = case_tree(FIXTURE);
    std::fs::create_dir_all(root.join("src/app")).unwrap();
    std::fs::copy(tree.join("project.vibon"), root.join("project.vibon")).unwrap();
    let module = std::fs::read_to_string(tree.join("src/app/main.vib")).unwrap();
    std::fs::write(root.join("src/app/main.vib"), edit(module)).unwrap();
}

/// The one target of the tree at `root`, from a capture of its own.
fn captured(root: &Path) -> PreparedTarget {
    let captured =
        SourceSnapshot::capture(&RealTree::new(), root, Discovery::Exact, Mode::Shared);
    if let Some(hold) = captured.hold {
        hold.release();
    }
    let snapshot = captured.snapshot.expect("the tree captures");
    prepare_target(&snapshot, None, &Expectations::default())
        .unwrap_or_else(|ended| panic!("{:?}", ended.diagnostics))
}

#[track_caller]
fn object(prepared: &PreparedTarget) -> Object {
    build_object(prepared, WINDOWS).unwrap_or_else(|error| panic!("{error}"))
}

fn lowered(prepared: &PreparedTarget) -> Program {
    lower_with_leaves(&prepared.program, &leaves(prepared)).unwrap()
}

/// The object of `prepared` with the origin table `rows` makes of the lowered
/// program's origins: a copy of the pipeline but for that table.
fn object_with_origins(
    prepared: &PreparedTarget,
    rows: impl Fn(&[SourceOrigin]) -> Vec<SourceOrigin>,
) -> Object {
    let program = lowered(prepared);
    let inputs = LaunchInputs {
        plan: prepared.plan(),
        shape: &prepared.shape,
        ceiling: &prepared.ceiling(),
        header: prepared.header.clone(),
    };
    let record =
        LaunchRecord::from_inputs(&inputs, prepared.target_origin.clone()).unwrap();
    let origins = encode_origins(&rows(&program.origins)).into_bytes();
    let inputs = Inputs {
        registry_minor: 0,
        symbols: required_symbols(&prepared.program, prepared.plan()),
        launch_record: encode(&record).into_bytes(),
        origins_digest: origins_digest(&origins),
        origins,
    };
    emit(verified(&program).unwrap(), &Target::WINDOWS_X64, &inputs).unwrap()
}

/// 06 Determinism: "compilation MUST produce byte-identical objects,
/// artifacts, and canonical build data, before signing." and "No clock,
/// absolute checkout path, address, hash-table iteration order, or thread
/// schedule may change the output."
#[test]
fn atk_native_object_deterministic() {
    let tree = Tree::new("deterministic");
    let roots = [tree.path("one"), tree.path("another/and deeper")];
    let mut objects = Vec::new();
    for (index, root) in roots.iter().enumerate() {
        if index > 0 {
            // The clock of an object file counts whole seconds.
            std::thread::sleep(Duration::from_millis(1100));
        }
        copied(root, |module| module);
        let object = object(&captured(root));
        // The link stops for want of an archive, with the object written.
        let mut options = options(WINDOWS);
        options.work_dir = tree.path(&format!("work {index}"));
        options.output = tree.path(&format!("{index}.exe"));
        let error = link_object("@app", &object, &options).expect_err("no archive");
        assert!(matches!(error, BuildError::Io { .. }), "{error}");
        let written = std::fs::read(options.work_dir.join(OBJECT_FILE)).unwrap();
        assert!(written == object.as_bytes(), "the file is the object");
        objects.push(written);
    }
    assert!(objects[0] == objects[1], "one object from two captures");

    // One byte of the source, which is still a program.
    let changed = tree.path("changed");
    copied(&changed, |module| {
        assert_eq!(module.matches("a.txt").count(), 1);
        module.replace("a.txt", "b.txt")
    });
    assert!(object(&captured(&changed)).as_bytes() != objects[0]);

    // A table in the order of a map's iteration is another table each time.
    let prepared = captured(&roots[0]);
    let faithful = object_with_origins(&prepared, <[_]>::to_vec);
    assert!(
        faithful.as_bytes() == objects[0],
        "the copy is the pipeline's"
    );
    let through_a_map = |origins: &[SourceOrigin]| {
        let map = origins
            .iter()
            .cloned()
            .enumerate()
            .collect::<HashMap<_, _>>();
        map.into_values().collect()
    };
    let [first, second] = [0, 1].map(|_| object_with_origins(&prepared, through_a_map));
    assert!(
        first.as_bytes() != second.as_bytes(),
        "the order of a map is seen"
    );
}

/// The descriptor as the archive of this host reads it. That of another
/// platform refuses it at the target, after every fact before that one held,
/// and the test goes on with the archive's own names there.
fn for_this_host(object: &Object) -> OwnedProgram {
    let mut descriptor = descriptor(object.as_bytes());
    assert_eq!(descriptor.triple, WINDOWS.as_bytes());
    if ARCHIVE_TRIPLE != WINDOWS {
        let refusal = descriptor.admit().expect_err("another target");
        assert_eq!(refusal.fact(), Fact::Target, "{refusal}");
        descriptor.triple = ARCHIVE_TRIPLE.into();
        descriptor.baseline = ARCHIVE_BASELINE.into();
    }
    descriptor
}

/// 06 Native execution, "Admission": each program of the slice is admitted with
/// the plan, the shape, the header, and the ceiling its target was prepared
/// with, and the origins of its own lowering.
#[test]
fn the_fixtures_object_is_admitted() {
    for name in SLICE_CASES {
        let prepared = slice_case(name);
        let admitted = for_this_host(&object(&prepared))
            .admit()
            .unwrap_or_else(|refusal| panic!("{name}: {refusal}"));
        // The decoded plan holds the leaves in startup order, without the
        // spans of their recipes.
        let plan = BindingPlan {
            target: prepared.plan().target.clone(),
            leaves: prepared
                .plan()
                .order()
                .into_iter()
                .map(|leaf| Leaf {
                    span: ByteSpan::new(0, 0),
                    ..leaf.clone()
                })
                .collect(),
        };
        assert_eq!(admitted.plan(), &plan, "{name}");
        assert_eq!(admitted.shape(), &prepared.shape, "{name}");
        let record = admitted.launch_record();
        assert_eq!(record.header(), prepared.header, "{name}");
        assert_eq!(record.ceiling, prepared.ceiling(), "{name}");

        let origins = lowered(&prepared).origins;
        assert!(!origins.is_empty(), "{name}");
        assert_eq!(admitted.origins(), origins, "{name}");

        let project = case_tree(name).join("project.vibon");
        let project = std::fs::read_to_string(project).unwrap();
        let named = "name = @app";
        assert_eq!(project.matches(named).count(), 1, "{name}");
        let end = project.find(named).unwrap() + named.len();
        let span = ByteSpan::new(end - "@app".len(), end);
        assert_eq!(
            record.target_origin,
            SourceOrigin::new("project.vibon", span),
            "{name}"
        );
    }
}

/// The descriptor keeps the leaves as the entry declares them, and the decoded
/// plan holds them as startup acquires them: two orders, which differ when the
/// entry takes the arguments last.
#[test]
fn the_leaves_have_the_entrys_order_and_the_plan_that_of_startup() {
    let prepared = target(
        &project(
            "@std.env.EnvReadArgs @std.fs.DirReadText",
            &directories(&["notes", "extra"], ""),
        ),
        "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.process.ExitCode enduse
        proc main takes {extra: DirReadText notes: DirReadText args: EnvReadArgs}
          returns code: ExitCode
          do return ExitCode(0u8) endproc",
    );
    let admitted = for_this_host(&object(&prepared)).admit().unwrap();
    let declared = admitted
        .shape()
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str());
    assert_eq!(declared.collect::<Vec<_>>(), ["@extra", "@notes", "@args"]);
    let started = admitted.plan().leaves.iter().map(|leaf| leaf.name.as_str());
    assert_eq!(started.collect::<Vec<_>>(), ["@args", "@extra", "@notes"]);
}

/// The symbols the descriptor of `prepared` requires.
fn symbols(prepared: &PreparedTarget) -> Vec<String> {
    let symbols = descriptor(object(prepared).as_bytes()).symbols;
    symbols
        .into_iter()
        .map(|symbol| String::from_utf8(symbol).unwrap())
        .collect()
}

/// An entry that holds the directory `notes` and runs `read`, after the
/// parameters in `takes`.
fn reading(takes: &str, effects: &str, grants: &str, read: &str) -> PreparedTarget {
    target(
        &project(effects, grants),
        &format!(
            "use @std.env.EnvReadArgs enduse
            use @std.fs.DirReadText enduse
            use @std.fs.RelativePath enduse
            use @std.process.ExitCode enduse
            proc main takes {{{takes}notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet
                {read}
                return ExitCode(0u8)
              endproc"
        ),
    )
}

/// Questions, Q22: an operation the ceiling names and no path performs is no
/// symbol of the program or of the object, and one a path performs is.
#[test]
fn atk_native_symbols_equal() {
    let unread = reading(
        "args: EnvReadArgs ",
        "@std.env.EnvReadArgs @std.fs.DirReadText",
        &directories(&["notes"], ""),
        "",
    );
    let ceiling = unread.ceiling();
    assert_eq!(ceiling.roots().len(), 2, "the ceiling names both");
    assert!(lowered(&unread).host_symbols().is_empty());
    assert!(!symbols(&unread).contains(&"fs.readText".to_owned()));

    // Startup performs nothing for a fixed path: the three lists are one.
    let fixed_path = r#"[@notes = {provider = @host.fs.directory
resource = {kind = @fixedPath path = "data"}
policy = {format = @scopePolicy.v1 family = @filesystem expression =
{kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read]
names = {kind = @suffix value = ".txt"}}} after = []}]"#;
    let read = "let _ be await DirReadText.read(notes at) endlet";
    for (read, expected) in [(read, &["fs.readText"][..]), ("", &[])] {
        let fixed = reading("", "@std.fs.DirReadText", fixed_path, read);
        assert!(lowered(&fixed).host_symbols().iter().eq(expected));
        assert_eq!(symbols(&fixed), expected);
        assert_eq!(required_symbols(&fixed.program, fixed.plan()), expected);
    }

    // Startup reads the arguments of the fixture, and no path of it does.
    let fixture = slice_case("V2-RUNTIME-slice-reads-twice");
    assert!(lowered(&fixture).host_symbols().iter().eq(&["fs.readText"]));
    assert_eq!(symbols(&fixture), ["env.readArgs", "fs.readText"]);
    for name in SLICE_CASES {
        let fixture = slice_case(name);
        let required = required_symbols(&fixture.program, fixture.plan());
        assert_eq!(symbols(&fixture), required, "{name}");
    }
}
