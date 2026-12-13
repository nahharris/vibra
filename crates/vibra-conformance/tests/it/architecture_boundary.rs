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
    // The new harness. It grows a dependency with each handler.
    (
        "vibra-conformance",
        &[
            "vibra-diagnostics",
            "vibra-fmt",
            "vibra-interp",
            "vibra-ir",
            "vibra-resolve",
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
    // The host provider over the major-1 host rows: the provider trait, the
    // system provider, the in-memory world, and the audit event. It reads the
    // registry of `vibra-ir` and the data grammar of `vibra-syntax` for the two
    // documents it owns, and its filesystem driver opens files through the
    // file-scope adapter. Only `vibra-workspace` depends on it: neither the
    // interpreter nor the checker reaches a host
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
    // The five crates below are the contracts the native track is still
    // compiled against. Package X2-01 of the Nexus plan moves the native track
    // to `vibra-ir`, `vibra-native`, and `vibra-host` and deletes them
    // (`the_only_v1_crates_are_the_native_tracks_contracts`).
    //
    // The diagnostic model of the native track's source origins.
    ("vibra-diagnostics-v1", &[]),
    // The data grammar the host provider decodes its two documents with.
    ("vibra-syntax-v1", &["vibra-diagnostics-v1"]),
    // The checked IR the native track lowers, with its closed registries.
    ("vibra-ir-v1", &["vibra-diagnostics-v1"]),
    // The toolchain-owned native code, written once against a value-access
    // interface that Nexus implements. It reaches no code generator: it reads
    // the closed table of native rows and the shape of an arena object
    // recorded in `vibra-ir-v1`.
    ("vibra-native-v1", &["vibra-ir-v1"]),
    // The host provider: the provider trait, the system provider, the in-memory
    // host world, and the audit event. It reads the closed host registry of
    // `vibra-ir-v1`, and the reader's VIBON data for the two documents it owns,
    // the world and the event. It reaches no code generator and no checker.
    // Nexus calls it.
    (
        "vibra-host-v1",
        &["vibra-diagnostics-v1", "vibra-ir-v1", "vibra-syntax-v1"],
    ),
    // The actor kernel is generic over an executor and knows no language, no
    // value layout, and no backend: it needs no other crate (N19).
    ("vibra-actors", &[]),
    // The execution IR sits downstream of checked IR and knows no runtime, no
    // value layout, and no target (docs/roadmap/nexus/decisions.md, N4). Its
    // tests build source origins, which need a span.
    ("vibra-exec", &["vibra-diagnostics", "vibra-ir"]),
    // The lowering is the one crate that knows both the checked IR and the
    // execution IR (docs/roadmap/nexus/design.md, section 1). It reaches no
    // runtime and no checker; its tests build checked programs by hand, whose
    // origins need a span.
    (
        "vibra-lower",
        &["vibra-diagnostics", "vibra-exec", "vibra-ir"],
    ),
    // Nexus owns execution state and reaches the host provider. It does not
    // depend on the execution IR or on a code generator: whatever executes a
    // program's blocks drives it through its transfers (N5).
    (
        "vibra-nexus",
        &["vibra-host-v1", "vibra-ir-v1", "vibra-native-v1"],
    ),
    // The reference stepper joins the two: verified execution IR, run on
    // Nexus with no generated code (N6). It names `vibra-ir` for the traps and
    // integer types of the execution IR, and `vibra-ir-v1` for what Nexus
    // takes: its trap codes, numeric types, and arena kinds. It is a test
    // instrument, and its tests supply a host world and spans.
    (
        "vibra-nexus-eval",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-host-v1",
            "vibra-ir",
            "vibra-ir-v1",
            "vibra-nexus",
        ],
    ),
    // The bridge joins generated code to Nexus: the C ABI, the launcher, and the
    // static archive, and the only crate with `unsafe` (N10). Its normal
    // dependencies are exactly `vibra-host-v1`, `vibra-ir-v1`, and `vibra-nexus`
    // (`the_bridge_carries_no_compiler_ir`): the archive linked into user
    // programs carries no compiler IR. Its tests drive hand-written step
    // functions against the reference stepper, which needs the execution IR
    // and the stepper, and the origins and traps of `vibra-ir` with spans for
    // the programs the stepper runs.
    (
        "vibra-nexus-bridge",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-host-v1",
            "vibra-ir",
            "vibra-ir-v1",
            "vibra-nexus",
            "vibra-nexus-eval",
        ],
    ),
    // The code generator: verified execution IR in, a native object out. It
    // is written against the bridge's contract (the ABI constants, the
    // descriptor types, and the routine table) and is the only crate that
    // names Cranelift (N12). It names `vibra-ir` for the traps and integer
    // types of the execution IR, and `vibra-ir-v1` for one thing: the number
    // the runtime gives a trap. Its tests build spans for the origin table and
    // read the stepper's list of kinds.
    (
        "vibra-codegen",
        &[
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-ir",
            "vibra-ir-v1",
            "vibra-nexus-bridge",
            "vibra-nexus-eval",
        ],
    ),
    // The build driver: toolchain discovery and the link driver (X3-07). It
    // lowers, verifies, generates, and links, so it names the lowering, the
    // execution IR, the generator, and the checked IR it is given. It is not
    // a semantic crate: it reads the environment, starts the linker, and
    // writes files, in one module (`system`). No command depends on it yet.
    // Its tests build a checked program by hand, whose origins need a span.
    (
        "vibra-build",
        &[
            "vibra-codegen",
            "vibra-diagnostics",
            "vibra-exec",
            "vibra-ir",
            "vibra-lower",
        ],
    ),
    // The file-scope adapter, on Windows, Linux, and macOS. It knows no
    // language: it opens files below a held directory handle. Only
    // `vibra-host` and `vibra-workspace` depend on it, and the tests of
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

