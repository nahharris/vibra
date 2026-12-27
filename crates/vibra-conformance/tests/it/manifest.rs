//! Case manifests, and the corpus layout, rule statuses and snapshot
//! comparisons that need a corpus on disk.

use std::path::Path;

use crate::support::{reader_case, rules, scratch_directory, write};

use vibra_conformance::{
    CaseManifest, CaseStatus, ConformanceOperation, ConformanceProfile,
    ConformanceRunner, Corpus, CorpusError, RuleIndex, Verdict, corpus_root,
    parse_identity, standard_dispatcher,
};

/// A reader manifest with `profile` and `operation` substituted.
fn manifest(id: &str, profile: &str, operation: &str, extra: &str) -> String {
    format!(
        "id = \"{id}\"\nrule = \"{id}\"\nprofile = \"{profile}\"\n\
         operation = \"{operation}\"\n\n[inputs]\ndata = [\"input.vibon\"]\n\n\
         [expect]\nverdict = \"accepted\"\n{extra}"
    )
}

fn error_of(text: &str) -> String {
    CaseManifest::from_str(text)
        .expect_err("the manifest is rejected")
        .to_string()
}

#[test]
fn every_profile_spelling_is_accepted() {
    for spelling in [
        "readerV2",
        "staticV2",
        "interpreterV2",
        "toolingV2",
        "nativeV1",
        "fullV2",
    ] {
        let profile = spelling
            .parse::<ConformanceProfile>()
            .unwrap_or_else(|error| panic!("{spelling}: {error}"));
        assert_eq!(profile.as_str(), spelling);
    }
    assert_eq!(ConformanceProfile::ALL.len(), 6);
}

/// Each operation and the profile it belongs to, from the profile table of
/// `docs/spec/07-diagnostics-and-conformance.md`, "Conformance profiles".
const OWN_PROFILES: &[(&str, &str)] = &[
    ("reader", "readerV2"),
    ("projectDecode", "staticV2"),
    ("sourceGraph", "staticV2"),
    ("resolve", "staticV2"),
    ("workspaceCheck", "staticV2"),
    ("format", "toolingV2"),
    ("query", "toolingV2"),
    ("edit", "toolingV2"),
    ("interpret", "interpreterV2"),
    ("eval", "interpreterV2"),
    ("workspaceRun", "interpreterV2"),
    ("workspaceTest", "interpreterV2"),
    ("workspaceBuild", "nativeV1"),
];

/// The profile `operation` belongs to.
fn own_profile(operation: &str) -> &'static str {
    OWN_PROFILES
        .iter()
        .find(|(name, _)| *name == operation)
        .map(|(_, profile)| *profile)
        .unwrap_or_else(|| panic!("`{operation}` is an operation of the table"))
}

#[test]
fn manifest_the_profile_of_the_operation() {
    for (operation, profile) in OWN_PROFILES {
        let case = CaseManifest::from_str(&manifest_of_operation(operation))
            .unwrap_or_else(|error| panic!("{operation}: {error}"));
        assert_eq!(case.profile.as_str(), *profile, "{operation}");
        assert_eq!(case.operation.profile(), case.profile, "{operation}");
    }
    assert_eq!(OWN_PROFILES.len(), ConformanceOperation::ALL.len());
}

#[test]
fn manifest_the_profile_of_the_operation_in_the_whole_corpus() {
    let corpus = Corpus::discover(vibra_conformance::corpus_root())
        .expect("every case of the corpus loads");
    assert!(!corpus.is_empty());
    for case in &corpus {
        let manifest = case.manifest();
        assert_eq!(
            manifest.profile.as_str(),
            own_profile(manifest.operation.as_str()),
            "{}",
            manifest.id
        );
    }
}

/// `manifest_of_operation(operation)` naming `profile` instead of the
/// operation's own.
fn manifest_naming(operation: &str, profile: &str) -> String {
    manifest_of_operation(operation).replace(
        &format!("profile = \"{}\"", own_profile(operation)),
        &format!("profile = \"{profile}\""),
    )
}

#[test]
fn manifest_another_profile() {
    let error = error_of(&manifest_naming("workspaceCheck", "interpreterV2"));
    assert!(
        error.contains("`workspaceCheck`")
            && error.contains("`staticV2`")
            && error.contains("`interpreterV2`"),
        "{error}"
    );
    // Every operation under every profile that is not its own.
    for (operation, own) in OWN_PROFILES {
        for profile in ConformanceProfile::ALL {
            if profile.as_str() == *own {
                continue;
            }
            let error = error_of(&manifest_naming(operation, profile.as_str()));
            assert!(
                error.contains(&format!("`{operation}`"))
                    && error.contains(&format!("`{own}`")),
                "{operation} under {profile}: {error}"
            );
        }
    }
}

#[test]
fn interpret_is_not_a_case_of_the_full_or_native_profile() {
    for profile in ["fullV2", "nativeV1"] {
        let error = error_of(&manifest_naming("interpret", profile));
        assert!(
            error.contains("`interpret`")
                && error.contains("`interpreterV2`")
                && error.contains(&format!("`{profile}`")),
            "{profile}: {error}"
        );
    }
}

#[test]
fn a_kebab_case_profile_is_an_unknown_profile() {
    let error = error_of(&manifest("V2-SRC-READER-x", "reader-v2", "reader", ""));
    assert!(
        error.contains("unknown conformance profile `reader-v2`"),
        "{error}"
    );
}

