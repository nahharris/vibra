//! The computed fields of the slice fixture's expectations.
//!
//! The nine `V2-RUNTIME-slice-*` cases are what the executors are compared
//! on, and their `@targetRun.v2` expectations are written from the
//! specification. A chapter sentence gives every field but three kinds: the
//! workspace revision, the identity of a library declaration, and the hash
//! of a recipe's policy. Those three are computed, by `workspace_revision`
//! over the case's tree, by `StdlibIdentity::seed` over the library's
//! package, and by `vibra_host::policy::hash` over the recipe's policy. The
//! tests here compute them again, without running a program, and compare
//! every occurrence in each expectation.
//!
//! The three functions are the ones the trace writer calls, so a defect of
//! theirs would be in an expectation and in every executor alike. One seed
//! and one policy hash are therefore also computed from the preimages the
//! chapters define, with `sha2` and nothing of `vibra-host`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use vibra_host::policy;
use vibra_host::trace::StdlibIdentity;
use vibra_syntax::{DataNode, DataValue, Document, parse_data};
use vibra_workspace::run::{CommandResult, Launch, run_target};
use vibra_workspace::{Expectations, MemoryBudget, decode_world, workspace_revision};

use crate::support::capture;

/// The fixture: one program, varied per case.
const CASES: [&str; 9] = [
    "V2-RUNTIME-slice-reads-twice",
    "V2-RUNTIME-slice-tail-await",
    "V2-RUNTIME-slice-guard-refuses",
    "V2-RUNTIME-slice-exit-guard-replaces",
    "V2-RUNTIME-slice-file-missing",
    "V2-RUNTIME-slice-invalid-path",
    "V2-RUNTIME-slice-required-refused",
    "V2-RUNTIME-slice-optional-absent",
    "V2-RUNTIME-slice-limit-exact",
];

/// The case the limit of memory exhaustion is fixed on.
const READS_TWICE: &str = "V2-RUNTIME-slice-reads-twice";

/// The directory leaf of the fixture's entry.
const DIRECTORY_LEAF: &str = "@notes";

/// The memory budget under which the fixture, with its small file, still
/// ends `ok`: the limit a comparison of memory exhaustion states.
const EXHAUSTION_LIMIT: u64 = 64 * 1024;

/// 03 "The wire form": the canonical bytes of the normalized
/// `@scopePolicy.v1` document of the directory leaf's recipe, on one line,
/// its fields in schema order, with no trailing newline.
const DIRECTORY_POLICY: &str = "{format: @scopePolicy.v1 family: @filesystem expression: {kind: @fileRule root: @notes prefix: [] depth: @tree actions: [@read] names: {kind: @suffix value: \".txt\"}}}";

fn repository() -> PathBuf {
    fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .expect("the repository root")
}

fn case_directory(case: &str) -> PathBuf {
    repository().join("conformance/cases/RUNTIME").join(case)
}

fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A VIBON document that parses, read from `path`.
fn data(path: &Path) -> Document {
    parsed(&read(path), &path.display().to_string())
}

fn parsed(bytes: &[u8], what: &str) -> Document {
    let document = parse_data(None, bytes);
    assert!(
        document.value().is_some(),
        "{what} does not parse: {:?}",
        document.diagnostics()
    );
    document
}

fn root(document: &Document) -> &DataNode {
    document.value().expect("a parsed document")
}

fn field<'a>(node: &'a DataNode, name: &str) -> Option<&'a DataNode> {
    match node.value() {
        DataValue::Record(fields) => fields
            .iter()
            .find(|field| field.name() == name)
            .map(|field| field.value()),
        _ => None,
    }
}

fn required<'a>(node: &'a DataNode, name: &str) -> &'a DataNode {
    field(node, name).unwrap_or_else(|| panic!("the field `{name}` of {node:?}"))
}

fn atom(node: &DataNode) -> Option<&str> {
    match node.value() {
        DataValue::Atom(atom) => Some(atom),
        _ => None,
    }
}

fn string(node: &DataNode) -> Option<&str> {
    match node.value() {
        DataValue::String(text) => Some(text),
        _ => None,
    }
}

fn list(node: &DataNode) -> &[DataNode] {
    match node.value() {
        DataValue::List(elements) => elements,
        _ => panic!("a list: {node:?}"),
    }
}

/// The package of the embedded library, read from its manifest: the anchor
/// of every identity a trace writes for a library declaration.
fn library() -> StdlibIdentity {
    let manifest = data(&repository().join("stdlib/manifest.vibon"));
    let package = required(root(&manifest), "package");
    let text = |name| {
        string(required(package, name))
            .expect("a string")
            .to_owned()
    };
    StdlibIdentity {
        package: text("name"),
        version: text("version"),
    }
}

