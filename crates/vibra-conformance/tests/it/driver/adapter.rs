//! The chapter 07 fixture owns its inputs. Only the adapter can change them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use object::{Object as _, ObjectSection, ObjectSymbol};
use vibra_build::{
    ArchiveProfile, BuildError, BuildOptions, CcProfile, Driver, LinkSources,
    LinkTools, OBJECT_FILE, Profile, Versions, archive, build_object, build_target,
    run_link,
};
use vibra_conformance::process;
use vibra_diagnostics::{ByteSpan, DiagnosticCode, Level};
use vibra_host::exit::RuntimeEnding;
use vibra_nexus::ABI_VERSION;
use vibra_workspace::{embedded_toolchain_record, run::PreparedTarget};

use super::{Fault, read_case};
use crate::support::{scratch_directory, workspace_root};
use crate::targets::{project, target};

struct Fixture {
    root: PathBuf,
    sources: LinkSources,
    pins: Versions,
    binary: PreparedTarget,
    archive: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

impl Fixture {
    fn new() -> Self {
        let sources = LinkSources::from_machine().expect("NOT RUN: no host profile");
        let pins = LinkTools::discover(&sources)
            .expect("NOT RUN: host tools required")
            .versions()
            .expect("NOT RUN: SDK version required");
        let binary = target(
            &project("", "[=]"),
            "use @std.process.ExitCode enduse
        proc main returns code: ExitCode do return ExitCode(0u8) endproc",
        );
        let source =
            archive(ArchiveProfile::Harness).expect("NOT RUN: build harness first");
        let root = scratch_directory("driver");
        let archive = root.join(sources.profile.archive_file);
        fs::copy(source, &archive).unwrap();
        Self {
            root,
            sources,
            pins,
            binary,
            archive,
        }
    }

    fn triple(&self, faults: &[Fault]) -> &'static str {
        if faults.contains(&Fault::UnsupportedTarget) {
            "riscv64-unknown-none"
        } else {
            self.sources.profile.target.triple()
        }
    }

    fn attempt(
        &self,
        faults: &[Fault],
        wrong_profile: bool,
    ) -> Result<PathBuf, BuildError> {
        let mut sources = self.sources.clone();
        if faults.contains(&Fault::MissingLinker) {
            sources.msvc.visual_studio = None;
            sources.cc.drivers.clear();
        }
        if faults.contains(&Fault::MissingSdk) {
            remove_sdk(&mut sources);
        }
        let mut pins = self.pins.clone();
        if faults.contains(&Fault::VersionMismatch) {
            pins.sdk.push_str("-other");
        }
        let triple = self.triple(faults);
        let mut toolchain = LinkTools::select(triple, &sources, Some(&pins))?;
        if faults.contains(&Fault::SpawnFailure) {
            let gone = self.root.join("gone.exe");
            match &mut toolchain {
                LinkTools::Msvc(t) => t.link = gone,
                LinkTools::Cc(t) => t.driver = gone,
            }
        }
        let options = BuildOptions {
            triple: triple.to_owned(),
            toolchain,
            archive: self.archive.clone(),
            profile: if wrong_profile {
                ArchiveProfile::System
            } else {
                ArchiveProfile::Harness
            },
            work_dir: self.root.join("work"),
            output: self.root.join("app.exe"),
        };
        if faults.contains(&Fault::IncompatibleArtifact) {
            return old_descriptor(&self.binary, &options);
        }
        Ok(build_target(&self.binary, &options)?.executable)
    }

    fn refuse(&self, faults: &[Fault], wrong_profile: bool, expected: DiagnosticCode) {
        let error = self.attempt(faults, wrong_profile).expect_err("a refusal");
        let triple = self.triple(faults);
        let diagnostic = error.diagnostic(&self.binary.plan().target, triple);
        assert_eq!(diagnostic.code(), expected, "{faults:?}: {error}");
        assert_eq!(diagnostic.level(), Level::Error);
        assert_eq!(diagnostic.source_id(), None);
        assert_eq!(diagnostic.primary_span(), ByteSpan::empty_at(0));
        let record = embedded_toolchain_record().unwrap();
        let identity = std::str::from_utf8(record.bytes()).unwrap();
        for part in ["`@app`", &format!("`{triple}`"), identity] {
            assert!(
                diagnostic.message().contains(part),
                "{part}: {diagnostic:?}"
            );
        }
        match error {
            BuildError::LinkFailed { status: None, .. } => {
                assert!(faults.contains(&Fault::SpawnFailure));
            }
            BuildError::LinkFailed {
                status: Some(status),
                ..
            } => {
                assert!(!faults.contains(&Fault::SpawnFailure));
                assert!(faults.contains(&Fault::LinkFailure));
                assert_ne!(status, 0);
            }
            BuildError::Io { path, .. } => assert_eq!(path, self.archive),
            _ => {}
        }
    }