/// A manifest of `operation` with the inputs its shape requires.
fn manifest_of_operation(operation: &str) -> String {
    if operation == "workspaceBuild" {
        return include_str!(concat!(
            "../../../../conformance/cases/TOOL/",
            "V2-TOOL-build-default/case.toml"
        ))
        .to_owned();
    }
    let inputs = match operation {
        "reader" => "data = [\"input.vibon\"]",
        "projectDecode" => "project = \"project.vibon\"",
        "interpret" => "source = \"main.vib\"\nentry = '@app.main.main'",
        "format" => {
            "tree = \"workspace\"\nproject = \"workspace/project.vibon\"\n\
             source = \"workspace/src/main.vib\""
        }
        "query" | "eval" => {
            "tree = \"workspace\"\nproject = \"workspace/project.vibon\"\n\
             subject = \"@workspace\""
        }
        "edit" => {
            "tree = \"workspace\"\nproject = \"workspace/project.vibon\"\n\
             operations = \"ops.vibon\""
        }
        _ => "tree = \"workspace\"\nproject = \"workspace/project.vibon\"",
    };
    // An operation outside the table (a misspelling) keeps a profile that
    // parses, so that the operation's own error is the one reported.
    let profile = OWN_PROFILES
        .iter()
        .find(|(name, _)| *name == operation)
        .map_or("readerV2", |(_, profile)| *profile);
    format!(
        "id = \"V2-TOOL-x\"\nrule = \"V2-TOOL-x\"\nprofile = \"{profile}\"\n\
         operation = \"{operation}\"\n\n[inputs]\n{inputs}\n\n\
         [expect]\nverdict = \"accepted\"\n"
    )
}

#[test]
fn every_operation_spelling_is_accepted() {
    let spellings = [
        "reader",
        "projectDecode",
        "sourceGraph",
        "resolve",
        "workspaceCheck",
        "format",
        "query",
        "edit",
        "interpret",
        "eval",
        "workspaceRun",
        "workspaceTest",
        "workspaceBuild",
    ];
    for spelling in spellings {
        let case = CaseManifest::from_str(&manifest_of_operation(spelling))
            .unwrap_or_else(|error| panic!("{spelling}: {error}"));
        assert_eq!(case.operation.as_str(), spelling);
    }
    assert_eq!(
        ConformanceOperation::ALL
            .iter()
            .map(|operation| operation.as_str())
            .collect::<Vec<_>>(),
        spellings
    );
}

/// A public case supplies selectors, never installation or launch options.
/// A syntactically invalid selector still reaches the command as written.
#[test]
fn build_inputs_are_closed_even_for_empty_lists() {
    let case = manifest_of_operation("workspaceBuild");
    let add = |row: &str| case.replace("[inputs]\n", &format!("[inputs]\n{row}\n"));
    for row in [
        "target = 'app'",
        "target = 'host'",
        "triple = 'host'",
        "triple = 'unsupported-triple'",
        "target = '@app'\ntriple = 'host'",
    ] {
        let input = add(row);
        CaseManifest::from_str(&input).unwrap_or_else(|err| panic!("{row}: {err}"));
    }
    for row in [
        "target = ''",
        "triple = ''",
        "target = ['@app']",
        "triple = 7",
        "data = []",
        "include = []",
        "expand = []",
        "arguments = []",
        "source = 'tree/src/app/main.vib'",
        "entry = '@app.main.main'",
        "hostWorld = 'world.vibon'",
        "linker = 'ld'",
        "output = 'program'",
        "fault = 'missingSdk'",
    ] {
        assert!(CaseManifest::from_str(&add(row)).is_err(), "{row}");
    }
    for bad in [
        case.replace("tree/project.vibon", "other/project.vibon"),
        case.replace("tree = \"tree\"\n", ""),
        case.replace("project = \"tree/project.vibon\"\n", ""),
    ] {
        assert!(CaseManifest::from_str(&bad).is_err(), "{bad}");
    }
}

/// Only successful commands can supply a selected target and portable digest
/// in the expectation. An invalid selector has no successful build payload.
#[test]
fn build_expectations_require_all_and_only_the_success_fields() {
    let case = manifest_of_operation("workspaceBuild");
    let (head, _) = case.split_once("[expect]").unwrap();
    let success = "verdict = 'accepted'\ncommandResult = '@command.ok'";
    let refusal = "verdict = 'refuted'\ncommandResult = '@command.invalidInput'";
    let target = "target = '@app'";
    let digest = format!("semanticIdentity = 'sha256:{}'", "a".repeat(64));
    let both = format!("{target}\n{digest}");
    let accepted = |fields: &str| {
        let text = format!("{head}[expect]\n{fields}\n");
        CaseManifest::from_str(&text).is_ok()
    };
    assert!(accepted(&format!("{success}\n{both}")));
    assert!(accepted(refusal));
    assert!(!accepted("verdict = 'refuted'"));
    assert!(!accepted(&format!("verdict = 'accepted'\n{both}")));
    assert!(!accepted(success));
    for partial in [target, digest.as_str()] {
        assert!(!accepted(&format!("{success}\n{partial}")));
        assert!(!accepted(&format!("{refusal}\n{partial}")));
    }
    assert!(!accepted(&format!("{refusal}\n{both}")));
    for bad in ["abcd", "sha256:0", &format!("sha256:{}", "F".repeat(64))] {
        let fields = format!("{success}\n{target}\nsemanticIdentity = '{bad}'");
        assert!(!accepted(&fields), "{bad}");
    }
}

