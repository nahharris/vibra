//! Exercise confinement, publication budgets and relocated execution
//! separately from public corpus cases that never launch the pair.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use vibra_build::{ArchiveProfile, BuildReader, BuildSlot, Profile, archive, manifest};
use vibra_cli::render::{OUTPUT_LIMIT, with_output_limit};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::read_only::contents;
use crate::support::{
    BINARY, TempDir, VIBRA, codes, envelope_in, run_in, single_document,
};

const MAIN: &str = "src/app/main.vib";
const ENTRY: &str = "use @std.process.ExitCode enduse\n\n\
    proc main returns code: ExitCode performs {} do return ExitCode(0u8) endproc\n";

fn install(tree: &TempDir, profile: &Profile) -> PathBuf {
    let bin = tree.join("tools");
    fs::create_dir(&bin).unwrap();
    let cli = bin.join(Path::new(VIBRA).file_name().unwrap());
    fs::copy(VIBRA, &cli).unwrap();
    let system = archive(ArchiveProfile::System).unwrap();
    let script =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../vibra-build/package_archive.py");
    let python = if profile.target == vibra_build::Target::WINDOWS_X64 {
        "python"
    } else {
        "python3"
    };
    let packaged = Command::new(python)
        .arg(script)
        .arg(system.parent().unwrap())
        .arg(&bin)
        .output()
        .unwrap();
    assert!(packaged.status.success(), "{packaged:?}");
    let triple = profile.target.triple();
    let tools = bin.join("vibra-toolchain").join(triple);
    assert!(tools.join(profile.archive_file).is_file());
    cli
}

fn command(cli: &Path, root: &Path, args: &[&str], exit: i32) -> Value {
    let result = Command::new(cli)
        .current_dir(root)
        .args(["--format", "json"])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(exit), "{result:?}");
    let document = single_document(std::str::from_utf8(&result.stdout).unwrap());
    vibra_schema::validate_command_result(&document).unwrap();
    assert_eq!(document["command"], "build");
    document
}

fn invoke(cli: &Path, tree: &TempDir, args: &[&str], exit: i32) -> Value {
    let mut line = vec!["--workspace", "@work", "build"];
    line.extend_from_slice(args);
    let document = command(cli, tree.path(), &line, exit);
    assert_eq!(
        document["workspaceRevision"],
        "sha256:544b3285530d92ca322719bbc7f57f9bd146c67e93f459c1b6337b21ebafb56b"
    );
    document
}

fn human(cli: &Path, root: &Path, slot: &BuildSlot) -> BuildReader {
    let output = Command::new(cli)
        .current_dir(root)
        .args(["build", "@app"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let held = slot.read(None).unwrap().unwrap();
    let relative = held.executable().strip_prefix(root).unwrap();
    let printed = relative.to_str().unwrap().replace('\\', "/");
    assert_eq!(output.stdout, format!("{printed}\n").as_bytes());
    held
}

fn selected(
    slot: &BuildSlot,
    root: &Path,
    response: &Value,
    target: &str,
    triple: &str,
    semantic: &str,
) -> BuildReader {
    assert_eq!(response["result"], "@command.ok");
    assert_eq!(response["status"], "passed");
    let payload = &response["payload"];
    assert_eq!(payload["target"], target);
    assert_eq!(payload["triple"], triple);
    assert_eq!(payload["semanticIdentity"], semantic);
    let held = slot.read(None).unwrap().unwrap();
    let path = held.executable();
    let relative = path.strip_prefix(root).unwrap().to_str().unwrap();
    assert_eq!(payload["executable"], relative.replace('\\', "/"));
    let bytes = fs::read(path).unwrap();
    let file = fs::read(path.with_file_name("program.build.vibon")).unwrap();
    let canonical = manifest::verify(&file, &bytes, target, triple).unwrap();
    assert_eq!(payload["manifest"], canonical);
    let record = manifest::read(&file).unwrap();
    for key in ["artifactIdentity", "semanticIdentity"] {
        assert_eq!(payload[key], record.text(key).unwrap());
    }
    let artifact = record.text("artifactIdentity").unwrap();
    println!(
        "verified selected {target} on {triple} semantic {semantic} artifact {artifact}"
    );
    held
}

fn relocate(tree: &TempDir, held: &BuildReader, name: &str) -> PathBuf {
    let path = tree
        .join(name)
        .with_extension(std::env::consts::EXE_EXTENSION);
    fs::copy(held.executable(), &path).unwrap();
    path
}

fn run_relocated(destination: &TempDir, program: &Path, code: i32) {
    let ran = Command::new(program)
        .current_dir(destination.path())
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(code), "{ran:?}");
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty(), "{ran:?}");
}

