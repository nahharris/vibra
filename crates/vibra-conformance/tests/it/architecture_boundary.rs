//! Enforces the roadmap's architecture boundary as a test rather than a
//! convention.
//!
//! `docs/roadmap/README.md` states that crate boundaries may evolve but that
//! dependency arrows may not point from language semantics into CLI, MCP,
//! filesystem UI, or a backend. This test reads every workspace manifest and
//! fails when the real dependency graph disagrees with the declared
//! architecture, so adding a forbidden arrow cannot pass CI unaccompanied by
//! a deliberate change to the table below.

// A test asserts by panicking, and indexes fixtures it just built.
use crate::ambient_reads::scan::outside_test_modules;
use crate::support::{rust_sources, workspace_root};

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The intra-workspace dependencies of each crate.
///
/// A crate depends on exactly the crates listed for it, and every directory
/// under `crates/` has exactly one row. A step that adds a crate or a
/// dependency edits this one table, and changing a row is a deliberate
/// architecture change recorded in the active milestone's step plan.
const ARCHITECTURE: &[(&str, &[&str])] = &[
    // The leaf of the new pipeline. Diagnostics are a language surface and
    // know nothing else.
    ("vibra-diagnostics", &[]),
    // The new reader: the lexer, the lossless tree, and the data grammar.
    ("vibra-syntax", &["vibra-diagnostics"]),
    // The new formatter: the layout rules over the reader's tree.
    ("vibra-fmt", &["vibra-diagnostics", "vibra-syntax"]),
    // The new harness. It drives the interpreter, the stepper, and the build
    // pipeline against the corpus.
    (
        "vibra-conformance",
        &[
            "vibra-build",
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-fmt",
            "vibra-host",
            "vibra-interp",
            "vibra-ir",
            "vibra-lower",
            "vibra-nexus",
            "vibra-nexus-eval",
            "vibra-resolve",
            "vibra-schema",
            "vibra-syntax",
            "vibra-types",
            "vibra-workspace",
        ],
    ),
    // The version 2 wire contracts. They render the diagnostic model; no
    // language phase depends on them.
    ("vibra-schema", &["vibra-diagnostics"]),
    // The command line: the grammar, the support inventory, the envelope,
    // and the commands, each an adapter over the workspace engine. Only its
    // tests name the file-scope adapter, to read its capability
    // (`vibra_fs_scope::supported`).
    (
        "vibra-cli",
        &[
            "vibra-build",
            "vibra-diagnostics",
            "vibra-fs-scope",
            "vibra-schema",
            "vibra-workspace",
        ],
    ),
    // Checked IR names its traps by diagnostic code and knows no syntax.
    ("vibra-ir", &["vibra-diagnostics"]),
    // The workspace reads a project's files and hands later phases a
    // snapshot with the embedded standard library, and its test runner runs
    // the checked tests in the reference interpreter. It is the only crate
    // that holds an interpreter and the host broker at once (M2 architecture,
    // section 1); no language crate depends on it. Its coordination of the
    // packages a command reads or writes takes its locks through the
    // file-scope adapter.
    (
        "vibra-workspace",
        &[
            "vibra-diagnostics",
            "vibra-fmt",
            "vibra-fs-scope",
            "vibra-host",
            "vibra-interp",
            "vibra-ir",
            "vibra-resolve",
            "vibra-syntax",
            "vibra-types",
        ],
    ),
    // Resolution reads the reader's views of the modules a caller hands it.
    ("vibra-resolve", &["vibra-diagnostics", "vibra-syntax"]),
    // The reference interpreter runs checked IR and knows no front end.
    ("vibra-interp", &["vibra-diagnostics", "vibra-ir"]),
    // The toolchain-owned native code: it reads the closed table of native
    // rows and the arena layout of `vibra-ir` and reaches no code generator.
    ("vibra-native", &["vibra-ir"]),
    // The host provider over the major-2 host rows: the broker, the system
    // driver, the in-memory world, startup, the launch sequence, and the audit
    // trace. It reads the registry of `vibra-ir` and the data grammar of
    // `vibra-syntax` for the documents it owns, and its filesystem driver
    // opens files through the file-scope adapter. Neither the interpreter nor
    // the checker reaches a host
    // (`the_interpreter_and_the_checker_do_not_reach_the_host`).
    (
        "vibra-host",
        &[
            "vibra-diagnostics",
            "vibra-fs-scope",
            "vibra-ir",
            "vibra-syntax",
        ],
    ),
    // The checker: the embedded standard library and its loader, the type
    // checker, and its lowering to checked IR. It reads the reader's tree,
    // resolves through `vibra-resolve`, and runs an accepted source in the
    // reference interpreter for `interpret`; only its tests use the
    // formatter, to hold the modules and the manifest canonical.
    (
        "vibra-types",
        &[
            "vibra-diagnostics",
            "vibra-fmt",
            "vibra-interp",
            "vibra-ir",
            "vibra-resolve",
            "vibra-syntax",
        ],
    ),
    // The actor kernel is generic over an executor and knows no language, no
    // value layout, and no backend: it needs no other crate (N19).
    ("vibra-actors", &[]),
    // The execution IR sits downstream of checked IR and knows no runtime, no
    // value layout, and no target (docs/roadmap/nexus/decisions.md, N4). Its
    // tests build source origins, which need a span.
    ("vibra-exec", &["vibra-diagnostics", "vibra-ir"]),
    // The lowering is the one crate that knows both the checked IR and the
    // execution IR (docs/roadmap/nexus/design.md, section 1). Its normal
    // dependencies reach no runtime and no checker; its tests check a source
    // through `vibra-workspace`, step the lowered program on `vibra-nexus` and
    // `vibra-nexus-eval`, run host tests on `vibra-host`, and build hand-made
    // IR fixtures from `vibra-ir/tests/it/fixtures.rs`, whose origins take a
    // `vibra-diagnostics` span.
    (
        "vibra-lower",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-host",
            "vibra-ir",
            "vibra-nexus",
            "vibra-nexus-eval",
            "vibra-workspace",
        ],
    ),
    // Nexus owns execution state: the store, laid out by the arena of
    // `vibra-ir` and read and written through `vibra-native`, and the context,
    // which holds the host context its caller gives it. It depends on no host
    // crate, on no execution IR, and on no code generator: whatever executes
    // a program's blocks drives it through its transfers (N5).
    ("vibra-nexus", &["vibra-ir", "vibra-native"]),
    // The reference stepper joins the two: verified execution IR, run on
    // Nexus with no generated code (N6). It names `vibra-ir` for what the
    // execution IR and Nexus share: the traps, the integer types, and the
    // arena kinds. It is a test instrument, and its tests build spans and
    // drive host transfers against `vibra-host`.
    (
        "vibra-nexus-eval",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-host",
            "vibra-ir",
            "vibra-nexus",
        ],
    ),
    // The bridge joins generated code to Nexus: the C ABI, the launcher, and the
    // static archive, and one of the two crates with `unsafe` (N10). Its normal
    // dependencies are `vibra-host`, `vibra-ir`, and `vibra-nexus`
    // (`the_bridge_carries_no_compiler_ir`): the archive linked into user
    // programs carries the runtime, the vocabulary of `vibra-ir`, and the host
    // broker and drivers, and no compiler crate. Its tests drive hand-written
    // step functions against the reference stepper, which needs the execution
    // IR and the stepper, with spans for the programs the stepper runs and the
    // registry's codes of `vibra-diagnostics` for the lines the launcher writes.
    (
        "vibra-nexus-bridge",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-host",
            "vibra-ir",
            "vibra-nexus",
            "vibra-nexus-eval",
        ],
    ),
    // The code generator: verified execution IR in, a native object out. It
    // is written against the bridge's contract (the ABI constants, the
    // descriptor types, the routine table, and the number of a trap) and is
    // the only crate that names Cranelift (N12). It names `vibra-ir` for the
    // traps and integer types of the execution IR. Its tests build spans for
    // the origin table and read the stepper's list of kinds.
    (
        "vibra-codegen",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-ir",
            "vibra-nexus-bridge",
            "vibra-nexus-eval",
        ],
    ),
    // The build driver: toolchain discovery and the link driver (X3-07). It
    // takes a prepared target from `vibra-workspace`, encodes its launch record
    // through `vibra-host`, lowers, verifies, generates, and links. It is not
    // a semantic crate: it reads the environment, starts the linker, and
    // writes files, in one module (`system`). No command depends on it yet.
    // Only its tests name the bridge, to admit the descriptor of an object.
    (
        "vibra-build",
        &[
            "vibra-codegen",
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-fmt",
            "vibra-fs-scope",
            "vibra-host",
            "vibra-ir",
            "vibra-lower",
            "vibra-nexus-bridge",
            "vibra-syntax",
            "vibra-workspace",
        ],
    ),
    // The file-scope adapter, on Windows, Linux, and macOS. It knows no
    // language: it opens files below a held directory handle. Its users
    // are the host, workspace, build publisher and the tests of
    // `vibra-cli`, which read its capability.
    ("vibra-fs-scope", &[]),
];

/// Every dependency section a manifest may use to create an arrow.
const DEPENDENCY_SECTIONS: &[&str] =
    &["dependencies", "dev-dependencies", "build-dependencies"];