/// The hash of the policy the directory leaf's recipe holds in `project`,
/// as `vibra_host::policy::hash` gives it.
fn recipe_policy_hash(project: &Document) -> String {
    let targets = list(required(root(project), "targets"));
    let [target] = targets else {
        panic!("the fixture's project has one target");
    };
    let DataValue::Dict(grants) = required(target, "grants").value() else {
        panic!("`grants` is a dict");
    };
    let recipe = grants
        .iter()
        .find(|entry| atom(entry.key()) == Some(DIRECTORY_LEAF))
        .expect("the recipe of the directory leaf")
        .value();
    let decoded = policy::decode_value(required(recipe, "policy"))
        .unwrap_or_else(|error| panic!("the recipe's policy decodes: {error:?}"));
    policy::hash(&decoded)
}

/// The three computed kinds of one case, from its inputs alone.
struct Computed {
    revision: String,
    library: StdlibIdentity,
    policy: String,
}

fn computed(case: &str) -> Computed {
    let directory = case_directory(case);
    let snapshot = capture(&directory.join("tree"))
        .unwrap_or_else(|diagnostics| panic!("{case} captures: {diagnostics:?}"));
    Computed {
        revision: workspace_revision(&snapshot.revision_records())
            .expect("the revision of the case's tree"),
        library: library(),
        policy: recipe_policy_hash(&data(&directory.join("tree/project.vibon"))),
    }
}

/// What a computed field of an expectation is computed from.
enum Kind {
    /// `auditTrace.revision`.
    Revision,
    /// The `seed` beside a `path`: the declaration the path names, of the
    /// kind its record implies.
    Seed { path: String, kind: &'static str },
    /// A key of `policies`, or a grant's `policy`.
    Policy,
}

/// One computed field of an expectation: where it is, and what it holds.
struct Occurrence {
    field: String,
    kind: Kind,
    value: String,
}

/// Every computed field of `document`, a `@targetRun.v2` expectation, in
/// document order.
fn occurrences(document: &DataNode) -> Vec<Occurrence> {
    let trace = required(document, "auditTrace");
    let mut found = vec![Occurrence {
        field: "auditTrace.revision".to_owned(),
        kind: Kind::Revision,
        value: string(required(trace, "revision"))
            .expect("a string")
            .to_owned(),
    }];
    walk(trace, "auditTrace", &mut found);
    found
}

fn walk(node: &DataNode, at: &str, found: &mut Vec<Occurrence>) {
    match node.value() {
        DataValue::Record(fields) => {
            if let (Some(path), Some(seed)) = (field(node, "path"), field(node, "seed"))
            {
                // A type record names a declared type; an entity reference
                // record, which has no `kind`, is the operation interface
                // of a grant's `rights`.
                let kind = match field(node, "kind").map(atom) {
                    Some(Some("@declared")) => "@type",
                    None => "@interface",
                    other => panic!("{at}: a seed in a record of kind {other:?}"),
                };
                found.push(Occurrence {
                    field: format!("{at}.seed"),
                    kind: Kind::Seed {
                        path: atom(path).expect("an atom path").to_owned(),
                        kind,
                    },
                    value: string(seed).expect("a string").to_owned(),
                });
            }
            for field in fields {
                let below = format!("{at}.{}", field.name());
                // The empty string is a provider without a policy.
                match (field.name(), string(field.value())) {
                    ("policy", Some(hash)) if !hash.is_empty() => {
                        found.push(Occurrence {
                            field: below.clone(),
                            kind: Kind::Policy,
                            value: hash.to_owned(),
                        });
                    }
                    _ => {}
                }
                walk(field.value(), &below, found);
            }
        }
        DataValue::List(elements) | DataValue::Tuple(elements) => {
            for (index, element) in elements.iter().enumerate() {
                walk(element, &format!("{at}[{index}]"), found);
            }
        }
        DataValue::Dict(entries) => {
            for (index, entry) in entries.iter().enumerate() {
                if at == "auditTrace.policies" {
                    found.push(Occurrence {
                        field: format!("{at}[{index}].key"),
                        kind: Kind::Policy,
                        value: string(entry.key()).expect("a string key").to_owned(),
                    });
                }
                walk(entry.value(), &format!("{at}[{index}].value"), found);
            }
        }
        _ => {}
    }
}

/// The value `kind` has when computed again from the case's inputs, and the
/// function that computes it.
fn recomputed(kind: &Kind, computed: &Computed) -> (String, &'static str) {
    match kind {
        Kind::Revision => (computed.revision.clone(), "workspace_revision"),
        Kind::Policy => (computed.policy.clone(), "vibra_host::policy::hash"),
        Kind::Seed { path, kind } => {
            let (module, name) = path.rsplit_once('.').expect("a module and a name");
            (
                computed.library.seed(module, kind, name),
                "StdlibIdentity::seed",
            )
        }
    }
}

/// Each computed field of `document` that differs from its function's
/// value, as its field, what the expectation holds, and what the function
/// gives.
fn differences(document: &DataNode, computed: &Computed) -> Vec<String> {
    occurrences(document)
        .into_iter()
        .filter_map(|occurrence| {
            let (expected, function) = recomputed(&occurrence.kind, computed);
            (occurrence.value != expected).then(|| {
                format!(
                    "{}: the expectation holds {}, {function} gives {expected}",
                    occurrence.field, occurrence.value
                )
            })
        })
        .collect()
}

/// `sha256:` and the lower-case hexadecimal SHA-256 of `bytes`.
fn sha256(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        write!(text, "{byte:02x}").expect("a string takes text");
    }
    text
}

