//! The ambient-read audit as a test (Milestone 4, Step 16a; ledger D31.1).
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Required implementation
//! suites": no crate that checks, lowers, or executes a program uses the ambient
//! filesystem, environment, clock, or random source. The few tooling crates that
//! read a project, a command line, or a corpus are named below, and the provider
//! crate `vibra-host` is where the ambient reads of a running program live, so
//! that every one of them passes through the host provider and a registry row. Inside `vibra-host` they live in one place,
//! the system drivers under `src/system/`: the broker, the host world, the
//! trace, and startup reach the process only through a driver.

// A test asserts by panicking, and indexes fixtures it just built.
use crate::support::{rust_sources, workspace_root};

pub(crate) mod scan;

use scan::{AMBIENT_PATTERNS, ambient_references, references};

use std::collections::BTreeSet;
use std::path::Path;

/// The crate that reads ambient state on behalf of a running program: the
/// system provider.
const PROVIDER_CRATES: &[&str] = &["vibra-host"];

/// The tooling crates that may read ambient state, each for the reason given.
/// They check, lower, or execute nothing by themselves: they hand explicit
/// inputs to the crates that do.
const TOOLING_EXCEPTIONS: &[(&str, &str)] = &[
    (
        "vibra-cli",
        "reads the command line, the working directory, and the standard streams of the `vibra` binary, in `main.rs`",
    ),
    (
        "vibra-workspace",
        "acquires a project's files: discovery and the source snapshot",
    ),
    (
        "vibra-conformance",
        "reads the conformance corpus, its rule index, and its fixtures, and its binary reads the command line",
    ),
    (
        "vibra-build",
        "finds and starts the linker. The installer checks the package and writes a new installation. Each target uses its own `system` module (`the_build_driver_reads_the_machine_in_one_module`)",
    ),
    (
        "vibra-fs-scope",
        "is the filesystem adapter itself: it opens entries relative to a held directory handle and does nothing else",
    ),
    (
        "vibra-nexus-bridge",
        "is the launcher: `main` in `entry.rs` hands the arguments and the standard streams of the process to its profile, and no other file names them (`atk_native_bridge_no_ambient`)",
    ),
];

/// The ambient APIs `vibra-host` names only under `src/system/`: those of
/// every other crate, and the clocks of `std::time` whatever their spelling.
const HOST_SYSTEM_PATTERNS: &[&str] = &["std::time"];

/// The directory of `vibra-host/src` where its system drivers live.
const HOST_SYSTEM_DIRECTORY: &str = "system/";

