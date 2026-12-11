//! Referential integrity of the index (Q66; `docs/spec/05-tooling.md`,
//! "Index records"). The index is a relation, and a reference's `from` is a
//! foreign key: every value it takes is an identity that a record of the
//! same index states, a record of `declarations` (`id`), an index
//! implementation record (`id`, the block's identity), or an entry of its
//! `members` (`id`, the identity of the member or choice). The test reads
//! the index of every corpus tree that has one and of `examples/gate`, and
//! lists every `from` that no record states.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use vibra_conformance::{Corpus, corpus_root};
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{Expand, Include, QueryOptions, query};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::support::workspace_root;

/// The stack of the thread the walk runs on, the conformance runner's: a
/// corpus tree nests 1,025 levels deep.
const STACK: usize = 64 * 1024 * 1024;

/// The most workers that read the trees: the index of a tree takes about
/// three seconds in a debug build, and the corpus holds over 1,300 trees.
const WORKERS: usize = 8;

/// The field `name` of the object `value`, if it has one.
fn field<'j>(value: &'j Json, name: &str) -> Option<&'j Json> {
    match value {
        Json::Object(fields) => fields
            .iter()
            .find(|(field, _)| field == name)
            .map(|(_, value)| value),
        _ => None,
    }
}

/// The elements of the list field `name` of `value`; none when it is no
/// list.
fn list<'j>(value: &'j Json, name: &str) -> &'j [Json] {
    match field(value, name) {
        Some(Json::Array(items)) => items,
        _ => &[],
    }
}

/// The string field `name` of `value`.
fn string(value: &Json, name: &str) -> Option<String> {
    match field(value, name) {
        Some(Json::String(text)) => Some(text.clone()),
        _ => None,
    }
}

/// The index of the tree at `root`, captured as a project root: the JSON
/// form `query @workspace --include index` states, or `None` where the
/// query answers no index (a capture fault, a module that does not parse).
fn index(root: &Path) -> Option<Json> {
    let capture = WorkspaceCapture::capture(root, Discovery::Exact);
    let options = QueryOptions {
        include: vec![Include::Index],
        expand: Vec::<Expand>::new(),
    };
    let payload = query(&capture, "@workspace", &options).ok()?.payload();
    let index = field(field(&payload, "metadata")?, "index")?;
    field(index, "format").is_some().then(|| index.clone())
}

/// The identities the records of `index` state: each declaration's `id`,
/// each implementation record's `id`, and the `id` of each entry of its
/// `members`.
fn stated(index: &Json) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for record in list(index, "declarations") {
        found.extend(string(record, "id"));
    }
    for record in list(index, "implementations") {
        found.extend(string(record, "id"));
        for entry in list(record, "members") {
            found.extend(string(entry, "id"));
        }
    }
    found
}

/// The findings of the index of `root`: each entry of an implementation's
/// `members` whose `id` is not its block's `id`, `.`, and a name, and each
/// reference whose `from` no record states, as
/// `<from> <source>:<start>-<end> <written>`.
fn findings(root: &Path, index: &Json) -> Vec<String> {
    let mut found = Vec::new();
    for record in list(index, "implementations") {
        let block = string(record, "id");
        for entry in list(record, "members") {
            let id = string(entry, "id");
            let joined = block.as_deref().zip(id.as_deref()).is_some_and(|(block, id)| {
                id.strip_prefix(block)
                    .and_then(|rest| rest.strip_prefix('.'))
                    .is_some_and(|name| !name.is_empty() && !name.contains('.'))
            });
            if !joined {
                found.push(format!(
                    "{}: the entry {id:?} is no member of its block {block:?}",
                    root.display()
                ));
            }
        }
    }
    let stated = stated(index);
    found.extend(list(index, "references").iter().filter_map(|reference| {
        let from = string(reference, "from")?;
        if stated.contains(&from) {
            return None;
        }
        let source = field(reference, "source");
        let part = |name: &str| {
            source
                .and_then(|source| field(source, name))
                .map_or_else(String::new, ToString::to_string)
        };
        Some(format!(
            "{}: {from} {}:{}-{} {}",
            root.display(),
            part("sourceId"),
            part("start"),
            part("end"),
            string(reference, "written").unwrap_or_default(),
        ))
    }));
    found
}

/// The tree of every corpus case that declares one, and `examples/gate`.
fn trees() -> Vec<PathBuf> {
    let corpus = Corpus::discover(corpus_root()).expect("the corpus loads");
    let mut trees = corpus
        .cases()
        .iter()
        .filter_map(|case| case.tree_directory().expect("a case's tree"))
        .collect::<Vec<_>>();
    trees.sort();
    trees.dedup();
    trees.push(workspace_root().join("examples/gate"));
    trees
}

/// What the walk of one worker saw: the indexes read, the references
/// inside an `impl` block, and the findings.
#[derive(Default)]
struct Seen {
    indexes: usize,
    inside_blocks: usize,
    findings: Vec<String>,
}

/// The walk of one worker: the trees of `trees` it takes from `next`.
fn walk(trees: &[PathBuf], next: &AtomicUsize) -> Seen {
    let mut seen = Seen::default();
    while let Some(root) = trees.get(next.fetch_add(1, Ordering::Relaxed)) {
        let Some(index) = index(root) else {
            continue;
        };
        seen.indexes += 1;
        seen.inside_blocks += list(&index, "references")
            .iter()
            .filter(|reference| string(reference, "from").is_some_and(|from| from.contains('.')))
            .count();
        seen.findings.extend(findings(root, &index));
    }
    seen
}

/// `V2-TOOL-index-referential-integrity`: in the index of every corpus tree
/// that has one and of `examples/gate`, every reference's `from` is an
/// identity a record of the same index states, inside an `impl` block as
/// everywhere else, and each entry of an implementation's `members` is a
/// member of its block by identity.
#[test]
fn every_from_names_an_identity_a_record_states() {
    let trees = trees();
    let next = AtomicUsize::new(0);
    let mut seen = Seen::default();
    std::thread::scope(|scope| {
        let count = std::thread::available_parallelism()
            .map_or(1, std::num::NonZeroUsize::get)
            .min(WORKERS);
        let workers = (0..count)
            .map(|_| {
                std::thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, || walk(&trees, &next))
                    .expect("a worker starts")
            })
            .collect::<Vec<_>>();
        for worker in workers {
            let part = worker.join().expect("a worker ends");
            seen.indexes += part.indexes;
            seen.inside_blocks += part.inside_blocks;
            seen.findings.extend(part.findings);
        }
    });
    seen.findings.sort();
    eprintln!(
        "{} trees, {} indexes read; {} references inside an impl block",
        trees.len(),
        seen.indexes,
        seen.inside_blocks
    );
    assert!(seen.indexes > 1, "no index was read");
    assert!(seen.inside_blocks > 0, "no reference lies inside an impl block");
    assert!(
        seen.findings.is_empty(),
        "{} findings:\n{}",
        seen.findings.len(),
        seen.findings.join("\n")
    );
}