#[test]
fn a_check_case_cannot_request_a_build_or_assert_its_outputs() {
    let case = manifest_of_operation("workspaceCheck");
    for key in ["target = '@app'", "triple = 'host'"] {
        let text = case.replace("[inputs]\n", &format!("[inputs]\n{key}\n"));
        assert!(CaseManifest::from_str(&text).is_err(), "{key}");
    }
    for key in [
        "target = '@app'",
        "commandResult = '@command.ok'",
        &format!("semanticIdentity = 'sha256:{}'", "a".repeat(64)),
    ] {
        let text = format!("{case}{key}\n");
        assert!(CaseManifest::from_str(&text).is_err(), "{key}");
    }
}

#[test]
fn a_kebab_case_operation_is_an_unknown_operation() {
    let error = error_of(&manifest_of_operation("workspace-check"));
    assert!(
        error.contains("unknown conformance operation `workspace-check`"),
        "{error}"
    );
}

#[test]
fn well_formed_identities_are_accepted() {
    for id in ["V2-SRC-READER-x", "V1-PROJECT-x"] {
        CaseManifest::from_str(&manifest(id, "readerV2", "reader", ""))
            .unwrap_or_else(|error| panic!("{id}: {error}"));
    }
    let parts = parse_identity("V2-SRC-READER-x").expect("an identity");
    assert_eq!(
        (parts.version, parts.prefix, parts.suffix),
        ("V2", "SRC-READER", "x")
    );
}

#[test]
fn malformed_identities_are_rejected() {
    for (id, reason) in [
        ("V3-SRC-READER-x", "the version is not `V1` or `V2`"),
        ("V2-SRC-x", "the section prefix is not one of the twenty"),
        (
            "V2-SRC-READER-X",
            "the suffix is not lower-case letters, digits, and hyphens",
        ),
    ] {
        let error = error_of(&manifest(id, "readerV2", "reader", ""));
        assert!(
            error.contains(id) && error.contains(reason),
            "{id}: {error}"
        );
    }
}

#[test]
fn a_case_identity_is_its_rule_or_the_rule_and_a_further_suffix() {
    let case = |id: &str| {
        format!(
            "id = \"{id}\"\nrule = \"V2-SRC-READER-x\"\nprofile = \"readerV2\"\n\
             operation = \"reader\"\n\n[inputs]\ndata = [\"input.vibon\"]\n\n\
             [expect]\nverdict = \"accepted\"\n"
        )
    };
    CaseManifest::from_str(&case("V2-SRC-READER-x-second")).expect("a further suffix");
    for id in [
        "V2-SRC-READER-y",
        "V2-SRC-READER-xy",
        "V2-SRC-READER-x-Second",
    ] {
        let error = error_of(&case(id));
        assert!(error.contains(id), "{id}: {error}");
    }
}

#[test]
fn an_unknown_key_in_expect_is_an_error_naming_the_key() {
    let error = error_of(&manifest(
        "V2-SRC-READER-x",
        "readerV2",
        "reader",
        "extra = true\n",
    ));
    assert!(error.contains("unknown field `extra`"), "{error}");
}

#[test]
fn an_unknown_key_anywhere_is_an_error() {
    let base = manifest("V2-SRC-READER-x", "readerV2", "reader", "");
    for (text, key) in [
        (format!("index = \"x\"\n{base}"), "index"),
        (
            base.replace("[inputs]\n", "[inputs]\nworld = \"w.vibon\"\n"),
            "world",
        ),
        (
            format!(
                "{base}\n[[expect.diagnostics]]\ncode = \"@syntax.invalidForm\"\n\
                 level = \"@error\"\nmessage = \"m\"\nspan = {{ start = 0, end = 1 }}\n"
            ),
            "message",
        ),
        (
            format!(
                "{base}\n[[expect.diagnostics]]\ncode = \"@syntax.invalidForm\"\n\
                 level = \"@error\"\nspan = {{ start = 0, end = 1, width = 1 }}\n"
            ),
            "width",
        ),
    ] {
        let error = error_of(&text);
        assert!(
            error.contains(&format!("unknown field `{key}`")),
            "{key}: {error}"
        );
    }
}

#[test]
fn the_expectation_keys_decode() {
    let text = format!(
        "{}\n[[expect.diagnostics]]\ncode = \"@syntax.unmatchedDelimiter\"\n\
         level = \"@error\"\nsource = \"input.vibon\"\nspan = {{ start = 4, end = 5 }}\n\
         related = [{{ source = \"input.vibon\", span = {{ start = 0, end = 1 }} }}]\n\
         notes = [\"a note\"]\nfixes = []\n",
        manifest(
            "V2-SRC-READER-x",
            "readerV2",
            "reader",
            "tree = \"tree.vibon\"\nformatted = \"formatted.vibon\"\n\
             graph = \"g.vibon\"\nresolved = \"r.vibon\"\ntypes = \"t.vibon\"\n\
             result = \"v.vibon\"\ntestRun = \"run.vibon\"\ntargetRun = \"target.vibon\"\n",
        )
    );
    let case = CaseManifest::from_str(&text).expect("a valid manifest");
    let expect = &case.expectations;
    assert_eq!(expect.verdict, Verdict::Accepted);
    assert_eq!(
        expect
            .snapshots()
            .iter()
            .map(|(key, _)| *key)
            .collect::<Vec<_>>(),
        [
            "tree",
            "formatted",
            "graph",
            "resolved",
            "types",
            "result",
            "testRun",
            "targetRun"
        ]
    );
    let [diagnostic] = expect.diagnostics.as_slice() else {
        panic!("one diagnostic");
    };
    assert_eq!(diagnostic.code.as_atom(), "@syntax.unmatchedDelimiter");
    assert_eq!(diagnostic.source_id.as_deref(), Some("input.vibon"));
    assert_eq!(diagnostic.related.len(), 1);
    assert_eq!(diagnostic.notes, ["a note"]);
    assert_eq!(diagnostic.fixes, Some(Vec::new()));
}

