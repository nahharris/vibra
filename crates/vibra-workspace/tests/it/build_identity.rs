//! The build identity of a fixed tree. The tree is the constants of this
//! file, so its bytes, and with them every digest below, change only here.

use std::path::Path;

use sha2::{Digest, Sha256};
use vibra_workspace::identity::build::{
    BuildIdentity, PreparedBuild, build_identity, reachable_symbols, required_symbols,
};
use vibra_workspace::run::{CommandResult, PreparedTarget, prepare_target};
use vibra_workspace::{Expectations, SourceSnapshot};

use crate::support::{TempDir, capture};

pub(crate) const MAIN: &str = "src/app/main.vib";
/// The project file of the fixed tree, byte for byte: one binary target whose
/// arguments leaf is read at startup for the path of its directory leaf.
pub(crate) const PROJECT: &str = concat!(
    "{format = @project.v2 package = {name = \"slice\" version = \"0.1.0\"} ",
    "targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main ",
    "effects = [@std.env.EnvReadArgs @std.fs.DirReadText] ",
    "grants = [@args = {provider = @host.env.args resource = {kind = @processArguments} ",
    "after = []} @notes = {provider = @host.fs.directory resource = {kind = @argumentPath ",
    "index = 0u64 source = @args} policy = {format = @scopePolicy.v1 family = @filesystem ",
    "expression = {kind = @fileRule root = @notes prefix = [] depth = @tree ",
    "actions = [@read] names = {kind = @suffix value = \".txt\"}}} after = [@args]}]}] ",
    "dependencies = [=]}\n",
);

/// The one module of the fixed tree, byte for byte, a line to a literal: its
/// entry reads one file twice through one plan and performs nothing else.
pub(crate) const SOURCE: &str = concat!(
    "use @std.env.EnvReadArgs enduse\n",
    "\n",
    "use @std.fs.DirReadText enduse\n",
    "\n",
    "use @std.fs.RelativePath enduse\n",
    "\n",
    "use @std.process.ExitCode enduse\n",
    "\n",
    "fn isCode\n",
    "  takes {code: ExitCode expected: U8}\n",
    "  returns same: Bool\n",
    "  do\n",
    "    let ExitCode(value) be code endlet\n",
    "    return Equatable.equal(value expected)\n",
    "endfn\n",
    "\n",
    "fn passed\n",
    "  takes {code: ExitCode}\n",
    "  returns outcome: Option(ExitCode)\n",
    "  requires isCode(code 0u8) else Option.none()\n",
    "  do\n",
    "    return Option.some(value = code)\n",
    "endfn\n",
    "\n",
    "fn finished\n",
    "  takes {value: U8}\n",
    "  returns code: ExitCode\n",
    "  requires Equatable.equal(value 0u8)\n",
    "  ensures isCode(code 0u8) else ExitCode(9u8)\n",
    "  do\n",
    "    return ExitCode(value)\n",
    "endfn\n",
    "\n",
    "proc readOnce\n",
    "  takes {notes: DirReadText at: RelativePath wanted: Bool}\n",
    "  returns code: ExitCode\n",
    "  requires wanted else ExitCode(7u8)\n",
    "  performs {DirReadText}\n",
    "  do\n",
    "    let Result.ok(value = _) be await DirReadText.read(notes at) else\n",
    "      return ExitCode(3u8)\n",
    "    endlet\n",
    "    return ExitCode(0u8)\n",
    "endproc\n",
    "\n",
    "proc main\n",
    "  takes {args: EnvReadArgs notes: DirReadText}\n",
    "  returns code: ExitCode\n",
    "  performs {DirReadText}\n",
    "  do\n",
    "    let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet\n",
    "    let plan be readOnce(notes at true) endlet\n",
    "    let first be await plan endlet\n",
    "    let Option.some(value = _) be passed(first) else\n",
    "      return first\n",
    "    endlet\n",
    "    let second be await plan endlet\n",
    "    let Option.some(value = _) be passed(second) else\n",
    "      return second\n",
    "    endlet\n",
    "    return finished(0u8)\n",
    "endproc\n",
);