    fn repair(&self) {
        let path = self.attempt(&[], false).expect("repair must link");
        assert!(path.is_file());
        let ran = launch(&path);
        assert!(ran.status.success(), "{ran:?}");
        assert!(!ran.stdout.bytes.is_empty());
    }
}

// Keep the real Linux driver. Ask it for a startup file that does not exist
// instead of changing the host's installed libc.
fn remove_sdk(sources: &mut LinkSources) {
    match sources.profile.driver {
        Driver::Msvc => {
            sources.msvc.kits_root = None;
            sources.msvc.program_files_x86 = None;
        }
        Driver::Cc(settings) if settings.sysroot.is_some() => sources.cc.sysroot = None,
        Driver::Cc(settings) => {
            static INPUTS: OnceLock<CcProfile> = OnceLock::new();
            static PROFILE: OnceLock<Profile> = OnceLock::new();
            let cc = INPUTS.get_or_init(|| CcProfile {
                inputs: &["vibra-absent-Scrt1.o"],
                ..*settings
            });
            sources.profile = PROFILE.get_or_init(|| {
                let mut profile = *sources.profile;
                profile.driver = Driver::Cc(cc);
                profile
            });
        }
    }
}

fn launch(path: &Path) -> process::Ended {
    let mut command = Command::new(path);
    command
        .env_clear()
        .arg("unbounded")
        .current_dir(path.parent().unwrap());
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    let ran = process::run(
        &mut command,
        b"{format = @hostWorld.v2 directories = [] files = [=] args = []}",
        process::Limits::default(),
    )
    .unwrap();
    assert!(ran.stdout.is_whole() && ran.stderr.is_whole());
    ran
}

// The first field of vibra_program is the little-endian ABI word. Locate
// the definition by symbol in COFF, ELF or Mach-O, never by byte search.
fn old_descriptor(
    binary: &PreparedTarget,
    options: &BuildOptions,
) -> Result<PathBuf, BuildError> {
    let mut bytes = build_object(binary, &options.triple)?.into_bytes();
    let file = object::File::parse(bytes.as_slice()).unwrap();
    let symbol = file
        .symbols()
        .find(|s| {
            s.is_definition()
                && matches!(s.name(), Ok("vibra_program" | "_vibra_program"))
        })
        .unwrap();
    let section = file
        .section_by_index(symbol.section_index().unwrap())
        .unwrap();
    let offset =
        section.file_range().unwrap().0 + (symbol.address() - section.address());
    let at = usize::try_from(offset).unwrap();
    assert_eq!(bytes[at..at + 4], ABI_VERSION.to_le_bytes());
    bytes[at..at + 4].copy_from_slice(&(ABI_VERSION - 1).to_le_bytes());
    fs::create_dir_all(&options.work_dir).unwrap();
    let path = options.work_dir.join(OBJECT_FILE);
    fs::write(&path, bytes).unwrap();
    let tools = &options.toolchain;
    let command = tools.command(&path, &options.archive, &options.output);
    run_link(&command, &tools.environment(&options.work_dir))?;
    let ran = launch(&options.output);
    assert_eq!(
        ran.status.code(),
        Some(RuntimeEnding::RefusedAdmission.status())
    );
    assert!(ran.stdout.bytes.is_empty());
    let stderr = std::str::from_utf8(&ran.stderr.bytes).unwrap();
    let mut lines = stderr.lines();
    let (code, detail) = lines.next().unwrap().split_once(' ').unwrap();
    assert_eq!(lines.next(), None);
    assert_eq!(code, DiagnosticCode::ToolIncompatibleArtifact.as_atom());
    assert!(detail.starts_with("runtime ABI:"), "{detail}");
    Err(BuildError::Admission(detail.to_owned()))
}

#[cfg(windows)]
fn unreadable(path: &Path, check: impl FnOnce()) {
    use std::os::windows::fs::OpenOptionsExt;
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(path)
        .unwrap();
    assert!(
        fs::File::open(path).is_err(),
        "NOT RUN: exclusive handle did not block reads"
    );
    check();
    drop(held);
}

#[cfg(unix)]
fn unreadable(path: &Path, check: impl FnOnce()) {
    use std::os::unix::fs::PermissionsExt;
    let before = fs::metadata(path).unwrap().permissions();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    let blocked = fs::File::open(path).is_err();
    if blocked {
        check();
    }
    fs::set_permissions(path, before).unwrap();
    assert!(blocked, "NOT RUN: this account can read mode 000 files");
}