fn read_manifest(path: &Path) -> toml::Table {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", path.display()));
    text.parse::<toml::Table>()
        .unwrap_or_else(|error| panic!("cannot parse {}: {error}", path.display()))
}

/// Reads every manifest under `crates/`, paired with its Vibra dependencies.
fn crate_manifests(root: &Path) -> Vec<(PathBuf, toml::Table)> {
    let entries = std::fs::read_dir(root.join("crates"))
        .expect("the workspace has a crates directory");

    let mut manifests = Vec::new();
    for entry in entries {
        let manifest_path = entry
            .expect("readable directory entry")
            .path()
            .join("Cargo.toml");
        if manifest_path.is_file() {
            let manifest = read_manifest(&manifest_path);
            manifests.push((manifest_path, manifest));
        }
    }

    assert!(!manifests.is_empty(), "the workspace defines no crates");
    manifests
}

/// Every `(resolved_package_name, dependency_value)` entry in `sections` of
/// `manifest`, including target-specific `[target.<cfg>.<section>]` tables.
///
/// When a dependency entry declares `package = "..."`, its resolved name is
/// that package name rather than the Cargo alias key.
fn section_dependency_entries<'a>(
    manifest: &'a toml::Table,
    sections: &[&str],
) -> Vec<(String, &'a toml::Value)> {
    let mut entries = Vec::new();
    let mut collect_table = |table: &'a toml::Table| {
        for (key, value) in table {
            let package = value
                .as_table()
                .and_then(|entry| entry.get("package"))
                .and_then(toml::Value::as_str)
                .unwrap_or(key.as_str());
            entries.push((package.to_owned(), value));
        }
    };
    for section in sections {
        if let Some(table) = manifest.get(*section).and_then(toml::Value::as_table) {
            collect_table(table);
        }
    }
    if let Some(targets) = manifest.get("target").and_then(toml::Value::as_table) {
        for target_table in targets.values().filter_map(toml::Value::as_table) {
            for section in sections {
                if let Some(table) =
                    target_table.get(*section).and_then(toml::Value::as_table)
                {
                    collect_table(table);
                }
            }
        }
    }
    entries
}

/// Resolved package names declared in `sections` of `manifest`, including
/// target-specific `[target.<cfg>.<section>]` tables and renamed packages.
fn section_dependencies(manifest: &toml::Table, sections: &[&str]) -> BTreeSet<String> {
    section_dependency_entries(manifest, sections)
        .into_iter()
        .map(|(package, _)| package)
        .collect()
}

/// The Vibra crates named in any dependency section of `manifest`, including
/// target-specific sections and renamed packages.
fn vibra_dependencies(manifest: &toml::Table) -> BTreeSet<String> {
    section_dependencies(manifest, DEPENDENCY_SECTIONS)
        .into_iter()
        .filter(|dependency| dependency.starts_with("vibra-"))
        .collect()
}

fn workspace_graph(root: &Path) -> BTreeMap<String, BTreeSet<String>> {
    crate_manifests(root)
        .into_iter()
        .map(|(path, manifest)| {
            let name = manifest
                .get("package")
                .and_then(|package| package.get("name"))
                .and_then(toml::Value::as_str)
                .unwrap_or_else(|| panic!("{} has no package name", path.display()))
                .to_owned();
            let edges = vibra_dependencies(&manifest);
            (name, edges)
        })
        .collect()
}

fn declared_architecture() -> BTreeMap<String, BTreeSet<String>> {
    ARCHITECTURE
        .iter()
        .map(|(crate_name, allowed)| {
            (
                (*crate_name).to_owned(),
                allowed.iter().map(|name| (*name).to_owned()).collect(),
            )
        })
        .collect()
}

/// Describes every way `graph` disagrees with `allowed`.
///
/// Kept pure so the checker itself is testable against synthetic graphs
/// rather than only against a workspace that is expected to pass.
fn violations(
    graph: &BTreeMap<String, BTreeSet<String>>,
    allowed: &BTreeMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut found = Vec::new();

    for (crate_name, edges) in graph {
        let Some(permitted) = allowed.get(crate_name) else {
            found.push(format!(
                "crate `{crate_name}` exists but the architecture table does not \
                 describe it"
            ));
            continue;
        };
        for edge in edges.difference(permitted) {
            // A crate's tests may name the crate itself to turn on one of its
            // own features; that is not an edge between crates.
            if edge == crate_name {
                continue;
            }
            found.push(format!(
                "crate `{crate_name}` depends on `{edge}`, which the architecture \
                 boundary does not permit"
            ));
        }
        for edge in permitted.difference(edges) {
            found.push(format!(
                "the architecture table lists `{edge}` for crate `{crate_name}`, \
                 whose manifest does not depend on it"
            ));
        }
    }

    for crate_name in allowed.keys() {
        if !graph.contains_key(crate_name) {
            found.push(format!(
                "the architecture table describes `{crate_name}`, which no manifest \
                 defines"
            ));
        }
    }

    found
}

#[test]
fn workspace_matches_the_declared_architecture() {
    let found = violations(
        &workspace_graph(&workspace_root()),
        &declared_architecture(),
    );
    assert!(
        found.is_empty(),
        "architecture boundary violated:\n{}",
        found.join("\n")
    );
}

/// The edges of the native crates that only their tests have. The table above
/// permits an edge in any section; this one says which must not be more than a
/// test's. An edge that is missing here must be a normal one.
const TEST_ONLY_EDGES: &[(&str, &[&str])] = &[
    ("vibra-build", &["vibra-nexus-bridge"]),
    ("vibra-codegen", &["vibra-diagnostics", "vibra-nexus-eval"]),
    ("vibra-exec", &["vibra-diagnostics"]),
    (
        "vibra-lower",
        &[
            "vibra-diagnostics",
            "vibra-host",
            "vibra-nexus",
            "vibra-nexus-eval",
            "vibra-workspace",
        ],
    ),
    ("vibra-nexus", &[]),
    (
        "vibra-nexus-bridge",
        &["vibra-diagnostics", "vibra-exec", "vibra-nexus-eval"],
    ),
    ("vibra-nexus-eval", &["vibra-diagnostics", "vibra-host"]),
];

/// The Vibra crates that only the tests of `manifest` name, besides `name`
/// itself.
fn test_only_edges(name: &str, manifest: &toml::Table) -> BTreeSet<String> {
    let built = section_dependencies(manifest, &["dependencies", "build-dependencies"]);
    vibra_dependencies(manifest)
        .into_iter()
        .filter(|edge| edge != name && !built.contains(edge))
        .collect()
}

#[test]
fn a_test_edge_is_no_production_edge() {
    let listed: Vec<&str> = TEST_ONLY_EDGES.iter().map(|(name, _)| *name).collect();
    assert_eq!(listed, NATIVE_TRACK_CRATES);
    for (name, edges) in TEST_ONLY_EDGES {
        let path = workspace_root()
            .join("crates")
            .join(name)
            .join("Cargo.toml");
        let expected = edges.iter().map(|edge| (*edge).to_owned()).collect();
        assert_eq!(
            test_only_edges(name, &read_manifest(&path)),
            expected,
            "{name}: the edges only its tests have"
        );
    }
}

#[test]
fn a_test_edge_that_becomes_a_production_edge_is_seen() {
    let edges = |text: &str| test_only_edges("a", &text.parse().expect("a manifest"));
    let only = BTreeSet::from(["vibra-b".to_owned()]);
    assert_eq!(
        edges("[dev-dependencies]\nvibra-b = \"1\"\na = \"1\""),
        only
    );
    for promoted in [
        "[dependencies]\nvibra-b = \"1\"",
        "[build-dependencies]\nvibra-b = \"1\"",
        "[dependencies]\nrenamed = { package = \"vibra-b\", version = \"1\" }",
        "[target.'cfg(windows)'.dependencies]\nvibra-b = \"1\"",
    ] {
        let text = format!("{promoted}\n[dev-dependencies]\nvibra-b = \"1\"");
        assert_eq!(edges(&text), BTreeSet::new(), "{promoted}");
    }
}
/// The crates of the native track.
const NATIVE_TRACK_CRATES: &[&str] = &[
    "vibra-build",
    "vibra-codegen",
    "vibra-exec",
    "vibra-lower",
    "vibra-nexus",
    "vibra-nexus-bridge",
    "vibra-nexus-eval",
];

/// Every token in `text` ending in the retired v1 package or Rust crate suffix,
/// excluding paths under `archive/`.
fn v1_references(text: &str) -> Vec<String> {
    const DASH_V1: &str = concat!("-", "v", "1");
    const UNDER_V1: &str = concat!("_", "v", "1");
    let is_token_char = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let mut found = Vec::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !is_token_char(bytes[index] as char) {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && is_token_char(bytes[index] as char) {
            index += 1;
        }
        let token = &text[start..index];
        if token.len() > DASH_V1.len()
            && (token.ends_with(DASH_V1) || token.ends_with(UNDER_V1))
            && !(token == concat!("pre-", "v", "1")
                && text[..start].ends_with("archive/"))
        {
            found.push(token.to_owned());
        }
    }
    found
}