/// The symbol of the one operation a member the entry reaches performs.
const READS: &str = "\"fs.readText\"";
/// The symbols of the fixed tree: startup reads the arguments.
const BOTH: &str = "\"env.readArgs\" \"fs.readText\"";
/// The resource of `@notes` in the fixed tree, read from the process, and one
/// that startup reads nothing for.
pub(crate) const ARGUMENT: &str = "{kind = @argumentPath index = 0u64 source = @args}";
pub(crate) const FIXED: &str = "{kind = @fixedPath path = \"notes\"}";

pub(crate) fn inputs<'a>(
    snapshot: &'a SourceSnapshot,
    target: &'a PreparedTarget,
) -> PreparedBuild<'a> {
    PreparedBuild {
        snapshot,
        plan: target.plan(),
        ceiling: target.ceiling(),
        header: &target.header,
        program: &target.program,
        sources: &target.sources,
    }
}

pub(crate) fn prepare(snapshot: &SourceSnapshot) -> PreparedTarget {
    prepare_target(snapshot, Some("@app"), &Expectations::default())
        .expect("checked target")
}

fn identity(root: &Path) -> BuildIdentity {
    let snapshot = capture(root).expect("closed snapshot");
    build_identity(&inputs(&snapshot, &prepare(&snapshot)))
        .expect("complete build inputs")
}

fn fixture(project: &str, source: &str) -> BuildIdentity {
    let tree = TempDir::project("identity", project, &[(MAIN, source)]);
    identity(tree.path())
}