#[test]
fn relocate_the_inferred_binary() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    let triple = profile.target.triple();
    let installation = TempDir::new("inferred-install");
    let cli = install(&installation, profile);
    let project =
        TempDir::project("inferred", &format!("{BINARY}\n"), &[(MAIN, ENTRY)]);
    let root = project.path().to_owned();
    let response = command(&cli, &root, &["build"], 0);
    assert_eq!(
        response["workspaceRevision"],
        "sha256:f7cad10c9fad51cf7417c9fbafaaa15579a1271ca5fdb42a11794918af5b885c"
    );
    let slot = build_slot(&project, "@app", triple);
    let held = selected(
        &slot,
        &root,
        &response,
        "@app",
        triple,
        "sha256:ada6bd453d591a121d83f2588d5348fb56ec71fb8eeccbd4f89c6d1fe3dae8e1",
    );
    let destination = TempDir::new("inferred-copy");
    let program = relocate(&destination, &held, "inferred");
    held.release().unwrap();
    drop((slot, project, installation));
    assert!(!root.exists() && !cli.exists());
    run_relocated(&destination, &program, 0);
    println!("relocated inferred binary on {triple} exit 0, empty streams");
}

#[test]
fn development_run_never_changes_the_published_pair() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        return;
    };
    let installation = TempDir::new("dev-install");
    let cli = install(&installation, profile);
    let companion = Path::new(env!("CARGO_BIN_EXE_vibra-dev"));
    let runner = cli.with_file_name(companion.file_name().unwrap());
    fs::copy(companion, &runner).unwrap();
    let project = TempDir::project(
        "dev-local",
        include_str!(
            "../../../../conformance/cases/TOOL/V2-TOOL-dev-preserve-build/tree/project.vibon"
        ),
        &[(MAIN, ENTRY)],
    );
    command(&cli, project.path(), &["build"], 0);
    let temporary = TempDir::new("dev-stage");
    for (source, exit) in [
        (
            include_str!(
                "../../../../conformance/cases/TOOL/V2-TOOL-dev-preserve-build/tree/src/app/main.vib"
            ),
            7,
        ),
        (
            "use @std.process.ExitCode enduse\nproc main returns code: ExitCode performs {} do return ExitCode(false) endproc\n",
            1,
        ),
    ] {
        fs::write(project.join(MAIN), source).unwrap();
        let before = contents(project.path());
        let result = Command::new(&runner)
            .current_dir(project.path())
            .env("TEMP", temporary.path())
            .env("TMP", temporary.path())
            .env("TMPDIR", temporary.path())
            .arg("@app")
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(exit), "{result:?}");
        assert_eq!(result.stderr.is_empty(), exit == 7, "{result:?}");
        assert_eq!(before, contents(project.path()));
        assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 0);
    }
}

fn checked_build(cli: &Path, tree: &TempDir, exit: i32) -> Value {
    let (code, checked) = envelope_in(tree.path(), &["--format", "json", "check"]);
    assert_eq!(code, 0, "{checked}");
    let revision = &checked["workspaceRevision"];
    assert!(revision.is_string());
    let result = command(cli, tree.path(), &["build"], exit);
    assert_eq!(&result["workspaceRevision"], revision);
    result
}

