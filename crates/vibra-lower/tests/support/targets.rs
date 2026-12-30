//! Binary targets prepared from sources a test writes, and from the cases of
//! the conformance corpus. Shared by the unit tests of `vibra-lower`, its
//! integration tests, and the comparison with the interpreter in
//! `vibra-conformance`.

use std::path::Path;
use std::sync::Arc;

use vibra_ir::{
    Case, CheckedModuleSet, CheckedProgram, Constant, Invariant, IrError,
    ModuleSetParts, Type, TypeBody, TypeDefinition, Value,
};
use vibra_workspace::run::{PreparedTarget, RunOutcome, prepare_target};
use vibra_workspace::{
    Discovery, Expectations, Mode, RealTree, SourceSnapshot, WorkspaceCapture,
    edit::staged::StagedTree,
};

/// A package model of the directory interface.
pub(super) const MODEL_IMPL: &str = "impl DirReadText
              proc read
                takes {grant: Self at: RelativePath}
                returns outcome: Result(Str FsError)
                do return Result.err(error: FsError.notFound()) endproc
              fn restrict
                takes {grant: Self policy: FsPolicy}
                returns narrowed: Result(Self ScopeError)
                do return Result.ok(value: grant) endfn
              fn sub
                takes {grant: Self prefix: RelativePath}
                returns narrowed: Result(Self ScopeError)
                do return Result.ok(value: grant) endfn
              fn limit
                takes {grant: Self limits: GrantLimits}
                returns narrowed: Self
                do return grant endfn
            endimpl";

/// The target of `project.vibon`, whose entry is `main` of `app.main`.
/// `effects` is its ceiling and `grants` its recipes.
pub(super) fn project(effects: &str, grants: &str) -> String {
    format!(
        r#"{{format = @project.v2 package = {{name = "core" version = "0.1.0"}}
targets = [{{name = @app kind = @bin root = "src/app" entry = @app.main.main
effects = [{effects}] grants = {grants}}}] dependencies = [=]}}"#
    )
}

/// The arguments leaf `@args`, and for each other leaf a directory named by
/// the argument at its place, with a policy that admits the files `*.txt`,
/// and `limits`, which is empty or a field.
pub(super) fn directories(leaves: &[&str], limits: &str) -> String {
    let directories = leaves.iter().enumerate().map(|(index, leaf)| {
        format!(
            r#"@{leaf} = {{provider = @host.fs.directory
resource = {{kind = @argumentPath index = {index}u64 source = @args}}
policy = {{format = @scopePolicy.v1 family = @filesystem expression =
{{kind = @fileRule root = @{leaf} prefix = [] depth = @tree actions = [@read]
names = {{kind = @suffix value = ".txt"}}}}}} {limits} after = [@args]}}"#
        )
    });
    let args =
        "@args = {provider = @host.env.args resource = {kind = @processArguments} \
                after = []}"
            .to_owned();
    let recipes = std::iter::once(args).chain(directories);
    format!("[{}]", recipes.collect::<Vec<_>>().join("\n"))
}

/// Prepares the target of `project` over the module `app.main`.
pub(super) fn prepared(
    project: &str,
    main: &str,
) -> Result<PreparedTarget, Box<RunOutcome>> {
    prepared_with_model(project, main, None)
}

fn prepared_with_model(
    project: &str,
    main: &str,
    model: Option<&str>,
) -> Result<PreparedTarget, Box<RunOutcome>> {
    let root = &Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.write(root.join("project.vibon"), project.as_bytes().to_vec());
    staged.write(root.join("src/app/main.vib"), main.as_bytes().to_vec());
    if let Some(model) = model {
        staged.write(root.join("src/app/models.vib"), model.as_bytes().to_vec());
    }
    let capture = WorkspaceCapture::capture_in(&staged, root, Discovery::Exact);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    prepare_target(snapshot, None, &Expectations::default())
}