/// 02 "Declared types": the identity of the interface `DirReadText` of
/// `@std.fs`, a top-level declaration of the package `package` at
/// `version`, from its preimage.
fn dir_read_text_identity(package: &str, version: &str) -> String {
    let mut bytes = b"vibraDeclarationIdentityV2".to_vec();
    bytes.push(0);
    for part in [package, version, "@std.fs", "", "@interface", "DirReadText"] {
        let length = u64::try_from(part.len()).expect("a length fits 64 bits");
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(part.as_bytes());
    }
    sha256(&bytes)
}

fn is_identity(text: &str) -> bool {
    text.strip_prefix("sha256:").is_some_and(|digits| {
        digits.len() == 64
            && digits
                .bytes()
                .all(|digit| digit.is_ascii_digit() || (b'a'..=b'f').contains(&digit))
    })
}

/// Whether the directory leaf was acquired in the run `document` expects:
/// its startup record is `@released`, as every acquired leaf's is.
fn directory_acquired(document: &DataNode) -> bool {
    list(required(document, "startup")).iter().any(|record| {
        atom(required(record, "binding")) == Some(DIRECTORY_LEAF)
            && atom(required(record, "status")) == Some("@released")
    })
}

/// `text` with one digit of the first `value` in it changed.
fn with_one_digit_changed(text: &str, value: &str) -> String {
    let mut changed = value.to_owned();
    let last = changed.pop().expect("a digit");
    changed.push(if last == '0' { '1' } else { '0' });
    assert!(text.contains(value), "the expectation holds {value}");
    text.replacen(value, &changed, 1)
}

/// The run of `case` in its world under `budget`: its result and its
/// `@targetRun.v2` document.
fn run(case: &str, budget: MemoryBudget) -> (CommandResult, String) {
    let directory = case_directory(case);
    let snapshot = capture(&directory.join("tree"))
        .unwrap_or_else(|diagnostics| panic!("{case} captures: {diagnostics:?}"));
    let world =
        decode_world(Some("world.vibon"), &read(&directory.join("world.vibon")))
            .unwrap_or_else(|diagnostics| {
                panic!("{case}: its world decodes: {diagnostics:?}")
            });
    let outcome = run_target(
        &snapshot,
        None,
        Launch::World(&world),
        budget,
        &Expectations::default(),
    );
    (outcome.result, outcome.document())
}