#[test]
fn no_v1_crates_remain() {
    let root = workspace_root();
    let mut found = Vec::new();

    for path in [root.join("Cargo.toml"), root.join("Cargo.lock")] {
        let text = std::fs::read_to_string(&path).expect("a readable file");
        for token in v1_references(&text) {
            found.push(format!("{} names `{token}`", path.display()));
        }
    }

    for entry in std::fs::read_dir(root.join("crates"))
        .expect("the workspace has a crates directory")
    {
        let crate_dir = entry.expect("readable directory entry").path();
        if !crate_dir.is_dir() {
            continue;
        }
        let name = crate_dir
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a UTF-8 crate directory name");
        if name.ends_with(concat!("-", "v", "1")) {
            found.push(format!("crate directory `{name}` still exists"));
        }
        let mut files = Vec::new();
        let manifest = crate_dir.join("Cargo.toml");
        if manifest.is_file() {
            files.push(manifest);
        }
        rust_sources(&crate_dir, &mut files);
        for path in files {
            let text = std::fs::read_to_string(&path).expect("a readable file");
            for token in v1_references(&text) {
                found.push(format!("{} names `{token}`", path.display()));
            }
        }
    }

    assert!(
        found.is_empty(),
        "retired v1 crates remain outside `archive/`:\n{}",
        found.join("\n")
    );
}

#[test]
fn a_v1_reference_is_found_in_manifest_source_and_lock() {
    let manifest_line = concat!("vibra-ir", "-", "v", "1.workspace = true");
    let source_line = concat!("use vibra_host", "_", "v", "1::HostProvider;");
    let lock_line = concat!("name = \"vibra-syntax", "-", "v", "1\"");
    assert_eq!(
        v1_references(manifest_line),
        [concat!("vibra-ir", "-", "v", "1")]
    );
    assert_eq!(
        v1_references(source_line),
        [concat!("vibra_host", "_", "v", "1")]
    );
    assert_eq!(
        v1_references(lock_line),
        [concat!("vibra-syntax", "-", "v", "1")]
    );
    assert!(
        v1_references(concat!(
            "use vibra_ir::Trap; // archive/pre-",
            "v",
            "1/Cargo.toml"
        ))
        .is_empty()
    );
}

/// Whether `graph` contains a directed cycle between distinct crates.
///
/// A crate's own self-edge (such as a dev-dependency enabling one of its own
/// features) is excluded, matching [`violations`].
fn has_cycle(graph: &BTreeMap<String, BTreeSet<String>>) -> bool {
    let mut in_degree = BTreeMap::<&str, usize>::new();
    let mut dependents = BTreeMap::<&str, Vec<&str>>::new();
    for crate_name in graph.keys() {
        in_degree.entry(crate_name.as_str()).or_insert(0);
    }
    for (crate_name, edges) in graph {
        for edge in edges {
            if edge == crate_name {
                continue;
            }
            in_degree.entry(edge.as_str()).or_insert(0);
            *in_degree.entry(crate_name.as_str()).or_insert(0) += 1;
            dependents
                .entry(edge.as_str())
                .or_default()
                .push(crate_name.as_str());
        }
    }
    let mut ready = in_degree
        .iter()
        .filter(|&(_, degree)| *degree == 0)
        .map(|(&name, _)| name)
        .collect::<Vec<_>>();
    let mut visited = 0usize;
    while let Some(node) = ready.pop() {
        visited += 1;
        if let Some(users) = dependents.get(node) {
            for &user in users {
                if let Some(degree) = in_degree.get_mut(user) {
                    *degree -= 1;
                    if *degree == 0 {
                        ready.push(user);
                    }
                }
            }
        }
    }
    visited != in_degree.len()
}

#[test]
fn the_dependency_graph_is_acyclic_and_workspace_reaches_no_native_crate() {
    let graph = workspace_graph(&workspace_root());
    let declared = declared_architecture();
    assert!(
        !has_cycle(&graph),
        "the workspace manifest graph has a cycle"
    );
    assert!(
        !has_cycle(&declared),
        "the declared architecture graph has a cycle"
    );

    let synthetic_cycle = BTreeMap::from([
        ("a".to_owned(), BTreeSet::from(["b".to_owned()])),
        ("b".to_owned(), BTreeSet::from(["c".to_owned()])),
        ("c".to_owned(), BTreeSet::from(["a".to_owned()])),
    ]);
    assert!(has_cycle(&synthetic_cycle));

    assert!(!reaches_native(&graph, "vibra-workspace"));
}

/// Removing the one public build edge must cut every path from the
/// CLI to native compilation. The workspace never gets that edge.
fn reaches_native(graph: &BTreeMap<String, BTreeSet<String>>, root: &str) -> bool {
    let reached = reachable(graph, root);
    NATIVE_TRACK_CRATES
        .iter()
        .any(|name| reached.contains(*name))
}

#[test]
fn the_cli_does_not_depend_on_codegen_for_run_or_test() {
    let mut graph = workspace_graph(&workspace_root());
    assert!(!reaches_native(&graph, "vibra-workspace"));
    assert!(reaches_native(&graph, "vibra-cli"));
    assert!(graph.get_mut("vibra-cli").unwrap().remove("vibra-build"));
    assert!(!reaches_native(&graph, "vibra-cli"));

    for bypass in ["vibra-lower", "vibra-codegen", "vibra-build"] {
        let mut changed = graph.clone();
        changed
            .get_mut("vibra-workspace")
            .unwrap()
            .insert(bypass.to_owned());
        assert!(reaches_native(&changed, "vibra-workspace"));
        assert!(reaches_native(&changed, "vibra-cli"));
    }
}

/// The CLI may declare the module, pass its entry to the dispatcher
/// and report its capability. The dispatcher test exercises the arms.
fn valid_build_boundary(file: &Path, text: &str) -> bool {
    let expected: &[&str] = if file == Path::new("lib.rs") {
        &["pub mod build;", "dispatch(invocation, build::run)"]
    } else if file == Path::new("inventory.rs") {
        &["supported: crate::build::SUPPORTED,"]
    } else {
        &[]
    };
    let code = code_only(text);
    if names_token(&code, "vibra_build") {
        return false;
    }
    let uses = scan_tokens(&code)
        .into_iter()
        .filter(|token| *token == "build")
        .count();
    uses == expected.len()
        && expected.iter().all(|line| {
            code.lines().filter(|actual| actual.trim() == *line).count() == 1
        })
}

#[test]
fn interpreter_commands_cannot_select_the_build_driver() {
    let root = workspace_root().join("crates/vibra-cli/src");
    let mut sources = Vec::new();
    rust_sources(&root, &mut sources);
    let mut adapter = false;
    for source in sources {
        let file = source.strip_prefix(&root).unwrap();
        let text = std::fs::read_to_string(&source).unwrap();
        let production = outside_test_modules(&text)
            .into_iter()
            .map(|(_, line)| line)
            .collect::<Vec<_>>()
            .join("\n");
        if file == Path::new("build.rs") || file.starts_with("build") {
            adapter |= names_token(&code_only(&production), "vibra_build");
            continue;
        }
        assert!(
            valid_build_boundary(file, &production),
            "{}",
            file.display()
        );
    }
    assert!(adapter, "missing the CLI build adapter");
    for input in [
        "use vibra_build as other;",
        "use crate::build as other;",
        "crate::build::run(invocation)",
        "use crate::{build, run};",
    ] {
        assert!(!valid_build_boundary(Path::new("run.rs"), input));
    }
    let wrong = "pub mod build;\n[\"run\"] => build::run(invocation),";
    assert!(!valid_build_boundary(Path::new("lib.rs"), wrong));
}

/// Splits already comment- and string-stripped Rust code into identifier and
/// punctuation tokens (`::` is kept as one token).
fn scan_tokens(code: &str) -> Vec<&str> {
    let bytes = code.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let ch = bytes[at] as char;
        if ch.is_whitespace() {
            at += 1;
        } else if ch.is_ascii_alphanumeric() || ch == '_' {
            let start = at;
            while at < bytes.len() {
                let c = bytes[at] as char;
                if c.is_ascii_alphanumeric() || c == '_' {
                    at += 1;
                } else {
                    break;
                }
            }
            tokens.push(&code[start..at]);
        } else if ch == ':' && bytes.get(at + 1) == Some(&b':') {
            tokens.push(&code[at..at + 2]);
            at += 2;
        } else {
            tokens.push(&code[at..at + 1]);
            at += 1;
        }
    }
    tokens
}

/// Aliases of `vibra_ir`, `vibra_host`, or `HostContext` in `source` (comments
/// and strings excluded).
///
/// Covers direct `as` aliases (`use vibra_ir as ir`, `extern crate vibra_host
/// as h`, `use ...::HostContext as HC`), grouped self aliases
/// (`use vibra_ir::{self as ir}`, `use vibra_host::{self as h}`), and trait
/// alias items (`trait HC = HostContext;`).
fn forbidden_native_aliases(source: &str) -> Vec<String> {
    let code = code_only(source);
    let tokens = scan_tokens(&code);
    let mut found = Vec::new();
    for index in 0..tokens.len() {
        let token = tokens[index];
        // Direct `as` alias: `vibra_ir as ...`, `vibra_host as ...`,
        // `HostContext as ...`.
        if matches!(token, "vibra_ir" | "vibra_host" | "HostContext")
            && tokens.get(index + 1) == Some(&"as")
        {
            found.push(format!("alias of `{token}`"));
        }
        // Grouped self alias: `vibra_ir::{... self as ...}` or
        // `vibra_host::{... self as ...}`.
        if matches!(token, "vibra_ir" | "vibra_host")
            && tokens.get(index + 1) == Some(&"::")
            && tokens.get(index + 2) == Some(&"{")
        {
            let mut depth = 0usize;
            let mut cursor = index + 2;
            while cursor < tokens.len() {
                match tokens[cursor] {
                    "{" => depth += 1,
                    "}" => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            break;
                        }
                    }
                    "self" if depth == 1 && tokens.get(cursor + 1) == Some(&"as") => {
                        found.push(format!("grouped self alias of `{token}`"));
                    }
                    _ => {}
                }
                cursor += 1;
            }
        }
        // Trait alias item: `trait <Name> = ... HostContext ...;`.
        if token == "trait" && tokens.get(index + 2) == Some(&"=") {
            let mut cursor = index + 3;
            while cursor < tokens.len()
                && tokens[cursor] != ";"
                && tokens[cursor] != "{"
            {
                if tokens[cursor] == "HostContext" {
                    found.push("trait alias of `HostContext`".to_owned());
                    break;
                }
                cursor += 1;
            }
        }
    }
    found
}

