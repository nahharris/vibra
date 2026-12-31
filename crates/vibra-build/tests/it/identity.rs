//! X3-23. Observe linked bytes independently of the producer. The link
//! controls run only in the test process and never publish their outputs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};
use vibra_build::{
    ArchiveProfile, BuildSlot, Driver, LinkSources, LinkTools, OBJECT_FILE, Profile,
    StagedPair, Target, archive, manifest, produce_pair, run_link,
};
use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_host::launch_data::{self, RecordedLeaf};
use vibra_nexus_bridge::{ABI_VERSION, Mismatch, Refusal};
use vibra_workspace::run::prepare_target;
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture};

use crate::discovery::Tree;
use crate::executable::ends;
use crate::image::{descriptor, with_the_next_abi};
use crate::linked::{ended, run, stage_probe};

mod closure;
mod reports;

const PROJECT: &str = include_str!(
    "../../../../conformance/cases/TOOL/V2-TOOL-build-default/tree/project.vibon"
);
const MAIN: &str = include_str!(
    "../../../../conformance/cases/TOOL/V2-TOOL-build-default/tree/src/app/main.vib"
);

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

// Keep each test's installation and link directory private. Do not teach
// production discovery to accept an override supplied by a test.
fn installed(name: &str, check: fn(&Profile, &Path)) {
    let Some(profile) = Profile::host() else {
        assert!(std::env::var_os("GITHUB_ACTIONS").is_none());
        eprintln!("NOT RUN: no native profile for this host");
        return;
    };
    let me = std::env::current_exe().unwrap();
    if me.file_stem().unwrap() == "identity-probe" {
        check(profile, me.parent().unwrap());
        println!("verified {name} on {}", profile.target.triple());
        return;
    }
    let tree = Tree::new("identity");
    let probe = tree
        .path("identity-probe")
        .with_extension(std::env::consts::EXE_EXTENSION);
    stage_probe(&me, &probe);
    let system = archive(ArchiveProfile::System).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("package_archive.py");
    let mut package = Command::new(if profile.target == Target::WINDOWS_X64 {
        "python"
    } else {
        "python3"
    });
    package
        .arg(script)
        .arg(system.parent().unwrap())
        .arg(tree.path(""));
    let packaged = ended(&mut package, &[]);
    assert_eq!(packaged.status, Some(0), "{packaged:?}");
    let mut child = Command::new(probe);
    child.current_dir(tree.path("")).args([
        "--exact",
        &format!("identity::{name}"),
        "--nocapture",
    ]);
    let observed = ended(&mut child, &[]);
    assert_eq!(observed.status, Some(0), "{observed:?}");
    assert!(
        observed.stdout.contains(&format!("verified {name} on ")),
        "{observed:?}"
    );
    println!("{}", observed.stdout);
}

macro_rules! control {
    ($name:ident, $check:expr) => {
        #[test]
        fn $name() {
            installed(stringify!($name), $check);
        }
    };
}

control!(
    compare_the_installed_versions_with_independent_host_reports,
    reports::check
);
control!(
    a_recursive_group_and_resolved_choice_are_in_the_pair,
    closure::group
);
control!(
    a_dependency_edit_reaches_the_entry_witness,
    closure::dependency
);
control!(
    adding_only_the_approval_changes_the_revision_and_semantic_identity,
    closure::approval
);

struct Sample {
    pair: StagedPair,
    slot: BuildSlot,
    portable: String,
    evidence: String,
    platform: String,
    object: Vec<u8>,
    file: Vec<u8>,
    exe: Vec<u8>,
}