/// The target of `project` over `modules`, each `(name, source)` the module
/// `app.<name>`; one of them is `main`.
#[track_caller]
pub(super) fn target_of(project: &str, modules: &[(&str, &str)]) -> PreparedTarget {
    let root = &Path::new(env!("CARGO_MANIFEST_DIR"))
        .canonicalize()
        .unwrap();
    let real = RealTree::new();
    let mut staged = StagedTree::new(&real);
    staged.write(root.join("project.vibon"), project.as_bytes().to_vec());
    for (name, source) in modules {
        let path = root.join(format!("src/app/{name}.vib"));
        staged.write(path, source.as_bytes().to_vec());
    }
    let capture = WorkspaceCapture::capture_in(&staged, root, Discovery::Exact);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    prepare_target(snapshot, None, &Expectations::default())
        .unwrap_or_else(|ended| panic!("{modules:?}\n{:?}", ended.diagnostics))
}

/// A grant read and an imported model with an unsupported member body.
/// Calling sample reaches the widening through its module initializer.
pub(super) fn imported_model(extra: &str) -> PreparedTarget {
    let model = format!(
        "use @std.fs.DirReadText enduse
        use @std.fs.RelativePath enduse
        use @std.fs.FsError enduse
        use @std.fs.FsPolicy enduse
        use @std.policy.GrantLimits enduse
        use @std.policy.ScopeError enduse
        type Model of U8 {} endtype
        let stored: DirReadText be Model(1u8) endlet
        fn sample returns r: DirReadText visibility @public do return stored endfn",
        MODEL_IMPL.replace(
            "do return Result.err",
            "do let _ be 1i32 endlet return Result.err"
        )
    );
    let main = format!(
        r#"use @app.models.sample enduse
        use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.fs.RelativePath enduse
        use @std.process.ExitCode enduse
        proc main takes {{args: EnvReadArgs notes: DirReadText}}
          returns code: ExitCode performs {{DirReadText}}
          do
            let Result.ok(value = at) be RelativePath(["a.txt"]) endlet
            let Result.ok(value = _) be await DirReadText.read(notes at) else return ExitCode(7u8) endlet
            {extra}
            return ExitCode(0u8)
        endproc"#
    );
    prepared_with_model(
        &project(
            "@std.env.EnvReadArgs @std.fs.DirReadText",
            &directories(&["notes"], ""),
        ),
        &main,
        Some(&model),
    )
    .unwrap_or_else(|ended| panic!("{main}\n{:?}", ended.diagnostics))
}

/// [`prepared`], of a target that checks.
#[track_caller]
pub(super) fn target(project: &str, main: &str) -> PreparedTarget {
    prepared(project, main)
        .unwrap_or_else(|ended| panic!("{main}\n{:?}", ended.diagnostics))
}

/// The nine programs of the corpus the slice is made of.
pub(super) const SLICE_CASES: [&str; 9] = [
    "V2-RUNTIME-slice-exit-guard-replaces",
    "V2-RUNTIME-slice-file-missing",
    "V2-RUNTIME-slice-guard-refuses",
    "V2-RUNTIME-slice-invalid-path",
    "V2-RUNTIME-slice-limit-exact",
    "V2-RUNTIME-slice-optional-absent",
    "V2-RUNTIME-slice-reads-twice",
    "V2-RUNTIME-slice-required-refused",
    "V2-RUNTIME-slice-tail-await",
];

/// The target of the corpus case `name`.
pub(super) fn slice_case(name: &str) -> PreparedTarget {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/RUNTIME")
        .join(name)
        .join("tree");
    let captured = SourceSnapshot::capture(
        &RealTree::new(),
        &root,
        Discovery::Exact,
        Mode::Shared,
    );
    if let Some(hold) = captured.hold {
        hold.release();
    }
    let snapshot = captured.snapshot.expect("the tree captures");
    prepare_target(&snapshot, None, &Expectations::default())
        .unwrap_or_else(|ended| panic!("{name}\n{:?}", ended.diagnostics))
}

/// The names of the leaves of `target`, in the order of its entry.
pub(super) fn leaves(target: &PreparedTarget) -> Vec<&str> {
    target
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect()
}

/// A statement whose default is the constant [`refusing`] refuses, in a module
/// that ends with [`REFUSED_TYPE`].
pub(super) const REFUSED: &str = "let _ be fn labelled {d: Refused be Refused(1u8 2u8)} \
     returns r: Refused do return d endfn endlet";

/// The declarations [`REFUSED`] names.
pub(super) const REFUSED_TYPE: &str = "
type Refused of {U8 U8} endtype
fn refuses takes {parts: {U8 U8}} returns kept: Bool do return Bool.true() endfn
";