fn overlapping(tree: &TempDir, cli: &Path, triple: &str) {
    let before = contents(tree.path());
    let refused = checked_build(cli, tree, 3);
    assert_eq!(refused["result"], "@command.operationalFailure");
    assert_eq!(refused["status"], "unknown");
    assert_eq!(codes(&refused), ["@tool.buildFileFailed"]);
    let span = &refused["diagnostics"][0]["primarySpan"];
    assert_eq!(span["sourceId"], Value::Null);
    assert_eq!(span["start"], 0);
    assert_eq!(span["end"], 0);
    assert_eq!(refused["payload"]["target"], "@app");
    assert_eq!(refused["payload"]["triple"], triple);
    for key in [
        "executable",
        "manifest",
        "semanticIdentity",
        "artifactIdentity",
    ] {
        assert_eq!(refused["payload"].get(key), Some(&Value::Null));
    }
    assert_eq!(contents(tree.path()), before);
    fs::rename(tree.join(".vibra-build"), tree.join("moved")).unwrap();
    let project = tree.read("project.vibon").replace(".vibra-build", "moved");
    tree.write("project.vibon", &project);
    let repaired = checked_build(cli, tree, 0);
    assert_eq!(repaired["result"], "@command.ok");
    assert!(
        tree.join(repaired["payload"]["executable"].as_str().unwrap())
            .is_file()
    );
}

#[test]
fn refuse_output_overlap_even_for_an_unselected_target_or_unused_dependency() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    let installation = TempDir::new("overlap-install");
    let cli = install(&installation, profile);
    let triple = profile.target.triple();
    let main = ENTRY;
    let function = "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
    let app = |root: &str| {
        TempDir::project(
            "input-root",
            &BINARY.replace("src/app", root),
            &[(&format!("{root}/main.vib"), main)],
        )
    };
    for root in [".vibra-build", ".vibra-build/app"] {
        overlapping(&app(root), &cli, triple);
    }
    let library = BINARY.replace(
        "] dependencies:",
        " {name = @helper kind = @lib root = \".vibra-build/auxiliary\"}] dependencies =",
    );
    let local = TempDir::project(
        "unselected",
        &library,
        &[
            ("src/app/main.vib", main),
            (".vibra-build/auxiliary/value.vib", function),
        ],
    );
    overlapping(&local, &cli, triple);
    let dependency = BINARY.replace(
        "dependencies = [=]",
        "dependencies = [\"helper\" = {kind = @path path = \".vibra-build/helper\"}]",
    );
    let helper = r#"{format = @project.v2 package = {name = "helper" version = "0.1.0"} targets = [{name = @helper kind = @lib root = "src"}] dependencies = [=]}"#;
    let external = TempDir::project(
        "unused-dependency",
        &dependency,
        &[
            ("src/app/main.vib", main),
            (".vibra-build/helper/project.vibon", helper),
            (".vibra-build/helper/src/value.vib", function),
        ],
    );
    overlapping(&external, &cli, triple);

    let sibling = app(".vibra-build-input/app");
    let first = checked_build(&cli, &sibling, 0);
    let payload = &first["payload"];
    let file = sibling.join(payload["executable"].as_str().unwrap());
    let manifest = file.with_file_name("program.build.vibon");
    let program = fs::read(&file).unwrap();
    let record = fs::read(&manifest).unwrap();
    let second = checked_build(&cli, &sibling, 0);
    assert_eq!(first["workspaceRevision"], second["workspaceRevision"]);
    assert_ne!(payload["executable"], second["payload"]["executable"]);
    assert_eq!(fs::read(file).unwrap(), program);
    assert_eq!(fs::read(manifest).unwrap(), record);
}