#[test]
fn the_host_event_key_is_camel_case() {
    let text = format!(
        "{}hostEvent = \"@runtime.memoryExhausted\"\n",
        manifest_of_operation("interpret")
    );
    let case = CaseManifest::from_str(&text).expect("a valid manifest");
    assert_eq!(
        case.expectations.host_event.map(|code| code.as_atom()),
        Some("@runtime.memoryExhausted")
    );
    let text = format!(
        "{}host_event = \"@runtime.memoryExhausted\"\n",
        manifest_of_operation("interpret")
    );
    let error =
        CaseManifest::from_str(&text).expect_err("the snake-case key is unknown");
    assert!(
        error.to_string().contains("unknown field `host_event`"),
        "{error}"
    );
}

#[test]
fn a_fix_on_a_code_without_fix_capability_is_rejected() {
    let text = format!(
        "{}\n[[expect.diagnostics]]\ncode = \"@style.casing\"\nlevel = \"@warning\"\n\
         span = {{ start = 0, end = 1 }}\nfixes = [{{ safe = true }}]\n",
        manifest("V2-SRC-READER-x", "readerV2", "reader", "")
    );
    let error = CaseManifest::from_str(&text).expect_err("@none offers no fix");
    assert!(
        error.to_string().contains("fix capability @none"),
        "{error}"
    );
    let text = text.replace("{ safe = true }", "{ safe = true, kind = 1 }");
    let error = CaseManifest::from_str(&text).expect_err("an unknown fix key");
    assert!(error.to_string().contains("kind"), "{error}");
}

#[test]
fn every_verdict_decodes_and_another_is_rejected() {
    for verdict in ["accepted", "refuted", "unknown", "unsupported"] {
        let text = manifest("V2-SRC-READER-x", "readerV2", "reader", "").replace(
            "verdict = \"accepted\"",
            &format!("verdict = \"{verdict}\""),
        );
        let case = CaseManifest::from_str(&text).expect("a verdict");
        assert_eq!(case.expectations.verdict.as_str(), verdict);
    }
    let text = manifest("V2-SRC-READER-x", "readerV2", "reader", "")
        .replace("verdict = \"accepted\"", "verdict = \"passed\"");
    assert!(error_of(&text).contains("unknown verdict `passed`"));
}

#[test]
fn a_level_that_differs_from_the_registry_is_rejected() {
    let text = format!(
        "{}\n[[expect.diagnostics]]\ncode = \"@style.casing\"\nlevel = \"@error\"\n\
         span = {{ start = 0, end = 1 }}\n",
        manifest("V2-SRC-READER-x", "readerV2", "reader", "")
    );
    let error = error_of(&text);
    assert!(
        error.contains("the registry fixes it at @warning"),
        "{error}"
    );
}

#[test]
fn a_code_outside_the_registry_is_rejected() {
    let text = format!(
        "{}\n[[expect.diagnostics]]\ncode = \"@syntax.unmatched-delimiter\"\n\
         level = \"@error\"\nspan = {{ start = 0, end = 1 }}\n",
        manifest("V2-SRC-READER-x", "readerV2", "reader", "")
    );
    assert!(error_of(&text).contains("is not in the registry"));
}

#[test]
fn a_reader_case_declares_exactly_one_document() {
    let two = manifest("V2-SRC-READER-x", "readerV2", "reader", "").replace(
        "data = [\"input.vibon\"]",
        "data = [\"input.vibon\"]\nsource = \"input.vib\"",
    );
    assert!(error_of(&two).contains("exactly one document"));
}

/// The successor of `the_world_path_is_a_relative_vibon_file_of_the_case`:
/// the world path of a case is a relative file of the case, outside the
/// source tree, never absolute and never through a parent. No extension is
/// required.
#[test]
fn the_world_path_is_a_relative_file_of_the_case() {
    let base = manifest_of_operation("workspaceRun");
    let with_world = |world: &str| {
        base.replace(
            "[inputs]\n",
            &format!("[inputs]\nhostWorld = \"{world}\"\n"),
        )
    };

    for accepted in ["world.vibon", "world", "worlds/host"] {
        let case = CaseManifest::from_str(&with_world(accepted))
            .unwrap_or_else(|error| panic!("{accepted}: {error}"));
        assert_eq!(case.inputs.host_world.as_deref(), Some(accepted));
    }

    for refused in [
        "/world.vibon",
        "C:/world.vibon",
        "../world.vibon",
        "workspace/../world.vibon",
        "workspace/world.vibon",
    ] {
        let error = error_of(&with_world(refused));
        assert!(
            error.contains("relative file of the case")
                || error.contains("must not be inside the confined tree"),
            "{refused}: {error}"
        );
    }
}

/// 07 "Case operations and inputs": "`workspaceRun` and `workspaceTest` may name
/// one `@hostWorld.v2` document". Every other operation refuses one, and neither
/// of the two needs one.
#[test]
fn a_host_world_belongs_only_to_run_and_test_cases() {
    for (operation, _) in OWN_PROFILES {
        let without = manifest_of_operation(operation);
        let case = CaseManifest::from_str(&without)
            .unwrap_or_else(|error| panic!("{operation}: {error}"));
        assert_eq!(case.inputs.host_world, None, "{operation}");

        let with =
            without.replace("[inputs]\n", "[inputs]\nhostWorld = \"world.vibon\"\n");
        if ["workspaceRun", "workspaceTest"].contains(operation) {
            let case = CaseManifest::from_str(&with)
                .unwrap_or_else(|error| panic!("{operation}: {error}"));
            assert_eq!(case.inputs.host_world.as_deref(), Some("world.vibon"));
        } else {
            let error = error_of(&with);
            assert!(
                error.contains(&format!("{operation} cases take no hostWorld input")),
                "{operation}: {error}"
            );
        }
    }
}