/// `ATK-slice-computed-fields`. 06 "Semantic reference": "Expected
/// results MUST be written from this specification and MUST NOT be
/// regenerated from a backend's output." No program runs here.
#[test]
fn atk_slice_computed_fields() {
    for case in CASES {
        let computed = computed(case);
        let expectation = data(&case_directory(case).join("target-run.vibon"));
        let document = root(&expectation);

        // Every computed field equals its function's value over the case's
        // inputs.
        let differences = differences(document, &computed);
        assert!(differences.is_empty(), "{case}: {differences:#?}");

        // The seed of `DirReadText` and the hash of the directory leaf's
        // policy, from the chapters' preimages with SHA-256 alone, equal
        // the functions' values.
        let seed = dir_read_text_identity(
            &computed.library.package,
            &computed.library.version,
        );
        let hash = sha256(DIRECTORY_POLICY.as_bytes());
        assert!(is_identity(&seed), "{case}: {seed}");
        assert!(is_identity(&hash), "{case}: {hash}");
        assert_eq!(
            seed,
            computed
                .library
                .seed("@std.fs", "@interface", "DirReadText"),
            "{case}: the seed of DirReadText"
        );
        assert_eq!(
            hash, computed.policy,
            "{case}: the hash of the directory leaf's policy"
        );

        // And they equal the expectation's, wherever it holds them: in the
        // projection of the directory leaf's grant, which a run has exactly
        // when the leaf was acquired.
        let found = occurrences(document);
        let seeds = found
            .iter()
            .filter(|occurrence| {
                matches!(&occurrence.kind, Kind::Seed { path, .. } if path == "@std.fs.DirReadText")
            })
            .collect::<Vec<_>>();
        let hashes = found
            .iter()
            .filter(|occurrence| matches!(occurrence.kind, Kind::Policy))
            .collect::<Vec<_>>();
        assert_eq!(
            !seeds.is_empty(),
            directory_acquired(document),
            "{case}: the seed of DirReadText is written exactly when the leaf was acquired"
        );
        assert_eq!(
            !hashes.is_empty(),
            directory_acquired(document),
            "{case}: the policy hash is written exactly when the leaf was acquired"
        );
        for occurrence in seeds {
            assert_eq!(occurrence.value, seed, "{case}: {}", occurrence.field);
        }
        for occurrence in hashes {
            assert_eq!(occurrence.value, hash, "{case}: {}", occurrence.field);
        }
    }

    // One seed, one policy hash, and the revision, each changed in turn in
    // a copy of one expectation: each change is reported, by its field and
    // alone.
    let computed = computed(READS_TWICE);
    let text =
        String::from_utf8(read(&case_directory(READS_TWICE).join("target-run.vibon")))
            .expect("UTF-8");
    let seed = computed
        .library
        .seed("@std.fs", "@interface", "DirReadText");
    for (value, field) in [
        (&seed, "auditTrace.events[2].grant.rights[0].seed"),
        (&computed.policy, "auditTrace.policies[0].key"),
        (&computed.revision, "auditTrace.revision"),
    ] {
        let changed = parsed(
            with_one_digit_changed(&text, value).as_bytes(),
            "the changed copy",
        );
        let differences = differences(root(&changed), &computed);
        let [difference] = differences.as_slice() else {
            panic!("one difference for {field}: {differences:#?}");
        };
        assert!(
            difference.starts_with(&format!("{field}: ")),
            "{difference}"
        );
    }
}

/// 06 "Activations and memory": "A comparison MUST state the limits
/// and compare like profiles." Under the stated limit the fixture, with its
/// small file, runs whole: startup and both reads fit, so a file many times
/// the limit is refused at the read and nowhere earlier.
#[test]
fn the_exhaustion_limit_admits_the_fixture() {
    let expectation = data(&case_directory(READS_TWICE).join("target-run.vibon"));
    let (result, document) = run(READS_TWICE, MemoryBudget::new(EXHAUSTION_LIMIT));
    assert_eq!(result, CommandResult::Ok, "{document}");
    let observed = parsed(document.as_bytes(), "the run's document");
    assert!(
        root(&observed).decoded_eq(root(&expectation)),
        "under {EXHAUSTION_LIMIT} bytes the run differs from the expectation: {document}"
    );
}

/// 06 "Audit trace": "The startup reads of the recipes come first, in
/// processing order, each an invocation with no parent; the launcher's run
/// of the entry's plan is the next invocation". The fixture has one startup
/// read, so its entry is invocation 2: an expectation that numbers the
/// entry 1, and every invocation of the entry one lower, is not the run's.
#[test]
fn an_expectation_that_numbers_the_entry_one_is_not_the_run() {
    let text =
        String::from_utf8(read(&case_directory(READS_TWICE).join("target-run.vibon")))
            .expect("UTF-8");
    let mut lowered = text.clone();
    for (written, lower) in [
        ("invocation: 4u64", "invocation: 3u64"),
        ("parent: 3u64", "parent: 2u64"),
        ("invocation: 6u64", "invocation: 5u64"),
        ("parent: 5u64", "parent: 4u64"),
    ] {
        assert_eq!(lowered.matches(written).count(), 1, "{written}");
        lowered = lowered.replace(written, lower);
    }
    let (_, document) = run(READS_TWICE, MemoryBudget::DEFAULT);
    let observed = parsed(document.as_bytes(), "the run's document");
    let written = parsed(text.as_bytes(), "the expectation");
    let lowered = parsed(lowered.as_bytes(), "the lowered copy");
    assert!(root(&observed).decoded_eq(root(&written)), "{document}");
    assert!(!root(&observed).decoded_eq(root(&lowered)), "{document}");
}
