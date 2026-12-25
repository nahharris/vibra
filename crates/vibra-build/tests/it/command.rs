//! The link command is a value: a pure function of the toolchain and three
//! paths, equal to the command the feasibility record observed to link
//! (`docs/roadmap/v0.0.3/m1/feasibility.md`, "The link and run").

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use vibra_build::{
    ArchiveProfile, LinkCommand, SYSTEM_LIBRARIES, Toolchain, archive, link_command,
    link_environment, native_target, parse_installation_path, parse_kits_root,
};

fn toolchain() -> Toolchain {
    Toolchain {
        link: PathBuf::from("<LINK>"),
        library_dirs: vec![
            PathBuf::from("<MSVC-LIB-X64>"),
            PathBuf::from("<SDK-UCRT-X64>"),
            PathBuf::from("<SDK-UM-X64>"),
        ],
        msvc_version: "14.43.34808".to_owned(),
        sdk_version: "10.0.22621.0".to_owned(),
    }
}

fn strings(command: &LinkCommand) -> Vec<String> {
    command
        .args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn the_link_command_is_the_recorded_literal_list() {
    let command = link_command(
        &toolchain(),
        &PathBuf::from("<OBJECT>"),
        &PathBuf::from("<ARCHIVE>"),
        &PathBuf::from("<OUT>"),
    );
    assert_eq!(command.program, PathBuf::from("<LINK>"));
    assert_eq!(
        strings(&command),
        [
            "/NOLOGO",
            "/MACHINE:X64",
            "/SUBSYSTEM:CONSOLE",
            "/OUT:<OUT>",
            "<OBJECT>",
            "<ARCHIVE>",
            "/LIBPATH:<MSVC-LIB-X64>",
            "/LIBPATH:<SDK-UCRT-X64>",
            "/LIBPATH:<SDK-UM-X64>",
            "kernel32.lib",
            "ntdll.lib",
            "userenv.lib",
            "ws2_32.lib",
            "dbghelp.lib",
            "/defaultlib:msvcrt",
        ],
        "{command}"
    );
}

/// The link command names the libraries `rustc` reports for the archive, in
/// its order. The line is what
///
/// ```text
/// cargo rustc -p vibra-nexus-bridge --features harness -- --print native-static-libs
/// ```
///
/// prints on Windows in the dev profile.
#[test]
fn the_system_libraries_are_those_rustc_reports_for_the_archive() {
    const REPORTED: &str = "native-static-libs: kernel32.lib ntdll.lib userenv.lib ws2_32.lib dbghelp.lib /defaultlib:msvcrt";
    let reported = REPORTED.split_whitespace().skip(1).collect::<Vec<_>>();
    assert_eq!(SYSTEM_LIBRARIES.as_slice(), reported);
}

/// An archive is the file of its profile's own target directory, or the
/// command that builds it there.
#[test]
fn an_archive_is_a_path_or_the_command_that_builds_it() {
    for (profile, directory, command) in [
        (
            ArchiveProfile::System,
            "nexus-system",
            "cargo build --locked --offline -p vibra-nexus-bridge --target-dir target/nexus-system",
        ),
        (
            ArchiveProfile::Harness,
            "nexus-harness",
            "cargo build --locked --offline -p vibra-nexus-bridge --features harness --target-dir target/nexus-harness",
        ),
    ] {
        assert_eq!(profile.build_command(), command);
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
        let built = workspace.join("target").join(directory).join("debug");
        let name = if cfg!(windows) {
            "vibra_nexus_bridge.lib"
        } else {
            "libvibra_nexus_bridge.a"
        };
        match archive(profile) {
            Ok(path) => {
                assert!(path.is_file(), "{}", path.display());
                let found = path.canonicalize().unwrap();
                assert_eq!(found, built.join(name).canonicalize().unwrap());
            }
            Err(given) => {
                assert_eq!(given, command);
                assert!(!built.join(name).exists());
            }
        }
    }
}

/// The answer is the host's: one target on Windows x64, on Linux x86-64, and on
/// macOS arm64, and elsewhere the reason a row that links nothing prints.
#[test]
fn a_host_has_a_native_target_or_the_reason_it_has_none() {
    let expected = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        ("linux", "x86_64") => Ok("x86_64-unknown-linux-gnu"),
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        _ => Err("no native target on this platform"),
    };
    assert_eq!(native_target().map(|target| target.triple()), expected);
}

#[test]
fn the_command_is_a_pure_function_of_its_inputs() {
    let build = || {
        link_command(
            &toolchain(),
            &PathBuf::from("a.obj"),
            &PathBuf::from("b.lib"),
            &PathBuf::from("c.exe"),
        )
    };
    assert_eq!(build(), build());
}

#[test]
fn an_argument_with_spaces_or_non_ascii_stays_one_element() {
    let output = PathBuf::from("out dir/sa\u{ed}da \u{fc}n\u{ef}.exe");
    let command = link_command(
        &toolchain(),
        &PathBuf::from("w ork/a.obj"),
        &PathBuf::from("b.lib"),
        &output,
    );
    assert!(
        command
            .args
            .contains(&OsString::from(format!("/OUT:{}", output.display())))
    );
    assert!(command.args.contains(&OsString::from("w ork/a.obj")));
    // The text form quotes what has a space, to show the boundaries.
    let text = command.to_string();
    assert!(
        text.contains("\"/OUT:out dir/sa\u{ed}da \u{fc}n\u{ef}.exe\""),
        "{text}"
    );
    assert!(text.contains("\"w ork/a.obj\""), "{text}");
    assert!(text.starts_with("<LINK> /NOLOGO"), "{text}");
}

#[test]
fn the_linker_environment_is_the_temporary_directory_only() {
    let work = PathBuf::from("work dir");
    assert_eq!(
        link_environment(&work),
        [(OsString::from("TMP"), OsString::from("work dir"))]
    );
}

#[test]
fn vswhere_and_reg_output_are_read_as_documented() {
    assert_eq!(
        parse_installation_path(
            "\r\nC:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools\r\n"
        ),
        Some(PathBuf::from(
            "C:\\Program Files (x86)\\Microsoft Visual Studio\\2022\\BuildTools"
        ))
    );
    assert_eq!(parse_installation_path("  \r\n"), None);
    let query = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots\r\n    KitsRoot10    REG_SZ    C:\\Program Files (x86)\\Windows Kits\\10\\\r\n\r\n";
    assert_eq!(
        parse_kits_root(query),
        Some(PathBuf::from("C:\\Program Files (x86)\\Windows Kits\\10\\"))
    );
    assert_eq!(
        parse_kits_root("ERROR: The system was unable to find"),
        None
    );
}