fn observe(
    file: &[u8],
    exe: &[u8],
    triple: &str,
    portable: &str,
    evidence: &str,
) -> manifest::Manifest {
    let record = manifest::read(file).unwrap();
    let verified = manifest::verify(file, exe, "@app", triple).unwrap();
    assert_eq!(record.canonical(), verified);
    let mut input = String::from("{format = @buildIdentity.v2");
    for field in [
        "toolchain",
        "revision",
        "target",
        "sources",
        "dependencies",
        "effects",
        "grants",
        "registry",
    ] {
        input.push_str(&format!(" {field} = {}", record.slice(field).unwrap()));
    }
    input.push('}');
    assert_eq!(input, portable);
    let semantic = digest(format!("vibraSemanticIdentityV2\0{input}").as_bytes());
    assert_eq!(record.text("semanticIdentity"), Some(semantic.as_str()));
    assert_eq!(record.slice("evidence"), Some(evidence));
    let artifact = digest(exe);
    assert_eq!(record.text("artifactIdentity"), Some(artifact.as_str()));
    let name = if triple == Target::WINDOWS_X64.triple() {
        "program.exe"
    } else {
        "program"
    };
    let outputs = format!(r#"[{{path = "{name}" digest = "{artifact}"}}]"#);
    assert_eq!(record.slice("outputs"), Some(outputs.as_str()));
    println!(
        "semantic {semantic} artifact {artifact} manifest {}",
        digest(file)
    );
    record
}

fn build(
    profile: &Profile,
    root: &Path,
    label: &str,
    project: &str,
    source: &str,
) -> Sample {
    let triple = profile.target.triple();
    let tree = root.join(label);
    fs::create_dir_all(tree.join("src/app")).unwrap();
    fs::write(tree.join("project.vibon"), project).unwrap();
    fs::write(tree.join("src/app/main.vib"), source).unwrap();
    let capture = WorkspaceCapture::capture(&tree, Discovery::Exact);
    let snapshot = capture
        .snapshot()
        .unwrap_or_else(|| panic!("{:?}", capture.diagnostics()));
    let target = prepare_target(snapshot, None, &Expectations::default())
        .unwrap_or_else(|outcome| panic!("{:?}", outcome.diagnostics));
    let (identity, evidence) = target.build_evidence(snapshot).unwrap();
    let work = root.join(format!("{label}-link"));
    let pair = produce_pair(snapshot, &target, triple, &work).unwrap();
    let file = fs::read(&pair.manifest).unwrap();
    let exe = fs::read(&pair.executable).unwrap();
    let object = fs::read(work.join(OBJECT_FILE)).unwrap();
    let record = observe(&file, &exe, triple, &identity.record, &evidence);
    closure::inputs(&tree, &record);
    assert_eq!(record.canonical(), pair.canonical);
    assert_eq!(pair.artifact_identity, digest(&exe));
    assert_eq!(pair.semantic_identity, identity.semantic_identity);
    let platform = record.slice("platform").unwrap().to_owned();
    let system = fs::read(archive(ArchiveProfile::System).unwrap()).unwrap();
    assert_eq!(record.archive_digest(), Some(digest(&system).as_str()));
    assert!(platform.contains(&format!(
        r#"{{kind = @object digest = "{}"}}"#,
        digest(&object)
    )));
    let descriptor = descriptor(&object);
    descriptor.admit().unwrap();
    let (launch, plan, shape) = launch_data::decode(&descriptor.launch_record).unwrap();
    assert_eq!(
        launch_data::encode(&launch).as_bytes(),
        descriptor.launch_record
    );
    assert_eq!(launch.revision, capture.revision().unwrap());
    assert_eq!(record.text("revision"), capture.revision());
    assert_eq!(launch.target, target.plan().target);
    assert_eq!(launch.target_origin, target.target_origin);
    assert_eq!(launch.library, target.header.library);
    assert_eq!(launch.ceiling, target.ceiling());
    assert_eq!(shape, target.shape);
    // The installed record contains canonical recipes, not project spans.
    let checked = target
        .plan()
        .order()
        .into_iter()
        .map(RecordedLeaf::from)
        .collect::<Vec<_>>();
    let decoded = plan
        .order()
        .into_iter()
        .map(RecordedLeaf::from)
        .collect::<Vec<_>>();
    assert_eq!(checked, decoded);
    assert_eq!(decoded.len(), shape.leaves.len());
    let origins = launch_data::decode_origins(&descriptor.origins).unwrap();
    assert_eq!(
        launch_data::encode_origins(&origins).as_bytes(),
        descriptor.origins
    );
    assert_eq!(
        digest(&descriptor.origins).as_bytes(),
        descriptor.origins_digest
    );
    assert_eq!(descriptor.triple, triple.as_bytes());
    assert_eq!(descriptor.baseline, profile.target.baseline().as_bytes());
    assert_eq!(record.text("platform.cpu"), Some(profile.target.baseline()));
    assert_eq!(
        record.text("platform.callingConvention"),
        Some(profile.target.abi())
    );
    let symbols = descriptor
        .symbols
        .iter()
        .map(|bytes| {
            vibra_syntax::canonical_string(std::str::from_utf8(bytes).unwrap())
        })
        .collect::<Vec<_>>()
        .join(" ");
    let registry = format!(
        "{{major = {}u32 minor = {}u32 symbols = [{symbols}]}}",
        descriptor.head.registry_major, descriptor.head.registry_minor,
    );
    assert_eq!(record.slice("registry"), Some(registry.as_str()));
    let abi = format!("{}u32", descriptor.head.abi);
    assert_eq!(
        record.slice("platform.descriptor.runtimeAbi"),
        Some(abi.as_str())
    );
    for (field, bytes) in [
        ("launchRecord", &descriptor.launch_record),
        ("origins", &descriptor.origins),
    ] {
        assert!(!bytes.is_empty() && memchr::memmem::find(&exe, bytes).is_some());
        let path = format!("platform.descriptor.{field}");
        assert_eq!(record.text(&path), Some(digest(bytes).as_str()));
    }
    let slot = BuildSlot::for_snapshot(snapshot, "@app", triple).unwrap();
    println!(
        "sample {label} semantic {} object {} artifact {}",
        pair.semantic_identity,
        digest(&object),
        pair.artifact_identity
    );
    Sample {
        pair,
        slot,
        portable: identity.record,
        evidence,
        platform,
        object,
        file,
        exe,
    }
}

// Parse the arguments of the actual controlled link, without consulting
// the driver's option or library lists. Paths are local to this invocation.
fn link_fields(
    profile: &Profile,
    record: &manifest::Manifest,
    command: &vibra_build::LinkCommand,
    object: &Path,
    archive: &Path,
    output: &Path,
) {
    use vibra_syntax::canonical_string;

    let args = &command.args;
    let at = args
        .iter()
        .position(|a| a.as_os_str() == object.as_os_str())
        .unwrap();
    assert_eq!(args[at + 1].as_os_str(), archive.as_os_str());
    let tail = &args[at + 2..];
    let (options, libraries) = match profile.driver {
        Driver::Msvc => {
            let mut name = std::ffi::OsString::from("/OUT:");
            name.push(output);
            assert_eq!(args[at - 1], name);
            let count = tail
                .iter()
                .take_while(|arg| arg.as_encoded_bytes().starts_with(b"/LIBPATH:"))
                .count();
            assert!(count > 0);
            (&args[..at - 1], &tail[count..])
        }
        Driver::Cc(settings) => {
            assert_eq!(args[at - 1].as_os_str(), output.as_os_str());
            assert_eq!(args[at - 2], "-o");
            let end = if settings.sysroot.is_some() {
                assert_eq!(args[at - 4], "-isysroot");
                assert!(Path::new(&args[at - 3]).is_absolute());
                at - 4
            } else {
                at - 2
            };
            (&args[..end], tail)
        }
    };
    let flags = options
        .iter()
        .map(|arg| canonical_string(arg.to_str().unwrap()))
        .collect::<Vec<_>>()
        .join(" ");
    let options = format!("[{flags}]");
    assert_eq!(record.slice("platform.options"), Some(options.as_str()));
    let mut inputs = vec![
        format!(
            r#"{{kind = @object digest = "{}"}}"#,
            digest(&fs::read(object).unwrap())
        ),
        format!(
            r#"{{kind = @archive profile = @system digest = "{}"}}"#,
            digest(&fs::read(archive).unwrap())
        ),
    ];
    assert!(!libraries.is_empty());
    for library in libraries {
        let arg = canonical_string(library.to_str().unwrap());
        inputs.push(format!("{{kind = @library argument = {arg}}}"));
    }
    let expected = format!("[{}]", inputs.join(" "));
    assert_eq!(record.slice("platform.inputs"), Some(expected.as_str()));
    println!("linked with {options} and {expected}");
}

impl Sample {
    /// Preserve every input other than the explicit object or option. Reuse
    /// the output path to keep the linker's own filename inputs constant.
    fn relink(
        &self,
        profile: &Profile,
        root: &Path,
        object: &[u8],
        extra: Option<&str>,
    ) -> (PathBuf, Vec<u8>) {
        let triple = profile.target.triple();
        let sources = LinkSources::from_machine().unwrap();
        let tools = LinkTools::select(triple, &sources, Some(&profile.pins())).unwrap();
        let work = root.join("control");
        fs::create_dir_all(&work).unwrap();
        let input = work.join(OBJECT_FILE);
        let archive = root
            .join("vibra-toolchain")
            .join(triple)
            .join(profile.archive_file);
        let output = work.join(self.pair.executable.file_name().unwrap());
        if output.exists() {
            fs::remove_file(&output).unwrap();
        }
        fs::write(&input, object).unwrap();
        let mut command = tools.command(&input, &archive, &output);
        let mut platform = self.platform.clone();
        if object != self.object {
            let abi = descriptor(&self.object).head.abi;
            let next = descriptor(object).head.abi;
            assert_eq!(next, abi + 1);
            platform = platform
                .replace(&digest(&self.object), &digest(object))
                .replace(
                    &format!("runtimeAbi = {abi}u32"),
                    &format!("runtimeAbi = {next}u32"),
                );
            assert!(platform.contains(&digest(object)));
            assert!(platform.contains(&format!("runtimeAbi = {next}u32")));
        }
        if let Some(option) = extra {
            let Driver::Cc(settings) = profile.driver else {
                panic!("expected the Linux profile");
            };
            let at = settings.options.len();
            for (actual, named) in command.args.iter().zip(settings.options) {
                assert_eq!(actual, std::ffi::OsStr::new(named));
            }
            command.args.insert(at, option.into());
            let options = format!("options = [\"{}\"]", settings.options.join("\" \""));
            let updated = format!(
                "options = [\"{}\" \"{option}\"]",
                settings.options.join("\" \"")
            );
            assert_eq!(platform.matches(&options).count(), 1);
            platform = platform.replace(&options, &updated);
        }
        run_link(&command, &tools.environment(&work)).unwrap();
        let bytes = fs::read(&output).unwrap();
        let file = manifest::assemble(
            &self.portable,
            &self.pair.semantic_identity,
            &self.evidence,
            &platform,
            triple,
            &bytes,
        )
        .unwrap();
        let seen = observe(
            file.as_bytes(),
            &bytes,
            triple,
            &self.portable,
            &self.evidence,
        );
        assert_eq!(seen.slice("platform"), Some(platform.as_str()));
        assert_eq!(
            seen.text("semanticIdentity"),
            Some(self.pair.semantic_identity.as_str())
        );
        assert_eq!(fs::read(&input).unwrap(), object);
        link_fields(profile, &seen, &command, &input, &archive, &output);
        (output, bytes)
    }
}

control!(
    an_abi_bump_moves_only_the_artifact_identity,
    |profile, root| {
        let sample = build(profile, root, "abi", PROJECT, MAIN);
        let (_, baseline) = sample.relink(profile, root, &sample.object, None);
        let (path, repeat) = sample.relink(profile, root, &sample.object, None);
        let stable = baseline == repeat;
        println!(
            "unchanged ABI links on {} identical {stable}",
            profile.target.triple()
        );
        let reproducible =
            matches!(profile.target, Target::LINUX_X64 | Target::WINDOWS_X64);
        if reproducible {
            assert!(stable, "uncontrolled difference on repeat");
        }
        let good = run(&path, &[] as &[&str], &[]);
        ends(&good, 0, None);
        assert!(good.stdout.is_empty());

        let changed = with_the_next_abi(sample.object.clone());
        assert_eq!(changed.len(), sample.object.len());
        assert_eq!(
            descriptor(&changed).admit().unwrap_err(),
            Refusal::Abi(Mismatch::new("the version", ABI_VERSION + 1, ABI_VERSION))
        );
        let (path, other) = sample.relink(profile, root, &changed, None);
        assert_ne!(digest(&baseline), digest(&other));
        assert_ne!(digest(&repeat), digest(&other));
        let refused = run(&path, &[] as &[&str], &[]);
        ends(
            &refused,
            RuntimeEnding::RefusedAdmission.status(),
            Some(DiagnosticCode::ToolIncompatibleArtifact),
        );
        assert!(refused.stdout.is_empty() && refused.stderr[0].contains("runtime ABI"));
        let (path, restored_bytes) = sample.relink(profile, root, &sample.object, None);
        assert_ne!(digest(&restored_bytes), digest(&other));
        let restored_identical = restored_bytes == baseline;
        if reproducible {
            assert!(restored_identical, "restored link differs from baseline");
        }
        let restored = run(&path, &[] as &[&str], &[]);
        ends(&restored, 0, None);
        assert!(restored.stdout.is_empty());
        println!(
            "runtime ABI {} refused by {} with status {}, restored exit 0, identical to baseline {restored_identical}",
            ABI_VERSION + 1,
            ABI_VERSION,
            RuntimeEnding::RefusedAdmission.status()
        );
    }
);

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
control!(
    a_linker_flag_change_moves_only_the_artifact_identity,
    |profile, root| {
        use object::Object;

        let sample = build(profile, root, "flags", PROJECT, MAIN);
        let link = |option| sample.relink(profile, root, &sample.object, option).1;
        let baseline = link(None);
        assert!(
            baseline == sample.exe,
            "uncontrolled difference from producer"
        );
        assert!(baseline == link(None), "uncontrolled difference on repeat");
        let inert = link(Some("-Wl,--fatal-warnings"));
        assert!(
            baseline == inert,
            "diagnostic flag changed executable bytes"
        );
        assert_eq!(digest(&baseline), digest(&inert));

        // Require the specific ELF note we asked the linker to emit.
        let effective = link(Some(
            "-Wl,--build-id=0x11223344556677889900aabbccddeeff10203040",
        ));
        let expected = [
            0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0, 0xaa, 0xbb, 0xcc,
            0xdd, 0xee, 0xff, 0x10, 0x20, 0x30, 0x40,
        ];
        let id = |bytes: &[u8]| {
            object::File::parse(bytes)
                .unwrap()
                .build_id()
                .unwrap()
                .map(<[u8]>::to_vec)
        };
        assert_ne!(id(&baseline).as_deref(), Some(expected.as_slice()));
        assert_eq!(id(&effective).as_deref(), Some(expected.as_slice()));
        assert_ne!(digest(&baseline), digest(&effective));
        println!(
            "ELF flags baseline {} inert {} effective {}",
            digest(&baseline),
            digest(&inert),
            digest(&effective)
        );
    }
);

control!(
    a_source_change_moves_the_semantic_identity_and_the_artifact_hash,
    |profile, root| {
        let triple = profile.target.triple();
        let zero = build(profile, root, "zero", PROJECT, MAIN);
        let changed = MAIN.replace("0u8", "7u8");
        let seven = build(profile, root, "seven", PROJECT, &changed);
        assert!(
            zero.object != seven.object,
            "source edit absent from object"
        );
        assert_ne!(zero.pair.semantic_identity, seven.pair.semantic_identity);
        assert_ne!(zero.pair.artifact_identity, seven.pair.artifact_identity);
        let original = manifest::read(&zero.file).unwrap();
        let edited = manifest::read(&seven.file).unwrap();
        for field in ["sources", "revision"] {
            assert_ne!(original.slice(field), edited.slice(field));
        }
        for (this, foreign, code) in [(&zero, &seven, 0), (&seven, &zero, 7)] {
            assert_eq!(
                manifest::verify(&foreign.file, &this.exe, "@app", triple),
                Err("executable")
            );
            let mut damaged = this.exe.clone();
            let index = damaged.len() / 2;
            damaged[index] ^= 1;
            assert_eq!(
                manifest::verify(&this.file, &damaged, "@app", triple),
                Err("executable")
            );

            let destination = root.join(format!("relocated-{code}"));
            fs::create_dir(&destination).unwrap();
            let program = destination.join(this.pair.executable.file_name().unwrap());
            fs::copy(&this.pair.executable, &program).unwrap();
            for sidecar in [false, true] {
                if sidecar {
                    fs::write(destination.join("program.build.vibon"), &foreign.file)
                        .unwrap();
                }
                let ran = run(&program, &[] as &[&str], &[]);
                ends(&ran, code, None);
                assert!(ran.stdout.is_empty());
                println!("relocated exit {code} foreign sidecar {sidecar}");
            }
        }

        let mut recipient = descriptor(&zero.object);
        let donor = MAIN.replace(
            "return (ExitCode",
            "let _ = (Equatable.equal 0u8 0u8) return (ExitCode",
        );
        let other = build(profile, root, "origins", PROJECT, &donor);
        let foreign = descriptor(&other.object);
        assert_ne!(recipient.origins, foreign.origins);
        let saved = std::mem::replace(&mut recipient.origins, foreign.origins);
        assert_eq!(
            recipient.admit().unwrap_err(),
            Refusal::Origins(Mismatch::new(
                "the digest of the origin table",
                digest(&saved),
                digest(&recipient.origins),
            ))
        );
        recipient.origins = saved;
        recipient.admit().unwrap();
        println!(
            "foreign origins refused and restored, both swaps and damaged files rejected"
        );

        let publish = || zero.slot.publish(&zero.pair, |_| Ok(())).unwrap();
        let first = publish();
        let second = publish();
        assert_ne!(first, second);
        for path in [first, second] {
            assert!(fs::read(&path).unwrap() == zero.exe);
            assert!(
                fs::read(path.with_file_name("program.build.vibon")).unwrap()
                    == zero.file
            );
        }
        println!("two distinct generations, identical executable and manifest");
    }
);

fn bindings(project: &str) -> String {
    let after = |start: &str, end: &str| {
        let (_, rest) = project.split_once(start).unwrap();
        rest.split_once(end).unwrap().0
    };
    let recipe = |start, end| {
        let text = after(start, end);
        digest(format!("vibraRecipeIdentityV2\0{text}").as_bytes())
    };
    let args = recipe("@args = ", " @notes = ");
    let notes = recipe("@notes = ", "]}] dependencies =");
    let policy = digest(after("policy = ", " after =").as_bytes());
    format!(
        r#"[{{leaf = @args recipe = "{args}"}} {{leaf = @notes recipe = "{notes}" policy = "{policy}"}}]"#
    )
}

control!(
    a_policy_change_is_visible_separately_from_both,
    |profile, root| {
        const SLICE: &str = include_str!(
            "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree/project.vibon"
        );
        const SOURCE: &str = include_str!(
            "../../../../conformance/cases/RUNTIME/V2-RUNTIME-slice-reads-twice/tree/src/app/main.vib"
        );
        let restricted = SLICE.replace(".txt", ".log");
        assert_eq!(SLICE.matches(".txt").count(), 1);
        let permitted = build(profile, root, "permitted", SLICE, SOURCE);
        let denied = build(profile, root, "denied", &restricted, SOURCE);
        let before = manifest::read(&permitted.file).unwrap();
        let after = manifest::read(&denied.file).unwrap();
        closure::policy(&permitted, &denied);
        for name in ["effects", "sources", "dependencies", "registry"] {
            assert!(before.slice(name).is_some());
            assert_eq!(before.slice(name), after.slice(name), "{name}");
        }
        for name in [
            "revision",
            "semanticIdentity",
            "grants",
            "evidence.bindings",
            "platform.descriptor.launchRecord",
        ] {
            assert_ne!(before.slice(name), after.slice(name), "{name}");
        }
        let directory = root.join("notes");
        fs::create_dir(&directory).unwrap();
        fs::write(directory.join("a.txt"), "hello").unwrap();
        for (sample, project, record, exit) in [
            (&permitted, SLICE, before, 0),
            (&denied, restricted.as_str(), after, 3),
        ] {
            let expected = bindings(project);
            println!("bindings {expected}");
            assert_eq!(record.slice("evidence.bindings"), Some(expected.as_str()));
            let status = run(&sample.pair.executable, &[&directory], &[]);
            assert!(status.stdout.is_empty());
            ends(&status, exit, None);
            println!("policy exit {exit}, empty streams");
        }
    }
);
