//! X3-23. Run the real producer from a disposable installation, without
//! changing the driver to accept a pin, toolchain root or archive override.

use std::fs;
use std::path::Path;
use std::process::Command;

use sha2::{Digest, Sha256};
use vibra_build::{
    ArchiveProfile, BuildError, BuildSlot, LinkSources, LinkTools, OBJECT_FILE,
    Profile, Target, archive, manifest, native_target, produce_pair,
};
use vibra_diagnostics::DiagnosticCode;
use vibra_workspace::edit::staged::StagedTree;
use vibra_workspace::run::prepare_target;
use vibra_workspace::{Discovery, Expectations, RealTree, WorkspaceCapture};

use crate::discovery::Tree;
use crate::image::descriptor;
use crate::linked::{ended, run, stage_probe};

const PROJECT: &str = r#"{format = @project.v2 package = {name = "hello" version = "0.1.0"} targets = [{name = @app kind = @bin root = "src/app" entry = @app.main.main effects = [] grants = [=]}] dependencies = [=]}
"#;

const MAIN: &str = "use @std.process.ExitCode enduse\n\n\
    proc main returns code: ExitCode performs {} do\n    \
    let _ be Equatable.equal(7u8 7u8) endlet\n    \
    return ExitCode(7u8)\nendproc\n";

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

#[test]
fn version_refusals_precede_the_link_and_recover() {
    let Ok(target) = native_target() else {
        return;
    };
    let sources = LinkSources::from_machine().unwrap();
    let pins = sources.profile.pins();
    let triple = target.triple();
    for component in ["SDK", "compiler", "linker", "all"] {
        let mut bad = pins.clone();
        if matches!(component, "SDK" | "all") {
            bad.sdk.clear();
        }
        if matches!(component, "compiler" | "all") {
            bad.compiler.push_str("-other");
        }
        if matches!(component, "linker" | "all") {
            bad.linker.push_str("-other");
        }
        let error = LinkTools::select(triple, &sources, Some(&bad)).unwrap_err();
        let BuildError::Version {
            component: found, ..
        } = error
        else {
            panic!("expected a version refusal, got {error:?}");
        };
        let expected = if component == "all" { "SDK" } else { component };
        assert_eq!(found, expected);
        let good = LinkTools::select(triple, &sources, Some(&pins)).unwrap();
        assert_eq!(good.versions().unwrap(), pins);
    }
}

#[test]
fn pinned_pair() {
    let Ok(target) = native_target() else {
        return;
    };
    let runner = std::env::current_exe().unwrap();
    if runner.file_stem().unwrap() == "pair-probe" {
        exercise_installation(Profile::host().unwrap());
        return;
    }

    let tree = Tree::new("installed-pair");
    let extension = std::env::consts::EXE_EXTENSION;
    let probe = tree.path("pair-probe").with_extension(extension);
    stage_probe(&runner, &probe);
    let mut command = Command::new(&probe);
    command.current_dir(tree.path(""));
    command.args(["--exact", "pair::pinned_pair", "--nocapture"]);
    let child = ended(&mut command, &[]);
    assert_eq!(child.status, Some(0), "{child:?}");
    assert!(child.stdout.contains("verified system pair"), "{child:?}");
    assert!(child.stdout.contains(target.triple()));
    println!("{}", child.stdout);
}