/// `program`, checked from a source with [`REFUSED`] and [`REFUSED_TYPE`], as
/// constructed IR no source gives: `Refused` states an invariant with a
/// consequence, so the checked constant of the default is one the lowering
/// refuses as `other literal`. The checker admits no constant of such a type.
pub(super) fn refusing(program: &CheckedProgram) -> CheckedProgram {
    let set = refusing_set(program.module_set());
    CheckedProgram::for_entry(set, program.entry()).expect("the entry is the same")
}

/// The module set of [`refusing`].
pub(super) fn refusing_set(set: &CheckedModuleSet) -> Arc<CheckedModuleSet> {
    let predicate = set
        .functions()
        .iter()
        .position(|function| function.name.ends_with(".refuses"))
        .expect("the source declares the predicate");
    with_types(set, |definition| {
        let refused = definition.id().path().ends_with(".Refused");
        let invariant = if refused {
            Some(Invariant {
                predicate,
                consequence: Some(Constant::new(Type::Void, Value::Void)?),
            })
        } else {
            definition.invariant().cloned()
        };
        TypeDefinition::new(
            definition.id().clone(),
            definition.parameters().to_vec(),
            definition.body().clone(),
            invariant,
            definition.representation(),
        )
    })
    .expect("the constructed set is valid")
}

/// `program` with the cases of the variant type at `path` as `edit` leaves
/// them.
///
/// # Errors
///
/// The set is no longer valid.
pub(super) fn with_cases(
    program: &CheckedProgram,
    path: &str,
    edit: impl Fn(&mut Vec<Case>),
) -> Result<CheckedProgram, IrError> {
    let set = with_types(program.module_set(), |definition| {
        if definition.id().path() != path {
            return Ok(definition.clone());
        }
        let mut body = definition.body().clone();
        let TypeBody::Variant(cases) = &mut body else {
            panic!("{path} is no variant type")
        };
        edit(cases);
        TypeDefinition::new(
            definition.id().clone(),
            definition.parameters().to_vec(),
            body,
            definition.invariant().cloned(),
            definition.representation(),
        )
    })?;
    CheckedProgram::for_entry(set, program.entry())
}

/// `set` with each type definition as `edit` gives it.
fn with_types(
    set: &CheckedModuleSet,
    edit: impl Fn(&TypeDefinition) -> Result<TypeDefinition, IrError>,
) -> Result<Arc<CheckedModuleSet>, IrError> {
    let types = set
        .types()
        .types()
        .values()
        .map(edit)
        .collect::<Result<Vec<_>, _>>()?;
    CheckedModuleSet::try_new(ModuleSetParts {
        library: set.library().clone(),
        types,
        interfaces: set.interfaces().values().cloned().collect(),
        globals: set.globals().to_vec(),
        functions: set.functions().to_vec(),
        implementations: set.implementations().to_vec(),
    })
}

/// A program whose entry awaits `call` on its one leaf.
pub(super) struct StatTarget {
    pub(super) symbol: &'static str,
    interface: &'static str,
    recipe: &'static str,
    call: &'static str,
}

/// The last registered filesystem operation.
pub(super) const STAT: StatTarget = StatTarget {
    symbol: "fs.metadataStat",
    interface: "std.fs.DirStat",
    recipe: r#"provider = @host.fs.directory
            resource = {kind = @fixedPath path = "data"}
            policy = {format = @scopePolicy.v1 family = @filesystem expression =
              {kind = @directoryRule root = @leaf prefix = [] depth = @tree
               actions = [@stat]}}"#,
    call: "let Result.ok(value: at) be RelativePath([]) endlet
               let _ be await DirStat.stat(leaf at) endlet",
};

impl StatTarget {
    pub(super) fn target(&self) -> PreparedTarget {
        let Self {
            interface,
            recipe,
            call,
            ..
        } = self;
        let name = interface.rsplit('.').next().unwrap();
        target(
            &project(
                &format!("@{interface}"),
                &format!("[@leaf = {{{recipe} after = []}}]"),
            ),
            &format!(
                "use @{interface} enduse
                use @std.fs.RelativePath enduse
                use @std.process.ExitCode enduse
                proc main takes {{leaf: {name}}} returns code: ExitCode
                  performs {{{name}}}
                  do {call} return ExitCode(0u8) endproc"
            ),
        )
    }
}