#[test]
fn installed_build_selects_both_entries_and_retires_after_release() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    let triple = profile.target.triple();
    let tree = TempDir::new("installed-build");
    let destination = TempDir::new("standalone-binaries");
    let cli = install(&tree, profile);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/TOOL/V2-TOOL-build-selected/tree");
    let root = tree.join("@work");
    for leaf in ["project.vibon", "src/app/main.vib", "src/other/main.vib"] {
        let file = root.join(leaf);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::copy(fixture.join(leaf), file).unwrap();
    }
    let capture = WorkspaceCapture::capture(&root, Discovery::Exact);
    let snapshot = capture.snapshot().unwrap();
    let slot = |name| BuildSlot::for_snapshot(snapshot, name, triple).unwrap();
    let app = slot("@app");
    let other = slot("@other");
    assert_ne!(app.path(), other.path());
    let args = ["@app", "--target", triple];
    let identity =
        "sha256:1129c074320559204e70ce450c8f5b2215f83dec84dfa1a4b6cdb303a7ace132";
    let build = || {
        let response = invoke(&cli, &tree, &args, 0);
        selected(&app, &root, &response, "@app", triple, identity)
    };
    let unsupported = "unlisted-vibra-platform";
    let bad = invoke(&cli, &tree, &["@app", "--target", unsupported], 3);
    assert_eq!(codes(&bad), ["@tool.unsupportedTarget"]);
    assert_eq!(bad["payload"]["triple"], unsupported);
    assert_eq!(bad["payload"]["target"], "@app");
    assert!(!root.join(".vibra-build").exists());
    #[cfg(unix)]
    let first = {
        let alias = tree.join("vibra-link");
        std::os::unix::fs::symlink(&cli, &alias).unwrap();
        let response = invoke(&alias, &tree, &args, 0);
        selected(&app, &root, &response, "@app", triple, identity)
    };
    #[cfg(not(unix))]
    let first = build();
    let original = fs::read(first.executable()).unwrap();
    let current = app.path().join("current.vibon");
    let selection = fs::read(&current).unwrap();
    let second = invoke(&cli, &tree, &["@other"], 0);
    let alternate = selected(
        &other,
        &root,
        &second,
        "@other",
        triple,
        "sha256:dc9ec755ca4a27b057925f8ba4f845f2c7eff74e20a8116835d9945d6c2f6044",
    );
    assert_eq!(fs::read(&current).unwrap(), selection);
    assert_eq!(fs::read(first.executable()).unwrap(), original);
    let seven = relocate(&destination, &alternate, "seven");
    let foreign =
        fs::read(first.executable().with_file_name("program.build.vibon")).unwrap();
    let correct =
        fs::read(alternate.executable().with_file_name("program.build.vibon")).unwrap();
    alternate.release().unwrap();

    // Alter the installed archive without changing its pin. An older
    // selection must never be returned as the output of a failed attempt.
    let archive = tree
        .join("tools/vibra-toolchain")
        .join(triple)
        .join(profile.archive_file);
    let saved = fs::read(&archive).unwrap();
    let mut damaged = saved.clone();
    *damaged.last_mut().unwrap() ^= 1;
    fs::write(&archive, damaged).unwrap();
    let failed = invoke(&cli, &tree, &args, 3);
    assert_eq!(failed["result"], "@command.operationalFailure");
    assert_eq!(failed["status"], "unknown");
    assert_eq!(failed["payload"]["target"], "@app");
    assert_eq!(failed["payload"]["triple"], triple);
    assert_eq!(codes(&failed), ["@tool.incompatibleArtifact"]);
    for key in [
        "executable",
        "manifest",
        "semanticIdentity",
        "artifactIdentity",
    ] {
        assert_eq!(failed["payload"].get(key), Some(&Value::Null));
    }
    assert_eq!(fs::read(&current).unwrap(), selection);
    assert!(!app.path().join("previous.vibon").exists());
    fs::write(archive, saved).unwrap();

    let middle = build();
    assert_ne!(middle.executable(), first.executable());
    assert_eq!(
        fs::read(app.path().join("previous.vibon")).unwrap(),
        selection
    );
    let latest = human(&cli, &root, &app);
    assert_ne!(middle.executable(), latest.executable());
    let generation = first.executable().parent().unwrap().to_owned();
    let name = generation.file_name().unwrap().to_str().unwrap();
    assert!(app.read(Some(name)).unwrap().is_none());
    assert_eq!(fs::read(first.executable()).unwrap(), original);
    let zero = relocate(&destination, &first, "zero");
    first.release().unwrap();
    assert!(!generation.exists());
    assert!(middle.executable().is_file());
    assert!(latest.executable().is_file());
    middle.release().unwrap();
    latest.release().unwrap();
    // Only the two generation directories and three coordination files remain.
    assert_eq!(fs::read_dir(app.path()).unwrap().count(), 5);
    drop((app, other, capture));
    drop(tree);
    assert!(!root.exists() && !cli.exists());
    for (program, code) in [(&zero, 0), (&seven, 7)] {
        run_relocated(&destination, program, code);
        println!("relocated {triple} exit {code}, empty streams");
    }
    // Chapter 06. Only distribution checks a neighboring manifest.
    // A program cannot acquire its entry or authority from that file.
    let program = seven
        .with_file_name("program")
        .with_extension(std::env::consts::EXE_EXTENSION);
    fs::rename(seven, &program).unwrap();
    let sidecar = program.with_file_name("program.build.vibon");
    let bytes = fs::read(&program).unwrap();
    manifest::verify(&correct, &bytes, "@other", triple).unwrap();
    manifest::verify(&foreign, &original, "@app", triple).unwrap();
    assert!(manifest::verify(&foreign, &bytes, "@other", triple).is_err());
    assert!(!sidecar.exists());
    run_relocated(&destination, &program, 7);
    for content in [
        correct.as_slice(),
        foreign.as_slice(),
        b"{broken",
        correct.as_slice(),
    ] {
        fs::write(&sidecar, content).unwrap();
        run_relocated(&destination, &program, 7);
        assert_eq!(fs::read(&sidecar).unwrap(), content);
        assert_eq!(fs::read(&program).unwrap(), bytes);
    }
    println!(
        "manifest independence {triple} absent, correct, swapped, corrupt, restored: exit 7"
    );
}