fn exercise_installation(profile: &Profile) {
    let root = std::env::current_dir().unwrap().canonicalize().unwrap();
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    tree.write(root.join("project.vibon"), PROJECT.as_bytes().to_vec());
    tree.write(root.join("src/app/main.vib"), MAIN.as_bytes().to_vec());
    let capture = WorkspaceCapture::capture_in(&tree, &root, Discovery::Exact);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let prepared = prepare_target(snapshot, None, &Expectations::default())
        .unwrap_or_else(|ended| panic!("{:?}", ended.diagnostics));
    let triple = profile.target.triple();
    let tools = root.join("vibra-toolchain").join(triple);
    let installed = tools.join(profile.archive_file);
    let pin = tools.join("archive.vibon");
    let system = archive(ArchiveProfile::System).unwrap();
    let harness = archive(ArchiveProfile::Harness).unwrap();
    let hash = digest(&fs::read(&system).unwrap());
    let record = format!(
        "{{\n  format = @archivePin.v1\n  triple = \"{triple}\"\n  digest = \"{hash}\"\n}}\n"
    );
    let build = |name: &str| produce_pair(snapshot, &prepared, triple, Path::new(name));
    let refused = |name: &str, expected| {
        let error = build(name).unwrap_err();
        assert_eq!(error.diagnostic("@app", triple).code(), expected, "{error}");
        let pair = Path::new(name).join("pair");
        assert!(!pair.join("program.build.vibon").exists());
        assert!(!pair.join("program.exe").exists());
        assert!(!pair.join("program").exists());
    };

    let mismatch = DiagnosticCode::ToolIncompatibleArtifact;
    refused("missing-both", DiagnosticCode::ToolBuildFileFailed);
    let python = if profile.target == Target::WINDOWS_X64 {
        "python"
    } else {
        "python3"
    };
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("package_archive.py");
    let mut package = Command::new(python);
    package.arg(script).arg(system.parent().unwrap()).arg(&root);
    let packaged = ended(&mut package, &[]);
    assert_eq!(packaged.status, Some(0), "{packaged:?}");
    assert!(packaged.stdout.contains(&hash));
    assert_eq!(fs::read(&pin).unwrap(), record.as_bytes());
    fs::remove_file(&pin).unwrap();
    refused("missing-pin", mismatch);
    fs::write(&pin, [0xff]).unwrap();
    refused("invalid-pin", mismatch);
    fs::write(&pin, &record).unwrap();
    let original = root.join("original");
    fs::rename(&installed, &original).unwrap();
    refused("missing-archive", DiagnosticCode::ToolBuildFileFailed);
    fs::write(&installed, b"no archive").unwrap();
    fs::write(&pin, record.replace(&hash, &digest(b"no archive"))).unwrap();
    refused("unrecognized", mismatch);
    fs::copy(harness, &installed).unwrap();
    let harness_hash = digest(&fs::read(&installed).unwrap());
    fs::write(&pin, record.replace(&hash, &harness_hash)).unwrap();
    refused("wrong-profile", mismatch);
    fs::copy(&system, &installed).unwrap();
    fs::write(&pin, record.replace(triple, "wrong-target")).unwrap();
    refused("wrong-platform", mismatch);
    fs::write(&pin, record.replace("@archivePin.v1", "@archivePin.v2")).unwrap();
    refused("wrong-major", mismatch);
    for (name, text) in [
        (
            "unknown-pin-field",
            record.replace("  digest:", "  extra: true\n  digest:"),
        ),
        (
            "duplicate-pin-field",
            record.replace("  digest:", &format!("  digest = \"{hash}\"\n  digest =")),
        ),
        ("noncanonical-pin", record.trim_end().to_owned()),
    ] {
        assert_ne!(text, record);
        fs::write(&pin, &text).unwrap();
        refused(name, mismatch);
        assert_eq!(fs::read(&pin).unwrap(), text.as_bytes());
    }
    fs::write(&pin, record.replace(&hash, &digest(b"wrong"))).unwrap();
    refused("wrong-digest", mismatch);
    fs::write(&pin, &record).unwrap();
    {
        use std::io::Write;

        let mut changed = fs::OpenOptions::new()
            .append(true)
            .open(&installed)
            .unwrap();
        changed.write_all(b"newer").unwrap();
        let later = fs::metadata(&system).unwrap().modified().unwrap();
        let newer = later + std::time::Duration::from_secs(60);
        changed.set_modified(newer).unwrap();
    }
    refused("newer", mismatch);
    fs::remove_file(&installed).unwrap();
    fs::rename(original, &installed).unwrap();
    fs::create_dir("occupied").unwrap();
    fs::write("occupied/sentinel", "preserve").unwrap();
    refused("occupied", DiagnosticCode::ToolBuildFileFailed);
    assert_eq!(fs::read("occupied/sentinel").unwrap(), b"preserve");

    let pair = build("@work").expect("corrected installation");
    assert!(pair.executable.is_absolute() && pair.manifest.is_absolute());
    let dir = pair.executable.parent().unwrap();
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
    let exe = fs::read(&pair.executable).unwrap();
    let file = fs::read(&pair.manifest).unwrap();
    assert_eq!(pair.artifact_identity, digest(&exe));
    assert_eq!(pair.manifest_digest, digest(&file));
    let text = manifest::verify(&file, &exe, "@app", triple).unwrap();
    assert_eq!(text, pair.canonical);
    assert!(text.contains(".equal\""));
    assert!(!text.contains("@work"));
    assert!(!text.contains(root.to_str().unwrap()));
    let object = fs::read(Path::new("@work").join(OBJECT_FILE)).unwrap();
    let mut program = descriptor(&object);
    assert_eq!(program.head.abi, vibra_nexus_bridge::ABI_VERSION);
    assert_eq!(program.triple, triple.as_bytes());
    assert_eq!(program.baseline, profile.target.baseline().as_bytes());
    program.admit().expect("valid emitted descriptor");
    for input in [&program.launch_record, &program.origins] {
        assert!(memchr::memmem::find(&exe, input).is_some());
        assert!(text.contains(&digest(input)));
    }
    for expected in [&hash, &digest(&object), &pair.semantic_identity] {
        assert!(text.contains(expected.as_str()));
    }
    program.origins[0] ^= 1;
    assert!(program.admit().is_err());
    program.origins[0] ^= 1;
    program.launch_record[0] ^= 1;
    assert!(program.admit().is_err());
    program.launch_record[0] ^= 1;
    assert!(program.admit().is_ok());
    let versions = profile.pins();
    for version in [&versions.sdk, &versions.compiler, &versions.linker] {
        assert!(text.contains(version.as_str()));
    }
    for (key, value) in profile.target.flags() {
        let flag = format!("\"{key}\" = \"{value}\"");
        assert!(text.contains(&flag), "{key}");
    }
    assert!(manifest::verify(&file, b"wrong", "@app", triple).is_err());
    assert!(manifest::verify(&file, &exe, "@other", triple).is_err());
    let slot = BuildSlot::for_snapshot(snapshot, "@app", triple).unwrap();
    assert!(slot.read(None).unwrap().is_none());
    for (path, original) in [(&pair.manifest, &file), (&pair.executable, &exe)] {
        fs::write(path, b"changed after production").unwrap();
        let changed = slot.publish(&pair, |_| panic!("budgeted a changed pair"));
        assert!(matches!(changed, Err(BuildError::Mismatch(_))));
        assert!(!slot.path().exists());
        fs::write(path, original).unwrap();
    }
    let published = slot
        .publish(&pair, |path| {
            assert!(path.starts_with(slot.path()));
            assert_eq!(fs::read(path).unwrap(), exe);
            Ok(())
        })
        .unwrap();
    let reader = slot.read(None).unwrap().unwrap();
    assert_eq!(reader.executable(), published);
    let selected = run(reader.executable(), &[] as &[&str], &[]);
    assert_eq!(selected.status, Some(7), "{selected:?}");
    reader.release().unwrap();
    let mut budgeted = false;
    let rejected = slot.publish(&pair, |path| {
        assert_ne!(path, published);
        budgeted = true;
        Err(BuildError::Mismatch("test response exceeds budget".into()))
    });
    assert!(budgeted && matches!(rejected, Err(BuildError::Mismatch(_))));
    let retained = slot.read(None).unwrap().unwrap();
    assert_eq!(retained.executable(), published);
    retained.release().unwrap();
    let relocated = root.join(pair.executable.file_name().unwrap());
    fs::rename(&pair.executable, &relocated).unwrap();
    fs::remove_file(pair.manifest).unwrap();
    let ran = run(&relocated, &[] as &[&str], &[]);
    assert_eq!(ran.status, Some(7), "{ran:?}");
    assert!(ran.stdout.is_empty() && ran.stderr.is_empty());
    println!("verified system pair {triple} {versions:?} archive {hash}");
    println!("object {} executable {}", digest(&object), digest(&exe));
    println!("manifest {} exit 7", pair.manifest_digest);
}