pub(crate) fn hash(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

// Chapter 04's field order. The fixture writes both bindings in canonical
// form. The two seeds use chapter 02's declaration framing, independently
// of the checked entry. The toolchain and revision use chapter 05.
fn expected(source: &str, project: &str, symbols: &str) -> String {
    let toolchain = r#"{format = @toolchain.v2 version = "0.0.3" grammar = "sourceV2" checker = "staticV2" stdlib = "sha256:2d889f161507c96df825a62b37385cb1e4791aa628778a77454880941a8588aa" drivers = "systemV2" policy = "scopePolicyV1" registry = {major = 2u32 minor = 0u32}}"#;
    let revision = framed(
        "vibraWorkspaceRevisionV2",
        Some(3),
        &[
            "project",
            "project.vibon",
            project,
            "source",
            MAIN,
            source,
            "toolchain",
            "@toolchain",
            toolchain,
        ],
    );
    let seed = |module, name| {
        framed(
            "vibraDeclarationIdentityV2",
            None,
            &["std", "0.0.2", module, "", "@interface", name],
        )
    };
    let env = seed("@std.env", "EnvReadArgs");
    let fs = seed("@std.fs", "DirReadText");
    let digest = hash(source.as_bytes());
    let grants = project
        .split_once(" grants = ")
        .unwrap()
        .1
        .split_once("}] dependencies =")
        .unwrap()
        .0;
    format!(
        "{{format = @buildIdentity.v2 toolchain = {toolchain} revision = \"{revision}\" target = @app \
         sources = [{{sourceId = \"src/app/main.vib\" digest = \"{digest}\"}}] dependencies = [] \
         effects = [{{path = @std.env.EnvReadArgs seed = \"{env}\"}} {{path = @std.fs.DirReadText seed = \"{fs}\"}}] \
         grants = {grants} registry = {{major = 2u32 minor = 0u32 symbols = [{symbols}]}}}}"
    )
}

pub(crate) fn framed(tag: &str, count: Option<u64>, fields: &[&str]) -> String {
    let mut bytes = tag.as_bytes().to_vec();
    bytes.push(0);
    if let Some(n) = count {
        bytes.extend(n.to_be_bytes());
    }
    for field in fields {
        bytes.extend(u64::try_from(field.len()).unwrap().to_be_bytes());
        bytes.extend(field.as_bytes());
    }
    hash(&bytes)
}

#[test]
fn fixture_has_exactly_the_build_identity_fields_in_schema_order() {
    let built = fixture(PROJECT, SOURCE);
    let record = expected(SOURCE, PROJECT, BOTH);
    assert_eq!(built.record, record);
    assert_eq!(
        built.semantic_identity,
        hash(format!("vibraSemanticIdentityV2\0{record}").as_bytes())
    );
}

#[test]
fn atk_build_identity_platform_independent() {
    // Fixed vector from the chapter 04 preimage, independently hashed
    // with SHA-256 over the exact fixture bytes and canonical manifest.
    let built = fixture(PROJECT, SOURCE);
    assert_eq!(
        built.semantic_identity,
        "sha256:ad045dd3b2b6198b1957c752603ecc471ba6f44dc9982daad91e5eed46798d27"
    );
}

#[test]
fn unchecked_target_returns_the_checks_diagnostics_without_a_record() {
    let broken = SOURCE.replace("return finished(0u8)", "return missing(0u8)");
    let tree = TempDir::project("identity-reject", PROJECT, &[(MAIN, &broken)]);
    let snapshot = capture(tree.path()).unwrap();
    let expectations = Expectations::default();
    let check = vibra_workspace::check_snapshot(&snapshot, Some("@app"), &expectations);
    assert!(check.has_errors());
    let error = prepare_target(&snapshot, Some("@app"), &expectations).unwrap_err();
    assert_eq!(error.result, CommandResult::Diagnostics);
    assert_eq!(error.diagnostics, check.diagnostics());
}

/// Chapter 06, "Registry versioning": "The symbols a build requires are the
/// host operations of the members reachable from its entry and those its
/// startup plan performs." No member the entry of the fixed tree reaches
/// reads the arguments, and its startup does, to find the path of `@notes`.
#[test]
fn symbols_include_the_operations_startup_performs() {
    let tree = TempDir::project("identity-startup", PROJECT, &[(MAIN, SOURCE)]);
    let snapshot = capture(tree.path()).unwrap();
    let target = prepare(&snapshot);
    assert_eq!(target.ceiling().roots().len(), 2);
    assert_eq!(reachable_symbols(&target.program), ["fs.readText"]);
    assert_eq!(
        required_symbols(&target.program, target.plan()),
        ["env.readArgs", "fs.readText"]
    );
    let built = build_identity(&inputs(&snapshot, &target)).unwrap();
    assert_eq!(built.record, expected(SOURCE, PROJECT, BOTH));

    // The path in a variable is read by the other operation of startup.
    let project = PROJECT
        .replace("@std.env.EnvReadArgs", "@std.env.EnvReadVar")
        .replace(
            "@args = {provider = @host.env.args resource = {kind = @processArguments} after = []} ",
            "",
        )
        .replace(
            "{kind = @argumentPath index = 0u64 source = @args}",
            "{kind = @variablePath name = \"NOTES\" source = @vars}",
        )
        .replace(
            "after = [@args]}]",
            "after = [@vars]} @vars = {provider = @host.env.vars \
             resource = {kind = @variableSet names = [\"NOTES\"]} after = []}]",
        );
    let source = SOURCE
        .replace("EnvReadArgs", "EnvReadVar")
        .replace("{args: ", "{vars: ");
    let variable = fixture(&project, &source);
    assert!(
        variable.record.ends_with(
            " registry = {major = 2u32 minor = 0u32 symbols = [\"env.readVar\" \"fs.readText\"]}}"
        ),
        "{}",
        variable.record
    );

    // A recipe that reads nothing from the process: the ceiling and the
    // `@args` leaf still name the interface, and no startup read performs
    // its operation.
    let fixed = PROJECT.replace(ARGUMENT, FIXED);
    assert_eq!(
        fixture(&fixed, SOURCE).record,
        expected(SOURCE, &fixed, READS)
    );
}

/// What an entry reaches is computed by one function,
/// `CheckedProgram::reachable`. The lowering and the build
/// identity both call it, and neither reads the flow of the module set, so
/// the two cannot disagree on a program.
#[test]
fn reachability_is_one_function_of_the_checked_program() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("the crates");
    for file in [
        "vibra-lower/src/lib.rs",
        "vibra-workspace/src/identity/build.rs",
    ] {
        let source = std::fs::read_to_string(crates.join(file)).expect("a source");
        let code = crate::run::shipped(&source).join("\n");
        assert!(code.contains(".reachable()"), "{file} calls the function");
        for own in ["Facts", "flow()"] {
            assert!(!code.contains(own), "{file} reads the flow itself: `{own}`");
        }
    }
}