fn crate_names(root: &Path) -> BTreeSet<String> {
    std::fs::read_dir(root.join("crates"))
        .expect("the workspace has a crates directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().join("Cargo.toml").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

/// Every crate of the workspace except the provider crate and the named tooling
/// crates: the crates that check, lower, or execute a program, and the wire and
/// formatting crates beside them.
fn scanned_crates(root: &Path) -> BTreeSet<String> {
    let exempt = TOOLING_EXCEPTIONS
        .iter()
        .map(|(name, _)| *name)
        .chain(PROVIDER_CRATES.iter().copied())
        .collect::<BTreeSet<_>>();
    crate_names(root)
        .into_iter()
        .filter(|name| !exempt.contains(name.as_str()))
        .collect()
}

/// The ambient references of `vibra-host` outside its system drivers: each
/// file is given by its path below the crate's `src`, with `/` separators.
fn host_reads_outside_system(files: &[(String, String)]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, source) in files {
        if path.starts_with(HOST_SYSTEM_DIRECTORY) {
            continue;
        }
        let patterns = AMBIENT_PATTERNS.iter().chain(HOST_SYSTEM_PATTERNS);
        for (line, pattern) in references(source, patterns) {
            found.push(format!("src/{path}:{line} names `{pattern}`"));
        }
    }
    found
}

/// The sources of a crate, by their paths below its `src` directory.
fn crate_sources(root: &Path, name: &str) -> Vec<(String, String)> {
    let source_root = root.join("crates").join(name).join("src");
    let mut sources = Vec::new();
    rust_sources(&source_root, &mut sources);
    assert!(!sources.is_empty(), "{name} has no sources");
    sources
        .into_iter()
        .map(|path| {
            let relative = path
                .strip_prefix(&source_root)
                .expect("a source below src")
                .components()
                .map(|component| component.as_os_str().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join("/");
            let source = std::fs::read_to_string(&path).expect("readable source");
            (relative, source)
        })
        .collect()
}

fn scan(root: &Path, crate_name: &str) -> Vec<String> {
    let mut sources = Vec::new();
    rust_sources(
        &root.join("crates").join(crate_name).join("src"),
        &mut sources,
    );
    assert!(!sources.is_empty(), "{crate_name} has no sources");
    let mut found = Vec::new();
    for path in sources {
        let source = std::fs::read_to_string(&path).expect("readable source");
        for (line, pattern) in ambient_references(&source) {
            found.push(format!("{}:{line} names `{pattern}`", path.display()));
        }
    }
    found
}

#[test]
fn no_crate_that_checks_lowers_or_executes_a_program_reads_ambient_state() {
    let root = workspace_root();
    let scanned = scanned_crates(&root);
    assert!(
        scanned.len() >= 10,
        "the scan covers the language crates ({scanned:?})"
    );
    let found = scanned
        .iter()
        .flat_map(|crate_name| scan(&root, crate_name))
        .collect::<Vec<_>>();
    assert!(
        found.is_empty(),
        "ambient reads outside the host provider and the named tooling crates:\n{}",
        found.join("\n")
    );
}

#[test]
fn the_tooling_exceptions_and_the_provider_crate_exist_and_the_provider_does_read() {
    let root = workspace_root();
    let crates = crate_names(&root);
    for (name, reason) in TOOLING_EXCEPTIONS {
        assert!(
            crates.contains(*name),
            "the exception `{name}` names no crate"
        );
        assert!(!reason.is_empty());
    }
    for provider_crate in PROVIDER_CRATES {
        assert!(crates.contains(*provider_crate));
        // The audit is not vacuous: the provider is where the reads are.
        let provider = scan(&root, provider_crate);
        for api in [
            "std::env",
            "SystemTime",
            "Instant::now",
            "getrandom",
            "io::stdin(",
            "io::stdout(",
            "io::stderr(",
        ] {
            assert!(
                provider.iter().any(|line| line.contains(api)),
                "`{provider_crate}` no longer reads through `{api}`: {provider:?}"
            );
        }
    }
}

/// The host provider is exempt from the scan above as a crate, and held to a
/// narrower rule here: every ambient read of `vibra-host` is in its system
/// drivers, under `src/system/`.
#[test]
fn the_host_reads_ambient_state_only_in_its_system_drivers() {
    let outside =
        host_reads_outside_system(&crate_sources(&workspace_root(), "vibra-host"));
    assert!(
        outside.is_empty(),
        "`vibra-host` reads ambient state outside `src/system/`:\n{}",
        outside.join("\n")
    );
}

/// The rule above is not vacuous: the system drivers of `vibra-host` are
/// where its reads are. Each API the drivers of the streams, the
/// environment, the clocks, and random need is named under `src/system/`.
#[test]
fn the_host_system_drivers_read_the_process() {
    let sources = crate_sources(&workspace_root(), "vibra-host");
    let named = sources
        .iter()
        .filter(|(path, _)| path.starts_with(HOST_SYSTEM_DIRECTORY))
        .flat_map(|(_, source)| ambient_references(source))
        .map(|(_, pattern)| pattern)
        .collect::<BTreeSet<_>>();
    for api in [
        "std::env",
        "SystemTime",
        "Instant::now",
        "getrandom",
        "io::stdin(",
        "io::stdout(",
        "io::stderr(",
    ] {
        assert!(
            named.contains(api),
            "`vibra-host` no longer reads through `{api}` under `src/system/`: {named:?}"
        );
    }
}

#[test]
fn atk_ambient_read_outside_system() {
    let file = |path: &str, source: &str| (path.to_owned(), source.to_owned());
    let broker = [file("broker.rs", "let bytes = std::fs::read(path)?;\n")];
    assert_eq!(
        host_reads_outside_system(&broker),
        [
            "src/broker.rs:1 names `std::fs`",
            "src/broker.rs:1 names `fs::`"
        ]
    );
    let clock = [file("world.rs", "use std::time::Duration;\n")];
    assert_eq!(
        host_reads_outside_system(&clock),
        ["src/world.rs:1 names `std::time`"]
    );
    let system = [
        file("system/fs.rs", "let bytes = std::fs::read(path)?;\n"),
        file(
            "system/clock.rs",
            "let now = std::time::SystemTime::now();\n",
        ),
    ];
    assert!(host_reads_outside_system(&system).is_empty());
}

/// Each target has one module for ambient access. Compare complete
/// paths below `src` so a matching file name alone is insufficient.
const BUILD_MODULES: [&str; 2] = ["system.rs", "bin/vibra-install/system.rs"];

fn build_readers(files: &[(String, String)]) -> BTreeSet<&str> {
    files
        .iter()
        .filter(|(_, source)| !ambient_references(source).is_empty())
        .map(|(path, _)| path.as_str())
        .collect()
}

#[test]
fn the_build_driver_reads_the_machine_in_one_module() {
    let sources = crate_sources(&workspace_root(), "vibra-build");
    assert_eq!(build_readers(&sources), BTreeSet::from(BUILD_MODULES));
}

#[test]
fn an_unrelated_system_module_is_not_an_installer() {
    let files = [
        ("system.rs".to_owned(), "use std::env;".to_owned()),
        ("other/system.rs".to_owned(), "use std::fs;".to_owned()),
        (
            "bin/vibra-install/main.rs".to_owned(),
            "use std::env;".to_owned(),
        ),
        (
            "bin/vibra-install/system.rs".to_owned(),
            "use std::fs;".to_owned(),
        ),
    ];
    let allowed = BTreeSet::from(BUILD_MODULES);
    let readers = build_readers(&files);
    let outside = readers.difference(&allowed).copied().collect::<Vec<_>>();
    assert_eq!(outside, ["bin/vibra-install/main.rs", "other/system.rs"]);
}

#[test]
fn the_emitter_the_checker_and_the_interpreter_are_scanned() {
    let scanned_crates = scanned_crates(&workspace_root());
    for scanned in [
        "vibra-syntax",
        "vibra-fmt",
        "vibra-resolve",
        "vibra-types",
        "vibra-ir",
        "vibra-interp",
        "vibra-native",
        "vibra-schema",
        "vibra-exec",
        "vibra-lower",
        "vibra-nexus",
        "vibra-nexus-eval",
        "vibra-codegen",
    ] {
        assert!(
            scanned_crates.contains(scanned),
            "`{scanned}` must be scanned"
        );
    }
    for exempt in TOOLING_EXCEPTIONS
        .iter()
        .map(|(name, _)| *name)
        .chain(PROVIDER_CRATES.iter().copied())
    {
        assert!(!scanned_crates.contains(exempt), "`{exempt}` is exempt");
    }
}

#[test]
fn an_ambient_read_is_reported_and_comments_and_test_modules_are_not() {
    assert_eq!(
        ambient_references("let text = std::fs::read_to_string(path);"),
        [(1, "std::fs"), (1, "fs::")]
    );
    assert_eq!(
        ambient_references("let now = std::time::SystemTime::now();"),
        [(1, "SystemTime")]
    );
    assert!(
        ambient_references("// std::env::var is read by the provider\n").is_empty()
    );
    assert!(
        ambient_references("fn f() {}\n#[cfg(test)]\nmod tests { use std::fs; }\n")
            .is_empty()
    );
    assert!(
        ambient_references("let x = 1; // std::fs in a trailing comment").is_empty()
    );
}

/// F3 of the review of grants: only a `#[cfg(test)]` module is skipped. A
/// read after a `#[cfg(test)]` field, function, or other item is found, and
/// so is a read after a `#[cfg(test)]` module that is not the last item.
#[test]
fn atk_read_after_a_test_only_item() {
    let field = "struct Slot {\n    #[cfg(test)]\n    delivered: u8,\n}\n\
                 fn read() { let _ = std::fs::read(\"x\"); }\n";
    assert_eq!(ambient_references(field), [(5, "std::fs"), (5, "fs::")]);
    let item =
        "#[cfg(test)]\nfn hook() {}\n\nfn now() { let _ = std::env::var(\"X\"); }\n";
    assert_eq!(ambient_references(item), [(4, "std::env"), (4, "env::var")]);
    let module = "#[cfg(test)]\nmod tests {\n    fn f() { std::env::args(); }\n}\n\n\
                  fn after() { let _ = std::env::var(\"X\"); }\n";
    assert_eq!(
        ambient_references(module),
        [(6, "std::env"), (6, "env::var")]
    );
    let inline =
        "#[cfg(test)] mod tests { use std::fs; }\nfn after() { getrandom(); }\n";
    assert_eq!(ambient_references(inline), [(2, "getrandom")]);
    let out_of_line = "#[cfg(test)]\nmod tests;\nfn after() { getrandom(); }\n";
    assert_eq!(ambient_references(out_of_line), [(3, "getrandom")]);
    let files = [(
        "broker.rs".to_owned(),
        "struct Slot {\n    #[cfg(test)]\n    seen: u8,\n}\nuse std::time::Duration;\n"
            .to_owned(),
    )];
    assert_eq!(
        host_reads_outside_system(&files),
        ["src/broker.rs:5 names `std::time`"]
    );
}

/// Only the differential harness launches a compiled case. Public builds
/// may invoke the installed CLI, never the selected executable.
#[test]
fn the_runner_starts_only_the_installed_cli_and_differential_cases() {
    let root = workspace_root()
        .join("crates")
        .join("vibra-conformance")
        .join("src");
    let mut users = Vec::new();
    let mut sources = Vec::new();
    rust_sources(&root, &mut sources);
    assert!(!sources.is_empty(), "vibra-conformance has no sources");
    for path in sources {
        let source = std::fs::read_to_string(&path).expect("readable source");
        if path == root.join("workspace_build.rs") {
            assert!(source.contains("Command::new(&installed.cli)"));
            assert!(source.contains("process::run(&mut command,"));
        }
        for _ in source.matches("Command::new") {
            users.push(path.clone());
        }
    }
    // The separate baseline binary probes the machine and tool versions.
    // Each caller constructs exactly one command.
    users.sort();
    assert_eq!(
        users,
        [
            root.join("bin/baseline.rs"),
            root.join("differential.rs"),
            root.join("workspace_build.rs"),
        ]
    );
}