/// The Vibra crates named in any dependency section of `manifest`.
fn vibra_dependencies(manifest: &toml::Table) -> BTreeSet<String> {
    let mut edges = BTreeSet::new();
    for section in DEPENDENCY_SECTIONS {
        let Some(table) = manifest.get(*section).and_then(toml::Value::as_table) else {
            continue;
        };
        for dependency in table.keys() {
            if dependency.starts_with("vibra-") {
                edges.insert(dependency.clone());
            }
        }
    }
    edges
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

/// The `-v1` crates that stay after the cutover: the contracts the native
/// track is compiled against until package X2-01 of the Nexus plan moves it
/// to the new `vibra-ir`, `vibra-native`, and `vibra-host`.
const NATIVE_TRACK_V1_CRATES: &[&str] = &[
    "vibra-diagnostics-v1",
    "vibra-host-v1",
    "vibra-ir-v1",
    "vibra-native-v1",
    "vibra-syntax-v1",
];

/// The crates of the native track, the only crates outside that set that
/// may depend on one of them.
const NATIVE_TRACK_CRATES: &[&str] = &[
    "vibra-build",
    "vibra-codegen",
    "vibra-exec",
    "vibra-lower",
    "vibra-nexus",
    "vibra-nexus-bridge",
    "vibra-nexus-eval",
];

#[test]
fn the_only_v1_crates_are_the_native_tracks_contracts() {
    let graph = workspace_graph(&workspace_root());
    let v1 = graph
        .keys()
        .filter(|name| name.ends_with("-v1"))
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        v1,
        NATIVE_TRACK_V1_CRATES
            .iter()
            .copied()
            .collect::<BTreeSet<_>>(),
        "the workspace keeps only the `-v1` crates the native track builds on"
    );
    let permitted = NATIVE_TRACK_V1_CRATES
        .iter()
        .chain(NATIVE_TRACK_CRATES)
        .copied()
        .collect::<BTreeSet<_>>();
    for (name, edges) in &graph {
        if edges.iter().any(|edge| edge.ends_with("-v1")) {
            assert!(
                permitted.contains(name.as_str()),
                "`{name}` depends on a `-v1` crate; only the native track may"
            );
        }
    }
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
        for section in DEPENDENCY_SECTIONS {
            let Some(table) = manifest.get(*section).and_then(toml::Value::as_table)
            else {
                continue;
            };
            for (dependency, value) in table {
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
    "vibra-diagnostics-v1",
    "vibra-syntax-v1",
    "vibra-ir-v1",
    "vibra-native-v1",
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

/// Every dependency, of any package, named in any dependency section.
fn all_dependencies(manifest: &toml::Table) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for section in DEPENDENCY_SECTIONS {
        if let Some(table) = manifest.get(*section).and_then(toml::Value::as_table) {
            found.extend(table.keys().cloned());
        }
    }
    found
}

/// The v1 toolchain-owned native code crate, which Nexus calls.
const NATIVE_CRATE: &str = "vibra-native-v1";

#[test]
fn only_nexus_runs_the_v1_native_code() {
    let graph = workspace_graph(&workspace_root());
    let dependents = graph
        .iter()
        .filter(|(_, edges)| edges.contains(NATIVE_CRATE))
        .map(|(name, _)| name.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(
        dependents,
        // Nexus hands the native code a view of its value store (N7).
        BTreeSet::from(["vibra-nexus"]),
        "Nexus calls the v1 native code, and nothing else does"
    );
    let own = graph.get(NATIVE_CRATE).expect("the native crate exists");
    assert_eq!(
        own,
        &BTreeSet::from(["vibra-ir-v1".to_owned()]),
        "the native code depends on the closed tables of `vibra-ir-v1` and on nothing else"
    );
}

/// The v1 host provider crate. Only the native track may call it. The
/// language phases never do: a host operation is bound only by the registry
/// symbol and signature that the checked IR records.
const HOST_CRATE: &str = "vibra-host-v1";

#[test]
fn only_the_native_track_depends_on_the_v1_host_provider() {
    let graph = workspace_graph(&workspace_root());
    let dependents = graph
        .iter()
        .filter(|(_, edges)| edges.contains(HOST_CRATE))
        .map(|(name, _)| name.as_str())
        .collect::<BTreeSet<_>>();
    let permitted = BTreeSet::from([
        // Nexus performs a native program's host operations, and the
        // reference stepper's tests hand it a host world.
        "vibra-nexus",
        // The launcher's `system` profile builds the system provider, and
        // its `harness` profile a world provider.
        "vibra-nexus-bridge",
        "vibra-nexus-eval",
    ]);
    assert!(
        dependents.is_subset(&permitted),
        "{dependents:?} depend on `{HOST_CRATE}`; only {permitted:?} may"
    );
    let own = graph.get(HOST_CRATE).expect("the host crate exists");
    assert_eq!(
        own,
        &BTreeSet::from([
            "vibra-diagnostics-v1".to_owned(),
            "vibra-ir-v1".to_owned(),
            "vibra-syntax-v1".to_owned()
        ]),
        "the host provider reads the registry and the reader's data and nothing above them"
    );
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

/// The test directories whose platform decisions read the file-scope
/// adapter's one capability function, `vibra_fs_scope::supported`.
const CAPABILITY_TEST_DIRECTORIES: &[&str] = &[
    "crates/vibra-host/tests",
    "crates/vibra-workspace/tests",
    "crates/vibra-fs-scope/tests",
    "crates/vibra-cli/tests",
];

/// Row `ATK-capability-one-function`: no test under
/// [`CAPABILITY_TEST_DIRECTORIES`] decides by `cfg!(windows)` or
/// `cfg!(unix)`, in code or prose, so whether the directory driver exists has
/// one answer, `vibra_fs_scope::supported`. A `#[cfg(...)]` attribute that
/// selects how a helper makes an object is not a decision and stays.
#[test]
fn every_platform_decision_of_a_test_reads_the_capability() {
    let root = workspace_root();
    let mut found = Vec::new();
    for directory in CAPABILITY_TEST_DIRECTORIES {
        let mut sources = Vec::new();
        rust_sources(&root.join(directory), &mut sources);
        assert!(!sources.is_empty(), "{directory} holds tests");
        for path in sources {
            let source = std::fs::read_to_string(&path).expect("readable source");
            for (number, line) in source.lines().enumerate() {
                if line.contains("cfg!(windows)") || line.contains("cfg!(unix)") {
                    found.push(format!(
                        "{}:{}: {}",
                        path.display(),
                        number + 1,
                        line.trim()
                    ));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a test decides by platform instead of `vibra_fs_scope::supported()`:\n{}",
        found.join("\n")
    );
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

#[test]
fn the_bridge_carries_no_compiler_ir() {
    let root = workspace_root();
    let manifest =
        read_manifest(&root.join("crates").join(BRIDGE_CRATE).join("Cargo.toml"));
    let section = |name: &str| -> BTreeSet<String> {
        manifest
            .get(name)
            .and_then(toml::Value::as_table)
            .map(|table| table.keys().cloned().collect())
            .unwrap_or_default()
    };
    assert_eq!(
        section("dependencies"),
        BTreeSet::from([
            "vibra-host-v1".to_owned(),
            "vibra-ir-v1".to_owned(),
            "vibra-nexus".to_owned()
        ]),
        "the archive's dependencies are the runtime, the host provider, and the closed registries"
    );
    assert!(section("build-dependencies").is_empty());
    assert!(
        section("dev-dependencies").is_subset(&BTreeSet::from([
            // Itself, for the library feature its tests link under.
            BRIDGE_CRATE.to_owned(),
            "vibra-diagnostics".to_owned(),
            "vibra-exec".to_owned(),
            "vibra-ir".to_owned(),
            "vibra-nexus-eval".to_owned()
        ])),
        "tests may use the stepper, the execution IR, and the origins, traps, \
         and spans its programs take"
    );
    let compiler = [
        "vibra-exec",
        "vibra-lower",
        "vibra-types",
        "vibra-syntax",
        "vibra-syntax-v1",
    ];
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