/// A corpus root `cases` with the rule index beside it.
fn corpus_with(
    rule_rows: &[(&str, &str)],
    cases: &[(&str, String)],
) -> std::path::PathBuf {
    let base = scratch_directory("corpus");
    write(&base, "rules.tsv", &rules(rule_rows));
    std::fs::create_dir_all(base.join("cases")).expect("create the corpus root");
    for (directory, manifest) in cases {
        write(&base, &format!("cases/{directory}/case.toml"), manifest);
        write(&base, &format!("cases/{directory}/input.vibon"), "{}");
    }
    base.join("cases")
}

#[test]
fn a_case_under_its_prefix_directory_loads() {
    let id = "V2-SRC-READER-x";
    let root = corpus_with(
        &[(id, "active")],
        &[(&format!("SRC-READER/{id}"), reader_case(id, id))],
    );
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    assert_eq!(corpus.len(), 1);
    let case = &corpus.cases()[0];
    assert_eq!(case.manifest().id, id);
    assert_eq!(
        case.read_bytes("input.vibon").expect("the input reads"),
        b"{}"
    );
}

#[test]
fn a_case_whose_rule_is_retired_or_absent_fails_the_load_naming_the_case() {
    let id = "V2-SRC-READER-x";
    for (rows, problem) in [
        (vec![(id, "retired")], "retired"),
        (vec![("V2-SRC-READER-other", "active")], "does not list"),
    ] {
        let root =
            corpus_with(&rows, &[(&format!("SRC-READER/{id}"), reader_case(id, id))]);
        let error = Corpus::discover(&root).expect_err("the load fails");
        let message = error.to_string();
        assert!(
            matches!(error, CorpusError::InvalidCase { .. }),
            "{message}"
        );
        assert!(
            message.contains(&format!("case `{id}`")) && message.contains(problem),
            "{message}"
        );
    }
}

#[test]
fn a_case_under_the_wrong_prefix_directory_is_a_corpus_error_naming_both() {
    let id = "V2-SRC-READER-x";
    let root = corpus_with(
        &[(id, "active")],
        &[(&format!("PROJECT/{id}"), reader_case(id, id))],
    );
    let message = Corpus::discover(&root)
        .expect_err("the load fails")
        .to_string();
    assert!(
        message.contains("`PROJECT`") && message.contains("`SRC-READER`"),
        "{message}"
    );
}

#[test]
fn a_case_directory_must_be_named_by_its_identity() {
    let id = "V2-SRC-READER-x";
    let root = corpus_with(
        &[(id, "active")],
        &[("SRC-READER/V2-SRC-READER-y", reader_case(id, id))],
    );
    let message = Corpus::discover(&root)
        .expect_err("the load fails")
        .to_string();
    assert!(message.contains("must equal the case id"), "{message}");
}

#[test]
fn a_case_two_levels_deep_is_found_and_a_stray_entry_is_an_error() {
    let id = "V2-SRC-READER-x";
    let root = corpus_with(
        &[(id, "active")],
        &[(&format!("SRC-READER/{id}"), reader_case(id, id))],
    );
    write(&root, "README.md", "stray");
    let message = Corpus::discover(&root)
        .expect_err("the load fails")
        .to_string();
    assert!(message.contains("only prefix directories"), "{message}");

    let root = corpus_with(&[(id, "active")], &[]);
    std::fs::create_dir_all(root.join("SRC-READER").join(id)).expect("an empty case");
    let message = Corpus::discover(&root)
        .expect_err("the load fails")
        .to_string();
    assert!(message.contains("has no case.toml"), "{message}");
}

#[test]
fn an_empty_corpus_root_loads_as_empty_without_a_rule_index() {
    let root = scratch_directory("empty-corpus");
    let corpus = Corpus::discover(&root).expect("an empty corpus");
    assert!(corpus.is_empty());
}

#[test]
fn the_rule_index_decodes_its_header_and_rows() {
    let index = RuleIndex::parse(&rules(&[
        ("V2-SRC-READER-x", "active"),
        ("V1-PROJECT-y", "retired"),
    ]))
    .expect("a valid index");
    assert_eq!(index.len(), 2);
    assert_eq!(
        index.status("V1-PROJECT-y").map(|status| status.as_str()),
        Some("retired")
    );
    assert!(RuleIndex::parse("identity\tstatus\n").is_err());
    assert!(
        RuleIndex::parse("identity\tstatus\tanchor\nV2-SRC-READER-x\tlive\ta\n")
            .is_err()
    );
    assert!(
        RuleIndex::parse("identity\tstatus\tanchor\nV2-SRC-READER-x\tactive\ta\nV2-SRC-READER-x\tactive\ta\n")
            .is_err()
    );
    assert!(
        RuleIndex::parse("identity\tstatus\tanchor\nV2-SRC-x\tactive\ta\n").is_err()
    );
}

#[test]
fn the_committed_rule_index_has_its_header_and_decodes() {
    let path = vibra_conformance::workspace_root().join("conformance/rules.tsv");
    let text = std::fs::read_to_string(&path).expect("the rule index exists");
    assert!(text.starts_with("identity\tstatus\tanchor\n"), "{text:?}");
    RuleIndex::parse(&text).expect("it decodes");
}