/// Whether `source` contains an `impl ... HostContext for ...` or an alias of
/// `HostContext` outside comments, string literals, and `#[cfg(test)]` modules.
fn has_host_context_impl_outside_tests(source: &str) -> bool {
    let non_test = outside_test_modules(source)
        .into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<_>>()
        .join("\n");
    if forbidden_native_aliases(&non_test)
        .iter()
        .any(|entry| entry.contains("HostContext"))
    {
        return true;
    }
    let code = code_only(&non_test);
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    for (start, _) in code.match_indices("impl") {
        let before_ok = !code[..start].chars().next_back().is_some_and(is_ident);
        let after_ok = !code[start + "impl".len()..]
            .chars()
            .next()
            .is_some_and(is_ident);
        if !(before_ok && after_ok) {
            continue;
        }
        let rest = &code[start + "impl".len()..];
        let header_end = rest.find(['{', ';']).unwrap_or(rest.len());
        let header = &rest[..header_end];
        let Some(host_pos) = header.find("HostContext") else {
            continue;
        };
        let host_before_ok =
            !header[..host_pos].chars().next_back().is_some_and(is_ident);
        let host_after_pos = host_pos + "HostContext".len();
        let host_after_ok = !header[host_after_pos..]
            .chars()
            .next()
            .is_some_and(is_ident);
        if host_before_ok
            && host_after_ok
            && names_token(&header[host_after_pos..], "for")
        {
            return true;
        }
    }
    false
}

#[test]
fn a_host_context_impl_outside_tests_is_reported() {
    assert!(has_host_context_impl_outside_tests(
        "impl HostContext for Fake {}"
    ));
    assert!(has_host_context_impl_outside_tests(
        "impl<'a> vibra_ir::authority::HostContext for Fake<'a> {}"
    ));
    assert!(has_host_context_impl_outside_tests(
        "impl<'a>\n    HostContext\nfor Fake<'a> {}"
    ));
    for harmless in [
        "// impl HostContext for Fake {}",
        "let s = \"impl HostContext for Fake {}\";",
        "impl Foo { fn run(host: &mut dyn HostContext) {} }",
        "fn f() {}\n#[cfg(test)]\nmod tests {\n    impl HostContext for Fake {}\n}\n",
    ] {
        assert!(
            !has_host_context_impl_outside_tests(harmless),
            "`{harmless}` is not a non-test HostContext impl"
        );
    }
}

/// Regression tests for A-07: target-specific dependency sections, renamed
/// packages, crate aliases, and trait aliases must not bypass the boundary
/// scans.
#[test]
fn disguised_dependency_and_alias_violations_are_reported() {
    // 1. Target-specific dependency section (dependencies, dev-dependencies,
    // and build-dependencies).
    let target_manifest: toml::Table = "\
        [package]\n\
        name = \"vibra-nexus\"\n\
        [target.'cfg(windows)'.dependencies]\n\
        vibra-host.workspace = true\n\
        [target.'cfg(unix)'.dev-dependencies]\n\
        vibra-exec.workspace = true\n"
        .parse()
        .expect("valid TOML");
    assert!(
        vibra_dependencies(&target_manifest).contains("vibra-host"),
        "target-specific dependency on `vibra-host` must be resolved"
    );
    assert!(
        vibra_dependencies(&target_manifest).contains("vibra-exec"),
        "target-specific dev-dependency on `vibra-exec` must be resolved"
    );
    assert!(
        section_dependencies(&target_manifest, &["dependencies", "build-dependencies"])
            .contains("vibra-host"),
        "section_dependencies must inspect `[target.<cfg>.dependencies]`"
    );
    assert!(
        all_dependencies(&target_manifest).contains("vibra-host"),
        "all_dependencies must include target-specific dependencies"
    );

    // 2. Renamed package (both top-level and inside a target-specific section).
    let renamed_manifest: toml::Table = "\
        [package]\n\
        name = \"vibra-nexus\"\n\
        [dependencies]\n\
        broker = { package = \"vibra-host\", path = \"../vibra-host\" }\n\
        [target.'cfg(windows)'.build-dependencies]\n\
        ir_alias = { package = \"vibra-ir\", path = \"../vibra-ir\" }\n"
        .parse()
        .expect("valid TOML");
    assert!(
        vibra_dependencies(&renamed_manifest).contains("vibra-host"),
        "renamed dependency `package = \"vibra-host\"` must be resolved"
    );
    assert!(
        vibra_dependencies(&renamed_manifest).contains("vibra-ir"),
        "renamed target-specific dependency `package = \"vibra-ir\"` must be resolved"
    );
    assert!(
        section_dependencies(&renamed_manifest, &["dependencies"])
            .contains("vibra-host"),
        "section_dependencies must resolve renamed package names"
    );
    assert!(
        all_dependencies(&renamed_manifest).contains("vibra-host"),
        "all_dependencies must resolve renamed package names"
    );

    // 3. Crate aliases of `vibra_ir` and `vibra_host` (direct, extern crate,
    // and grouped `self as`).
    for alias in [
        "use vibra_ir as ir;\nuse ir::CheckedProgram;",
        "use vibra_ir::{self as ir, Trap};",
        "extern crate vibra_ir as ir;",
    ] {
        assert!(
            !bridge_disallowed_vibra_ir_paths(alias).is_empty(),
            "crate alias `{alias}` must be rejected by bridge scan"
        );
        assert!(
            !forbidden_native_aliases(alias).is_empty(),
            "crate alias `{alias}` must be rejected in native crates"
        );
    }
    for host_alias in [
        "use vibra_host as h;",
        "use vibra_host::{self as h, trace};",
        "extern crate vibra_host as h;",
    ] {
        assert!(
            !forbidden_native_aliases(host_alias).is_empty(),
            "host crate alias `{host_alias}` must be rejected in native crates"
        );
    }

    // 4. Trait aliases of `HostContext`.
    for trait_alias in [
        "use vibra_ir::authority::HostContext as HC;\nimpl HC for Refusing {}",
        "use vibra_ir::authority::{HostContext as HC, HostRequest};",
        "trait HC = HostContext;",
    ] {
        assert!(
            has_host_context_impl_outside_tests(trait_alias),
            "trait alias `{trait_alias}` must be rejected outside tests"
        );
        assert!(
            !forbidden_native_aliases(trait_alias).is_empty(),
            "trait alias `{trait_alias}` must be reported by alias scan"
        );
    }

    // Harmless non-aliases are not rejected.
    for harmless in [
        "use vibra_ir::authority::HostContext;",
        "fn run(h: &mut dyn HostContext) { let _ = h as &dyn HostContext; }",
        "// use vibra_ir as ir; use HostContext as HC;",
        "let s = \"use vibra_host as h;\";",
        "#[cfg(test)]\nmod tests {\n    use vibra_ir::authority::HostContext as HC;\n    impl HC for Fake {}\n}\n",
    ] {
        assert!(
            !has_host_context_impl_outside_tests(harmless),
            "`{harmless}` must not trigger HostContext check"
        );
    }
}