fn broken_archive(fixture: &Fixture, check: impl FnOnce()) {
    let saved = fixture.root.join("saved");
    fs::rename(&fixture.archive, &saved).unwrap();
    fs::write(&fixture.archive, b"invalid link input").unwrap();
    check();
    fs::remove_file(&fixture.archive).unwrap();
    fs::rename(saved, &fixture.archive).unwrap();
}

#[test]
fn controlled_refusals_and_repairs() {
    let directory = workspace_root().join("conformance/driver");
    let mut cases = Vec::new();
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        let text = fs::read_to_string(path.join("case.toml")).unwrap();
        cases.push(read_case(name, &text).unwrap());
    }
    assert_eq!(cases.len(), 8);
    for (fault, code) in cases {
        let fixture = Fixture::new();
        let check = || fixture.refuse(&[fault], false, code);
        match fault {
            Fault::FileIo => unreadable(&fixture.archive, check),
            Fault::LinkFailure => broken_archive(&fixture, check),
            _ => check(),
        }
        fixture.repair();
        eprintln!("{fault:?}: refusal and repaired link verified");
    }
}

// One real library in a private SDK. Discovery must not treat a failed
// open as absence, or silently select a different version.
#[test]
fn unreadable_sdk_library_stops_discovery() {
    let f = Fixture::new();
    let mut sources = LinkSources::none().unwrap();
    sources.profile = Profile::of(vibra_build::Target::WINDOWS_X64.triple()).unwrap();
    sources.msvc.visual_studio = Some(f.root.clone());
    sources.msvc.kits_root = Some(f.root.clone());
    for file in [
        "VC/Tools/MSVC/14/bin/Hostx64/x64/link.exe",
        "VC/Tools/MSVC/14/lib/x64/msvcrt.lib",
        "Lib/10/ucrt/x64/ucrt.lib",
        "Lib/10/um/x64/kernel32.lib",
    ] {
        crate::support::write(&f.root, file, "fixture");
    }
    let path = f.root.join("Lib/10/um/x64/kernel32.lib");
    unreadable(&path, || {
        let error = LinkTools::discover(&sources).unwrap_err();
        assert!(
            matches!(&error,BuildError::DiscoveryIo{path:failed,..} if failed==&path)
        );
        assert_eq!(
            error
                .diagnostic("@app", sources.profile.target.triple())
                .code(),
            DiagnosticCode::ToolBuildFileFailed
        );
    });
    LinkTools::discover(&sources).unwrap();
}

#[test]
fn adjacent_stages_stop_at_the_first_fault() {
    use DiagnosticCode as Code;
    use Fault::{
        FileIo, IncompatibleArtifact, LinkFailure, MissingLinker, MissingSdk,
        SpawnFailure, UnsupportedTarget, VersionMismatch,
    };
    let mut f = Fixture::new();
    f.refuse(
        &[UnsupportedTarget, MissingLinker],
        false,
        Code::ToolUnsupportedTarget,
    );
    f.refuse(
        &[MissingLinker, MissingSdk],
        false,
        Code::ToolMissingLinkTool,
    );
    f.refuse(&[MissingSdk, VersionMismatch], false, Code::ToolMissingSdk);
    for (name, second) in [
        ("linker", None),
        ("compiler", Some("linker")),
        ("SDK", Some("compiler")),
    ] {
        let mut pins = f.pins.clone();
        match second {
            Some("linker") => pins.linker.push_str("-other"),
            Some("compiler") => pins.compiler.push_str("-other"),
            _ => {}
        }
        let pin = match name {
            "linker" => &mut pins.linker,
            "compiler" => &mut pins.compiler,
            _ => &mut pins.sdk,
        };
        pin.push_str("-other");
        let error =
            LinkTools::select(f.triple(&[]), &f.sources, Some(&pins)).unwrap_err();
        assert!(
            matches!(error, BuildError::Version { component, .. } if component == name)
        );
    }
    unreadable(&f.archive, || {
        f.refuse(
            &[VersionMismatch, FileIo],
            false,
            Code::ToolIncompatibleToolchain,
        );
        f.refuse(&[FileIo], true, Code::ToolBuildFileFailed);
    });
    let installed = f.pins.linker.clone();
    f.pins.linker.push_str("-other");
    unreadable(&f.archive, || {
        f.refuse(&[FileIo], false, Code::ToolIncompatibleToolchain)
    });
    f.pins.linker = installed;
    f.refuse(&[SpawnFailure], true, Code::ToolIncompatibleArtifact);
    broken_archive(&f, || {
        f.refuse(&[SpawnFailure, LinkFailure], false, Code::ToolLinkFailed);
        f.refuse(
            &[LinkFailure, IncompatibleArtifact],
            false,
            Code::ToolLinkFailed,
        );
    });
    f.repair();
}