fn budgeted(tree: &TempDir, limit: u64, code: i32) -> (Value, u64) {
    let output = with_output_limit(limit, || {
        run_in(tree.path(), &["--format", "json", "build"])
    });
    let bytes = u64::try_from(output.stdout.len()).unwrap();
    assert!(bytes <= limit);
    let document = single_document(&output.stdout);
    vibra_schema::validate_command_result(&document).unwrap();
    assert_eq!(output.code, code, "{document}");
    (document, bytes)
}

fn limit_response(document: &Value, reached: &[&str], target: &str, triple: &str) {
    assert_eq!(document["result"], "@command.diagnostics");
    assert_eq!(document["status"], "unknown");
    assert_eq!(document["limits"]["complete"], false);
    assert_eq!(document["limits"]["reached"], json!(reached));
    assert_eq!(codes(document), vec!["@tool.limitExceeded"; reached.len()]);
    for diagnostic in document["diagnostics"].as_array().unwrap() {
        let span = &diagnostic["primarySpan"];
        assert_eq!(span["sourceId"], Value::Null);
        assert_eq!(span["start"], 0);
        assert_eq!(span["end"], 0);
    }
    let payload = &document["payload"];
    assert_eq!(payload["target"], target);
    assert_eq!(payload["triple"], triple);
    for key in [
        "executable",
        "manifest",
        "semanticIdentity",
        "artifactIdentity",
    ] {
        assert_eq!(payload.get(key), Some(&Value::Null));
    }
}

fn build_slot(tree: &TempDir, target: &str, triple: &str) -> BuildSlot {
    let capture = WorkspaceCapture::capture(tree.path(), Discovery::Exact);
    BuildSlot::for_snapshot(capture.snapshot().unwrap(), target, triple).unwrap()
}

fn unselected(slot: &BuildSlot) {
    assert!(!slot.path().join("current.vibon").exists());
    assert!(!slot.path().join("previous.vibon").exists());
    assert!(slot.read(None).unwrap().is_none());
}

