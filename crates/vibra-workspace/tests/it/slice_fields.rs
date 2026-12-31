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

use std::collections::BTreeMap;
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
const DIRECTORY_POLICY: &str = "{format = @scopePolicy.v1 family = @filesystem expression = {kind = @fileRule root = @notes prefix = [] depth = @tree actions = [@read] names = {kind = @suffix value = \".txt\"}}}";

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

/// Every leaf's policy hash from `project`, as `vibra_host::policy::hash`
/// gives it (`None` when the leaf's recipe carries no policy).
fn recipe_leaf_policies(project: &Document) -> BTreeMap<String, Option<String>> {
    let targets = list(required(root(project), "targets"));
    let [target] = targets else {
        panic!("the fixture's project has one target");
    };
    let DataValue::Dict(grants) = required(target, "grants").value() else {
        panic!("`grants` is a dict");
    };
    let mut policies = BTreeMap::new();
    for entry in grants {
        let leaf = atom(entry.key()).expect("a leaf atom").to_owned();
        let hash = field(entry.value(), "policy").map(|policy_node| {
            let decoded = policy::decode_value(policy_node).unwrap_or_else(|error| {
                panic!("the recipe's policy for `{leaf}` decodes: {error:?}")
            });
            policy::hash(&decoded)
        });
        policies.insert(leaf, hash);
    }
    policies
}

/// The three computed kinds of one case, from its inputs alone.
struct Computed {
    revision: String,
    library: StdlibIdentity,
    policy: String,
    leaf_policies: BTreeMap<String, Option<String>>,
}

fn computed(case: &str) -> Computed {
    let directory = case_directory(case);
    let snapshot = capture(&directory.join("tree"))
        .unwrap_or_else(|diagnostics| panic!("{case} captures: {diagnostics:?}"));
    let project = data(&directory.join("tree/project.vibon"));
    let leaf_policies = recipe_leaf_policies(&project);
    let policy = leaf_policies
        .get(DIRECTORY_LEAF)
        .and_then(|hash| hash.clone())
        .expect("the directory leaf's recipe carries a policy");
    Computed {
        revision: workspace_revision(&snapshot.revision_records())
            .expect("the revision of the case's tree"),
        library: library(),
        policy,
        leaf_policies,
    }
}