/// 06 "Host world": the shipped launcher has no user-selectable world, and
/// conformance never launches on the process.
#[test]
fn the_handler_constructs_no_system_launch() {
    let mut pending =
        vec![std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
    let mut searched = 0;
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("a source directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).expect("a source file");
                assert!(!text.contains("Launch::System"), "{}", path.display());
                searched += 1;
            }
        }
    }
    assert!(searched > 0);
}

/// 07 "Persistent observations": a `targetRun` snapshot is compared as a
/// decoded value whose startup failures are compared without their message.
/// The hello run and the refused run match their hand-written observations,
/// the refused one with another message, and one changed byte of the hello
/// run's stdout is a mismatch.
#[test]
fn the_target_run_observation_is_compared_without_failure_messages() {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("create a case directory");
        for entry in std::fs::read_dir(from).expect("a case directory reads") {
            let path = entry.expect("a directory entry").path();
            let target = to.join(path.file_name().expect("a file name"));
            if path.is_dir() {
                copy(&path, &target);
            } else {
                std::fs::copy(&path, &target).expect("copy a case file");
            }
        }
    }
    let ids = ["V2-RUNTIME-run-hello", "V2-RUNTIME-run-required-refused"];
    let committed = Corpus::discover(corpus_root()).expect("the corpus loads");
    let base = scratch_directory("target-run");
    let mut rows = Vec::new();
    for id in ids {
        let case = committed
            .cases()
            .iter()
            .find(|case| case.manifest().id == id)
            .expect("the case is in the corpus");
        rows.push(case.manifest().rule.clone());
        copy(case.directory(), &base.join("cases/RUNTIME").join(id));
    }
    let rows: Vec<(&str, &str)> =
        rows.iter().map(|rule| (rule.as_str(), "active")).collect();
    write(&base, "rules.tsv", &rules(&rows));
    let edit = |id: &str, from: &str, to: &str| {
        let path = base.join("cases/RUNTIME").join(id).join("target-run.vibon");
        let text = std::fs::read_to_string(&path).expect("the observation reads");
        let changed = text.replacen(from, to, 1);
        assert_ne!(changed, text, "{id} writes `{from}`");
        std::fs::write(&path, changed).expect("write the observation");
    };
    let statuses = || {
        let corpus = Corpus::discover(base.join("cases")).expect("the copy loads");
        ConformanceRunner::new(standard_dispatcher())
            .run(&corpus)
            .cases()
            .iter()
            .map(|case| (case.case_id.clone(), case.status.clone()))
            .collect::<Vec<_>>()
    };
    edit(
        "V2-RUNTIME-run-required-refused",
        "message: \"the directory /missing is absent\"",
        "message: \"another text for a person\"",
    );
    for (id, status) in statuses() {
        assert_eq!(status, CaseStatus::Passed, "{id}");
    }
    edit("V2-RUNTIME-run-hello", "values: [104u8", "values: [105u8");
    let statuses = statuses();
    assert!(
        statuses
            .iter()
            .any(|(id, status)| id == "V2-RUNTIME-run-hello"
                && matches!(status, CaseStatus::Failed { reason }
                if reason.contains("targetRun snapshot mismatch"))),
        "{statuses:?}"
    );
}

/// A manifest of `operation` under its own profile with `inputs` and
/// `expect` lines.
fn keyed(operation: &str, inputs: &str, expect: &str) -> String {
    format!(
        "id = \"V2-TOOL-x\"\nrule = \"V2-TOOL-x\"\nprofile = \"{}\"\n\
         operation = \"{operation}\"\n\n[inputs]\n\
         tree = \"workspace\"\nproject = \"workspace/project.vibon\"\n{inputs}\n\n\
         [expect]\nverdict = \"accepted\"\n{expect}",
        own_profile(operation)
    )
}

/// Q30, Q31: a `query` case names `subject`, `include`, and `expand`, and
/// expects `query` and `index`; an `eval` case names `subject` and
/// `arguments` under `interpreterV2` and expects `eval` or, for a result
/// that cannot be shown, `observationError`; an `edit` case
/// names `operations` under `toolingV2` and expects `edit`.
#[test]
fn manifest_keys_of_query_eval_and_edit_decode() {
    let query = CaseManifest::from_str(&keyed(
        "query",
        "subject = \"src/app/main.vib:12\"\ninclude = [\"syntax\", \"type\"]\n\
         expand = [\"references\"]",
        "query = \"expected/query.vibon\"\nindex = \"expected/index.vibon\"",
    ))
    .expect("a query case decodes");
    assert_eq!(query.operation, ConformanceOperation::Query);
    assert_eq!(query.inputs.subject.as_deref(), Some("src/app/main.vib:12"));
    assert_eq!(query.inputs.include, ["syntax", "type"]);
    assert_eq!(query.inputs.expand, ["references"]);
    assert_eq!(
        query.expectations.query.as_deref(),
        Some("expected/query.vibon")
    );
    assert_eq!(
        query.expectations.index.as_deref(),
        Some("expected/index.vibon")
    );
    assert_eq!(
        query.expectations.snapshots(),
        [
            ("query", "expected/query.vibon"),
            ("index", "expected/index.vibon")
        ]
    );

    let eval = CaseManifest::from_str(&keyed(
        "eval",
        "subject = \"@app.math.double\"\narguments = [\"args/one.vibon\"]",
        "eval = \"expected/value.vibon\"",
    ))
    .expect("an eval case decodes");
    assert_eq!(eval.profile, ConformanceProfile::InterpreterV2);
    assert_eq!(eval.inputs.arguments, ["args/one.vibon"]);
    assert_eq!(
        eval.expectations.eval.as_deref(),
        Some("expected/value.vibon")
    );

    let unobservable = CaseManifest::from_str(&keyed(
        "eval",
        "subject = \"@app.math.hidden\"",
        "observationError = \"expected/error.vibon\"",
    ))
    .expect("an eval case of a result that cannot be shown decodes");
    assert_eq!(unobservable.expectations.eval, None);
    assert_eq!(
        unobservable.expectations.snapshots(),
        [("observationError", "expected/error.vibon")]
    );

    let edit = CaseManifest::from_str(&keyed(
        "edit",
        "operations = \"ops.vibon\"",
        "edit = \"expected/edit.vibon\"",
    ))
    .expect("an edit case decodes");
    assert_eq!(edit.profile, ConformanceProfile::ToolingV2);
    assert_eq!(edit.inputs.operations.as_deref(), Some("ops.vibon"));
    assert_eq!(
        edit.expectations.edit.as_deref(),
        Some("expected/edit.vibon")
    );
}