/// The fixed tree is this file's own: it includes no file and names no case
/// of the conformance corpus, so no other step's fixture moves a digest here.
#[test]
fn the_fixed_tree_is_read_from_no_file() {
    let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/it/build_identity.rs");
    let text = std::fs::read_to_string(own).expect("this file");
    let naming = |word: String| {
        text.lines()
            .filter(|line| line.contains(&word))
            .map(str::trim)
            .collect::<Vec<_>>()
    };
    assert_eq!(naming(["include", "_str!"].concat()), Vec::<&str>::new());
    assert_eq!(naming(["include", "_bytes!"].concat()), Vec::<&str>::new());
    assert_eq!(
        naming(["conformance", "/cases"].concat()),
        Vec::<&str>::new()
    );
}

#[test]
fn atk_build_identity_path_independent() {
    let shallow = TempDir::project("shallow", PROJECT, &[(MAIN, SOURCE)]);
    let deep = TempDir::new("deep");
    deep.write("one/two/src/app/main.vib", SOURCE);
    deep.write("one/two/project.vibon", PROJECT);
    let first = identity(shallow.path());
    let snapshot = capture(&deep.join("one/two")).unwrap();
    let prepared = prepare(&snapshot);
    drop(deep);
    let second = build_identity(&inputs(&snapshot, &prepared)).unwrap();
    assert_eq!(first.record.as_bytes(), second.record.as_bytes());
    assert_eq!(first.semantic_identity, second.semantic_identity);
}

#[test]
fn build_directories_outputs_and_triples_are_outside_the_preimage() {
    let tree = TempDir::project("outputs", PROJECT, &[(MAIN, SOURCE)]);
    let clean = identity(tree.path());
    for (directory, triple, file) in [
        ("target", "x86_64-pc-windows-msvc", "app.exe"),
        ("another/build", "x86_64-unknown-linux-gnu", "app"),
        ("out", "aarch64-apple-darwin", "app"),
    ] {
        tree.write(&format!("{directory}/{triple}/{file}"), triple);
        tree.write(
            &format!("{directory}/app.build.vibon"),
            &format!("{{triple = \"{triple}\"}}"),
        );
        let with_output = identity(tree.path());
        assert_eq!(with_output, clean);
        assert!(!with_output.record.contains("triple:"));
        assert!(!with_output.record.contains(triple));
    }
}

// Compare every field and the digest to a fresh preimage. A change of
// revision alone must not mask a stale source, binding or registry field.
fn changed(
    base: &BuildIdentity,
    project: &str,
    source: &str,
    symbols: &str,
) -> BuildIdentity {
    let built = fixture(project, source);
    let record = expected(source, project, symbols);
    assert_eq!(built.record, record);
    assert_eq!(
        built.semantic_identity,
        hash(format!("vibraSemanticIdentityV2\0{record}").as_bytes())
    );
    assert_ne!(built.semantic_identity, base.semantic_identity);
    built
}

#[test]
fn atk_build_identity_moves_with_source() {
    let base = fixture(PROJECT, SOURCE);
    let source = SOURCE.replace("a.txt", "b.txt");
    let recipe = PROJECT.replace("index = 0u64", "index = 1u64");
    changed(&base, PROJECT, &source, BOTH);
    changed(&base, &recipe, SOURCE, BOTH);

    // A recipe that startup reads nothing for takes the read of the
    // arguments out of the symbols.
    let fixed = PROJECT.replace(ARGUMENT, FIXED);
    let unread = changed(&base, &fixed, SOURCE, READS);

    // Widen only the entry row. The admission ceiling already names both
    // operations, and the entry still reaches just the file read.
    let wider = SOURCE.replace(
        "performs {DirReadText}\n  do\n    let Result.ok(value = at)",
        "performs {DirReadText EnvReadArgs}\n  do\n    let Result.ok(value = at)",
    );
    let widened = changed(&unread, &fixed, &wider, READS);
    let reachable = wider.replace(
        "let plan be",
        "let _ be await EnvReadArgs.read(args) endlet\n    let plan be",
    );
    changed(&widened, &fixed, &reachable, BOTH);
}

#[test]
fn unreachable_body_moves_sources_and_revision_but_not_registry() {
    let source = format!("{SOURCE}\nfn unused returns value: U8 do return 1u8 endfn\n");
    let edited = source.replace("return 1u8", "return 2u8");
    let first = fixture(PROJECT, &source);
    assert_eq!(first.record, expected(&source, PROJECT, BOTH));
    changed(&first, PROJECT, &edited, BOTH);
}

