//! The corpus observation cache: hermetic keys, hits, misses, and replay.

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use vibra_conformance::cache::{self, cache_enabled, case_key, entry_file};
use vibra_conformance::{CaseStatus, ConformanceRunner, Corpus, standard_dispatcher};

use crate::support::{reader_case, rules, scratch_directory, write};

fn two_reader_cases(tag: &str) -> PathBuf {
    let id_a = format!("V2-SRC-READER-{tag}-a");
    let id_b = format!("V2-SRC-READER-{tag}-b");
    let base = scratch_directory(&format!("cache-{tag}"));
    write(
        &base,
        "rules.tsv",
        &rules(&[(&id_a, "active"), (&id_b, "active")]),
    );
    for id in [&id_a, &id_b] {
        write(
            &base,
            &format!("cases/SRC-READER/{id}/case.toml"),
            &reader_case(id, id),
        );
        write(
            &base,
            &format!("cases/SRC-READER/{id}/input.vibon"),
            &format!("{{tag = \"{tag}-{id}\"}}"),
        );
    }
    base.join("cases")
}

fn run(root: &Path) -> vibra_conformance::RunReport {
    let corpus = Corpus::discover(root).expect("corpus loads");
    ConformanceRunner::new(standard_dispatcher()).run(&corpus)
}

#[test]
fn keys_hash_contents_and_ignore_modification_times() {
    let root = two_reader_cases("keys");
    let corpus = Corpus::discover(&root).expect("corpus loads");
    let case = &corpus.cases()[0];
    let before = case_key(case, None);
    let input = case.directory().join("input.vibon");
    let contents = fs::read(&input).expect("input");
    thread::sleep(Duration::from_millis(20));
    fs::write(&input, &contents).expect("rewrite the same bytes");
    let corpus = Corpus::discover(&root).expect("corpus reloads");
    let after = case_key(&corpus.cases()[0], None);
    assert_eq!(before, after, "a restored file keeps its key");

    fs::write(&input, "{tag = \"changed\"}").expect("change the input");
    let corpus = Corpus::discover(&root).expect("corpus reloads");
    let changed = case_key(&corpus.cases()[0], None);
    assert_ne!(before, changed, "changed contents change the key");
}

#[test]
fn a_second_run_hits_and_one_edited_case_misses_alone() {
    let root = two_reader_cases("hits");
    let first = run(&root);
    assert!(first.is_success(), "{:?}", first.cases());
    if !cache_enabled() {
        let second = run(&root);
        assert_eq!(first.total(), second.total());
        return;
    }
    let corpus = Corpus::discover(&root).expect("corpus loads");
    for case in corpus.cases() {
        assert!(
            entry_file(case, "runner", None).is_file(),
            "cold run stores {}",
            case.manifest().id
        );
    }
    let warm = run(&root);
    assert_eq!(first.cases(), warm.cases());

    let edited = root.join("SRC-READER/V2-SRC-READER-hits-a/input.vibon");
    fs::write(&edited, "{tag = \"edited\"}").expect("edit one case");
    let corpus = Corpus::discover(&root).expect("corpus reloads");
    let case_b = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-SRC-READER-hits-b")
        .expect("case b");
    let key_b_before = case_key(case_b, None);
    let third = run(&root);
    assert!(third.is_success(), "{:?}", third.cases());
    let corpus = Corpus::discover(&root).expect("corpus reloads");
    let case_b = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-SRC-READER-hits-b")
        .expect("case b");
    assert_eq!(case_key(case_b, None), key_b_before);
    assert!(entry_file(case_b, "runner", None).is_file());
}

#[test]
fn a_corrupted_entry_is_a_miss() {
    let root = two_reader_cases("corrupt");
    let _ = run(&root);
    if !cache_enabled() {
        return;
    }
    let corpus = Corpus::discover(&root).expect("corpus loads");
    let case = &corpus.cases()[0];
    let path = entry_file(case, "runner", None);
    assert!(path.is_file(), "an entry was stored");
    fs::write(&path, b"{truncated").expect("corrupt the entry");
    assert!(cache::lookup_runner(case).is_none(), "corrupt is a miss");
    let report = run(&root);
    assert!(report.is_success());
    assert!(
        cache::lookup_runner(case).is_some(),
        "the miss writes a complete entry again"
    );
}

#[test]
fn a_stale_expectation_fails_on_a_cache_hit() {
    let root = two_reader_cases("stale");
    let first = run(&root);
    assert!(first.is_success());
    let manifest = root.join("SRC-READER/V2-SRC-READER-stale-a/case.toml");
    let text = fs::read_to_string(&manifest).expect("manifest");
    fs::write(
        &manifest,
        text.replace("verdict = \"accepted\"", "verdict = \"refuted\""),
    )
    .expect("edit the expectation");
    let corpus = Corpus::discover(&root).expect("corpus reloads");
    let case = corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == "V2-SRC-READER-stale-a")
        .expect("stale case");
    if cache_enabled() {
        assert!(
            cache::lookup_runner(case).is_some(),
            "editing the expectation keeps the observation key"
        );
    }
    let report = run(&root);
    let failed = report.cases().iter().find(|case| {
        case.case_id == "V2-SRC-READER-stale-a"
            && matches!(case.status, CaseStatus::Failed { .. })
    });
    assert!(
        failed.is_some(),
        "a wrong expectation fails on a hit or a miss: {:?}",
        report.cases()
    );
}