/// 07 "Conformance profiles": a case naming another profile than its
/// operation's is malformed; and a key of one operation is refused on
/// another, a required key missing is refused, and an input file outside
/// the case or not a `.vibon` document is refused.
#[test]
fn manifest_keys_belong_to_their_operations() {
    let wrong = keyed("eval", "subject = \"@app.math.double\"", "")
        .replace("profile = \"interpreterV2\"", "profile = \"toolingV2\"");
    let error = error_of(&wrong);
    assert!(
        error.contains("`eval`") && error.contains("`interpreterV2`"),
        "{error}"
    );

    for (operation, inputs, expect, needle) in [
        (
            "workspaceCheck",
            "subject = \"@workspace\"",
            "",
            "`subject`",
        ),
        (
            "eval",
            "subject = \"@a\"\ninclude = [\"type\"]",
            "",
            "`include`",
        ),
        (
            "query",
            "subject = \"@a\"\narguments = [\"a.vibon\"]",
            "",
            "`arguments`",
        ),
        (
            "query",
            "subject = \"@a\"\noperations = \"ops.vibon\"",
            "",
            "`operations`",
        ),
        ("workspaceCheck", "entry = '@app.main.main'", "", "`entry`"),
        (
            "eval",
            "subject = \"@a\"\nentry = '@app.main.main'",
            "",
            "`entry`",
        ),
        ("query", "", "", "requires the `subject`"),
        ("eval", "", "", "requires the `subject`"),
        ("edit", "", "", "requires the `operations`"),
        (
            "edit",
            "operations = \"../ops.vibon\"",
            "",
            "relative `.vibon`",
        ),
        ("edit", "operations = \"ops.json\"", "", "relative `.vibon`"),
        (
            "eval",
            "subject = \"@a\"\narguments = [\"/abs.vibon\"]",
            "",
            "relative `.vibon`",
        ),
        ("query", "subject = \"\"", "", "empty"),
        (
            "query",
            "subject = \"@a\"",
            "eval = \"v.vibon\"",
            "`eval` expectation",
        ),
        (
            "edit",
            "operations = \"ops.vibon\"",
            "query = \"q.vibon\"",
            "`query` expectation",
        ),
        (
            "eval",
            "subject = \"@a\"",
            "edit = \"e.vibon\"",
            "`edit` expectation",
        ),
        (
            "workspaceCheck",
            "",
            "index = \"i.vibon\"",
            "`index` expectation",
        ),
        (
            "query",
            "subject = \"@a\"",
            "observationError = \"o.vibon\"",
            "`observationError` expectation",
        ),
        (
            "workspaceCheck",
            "",
            "observationError = \"o.vibon\"",
            "`observationError` expectation",
        ),
        (
            "eval",
            "subject = \"@a\"",
            "eval = \"v.vibon\"\nobservationError = \"o.vibon\"",
            "at most one of `eval` and `observationError`",
        ),
    ] {
        let error = error_of(&keyed(operation, inputs, expect));
        assert!(
            error.contains(needle),
            "{operation} {inputs} {expect}: {error}"
        );
    }
}

/// The `edit`, `query`, and `eval` handlers run their cases: the `edit`
/// handler plans a `format` of an empty module, which plans, and a subject
/// that names no function is invalid input to `eval`.
#[test]
fn the_new_handlers_run_their_cases() {
    let project = "{format: @project.v2 package: {name: \"hello\" version: \"0.1.0\"} \
                   targets: [{name: @app kind: @lib root: \"src/app\"}] dependencies: [:]}";
    let cases = [
        (
            "V2-TOOL-query-x",
            "query",
            "subject = \"@workspace\"",
            "accepted",
        ),
        (
            "V2-TOOL-edit-x",
            "edit",
            "operations = \"ops.vibon\"",
            "accepted",
        ),
        ("V2-TOOL-eval-x", "eval", "subject = \"@app.f\"", "refuted"),
    ];
    let rows = cases.map(|(id, ..)| (id, "active"));
    let manifests = cases.map(|(id, operation, inputs, verdict)| {
        (
            format!("TOOL/{id}"),
            keyed(operation, inputs, "")
                .replace("V2-TOOL-x", id)
                .replace(
                    "verdict = \"accepted\"",
                    &format!("verdict = \"{verdict}\""),
                ),
        )
    });
    let listed = manifests
        .iter()
        .map(|(directory, manifest)| (directory.as_str(), manifest.clone()))
        .collect::<Vec<_>>();
    let root = corpus_with(&rows, &listed);
    for (directory, _) in &manifests {
        write(
            &root,
            &format!("{directory}/workspace/project.vibon"),
            project,
        );
        write(
            &root,
            &format!("{directory}/workspace/src/app/main.vib"),
            "",
        );
        write(
            &root,
            &format!("{directory}/ops.vibon"),
            "[{kind: @format path: \"src/app/main.vib\"}]",
        );
    }
    let corpus = Corpus::discover(&root).expect("the corpus loads");
    let runner = ConformanceRunner::new(standard_dispatcher());
    for case in &corpus {
        let report = runner.run_case(case);
        assert_eq!(report.status, CaseStatus::Passed, "{}", report.case_id);
    }
    assert_eq!(corpus.len(), 3);
}