/// Row `ATK-native-authority-single-path` (architecture, row I11): every host
/// operation of native code passes the one broker.
#[test]
fn atk_native_authority_single_path() {
    let root = workspace_root();
    let graph = workspace_graph(&root);

    // No native crate, `vibra-build` included, holds an implementation of
    // `HostContext` or an alias of `vibra_ir`, `vibra_host`, or `HostContext`
    // outside a test.
    let mut impls = Vec::new();
    let mut aliases = Vec::new();
    for crate_name in NATIVE_TRACK_CRATES {
        let mut sources = Vec::new();
        rust_sources(
            &root.join("crates").join(crate_name).join("src"),
            &mut sources,
        );
        assert!(!sources.is_empty(), "{crate_name} has no sources");
        for path in sources {
            let source = std::fs::read_to_string(&path).expect("readable source");
            if has_host_context_impl_outside_tests(&source) {
                impls.push(path.display().to_string());
            }
            let non_test = outside_test_modules(&source)
                .into_iter()
                .map(|(_, line)| line)
                .collect::<Vec<_>>()
                .join("\n");
            for alias in forbidden_native_aliases(&non_test) {
                aliases.push(format!("{}: {alias}", path.display()));
            }
        }
    }
    assert!(
        impls.is_empty(),
        "a native crate implements `HostContext` outside tests:\n{}",
        impls.join("\n")
    );
    assert!(
        aliases.is_empty(),
        "a native crate aliases `vibra_ir`, `vibra_host`, or `HostContext` \
         outside tests:\n{}",
        aliases.join("\n")
    );

    // `vibra-nexus` names `vibra-host` in no section, and a copy of the table
    // with `vibra-host` added to the runtime's row fails against the manifests.
    assert!(
        !graph
            .get("vibra-nexus")
            .expect("`vibra-nexus` exists")
            .contains("vibra-host"),
        "`vibra-nexus` must not depend on `vibra-host` in any section"
    );
    let mut altered = declared_architecture();
    altered
        .get_mut("vibra-nexus")
        .expect("`vibra-nexus` has a row")
        .insert("vibra-host".to_owned());
    let table_violations = violations(&graph, &altered);
    assert!(
        table_violations.iter().any(|message| {
            message.contains("vibra-nexus") && message.contains("vibra-host")
        }),
        "adding `vibra-host` to `vibra-nexus` must fail against the manifests: \
         {table_violations:?}"
    );

    let section_names = |crate_name: &str, sections: &[&str]| -> BTreeSet<String> {
        let manifest =
            read_manifest(&root.join("crates").join(crate_name).join("Cargo.toml"));
        section_dependencies(&manifest, sections)
    };

    // Among the native crates other than the build driver `vibra-build`, only
    // `vibra-nexus-bridge` names `vibra-host` in `[dependencies]` or
    // `[build-dependencies]`.
    let non_dev_host_dependents = NATIVE_TRACK_CRATES
        .iter()
        .copied()
        .filter(|crate_name| *crate_name != "vibra-build")
        .filter(|crate_name| {
            section_names(crate_name, &["dependencies", "build-dependencies"])
                .contains("vibra-host")
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        non_dev_host_dependents,
        BTreeSet::from([BRIDGE_CRATE]),
        "among the native crates other than `vibra-build`, only `{BRIDGE_CRATE}` \
         may name `vibra-host` in `[dependencies]` or `[build-dependencies]`"
    );

    // `vibra-build` names `vibra-host` in `[dependencies]` (it encodes the
    // launch record; it is not linked into a program).
    assert!(
        section_names("vibra-build", &["dependencies"]).contains("vibra-host"),
        "`vibra-build` names `vibra-host` in `[dependencies]`"
    );

    // The `[dev-dependencies]` edges to `vibra-host` among native crates are
    // exactly those of `vibra-lower` and `vibra-nexus-eval`.
    let dev_host_dependents = NATIVE_TRACK_CRATES
        .iter()
        .copied()
        .filter(|crate_name| {
            section_names(crate_name, &["dev-dependencies"]).contains("vibra-host")
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        dev_host_dependents,
        BTreeSet::from(["vibra-lower", "vibra-nexus-eval"]),
        "among native crates, only `vibra-lower` and `vibra-nexus-eval` may name \
         `vibra-host` in `[dev-dependencies]`"
    );
}

#[test]
fn every_crate_directory_has_exactly_one_row() {
    let mut rows = BTreeSet::new();
    for (crate_name, _) in ARCHITECTURE {
        assert!(rows.insert(*crate_name), "`{crate_name}` has two rows");
    }
    let mut directories = BTreeSet::new();
    for entry in std::fs::read_dir(workspace_root().join("crates"))
        .expect("the workspace has a crates directory")
    {
        let path = entry.expect("readable directory entry").path();
        if !path.is_dir() {
            continue;
        }
        let directory = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a UTF-8 directory name")
            .to_owned();
        let manifest = read_manifest(&path.join("Cargo.toml"));
        assert_eq!(
            package_name(&manifest),
            directory,
            "the crate in `crates/{directory}` is named after its directory"
        );
        directories.insert(directory);
    }
    let rows = rows.into_iter().map(str::to_owned).collect::<BTreeSet<_>>();
    assert_eq!(
        directories, rows,
        "every directory under `crates/` has a row, and every row a directory"
    );
}

#[test]
fn an_unused_permitted_arrow_is_reported() {
    let graph = BTreeMap::from([("vibra-conformance".to_owned(), BTreeSet::new())]);
    let allowed = BTreeMap::from([(
        "vibra-conformance".to_owned(),
        BTreeSet::from(["vibra-diagnostics".to_owned()]),
    )]);
    let found = violations(&graph, &allowed);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("does not depend on it"), "{}", found[0]);
}

#[test]
fn a_forbidden_arrow_is_reported() {
    let graph = BTreeMap::from([
        (
            "vibra-diagnostics".to_owned(),
            BTreeSet::from(["vibra-fmt".to_owned()]),
        ),
        ("vibra-fmt".to_owned(), BTreeSet::new()),
    ]);
    let allowed = BTreeMap::from([
        ("vibra-diagnostics".to_owned(), BTreeSet::new()),
        ("vibra-fmt".to_owned(), BTreeSet::new()),
    ]);

    let found = violations(&graph, &allowed);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("vibra-diagnostics"), "{}", found[0]);
    assert!(found[0].contains("vibra-fmt"), "{}", found[0]);
}

/// The crates `crate_name` reaches through the edges of `graph`, itself
/// excluded, found with a work list.
fn reachable(
    graph: &BTreeMap<String, BTreeSet<String>>,
    crate_name: &str,
) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut pending = vec![crate_name.to_owned()];
    while let Some(next) = pending.pop() {
        for edge in graph.get(&next).into_iter().flatten() {
            if edge != crate_name && found.insert(edge.clone()) {
                pending.push(edge.clone());
            }
        }
    }
    found
}

/// The crates that must not reach the host: compile-time evaluation and
/// `interpret` run with no host context (M2 architecture, section 1).
const HOSTLESS_CRATES: &[&str] = &["vibra-interp", "vibra-types"];

/// The host broker and the file-scope adapter under it.
const HOST_CRATES: &[&str] = &["vibra-host", "vibra-fs-scope"];

#[test]
fn the_interpreter_and_the_checker_do_not_reach_the_host() {
    let declared = declared_architecture();
    for crate_name in HOSTLESS_CRATES {
        let reached = reachable(&declared, crate_name);
        for host in HOST_CRATES {
            assert!(
                !reached.contains(*host),
                "the table lets `{crate_name}` reach `{host}`"
            );
        }
    }
}

#[test]
fn a_hostless_crate_depending_on_the_host_is_reported() {
    for crate_name in HOSTLESS_CRATES {
        let manifest = format!(
            "[package]\nname = \"{crate_name}\"\n\n[dependencies]\n\
             vibra-host.workspace = true\n"
        )
        .parse::<toml::Table>()
        .expect("a manifest table");
        let mut graph = workspace_graph(&workspace_root());
        graph
            .entry((*crate_name).to_owned())
            .or_default()
            .extend(vibra_dependencies(&manifest));
        let found = violations(&graph, &declared_architecture());
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains(&format!("`{crate_name}` depends on `vibra-host`")),
            "{}",
            found[0]
        );
    }
}

#[test]
fn an_undescribed_crate_is_reported() {
    let graph = BTreeMap::from([("vibra-newcomer".to_owned(), BTreeSet::new())]);
    let found = violations(&graph, &BTreeMap::new());
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("does not describe it"), "{}", found[0]);
}

#[test]
fn a_missing_crate_is_reported() {
    let allowed = BTreeMap::from([("vibra-departed".to_owned(), BTreeSet::new())]);
    let found = violations(&BTreeMap::new(), &allowed);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("no manifest defines"), "{}", found[0]);
}

#[test]
fn no_crate_depends_on_the_archived_tree() {
    for (manifest_path, manifest) in crate_manifests(&workspace_root()) {
        for (dependency, value) in
            section_dependency_entries(&manifest, DEPENDENCY_SECTIONS)
        {
            let path = value
                .get("path")
                .and_then(toml::Value::as_str)
                .unwrap_or_default();
            assert!(
                !path.contains("archive"),
                "{} depends on `{dependency}` at `{path}`; `archive/pre-v1` is \
                 evidence, never a build input",
                manifest_path.display()
            );
        }
    }
}

#[test]
fn the_workspace_excludes_the_archived_tree() {
    let manifest = read_manifest(&workspace_root().join("Cargo.toml"));
    let excluded = manifest
        .get("workspace")
        .and_then(|workspace| workspace.get("exclude"))
        .and_then(toml::Value::as_array)
        .expect("the workspace declares an exclude list");

    assert!(
        excluded
            .iter()
            .filter_map(toml::Value::as_str)
            .any(|path| path == "archive"),
        "`archive/pre-v1/Cargo.toml` must stay outside the workspace"
    );
}

/// Crates that implement language semantics. The M2 plan says they accept
/// explicit inputs and never search disk; filesystem acquisition belongs to
/// `vibra-workspace`.
const SEMANTIC_CRATES: &[&str] = &[
    "vibra-diagnostics",
    "vibra-syntax",
    "vibra-fmt",
    "vibra-resolve",
    "vibra-ir",
    "vibra-interp",
    "vibra-native",
    "vibra-types",
    "vibra-exec",
    "vibra-actors",
    "vibra-lower",
    // It maps the execution IR to machine code from explicit inputs (the
    // verified program, a target, and the registry's minor version) and
    // writes no file: the caller receives the object's bytes.
    "vibra-codegen",
    "vibra-nexus",
    "vibra-nexus-bridge",
    "vibra-nexus-eval",
];