#[test]
fn installed_build_keeps_current_and_stale_approval_facts() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    let installation = TempDir::new("approval-install");
    let cli = install(&installation, profile);
    let tree = TempDir::project("build-approval", BINARY, &[(MAIN, ENTRY)]);
    let invoke = |args: &[&str]| {
        let mut line = vec!["--format", "json"];
        line.extend_from_slice(args);
        let outcome = run_in(tree.path(), &line);
        assert_eq!(outcome.code, 0, "{}", outcome.stdout);
        let response = single_document(&outcome.stdout);
        vibra_schema::validate_command_result(&response).unwrap();
        response
    };
    let written = invoke(&["approve", "@app", "--write"]);
    let identity = written["payload"]["approval"]["identity"].as_str().unwrap();
    let triple = profile.target.triple();
    let slot = build_slot(&tree, "@app", triple);
    let mut prior = None;
    for state in ["@current", "@stale"] {
        if state == "@stale" {
            tree.write(
                "tests/support.vib",
                "fn value returns n: U8 visibility @public do return 0u8 endfn\n",
            );
        }
        let reference = invoke(&["check", "@app"]);
        let approvals = reference["approvals"].as_array().unwrap();
        assert_eq!(approvals.len(), 1);
        assert_eq!(approvals[0]["state"], state);
        assert_eq!(approvals[0]["target"], "@app");
        assert_eq!(approvals[0]["identity"], identity);
        let causes = approvals[0]["causes"].as_array().unwrap();
        assert_eq!(causes.is_empty(), state == "@current");

        let success = command(&cli, tree.path(), &["build", "@app"], 0);
        assert_eq!(success["approvals"], reference["approvals"]);
        assert_eq!(success["workspaceRevision"], reference["workspaceRevision"]);
        assert_eq!(success["diagnostics"], reference["diagnostics"]);
        let semantic = success["payload"]["semanticIdentity"].as_str().unwrap();
        let held = selected(&slot, tree.path(), &success, "@app", triple, semantic);
        let bytes =
            fs::read(held.executable().with_file_name("program.build.vibon")).unwrap();
        let record = manifest::read(&bytes).unwrap();
        assert_eq!(record.text("evidence.approval.identity"), Some(identity));
        assert_eq!(record.text("evidence.approval.state"), Some(state));
        let declarations = record.slice("evidence.declarations").unwrap();
        if let Some((revision, previous, rows)) = &prior {
            assert_ne!(revision, &success["workspaceRevision"]);
            assert_ne!(previous, semantic);
            assert_eq!(rows, declarations);
        }
        prior = Some((
            success["workspaceRevision"].clone(),
            semantic.to_owned(),
            declarations.to_owned(),
        ));
        held.release().unwrap();

        let current = slot.path().join("current.vibon");
        let before = fs::read(&current).unwrap();
        let failed = command(
            &cli,
            tree.path(),
            &["build", "@app", "--target", "unlisted-vibra-platform"],
            3,
        );
        assert_eq!(failed["approvals"], reference["approvals"]);
        assert_eq!(failed["workspaceRevision"], reference["workspaceRevision"]);
        for key in [
            "manifest",
            "executable",
            "semanticIdentity",
            "artifactIdentity",
        ] {
            assert_eq!(failed["payload"].get(key), Some(&Value::Null));
        }
        assert_eq!(fs::read(current).unwrap(), before);
        println!("verified build approval {state} on {triple}");
    }
}

fn frame_excess(triple: &str) {
    // A flat construction stages all operands simultaneously. The long
    // atom leaves room for a second diagnostic when the payload is cleared.
    let target = format!("@app{}", "x".repeat(1024));
    let project = BINARY.replace("@app", &target);
    let list = format!("let _ be [{}] endlet return", "0u8 ".repeat(65_537));
    let source = ENTRY.replace("return ExitCode", &format!("{list} ExitCode"));
    let tree = TempDir::project("frame-limit", &project, &[(MAIN, &source)]);
    let (code, checked) = envelope_in(tree.path(), &["--format", "json", "check"]);
    assert_eq!(code, 0, "{checked}");
    let slot = build_slot(&tree, &target, triple);
    let (single, bytes) = budgeted(&tree, OUTPUT_LIMIT, 1);
    limit_response(&single, &["nativeBuildSize"], &target, triple);
    assert_eq!(single["workspaceRevision"], checked["workspaceRevision"]);
    let diagnostic = &single["diagnostics"][0];
    assert!(diagnostic["message"].as_str().unwrap().contains("frame"));
    unselected(&slot);
    let (both, _) = budgeted(&tree, bytes - 1, 1);
    limit_response(&both, &["nativeBuildSize", "outputBytes"], "", "");
    assert_eq!(both["workspaceRevision"], checked["workspaceRevision"]);
    assert_eq!(&both["diagnostics"][0], diagnostic);
    let second = both["diagnostics"][1]["message"].as_str().unwrap();
    assert!(second.contains("outputBytes"));
    unselected(&slot);

    let (exit, foreign) = envelope_in(
        tree.path(),
        &["--format", "json", "build", "--target", "unsupported"],
    );
    assert_eq!(exit, 3, "{foreign}");
    assert_eq!(codes(&foreign), ["@tool.unsupportedTarget"]);
    unselected(&slot);

    let overlap = TempDir::project(
        "frame-before-output",
        &project.replace("src/app", ".vibra-build/app"),
        &[(".vibra-build/app/main.vib", &source)],
    );
    let before = contents(overlap.path());
    let (limited, _) = budgeted(&overlap, OUTPUT_LIMIT, 1);
    limit_response(&limited, &["nativeBuildSize"], &target, triple);
    assert_eq!(contents(overlap.path()), before);
}