/// The seams of step 02: every derived operation kind driven through the
/// `edit` handler is planned through the operation table of
/// `vibra_workspace::edit`, and none answers unavailable. The empty plan is
/// no operation of the table: it is refuted as invalid input, with no
/// payload.
#[test]
fn every_edit_kind_is_planned_through_the_table() {
    use vibra_workspace::edit::Operation;
    use vibra_workspace::edit::plan::AtomText;
    use vibra_workspace::{Discovery, WorkspaceCapture};
    let root = scratch_directory("edit-table");
    write(
        &root,
        "project.vibon",
        "{format: @project.v2 package: {name: \"hello\" version: \"0.1.0\"} \
         targets: [{name: @app kind: @lib root: \"src/app\"}] dependencies: [:]}",
    );
    write(&root, "src/app/main.vib", "");
    let capture = WorkspaceCapture::capture(&root, Discovery::Exact);
    let subject = AtomText::parse("@app.main").expect("an atom");
    // `rename` is planned (step 30): a module is no renameable identity.
    let renamed = vibra_conformance::edit::answer(
        &capture,
        &[Operation::Rename {
            subject: subject.clone(),
            name: "other".to_owned(),
        }],
    )
    .expect("an observation");
    assert_eq!(renamed.verdict, Verdict::Refuted);
    // `fix` is planned (step 32): no safe fix applies in an empty module.
    let fixed =
        vibra_conformance::edit::answer(&capture, &[Operation::Fix { subject }])
            .expect("an observation");
    assert_eq!(fixed.verdict, Verdict::Refuted);
    // `imports` is planned (step 31): an empty module has nothing to organize.
    let organized = vibra_conformance::edit::answer(
        &capture,
        &[Operation::Imports {
            path: "src/app/main.vib".to_owned(),
        }],
    )
    .expect("an observation");
    assert_eq!(organized.verdict, Verdict::Accepted);
    // `format` is planned (step 34): an empty module prints as it is.
    let formatted = vibra_conformance::edit::answer(
        &capture,
        &[Operation::Format {
            path: "src/app/main.vib".to_owned(),
        }],
    )
    .expect("an observation");
    assert_eq!(formatted.verdict, Verdict::Accepted);
    let empty = vibra_conformance::edit::answer(&capture, &[]).expect("an observation");
    assert_eq!(empty.verdict, Verdict::Refuted);
    assert!(empty.edit.is_none(), "{empty:?}");
}

/// An `interpret` manifest with `expect` lines after its verdict.
fn interpreted(expect: &str) -> String {
    format!(
        "id = \"V2-TOOL-x\"\nrule = \"V2-TOOL-x\"\nprofile = \"interpreterV2\"\n\
         operation = \"interpret\"\n\n[inputs]\nsource = \"main.vib\"\n\
         entry = '@app.main.main'\n\n\
         [expect]\nverdict = \"accepted\"\n{expect}"
    )
}

/// `docs/spec/07-diagnostics-and-conformance.md`, "Case operations and
/// inputs": an `interpret` case whose result cannot be shown expects
/// `@tool.unsupportedValue` and no `result`, a shown one its `result`; a case
/// that states both is malformed.
#[test]
fn interpret_states_a_result_or_an_unshowable_value() {
    let unshowable = "[[expect.diagnostics]]\ncode = \"@tool.unsupportedValue\"\n\
                      level = \"@error\"\nsource = \"main.vib\"\n\
                      span = { start = 0, end = 4 }\n";
    let shown = "result = \"result.vibon\"\n";
    let manifest = CaseManifest::from_str(&interpreted(unshowable))
        .expect("an unshowable expectation decodes");
    assert_eq!(manifest.expectations.result, None);
    assert_eq!(manifest.expectations.diagnostics.len(), 1);
    let manifest = CaseManifest::from_str(&interpreted(shown))
        .expect("a shown expectation decodes");
    assert_eq!(
        manifest.expectations.result.as_deref(),
        Some("result.vibon")
    );
    let error = error_of(&interpreted(&format!("{shown}{unshowable}")));
    assert!(
        error.contains("at most one of `result` and `@tool.unsupportedValue`"),
        "{error}"
    );
}

/// 07 "Case operations and inputs": an `interpret` case names its root with
/// `entry`, an atom of `@app.main` and one more part, the function's name. A
/// case without it, or whose atom names no function of that module, is
/// malformed.
#[test]
fn an_interpret_case_names_its_entry() {
    let case = CaseManifest::from_str(&manifest_of_operation("interpret"))
        .expect("an interpret case decodes");
    assert_eq!(case.inputs.entry.as_deref(), Some("@app.main.main"));
    let missing =
        manifest_of_operation("interpret").replace("entry = '@app.main.main'\n", "");
    assert!(
        error_of(&missing).contains("requires the `entry`"),
        "{}",
        error_of(&missing)
    );
    for entry in [
        "@app.main",
        "@app.main.",
        "@app.other.main",
        "@app.main.Type.member",
        "app.main.main",
        "@app.main.endfn",
        "",
    ] {
        let text = manifest_of_operation("interpret")
            .replace("'@app.main.main'", &format!("'{entry}'"));
        let error = error_of(&text);
        assert!(error.contains("`entry`"), "{entry}: {error}");
    }
}