/// Every dependency, of any package, named in any dependency section,
/// including target-specific sections and renamed packages.
fn all_dependencies(manifest: &toml::Table) -> BTreeSet<String> {
    section_dependencies(manifest, DEPENDENCY_SECTIONS)
}

/// Filesystem entry points a semantic crate must not name.
const FILESYSTEM_PATTERNS: &[&str] = &["std::fs", "fs::", "File::open", "read_dir("];

fn filesystem_references(source: &str) -> Vec<&'static str> {
    FILESYSTEM_PATTERNS
        .iter()
        .copied()
        .filter(|pattern| source.contains(pattern))
        .collect()
}

#[test]
fn semantic_crates_do_not_touch_the_filesystem() {
    let root = workspace_root();
    let mut found = Vec::new();
    for crate_name in SEMANTIC_CRATES {
        let mut sources = Vec::new();
        rust_sources(
            &root.join("crates").join(crate_name).join("src"),
            &mut sources,
        );
        assert!(!sources.is_empty(), "{crate_name} has no sources");
        for path in sources {
            let source = std::fs::read_to_string(&path).expect("readable source");
            for pattern in filesystem_references(&source) {
                found.push(format!("{} names `{pattern}`", path.display()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "semantic crates must accept explicit inputs:\n{}",
        found.join("\n")
    );
}

/// What the actor kernel must not name: it is deterministic by construction.
const KERNEL_FORBIDDEN: &[&str] = &[
    "unsafe",
    "std::thread",
    "thread::",
    "std::time",
    "Instant",
    "SystemTime",
    "std::sync",
    "std::process",
    "std::env",
];

fn kernel_forbidden_references(source: &str) -> Vec<&'static str> {
    KERNEL_FORBIDDEN
        .iter()
        .copied()
        .filter(|pattern| source.contains(pattern))
        .collect()
}

#[test]
fn the_actor_kernel_has_no_unsafe_no_thread_and_no_clock() {
    let root = workspace_root();
    let crate_root = root.join("crates").join("vibra-actors");
    let mut sources = Vec::new();
    rust_sources(&crate_root.join("src"), &mut sources);
    assert!(!sources.is_empty(), "vibra-actors has no sources");
    let mut found = Vec::new();
    for path in sources {
        let source = std::fs::read_to_string(&path).expect("readable source");
        for pattern in kernel_forbidden_references(&source) {
            found.push(format!("{} names `{pattern}`", path.display()));
        }
    }
    assert!(
        found.is_empty(),
        "the actor kernel is single-threaded, clockless, and safe:\n{}",
        found.join("\n")
    );

    let manifest = read_manifest(&crate_root.join("Cargo.toml"));
    assert!(
        all_dependencies(&manifest).is_empty(),
        "the actor kernel has no dependency of any kind"
    );
}

#[test]
fn a_thread_or_clock_reference_in_the_actor_kernel_is_reported() {
    assert_eq!(
        kernel_forbidden_references("use std::time::Instant;"),
        ["std::time", "Instant"]
    );
    assert!(kernel_forbidden_references("let t = Time(0);").is_empty());
}

#[test]
fn a_filesystem_reference_is_reported() {
    assert_eq!(
        filesystem_references("use std::fs;\nfs::read(path)"),
        ["std::fs", "fs::"]
    );
    assert!(filesystem_references("let bytes = include_bytes!(\"x\");").is_empty());
}

/// Crates compiled into the shipped `vibra` binary.
const SHIPPED_CRATES: &[&str] = &[
    "vibra-diagnostics",
    "vibra-syntax",
    "vibra-fmt",
    "vibra-resolve",
    "vibra-types",
    "vibra-ir",
    "vibra-interp",
    "vibra-schema",
    "vibra-workspace",
    "vibra-cli",
];

#[test]
fn shipped_crates_do_not_depend_on_their_build_checkout() {
    // `env!("CARGO_MANIFEST_DIR")` is an absolute build-host path; a binary
    // that reads through it breaks once installed or relocated.
    let root = workspace_root();
    let mut found = Vec::new();
    for crate_name in SHIPPED_CRATES {
        let mut sources = Vec::new();
        rust_sources(
            &root.join("crates").join(crate_name).join("src"),
            &mut sources,
        );
        for path in sources {
            let source = std::fs::read_to_string(&path).expect("readable source");
            if source.contains("CARGO_MANIFEST_DIR") {
                found.push(path.display().to_string());
            }
        }
    }
    assert!(
        found.is_empty(),
        "build-checkout paths in:\n{}",
        found.join("\n")
    );
}

/// The crate that contains `unsafe` code and `extern "C"` items (decision
/// N10). Its lint tables restate the workspace's.
const BRIDGE_CRATE: &str = "vibra-nexus-bridge";

/// The file-scope adapter, whose system calls need `unsafe`: the NT calls of
/// the Windows module, and the `libc` calls of the seam's real implementation
/// under the POSIX module. Only the source files below may contain it, and
/// its lint tables restate the workspace's as the bridge's do.
const FS_SCOPE_CRATE: &str = "vibra-fs-scope";
const FS_SCOPE_UNSAFE_SOURCES: &[&str] =
    &["src/windows.rs", "src/posix.rs", "src/sys.rs"];

/// Every crate with its own lint tables.
const UNSAFE_CRATES: &[&str] = &[BRIDGE_CRATE, FS_SCOPE_CRATE];

/// `source` with comments, string literals, and character literals blanked
/// out, so a scan sees code only.
fn code_only(source: &str) -> String {
    let chars = source.chars().collect::<Vec<_>>();
    let mut out = String::with_capacity(source.len());
    let mut at = 0;
    while at < chars.len() {
        let current = chars[at];
        let next = chars.get(at + 1).copied();
        if current == '/' && next == Some('/') {
            while at < chars.len() && chars[at] != '\n' {
                at += 1;
            }
        } else if current == '/' && next == Some('*') {
            let mut depth = 0;
            while at < chars.len() {
                if chars[at] == '/' && chars.get(at + 1) == Some(&'*') {
                    depth += 1;
                    at += 2;
                } else if chars[at] == '*' && chars.get(at + 1) == Some(&'/') {
                    depth -= 1;
                    at += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    at += 1;
                }
            }
            out.push(' ');
        } else if current == 'r' && matches!(next, Some('"' | '#')) && {
            let mut hashes = at + 1;
            while chars.get(hashes) == Some(&'#') {
                hashes += 1;
            }
            chars.get(hashes) == Some(&'"')
        } {
            let mut hashes = 0;
            at += 1;
            while chars.get(at) == Some(&'#') {
                hashes += 1;
                at += 1;
            }
            at += 1;
            while at < chars.len() {
                if chars[at] == '"'
                    && (0..hashes)
                        .all(|offset| chars.get(at + 1 + offset) == Some(&'#'))
                {
                    at += 1 + hashes;
                    break;
                }
                at += 1;
            }
            out.push(' ');
        } else if current == '"' {
            at += 1;
            while at < chars.len() && chars[at] != '"' {
                at += if chars[at] == '\\' { 2 } else { 1 };
            }
            at += 1;
            out.push(' ');
        } else if current == '\''
            && (next == Some('\\') || chars.get(at + 2) == Some(&'\''))
        {
            at += 1;
            while at < chars.len() && chars[at] != '\'' {
                at += if chars[at] == '\\' { 2 } else { 1 };
            }
            at += 1;
            out.push(' ');
        } else {
            out.push(current);
            at += 1;
        }
    }
    out
}

/// Whether `code` contains `word` as a whole identifier.
fn names_token(code: &str, word: &str) -> bool {
    let is_identifier = |c: char| c.is_alphanumeric() || c == '_';
    code.match_indices(word).any(|(start, _)| {
        !code[..start].chars().next_back().is_some_and(is_identifier)
            && !code[start + word.len()..]
                .chars()
                .next()
                .is_some_and(is_identifier)
    })
}

fn package_name(manifest: &toml::Table) -> &str {
    manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(toml::Value::as_str)
        .expect("a package name")
}

#[test]
fn only_the_bridge_and_the_file_scope_adapter_contain_unsafe() {
    let root = workspace_root();
    let mut checked = 0;
    let mut found = Vec::new();
    for (path, manifest) in crate_manifests(&root) {
        let name = package_name(&manifest).to_owned();
        if name == BRIDGE_CRATE {
            continue;
        }
        checked += 1;
        let crate_dir = path.parent().expect("a crate directory");
        let allowed_sources = if name == FS_SCOPE_CRATE {
            FS_SCOPE_UNSAFE_SOURCES
                .iter()
                .map(|source| crate_dir.join(source))
                .collect()
        } else {
            Vec::new()
        };
        if name != FS_SCOPE_CRATE {
            let lints = manifest.get("lints").and_then(toml::Value::as_table);
            let inherits = lints.is_some_and(|lints| {
                lints.len() == 1
                    && lints.get("workspace").and_then(toml::Value::as_bool)
                        == Some(true)
            });
            if !inherits {
                found.push(format!(
                    "{} does not inherit the workspace lints (`[lints] workspace = true`)",
                    path.display()
                ));
            }
        }
        let mut sources = Vec::new();
        rust_sources(crate_dir, &mut sources);
        for source_path in sources {
            if allowed_sources.contains(&source_path) {
                continue;
            }
            let source =
                std::fs::read_to_string(&source_path).expect("readable source");
            if names_token(&code_only(&source), "unsafe") {
                found.push(format!("{} contains `unsafe`", source_path.display()));
            }
        }
    }
    assert!(
        checked >= 15,
        "the scan covers the workspace ({checked} crates)"
    );
    assert!(
        found.is_empty(),
        "only `{BRIDGE_CRATE}` and `{FS_SCOPE_CRATE}`'s {FS_SCOPE_UNSAFE_SOURCES:?} \
         may contain `unsafe`, and only those two crates may have their own lint \
         tables:\n{}",
        found.join("\n")
    );
}

/// The test directories whose platform decisions read a capability function,
/// each with the function: the file-scope adapter's for the directory driver,
/// and the build's for a native target.
const CAPABILITY_TEST_DIRECTORIES: &[(&str, &str)] = &[
    ("crates/vibra-host/tests", "vibra_fs_scope::supported"),
    ("crates/vibra-workspace/tests", "vibra_fs_scope::supported"),
    ("crates/vibra-fs-scope/tests", "vibra_fs_scope::supported"),
    ("crates/vibra-cli/tests", "vibra_fs_scope::supported"),
    ("crates/vibra-build/tests", "vibra_build::native_target"),
    (
        "crates/vibra-conformance/tests",
        "vibra_build::native_target",
    ),
];

/// The lines that may name a platform, each with its file and why: they decide
/// no test.
const PLATFORM_LINES: &[(&str, &str, &str)] = &[
    (
        "crates/vibra-build/tests/it/command.rs",
        concat!("let name = if cfg!", "(windows) {"),
        "the file name of a static archive",
    ),
    (
        "crates/vibra-conformance/tests/it/differential/demo.rs",
        concat!(
            "const DEFECT_STATUS: i32 = if cfg!",
            "(windows) { 1001 } else { 101 };"
        ),
        "the exit status chapter 06 states for each platform",
    ),
];

/// Row `ATK-capability-one-function`: no test under
/// [`CAPABILITY_TEST_DIRECTORIES`] decides by the platform through the macro
/// `cfg!`, in code or prose, so whether the directory driver or a native target
/// exists has one answer, that of the directory's function. A `#[cfg(...)]`
/// attribute that selects how a helper makes an object is not a decision and
/// stays, and so do [`PLATFORM_LINES`].
#[test]
fn every_platform_decision_of_a_test_reads_the_capability() {
    // Written in two parts, because this file is scanned too.
    let decisions = ["(windows)", "(unix)"].map(|platform| format!("cfg!{platform}"));
    let root = workspace_root();
    let mut found = Vec::new();
    let mut allowed = Vec::new();
    for (directory, capability) in CAPABILITY_TEST_DIRECTORIES {
        let mut sources = Vec::new();
        rust_sources(&root.join(directory), &mut sources);
        assert!(!sources.is_empty(), "{directory} holds tests");
        for path in sources {
            let source = std::fs::read_to_string(&path).expect("readable source");
            for (number, line) in source.lines().enumerate() {
                if !decisions.iter().any(|decision| line.contains(decision)) {
                    continue;
                }
                let line = line.trim();
                let exception = PLATFORM_LINES.iter().position(|(file, text, _)| {
                    path == root.join(file) && line == *text
                });
                match exception {
                    Some(exception) => allowed.push(exception),
                    None => found.push(format!(
                        "{}:{}: {line}: ask `{capability}`",
                        path.display(),
                        number + 1,
                    )),
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a test decides by platform instead of by its capability function:\n{}",
        found.join("\n")
    );
    allowed.sort_unstable();
    let each: Vec<usize> = (0..PLATFORM_LINES.len()).collect();
    assert_eq!(allowed, each, "each exception is one line");
}
#[test]
fn the_unsafe_scan_reads_code_only() {
    assert!(names_token(&code_only("let x = unsafe { f() };"), "unsafe"));
    assert!(names_token(
        &code_only("unsafe extern \"C\" fn f() {}"),
        "unsafe"
    ));
    for harmless in [
        "// unsafe is not used",
        "/* unsafe /* nested */ still a comment */",
        "let s = \"unsafe\";",
        "let s = r#\"unsafe \"quoted\"\"#;",
        "let c = 'u'; let t: &'static str = \"\";",
        "#![forbid(unsafe_code)]",
        "let unsafe_count = 0;",
    ] {
        assert!(
            !names_token(&code_only(harmless), "unsafe"),
            "`{harmless}` is not unsafe code"
        );
    }
}

#[test]
fn the_unsafe_crates_restate_the_workspace_lints() {
    for crate_name in UNSAFE_CRATES {
        lints_are_the_workspace_lints_except_for_unsafe(crate_name);
    }
}

fn lints_are_the_workspace_lints_except_for_unsafe(crate_name: &str) {
    let root = workspace_root();
    let workspace = read_manifest(&root.join("Cargo.toml"));
    let manifest =
        read_manifest(&root.join("crates").join(crate_name).join("Cargo.toml"));
    let table = |manifest: &toml::Table, outer: &str, tool: &str| -> toml::Table {
        manifest
            .get(outer)
            .and_then(|lints| lints.get(tool))
            .and_then(toml::Value::as_table)
            .cloned()
            .unwrap_or_else(|| panic!("`[{outer}.{tool}]` is missing"))
    };
    let string = |value: &str| toml::Value::String(value.to_owned());
    for (tool, replaced, added) in [
        (
            "rust",
            ("unsafe_code", "allow"),
            ("unsafe_op_in_unsafe_fn", "deny"),
        ),
        (
            "clippy",
            // No workspace clippy lint is replaced; the pair below is a no-op
            // placeholder that keeps the shape of the check uniform.
            ("", ""),
            ("undocumented_unsafe_blocks", "deny"),
        ),
    ] {
        let mut expected = table(&workspace, "workspace", "lints")
            .get(tool)
            .and_then(toml::Value::as_table)
            .cloned()
            .expect("workspace lints");
        if !replaced.0.is_empty() {
            assert!(
                expected.contains_key(replaced.0),
                "the workspace sets `{}`",
                replaced.0
            );
            expected.insert(replaced.0.to_owned(), string(replaced.1));
        }
        expected.insert(added.0.to_owned(), string(added.1));
        assert_eq!(
            table(&manifest, "lints", tool),
            expected,
            "{crate_name}: `[lints.{tool}]` must be the workspace's, except for `unsafe`"
        );
    }
    let workspace_rust = table(&workspace, "workspace", "lints");
    assert_eq!(
        workspace_rust
            .get("rust")
            .and_then(|rust| rust.get("unsafe_code"))
            .and_then(toml::Value::as_str),
        Some("forbid"),
        "the workspace keeps `unsafe_code = \"forbid\"`"
    );
    assert!(
        manifest
            .get("lints")
            .and_then(|lints| lints.get("workspace"))
            .is_none(),
        "{crate_name} states its own lints"
    );
}

/// Expands one Rust path tree (such as `arena::{class, kind}` or `Trap`) into
/// its leaf segment lists.
fn expand_use_tree(tree: &str, prefix: &[String], out: &mut Vec<Vec<String>>) {
    let tree = tree.trim();
    if tree.is_empty() {
        return;
    }
    if let Some(inner) = tree.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        let mut depth = 0usize;
        let mut start = 0usize;
        for (index, ch) in inner.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                ',' if depth == 0 => {
                    expand_use_tree(&inner[start..index], prefix, out);
                    start = index + 1;
                }
                _ => {}
            }
        }
        expand_use_tree(&inner[start..], prefix, out);
        return;
    }
    if let Some(brace) = tree.find('{') {
        let head = tree[..brace].trim().trim_end_matches("::").trim();
        let mut next_prefix = prefix.to_vec();
        for segment in head.split("::").map(str::trim).filter(|s| !s.is_empty()) {
            next_prefix.push(segment.to_owned());
        }
        expand_use_tree(&tree[brace..], &next_prefix, out);
        return;
    }
    let without_alias = tree.split(" as ").next().unwrap_or(tree).trim();
    let mut segments = prefix.to_vec();
    for segment in without_alias
        .split("::")
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != "self")
    {
        segments.push(segment.to_owned());
    }
    if !segments.is_empty() {
        out.push(segments);
    }
}

/// Whether `segments` (the path after `vibra_ir::`) lies inside the modules
/// and names the bridge may reference: `arena`, `authority`, `trap`, `origin`,
/// `external::host`, and the one name `external::IntegerType`.
fn bridge_allows_vibra_ir_path(segments: &[String]) -> bool {
    let Some(first) = segments.first().map(String::as_str) else {
        return false;
    };
    match first {
        "arena" | "authority" | "trap" | "Trap" | "origin" | "SourceOrigin" => true,
        "external" => match segments.get(1).map(String::as_str) {
            Some("host") => true,
            Some("IntegerType") => segments.len() == 2 || segments.len() == 3,
            _ => false,
        },
        _ => false,
    }
}

/// Every `vibra_ir::...` path in `source` (comments and strings excluded) that
/// falls outside the modules the bridge may name.
fn bridge_disallowed_vibra_ir_paths(source: &str) -> Vec<String> {
    let code = code_only(source);
    let is_ident = |c: char| c.is_alphanumeric() || c == '_';
    let mut paths = Vec::new();
    let mut search = 0usize;
    while let Some(offset) = code[search..].find("vibra_ir::") {
        let start = search + offset;
        let before_ok = !code[..start].chars().next_back().is_some_and(is_ident);
        let after = start + "vibra_ir::".len();
        search = after;
        if !before_ok {
            continue;
        }
        // Read either a grouped tree (`...::{...}`) or a single qualified path.
        let rest = &code[after..];
        let mut end = 0usize;
        let mut depth = 0usize;
        let bytes = rest.as_bytes();
        while end < bytes.len() {
            let ch = bytes[end] as char;
            if depth > 0 {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        end += 1;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    _ => {}
                }
                end += 1;
            } else if ch == '{' {
                depth = 1;
                end += 1;
            } else if is_ident(ch)
                || ch == ':'
                || ch == '*'
                || (ch.is_whitespace() && rest[end..].trim_start().starts_with('{'))
            {
                end += 1;
            } else {
                break;
            }
        }
        expand_use_tree(&rest[..end], &[], &mut paths);
    }
    let mut disallowed: Vec<String> = paths
        .into_iter()
        .filter(|segments| !bridge_allows_vibra_ir_path(segments))
        .map(|segments| format!("vibra_ir::{}", segments.join("::")))
        .collect();
    for alias in forbidden_native_aliases(source) {
        if alias.contains("vibra_ir") {
            disallowed.push(alias);
        }
    }
    disallowed
}

#[test]
fn a_disallowed_vibra_ir_module_in_the_bridge_is_reported() {
    for allowed in [
        "use vibra_ir::arena::{class, kind};",
        "use vibra_ir::authority::HostContext;",
        "use vibra_ir::Trap;",
        "use vibra_ir::SourceOrigin;",
        "use vibra_ir::external::host::HostOp;",
        "use vibra_ir::external::IntegerType;",
        "use vibra_ir::{SourceOrigin, Trap};",
    ] {
        assert!(
            bridge_disallowed_vibra_ir_paths(allowed).is_empty(),
            "`{allowed}` should be allowed"
        );
    }
    assert_eq!(
        bridge_disallowed_vibra_ir_paths("use vibra_ir::CheckedProgram;"),
        ["vibra_ir::CheckedProgram"]
    );
    assert_eq!(
        bridge_disallowed_vibra_ir_paths("use vibra_ir::external::FloatType;"),
        ["vibra_ir::external::FloatType"]
    );
    assert_eq!(
        bridge_disallowed_vibra_ir_paths(
            "use vibra_ir::external::compiler::IntegerType;"
        ),
        ["vibra_ir::external::compiler::IntegerType"]
    );
    assert_eq!(
        bridge_disallowed_vibra_ir_paths("use vibra_ir::external::CompilerIntrinsic;"),
        ["vibra_ir::external::CompilerIntrinsic"]
    );
    assert_eq!(
        bridge_disallowed_vibra_ir_paths("use vibra_ir::{Expr, Trap};"),
        ["vibra_ir::Expr"]
    );
}

#[test]
fn the_bridge_carries_no_compiler_ir() {
    let root = workspace_root();
    let manifest =
        read_manifest(&root.join("crates").join(BRIDGE_CRATE).join("Cargo.toml"));
    let section =
        |name: &str| -> BTreeSet<String> { section_dependencies(&manifest, &[name]) };
    assert_eq!(
        section("dependencies"),
        BTreeSet::from([
            // On Linux and macOS, for what the start of the process asks of the
            // system.
            "libc".to_owned(),
            "vibra-host".to_owned(),
            "vibra-ir".to_owned(),
            "vibra-nexus".to_owned(),
        ]),
        "the archive's dependencies are the runtime, the vocabulary of `vibra-ir`, \
         `vibra-host`, and the system's C library"
    );
    assert!(section("build-dependencies").is_empty());
    assert!(
        section("dev-dependencies").is_subset(&BTreeSet::from([
            // Itself, for the library feature its tests link under.
            BRIDGE_CRATE.to_owned(),
            "vibra-diagnostics".to_owned(),
            "vibra-exec".to_owned(),
            "vibra-nexus-eval".to_owned()
        ])),
        "tests may use the stepper, the execution IR, and the spans and \
         diagnostic codes its programs and expectations take"
    );

    let mut bridge_sources = Vec::new();
    rust_sources(
        &root.join("crates").join(BRIDGE_CRATE).join("src"),
        &mut bridge_sources,
    );
    assert!(!bridge_sources.is_empty(), "{BRIDGE_CRATE} has no sources");
    let mut disallowed = Vec::new();
    for path in bridge_sources {
        let source = std::fs::read_to_string(&path).expect("readable source");
        for item in bridge_disallowed_vibra_ir_paths(&source) {
            disallowed.push(format!("{} names `{item}`", path.display()));
        }
    }
    assert!(
        disallowed.is_empty(),
        "`{BRIDGE_CRATE}` may name only `arena`, `authority`, `trap`, `origin`, \
         `external::host`, and `external::IntegerType` of `vibra-ir`:\n{}",
        disallowed.join("\n")
    );

    let compiler = ["vibra-exec", "vibra-lower", "vibra-types", "vibra-syntax"];
    for (name, edges) in workspace_graph(&root) {
        if name == "vibra-nexus" {
            assert!(
                compiler
                    .iter()
                    .all(|crate_name| !edges.contains(*crate_name)),
                "the runtime depends on no compiler crate"
            );
        }
    }
}

/// The one crate that may depend on Cranelift (decision N12).
const CODEGEN_CRATE: &str = "vibra-codegen";

/// The Cranelift packages the generator names, all pinned to one version.
const CRANELIFT_PACKAGES: &[&str] = &[
    "cranelift-codegen",
    "cranelift-frontend",
    "cranelift-module",
    "cranelift-object",
];

#[test]
fn only_codegen_depends_on_cranelift() {
    let mut checked = 0;
    for (path, manifest) in crate_manifests(&workspace_root()) {
        let name = package_name(&manifest).to_owned();
        let cranelift = all_dependencies(&manifest)
            .into_iter()
            .filter(|dependency| dependency.starts_with("cranelift"))
            .collect::<BTreeSet<_>>();
        if name == CODEGEN_CRATE {
            assert_eq!(
                cranelift,
                CRANELIFT_PACKAGES
                    .iter()
                    .map(|package| (*package).to_owned())
                    .collect::<BTreeSet<_>>(),
                "{}: the generator names the four Cranelift packages",
                path.display()
            );
        } else {
            assert!(
                cranelift.is_empty(),
                "{}: `{name}` names {cranelift:?}; only `{CODEGEN_CRATE}` depends on Cranelift",
                path.display()
            );
        }
        checked += 1;
    }
    assert!(
        checked >= 15,
        "the scan covers the workspace ({checked} crates)"
    );
}

/// The locked versions of every package called `name`.
fn locked_versions(lock: &toml::Table, name: &str) -> Vec<String> {
    lock.get("package")
        .and_then(toml::Value::as_array)
        .expect("a lock file with packages")
        .iter()
        .filter(|package| {
            package.get("name").and_then(toml::Value::as_str) == Some(name)
        })
        .filter_map(|package| package.get("version").and_then(toml::Value::as_str))
        .map(str::to_owned)
        .collect()
}

#[test]
fn the_lock_file_holds_one_cranelift_and_the_generator_pins_it() {
    let root = workspace_root();
    let lock = read_manifest(&root.join("Cargo.lock"));
    let manifest =
        read_manifest(&root.join("crates").join(CODEGEN_CRATE).join("Cargo.toml"));
    let dependencies = manifest
        .get("dependencies")
        .and_then(toml::Value::as_table)
        .expect("dependencies");
    let locked = locked_versions(&lock, "cranelift-codegen");
    assert_eq!(
        locked.len(),
        1,
        "one version of `cranelift-codegen`: {locked:?}"
    );
    for package in CRANELIFT_PACKAGES {
        let requirement = dependencies
            .get(*package)
            // Either the version alone, or a table that also names features.
            .and_then(|entry| {
                entry
                    .as_str()
                    .or_else(|| entry.get("version").and_then(toml::Value::as_str))
            })
            .unwrap_or_else(|| panic!("`{package}` states its version"));
        assert_eq!(
            requirement.strip_prefix('='),
            Some(locked[0].as_str()),
            "`{package}` is pinned with `=` to the locked `cranelift-codegen`"
        );
        assert_eq!(
            locked_versions(&lock, package),
            locked,
            "`{package}` is locked once, at the version of `cranelift-codegen`"
        );
    }
    // No Cranelift package, and no package the object writer shares with it,
    // is locked twice.
    let all = lock
        .get("package")
        .and_then(toml::Value::as_array)
        .expect("packages")
        .iter()
        .filter_map(|package| package.get("name").and_then(toml::Value::as_str))
        .filter(|name| name.starts_with("cranelift-"))
        .collect::<BTreeSet<_>>();
    for name in all {
        assert_eq!(
            locked_versions(&lock, name).len(),
            1,
            "`{name}` is locked once"
        );
    }
    for shared in ["object", "gimli", "target-lexicon"] {
        assert_eq!(
            locked_versions(&lock, shared).len(),
            1,
            "`{shared}` is locked once"
        );
    }
}