/// What a computed field of an expectation is computed from.
enum Kind {
    /// `auditTrace.revision`.
    Revision,
    /// The `seed` beside a `path`: the declaration the path names, of the
    /// kind its record implies.
    Seed { path: String, kind: &'static str },
    /// A key of `policies`, or a grant's `policy` when the leaf carries one.
    Policy(String),
    /// A grant's `policy` for a provider without a policy (`""`).
    EmptyPolicy,
}

/// One owed computed field of an expectation: where it is, what it is
/// computed from, and what the expectation holds (`None` when absent).
struct Occurrence {
    field: String,
    kind: Kind,
    value: Option<String>,
}

/// Every owed computed field of `document`, a `@targetRun.v2` expectation,
/// enumerated from `computed` (the case's inputs) and the document's event
/// shapes.
fn occurrences(document: &DataNode, computed: &Computed) -> Vec<Occurrence> {
    let trace = required(document, "auditTrace");
    let mut found = vec![Occurrence {
        field: "auditTrace.revision".to_owned(),
        kind: Kind::Revision,
        value: field(trace, "revision").and_then(string).map(str::to_owned),
    }];

    // Owed policy dictionary entries: every distinct policy hash belonging to
    // a leaf that startup acquired (`status: @released`).
    let mut owed_policies: Vec<String> = Vec::new();
    for record in list(required(document, "startup")) {
        if atom(required(record, "status")) == Some("@released")
            && let Some(leaf) = atom(required(record, "binding"))
            && let Some(Some(hash)) = computed.leaf_policies.get(leaf)
            && !owed_policies.contains(hash)
        {
            owed_policies.push(hash.clone());
        }
    }

    let DataValue::Dict(policy_entries) = required(trace, "policies").value() else {
        panic!("`auditTrace.policies` is a dict");
    };
    let mut seen_policy_keys = Vec::new();
    for (index, entry) in policy_entries.iter().enumerate() {
        let key = string(entry.key()).map(str::to_owned);
        if let Some(hash) = &key {
            seen_policy_keys.push(hash.clone());
        }
        let kind = match owed_policies.get(index) {
            Some(expected_hash) => Kind::Policy(expected_hash.clone()),
            None => Kind::EmptyPolicy,
        };
        found.push(Occurrence {
            field: format!("auditTrace.policies[{index}].key"),
            kind,
            value: key,
        });
    }
    for owed in &owed_policies {
        if policy_entries.is_empty() || !seen_policy_keys.contains(owed) {
            // Only add a missing-entry occurrence if the dict had fewer
            // entries than owed policies (a wrong key in place was already
            // recorded at `auditTrace.policies[{index}].key`).
            if policy_entries.len() < owed_policies.len() {
                found.push(Occurrence {
                    field: "auditTrace.policies".to_owned(),
                    kind: Kind::Policy(owed.clone()),
                    value: None,
                });
            }
        }
    }

    // Event shapes: every `@startup` event with `status: @acquired` owes a
    // grant projection; every `@host` event owes a grant projection and
    // seeds on every declared `typeInfo` in `args` and `result`.
    for (index, event) in list(required(trace, "events")).iter().enumerate() {
        let at = format!("auditTrace.events[{index}]");
        match atom(required(event, "kind")) {
            Some("@startup") => {
                if atom(required(event, "status")) == Some("@acquired") {
                    let grant = required(event, "grant");
                    collect_grant(grant, &format!("{at}.grant"), computed, &mut found);
                }
            }
            Some("@host") => {
                let grant = required(event, "grant");
                collect_grant(grant, &format!("{at}.grant"), computed, &mut found);
                if let Some(args) = field(event, "args") {
                    walk_declared_seeds(args, &format!("{at}.args"), &mut found);
                }
                if let Some(result) = field(event, "result") {
                    walk_declared_seeds(result, &format!("{at}.result"), &mut found);
                }
            }
            _ => {}
        }
    }
    found
}

/// Collects owed policy and interface seed fields from a grant projection.
fn collect_grant(
    grant: &DataNode,
    at: &str,
    computed: &Computed,
    found: &mut Vec<Occurrence>,
) {
    let issued_by = required(grant, "issuedBy");
    let leaf = atom(required(issued_by, "leaf"))
        .unwrap_or_else(|| panic!("{at}.issuedBy.leaf is an atom"));
    let expected_policy = computed
        .leaf_policies
        .get(leaf)
        .unwrap_or_else(|| panic!("{at}: leaf `{leaf}` is not in project.vibon"));
    let kind = match expected_policy {
        Some(hash) => Kind::Policy(hash.clone()),
        None => Kind::EmptyPolicy,
    };
    found.push(Occurrence {
        field: format!("{at}.policy"),
        kind,
        value: field(grant, "policy").and_then(string).map(str::to_owned),
    });

    let rights = list(required(grant, "rights"));
    assert!(!rights.is_empty(), "{at}.rights must not be empty");
    for (index, right) in rights.iter().enumerate() {
        let right_at = format!("{at}.rights[{index}]");
        let path = atom(required(right, "path"))
            .unwrap_or_else(|| panic!("{right_at}.path is an atom"))
            .to_owned();
        found.push(Occurrence {
            field: format!("{right_at}.seed"),
            kind: Kind::Seed {
                path,
                kind: "@interface",
            },
            value: field(right, "seed").and_then(string).map(str::to_owned),
        });
    }
}

/// Walks a canonical value tree and collects an owed `@type` seed for every
/// declared type record (`{kind: @declared path: ...}`).
fn walk_declared_seeds(node: &DataNode, at: &str, found: &mut Vec<Occurrence>) {
    match node.value() {
        DataValue::Record(fields) => {
            if field(node, "kind").and_then(atom) == Some("@declared")
                && let Some(path) = field(node, "path").and_then(atom)
            {
                found.push(Occurrence {
                    field: format!("{at}.seed"),
                    kind: Kind::Seed {
                        path: path.to_owned(),
                        kind: "@type",
                    },
                    value: field(node, "seed").and_then(string).map(str::to_owned),
                });
            }
            for field in fields {
                walk_declared_seeds(
                    field.value(),
                    &format!("{at}.{}", field.name()),
                    found,
                );
            }
        }
        DataValue::List(elements) | DataValue::Tuple(elements) => {
            for (index, element) in elements.iter().enumerate() {
                walk_declared_seeds(element, &format!("{at}[{index}]"), found);
            }
        }
        DataValue::Dict(entries) => {
            for (index, entry) in entries.iter().enumerate() {
                walk_declared_seeds(
                    entry.value(),
                    &format!("{at}[{index}].value"),
                    found,
                );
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
        Kind::Policy(hash) => (hash.clone(), "vibra_host::policy::hash"),
        Kind::EmptyPolicy => (String::new(), "provider without a policy"),
        Kind::Seed { path, kind } => {
            let (module, name) = path.rsplit_once('.').expect("a module and a name");
            (
                computed.library.seed(module, kind, name),
                "StdlibIdentity::seed",
            )
        }
    }
}

/// Each owed computed field of `document` that is missing or differs from its
/// function's value, as its field, what the expectation holds, and what the
/// function gives.
fn differences(document: &DataNode, computed: &Computed) -> Vec<String> {
    occurrences(document, computed)
        .into_iter()
        .filter_map(|occurrence| {
            let (expected, function) = recomputed(&occurrence.kind, computed);
            match occurrence.value {
                None => Some(format!(
                    "{}: the expectation omits the field, {function} gives {expected}",
                    occurrence.field
                )),
                Some(actual) if actual != expected => Some(format!(
                    "{}: the expectation holds {actual}, {function} gives {expected}",
                    occurrence.field
                )),
                Some(_) => None,
            }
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
        let found = occurrences(document, &computed);
        let seeds = found
            .iter()
            .filter(|occurrence| {
                matches!(&occurrence.kind, Kind::Seed { path, .. } if path == "@std.fs.DirReadText")
            })
            .collect::<Vec<_>>();
        let hashes = found
            .iter()
            .filter(|occurrence| matches!(occurrence.kind, Kind::Policy(_)))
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
            assert_eq!(
                occurrence.value.as_deref(),
                Some(seed.as_str()),
                "{case}: {}",
                occurrence.field
            );
        }
        for occurrence in hashes {
            assert_eq!(
                occurrence.value.as_deref(),
                Some(hash.as_str()),
                "{case}: {}",
                occurrence.field
            );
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

    // A-08: blanking a policy hash where the leaf's recipe carries a policy
    // (event 2's `@notes` grant) must be reported at that field, even when
    // other occurrences remain intact.
    let blank_policy = text.replacen(
        &format!("policy = \"{}\"", computed.policy),
        "policy = \"\"",
        1,
    );
    assert_ne!(blank_policy, text, "event 2 carries the policy hash");
    let blank_policy_doc = parsed(blank_policy.as_bytes(), "blanked policy copy");
    let blank_diffs = differences(root(&blank_policy_doc), &computed);
    let [blank_diff] = blank_diffs.as_slice() else {
        panic!("one difference for blanked policy: {blank_diffs:#?}");
    };
    assert!(
        blank_diff.starts_with("auditTrace.events[2].grant.policy: "),
        "{blank_diff}"
    );

    // A-08: omitting a repeated seed on an entity reference or declared type
    // must be reported at that field, even when other occurrences remain.
    let target_seed = format!(" seed = \"{seed}\"");
    let first_seed_pos = text.find(&target_seed).expect("first DirReadText seed");
    let second_seed_pos = text[first_seed_pos + target_seed.len()..]
        .find(&target_seed)
        .expect("second DirReadText seed")
        + first_seed_pos
        + target_seed.len();
    let mut missing_grant_seed = text.clone();
    missing_grant_seed
        .replace_range(second_seed_pos..second_seed_pos + target_seed.len(), "");
    let missing_grant_seed_doc =
        parsed(missing_grant_seed.as_bytes(), "missing repeated grant seed");
    let grant_seed_diffs = differences(root(&missing_grant_seed_doc), &computed);
    let [grant_seed_diff] = grant_seed_diffs.as_slice() else {
        panic!("one difference for missing repeated grant seed: {grant_seed_diffs:#?}");
    };
    assert!(
        grant_seed_diff.starts_with("auditTrace.events[3].grant.rights[0].seed: "),
        "{grant_seed_diff}"
    );

    let str_seed = computed.library.seed("@std.str", "@type", "Str");
    let target_type_seed = format!(" seed = \"{str_seed}\"");
    let first_str_pos = text.find(&target_type_seed).expect("first Str seed");
    let second_str_pos = text[first_str_pos + target_type_seed.len()..]
        .find(&target_type_seed)
        .expect("second Str seed")
        + first_str_pos
        + target_type_seed.len();
    let mut missing_type_seed = text.clone();
    missing_type_seed
        .replace_range(second_str_pos..second_str_pos + target_type_seed.len(), "");
    let missing_type_seed_doc =
        parsed(missing_type_seed.as_bytes(), "missing repeated type seed");
    let type_seed_diffs = differences(root(&missing_type_seed_doc), &computed);
    let [type_seed_diff] = type_seed_diffs.as_slice() else {
        panic!("one difference for missing repeated type seed: {type_seed_diffs:#?}");
    };
    assert!(
        type_seed_diff
            .starts_with("auditTrace.events[3].result.typeInfo.arguments[0].seed: "),
        "{type_seed_diff}"
    );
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
        ("invocation = 4u64", "invocation = 3u64"),
        ("parent = 3u64", "parent = 2u64"),
        ("invocation = 6u64", "invocation = 5u64"),
        ("parent = 5u64", "parent = 4u64"),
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