#[test]
fn ceiling_and_grants_use_schema_order_and_unused_operations_have_no_symbol() {
    let project = PROJECT
        .replace(
            "@std.env.EnvReadArgs @std.fs.DirReadText",
            "@std.io.StdoutText @std.fs.DirReadText @std.env.EnvReadArgs",
        )
        .replace(
            "provider = @host.env.args resource = {kind = @processArguments} after = []",
            "after = [] resource = {kind = @processArguments} provider = @host.env.args",
        );
    let built = fixture(&project, SOURCE);
    let original = fixture(PROJECT, SOURCE);
    assert_ne!(built.semantic_identity, original.semantic_identity);
    let seed = framed(
        "vibraDeclarationIdentityV2",
        None,
        &["std", "0.0.2", "@std.io", "", "@interface", "StdoutText"],
    );
    let original_fields = expected(SOURCE, PROJECT, BOTH);
    let fields = original_fields.split_once(" target = ").unwrap().1.replace(
        "] grants = ",
        &format!(" {{path = @std.io.StdoutText seed = \"{seed}\"}}] grants = "),
    );
    assert_eq!(built.record.split_once(" target = ").unwrap().1, fields);
    assert!(!built.record.contains("io.stdoutText"));
}

// Q24: each key covers the shared project file and just its own modules.
// The file order and the package-relative paths below are written explicitly.
#[test]
fn q24_each_library_hashes_its_captured_tree_only() {
    const LIB: &str = r#"{format = @project.v2 package = {name = "pair" version = "0.1.0"} targets = [{name = @zed kind = @lib root = "first"} {name = @alpha kind = @lib root = "second"}] dependencies = [=]}"#;
    const ONE: &str = "fn number returns n: U8 do return 1u8 endfn\n";
    const TWO: &str = "fn number returns n: U8 do return 2u8 endfn\n";
    let project = PROJECT.replace("dependencies = [=]", r#"dependencies = ["zed" = {kind = @path path = "deps/pair"} "alpha" = {kind = @path path = "deps/pair"}]"#);
    let tree = TempDir::project(
        "pair",
        &project,
        &[
            (MAIN, SOURCE),
            ("deps/pair/second/z.vib", ONE),
            ("deps/pair/second/a.vib", TWO),
            ("deps/pair/first/b.vib", ONE),
            ("deps/pair/project.vibon", LIB),
        ],
    );
    let before = identity(tree.path());
    tree.write("deps/pair/second/notes.txt", "uncaptured");
    assert_eq!(identity(tree.path()), before);
    tree.write("deps/pair/first/b.vib", TWO);
    let after = identity(tree.path());
    assert_ne!(before.semantic_identity, after.semantic_identity);

    let alpha = framed(
        "vibraContentHashV2",
        Some(3),
        &[
            "project.vibon",
            LIB,
            "second/a.vib",
            TWO,
            "second/z.vib",
            ONE,
        ],
    );
    for (built, content) in [(before, ONE), (after, TWO)] {
        let zed = framed(
            "vibraContentHashV2",
            Some(2),
            &["first/b.vib", content, "project.vibon", LIB],
        );
        // The program imports neither library, so only its own module
        // contributes, while each content hash covers the whole library.
        let source = hash(SOURCE.as_bytes());
        assert!(built.record.contains(&format!(
            "sources = [{{sourceId = \"{MAIN}\" digest = \"{source}\"}}] dependencies = [{{name = \"alpha\" contentHash = \"{alpha}\"}} {{name = \"zed\" contentHash = \"{zed}\"}}]"
        )), "{}", built.record);
    }
}

#[test]
fn sources_follow_the_selected_binary_and_its_local_imports_only() {
    let project = PROJECT.replace("] dependencies =", r#" {name = @other kind = @bin root = "src/other" entry = @other.main.main effects = [] grants = [=]} {name = @helper kind = @lib root = "src/helper"}] dependencies ="#);
    let main = "use @std.process.ExitCode enduse\nuse @helper.result enduse\nproc main takes {} returns code: ExitCode performs {} do return ExitCode(result.value()) endproc\n";
    let library = "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
    let tree = TempDir::project(
        "selected",
        &project,
        &[
            (MAIN, SOURCE),
            ("src/other/main.vib", main),
            ("src/helper/result.vib", library),
            ("src/helper/unrelated.vib", library),
            ("tests/support.vib", library),
        ],
    );
    let snapshot = capture(tree.path()).unwrap();
    let other =
        prepare_target(&snapshot, Some("@other"), &Expectations::default()).unwrap();
    let second = build_identity(&inputs(&snapshot, &other)).unwrap();
    let first = build_identity(&inputs(&snapshot, &prepare(&snapshot))).unwrap();
    let app = hash(SOURCE.as_bytes());
    let helper = hash(library.as_bytes());
    let other = hash(main.as_bytes());
    assert!(first.record.contains(&format!(
        "target = @app sources = [{{sourceId = \"{MAIN}\" digest = \"{app}\"}}]"
    )));
    assert!(second.record.ends_with(&format!("target = @other sources = [{{sourceId = \"src/helper/result.vib\" digest = \"{helper}\"}} {{sourceId = \"src/other/main.vib\" digest = \"{other}\"}}] dependencies = [] effects = [] grants = [=] registry = {{major = 2u32 minor = 0u32 symbols = []}}}}")));
    assert_ne!(first.semantic_identity, second.semantic_identity);
}

/// Chapter 04, "Build products": a source contributed when it is a module of
/// the target or one a contributing module imports. One rule holds for a
/// library of the package and for a dependency.
#[test]
fn a_dependency_contributes_the_modules_an_import_reaches() {
    const LIB: &str = r#"{format = @project.v2 package = {name = "pair" version = "0.1.0"} targets = [{name = @pair kind = @lib root = "src"}] dependencies = [=]}"#;
    const REACHED: &str =
        "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
    const IMPORTED: &str = "use @pair.reached enduse\nfn value returns n: U8 visibility @public do return reached.value() endfn\n";
    // A type error: the check of the program covers no module it does not
    // import.
    const UNIMPORTED: &str =
        "fn value returns n: U8 visibility @public do return \"text\" endfn\n";
    let project = PROJECT.replace(
        "dependencies = [=]",
        r#"dependencies = ["pair" = {kind = @path path = "deps/pair"}]"#,
    );
    let main = format!(
        "use @pair.imported enduse\n{SOURCE}\nfn used returns n: U8 do return imported.value() endfn\n"
    );
    let tree = TempDir::project(
        "dependency-sources",
        &project,
        &[
            (MAIN, &main),
            ("deps/pair/src/imported.vib", IMPORTED),
            ("deps/pair/src/reached.vib", REACHED),
            ("deps/pair/src/unimported.vib", UNIMPORTED),
            ("deps/pair/project.vibon", LIB),
        ],
    );
    let files = [
        ("deps/pair/src/imported.vib", IMPORTED),
        ("deps/pair/src/reached.vib", REACHED),
        (MAIN, &main),
    ]
    .map(|(path, text)| {
        format!(
            "{{sourceId = \"{path}\" digest = \"{}\"}}",
            hash(text.as_bytes())
        )
    })
    .join(" ");
    let before = identity(tree.path());
    assert!(
        before
            .record
            .contains(&format!("sources = [{files}] dependencies =")),
        "{}",
        before.record
    );
    // The unimported module is in no list, and still moves the identity
    // through the revision and the content hash.
    tree.write("deps/pair/src/unimported.vib", REACHED);
    let after = identity(tree.path());
    assert!(
        after
            .record
            .contains(&format!("sources = [{files}] dependencies ="))
    );
    assert_ne!(before.semantic_identity, after.semantic_identity);
}

#[test]
fn mismatched_snapshot_or_target_has_no_build_identity() {
    let tree = TempDir::project("identity-mismatch", PROJECT, &[(MAIN, SOURCE)]);
    let snapshot = capture(tree.path()).unwrap();
    let mut target = prepare(&snapshot);
    let changed = snapshot.with_module_bytes(MAIN, b"").unwrap();
    assert!(build_identity(&inputs(&changed, &target)).is_err());
    target.header.target = Some("@other".to_owned());
    assert!(build_identity(&inputs(&snapshot, &target)).is_err());
}