fn publication_budget(triple: &str) {
    // All variable fields on this input are fixed-width hashes and the
    // generation name. Measure actual escaped JSON including its LF.
    let project = || TempDir::project("publication-budget", BINARY, &[(MAIN, ENTRY)]);
    let tree = project();
    let (first, limit) = budgeted(&tree, OUTPUT_LIMIT, 0);
    let (second, bytes) = budgeted(&tree, limit, 0);
    assert_eq!(bytes, limit);
    assert_ne!(
        first["payload"]["executable"],
        second["payload"]["executable"]
    );
    let slot = build_slot(&tree, "@app", triple);
    let records = || {
        ["current.vibon", "previous.vibon"]
            .map(|name| fs::read(slot.path().join(name)).unwrap())
    };
    let before = records();
    let (over, _) = budgeted(&tree, limit - 1, 1);
    limit_response(&over, &["outputBytes"], "", "");
    assert_eq!(records(), before);
    let human = |bound| with_output_limit(bound, || run_in(tree.path(), &["build"]));
    let failed = human(limit - 1);
    assert_eq!(failed.code, 1);
    assert!(failed.stdout.is_empty());
    assert!(failed.stderr.contains("@tool.limitExceeded"));
    assert_eq!(records(), before);
    let retry = human(limit);
    assert_eq!(retry.code, 0, "{}", retry.stderr);
    let after = records();
    assert_eq!(after[1], before[0]);
    assert_ne!(after[0], before[0]);
    let held = slot.read(None).unwrap().unwrap();
    let selected = held.executable().strip_prefix(tree.path()).unwrap();
    let path = selected.to_str().unwrap().replace('\\', "/");
    assert_eq!(retry.stdout, format!("{path}\n"));
    held.release().unwrap();

    let fresh = project();
    let (over, _) = budgeted(&fresh, limit - 1, 1);
    limit_response(&over, &["outputBytes"], "", "");
    let empty = build_slot(&fresh, "@app", triple);
    unselected(&empty);
    budgeted(&fresh, limit, 0);
    empty.read(None).unwrap().unwrap().release().unwrap();
}

#[test]
fn installed_command_enforces_both_limits_before_selection() {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    // The host suite installs the pinned archive beside this test binary.
    // The output bound is thread-local, so no second installation is needed.
    let triple = profile.target.triple();
    frame_excess(triple);
    publication_budget(triple);
    println!("verified nativeBuildSize and outputBytes on {triple}");
}

#[test]
fn session_recaptures_edits_and_never_runs_a_stale_target() {
    use std::io::{BufRead, BufReader, Write};
    use std::process::Stdio;
    let tree = TempDir::project("resident", BINARY, &[(MAIN, ENTRY)]);
    let mut process = Command::new(env!("CARGO_BIN_EXE_vibra-dev"))
        .args(["--session", "@app"])
        .current_dir(tree.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = process.stdin.take().unwrap();
    let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
    let mut ask = |command: &str| -> Value {
        writeln!(input, "{command}").unwrap();
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    let initial = ask("prepare");
    assert_eq!(initial["version"], 1);
    assert_eq!(initial["reused"], false, "{initial}");
    let hit = ask("interpret");
    assert_eq!(hit["reused"], true);
    assert_eq!(hit["exit"], 0);
    assert_eq!(initial["revision"], hit["revision"]);
    fs::write(tree.join(MAIN), include_str!("../../../../conformance/cases/TOOL/V2-TOOL-session-recapture/tree/src/app/main.vib")).unwrap();
    let edited = ask("interpret");
    assert_eq!(edited["exit"], 7, "{edited}");
    assert_eq!(edited["reused"], false);
    assert_ne!(edited["revision"], hit["revision"]);
    fs::write(tree.join(MAIN), ENTRY.replace("0u8", "false")).unwrap();
    assert_eq!(ask("interpret")["ok"], false);
    fs::write(tree.join(MAIN), ENTRY).unwrap();
    let restored = ask("interpret");
    assert_eq!(restored["exit"], 0);
    assert_eq!(restored["reused"], false);
    assert_eq!(ask("unknown")["ok"], false);
    drop(input);
    assert!(process.wait().unwrap().success());
    assert!(!tree.join(".vibra-build").exists());
}
