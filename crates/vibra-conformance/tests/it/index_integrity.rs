//! Referential integrity of the index (Q66; `docs/spec/05-tooling.md`,
//! "Index records"). The index is a relation, and every field whose value
//! is a declaration's identity is a foreign key: every identity the index
//! states that names something of the local package (`from`, `to`,
//! `owner`, `callee`, `member`, `contract`, `selected`, the `seed` of a
//! type, an interface key, or a row's entity) is an identity that a record
//! of the same index states, a record of `declarations` (`id`), an index
//! implementation record (`id`, the block's identity), or an entry of its
//! `members` (`id`, the identity of the member or choice). An identity of
//! another package is outside it. A declaration is of the local package as
//! the index decides it: resolution lists it in a module of a unit with no
//! package. The test reads the index of every corpus tree that has one and
//! of `examples/gate`, and lists every such identity that no record states.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use vibra_conformance::{Corpus, corpus_root};
use vibra_resolve::resolve;
use vibra_workspace::query::subject::Json;
use vibra_workspace::query::{Expand, Include, QueryOptions, query};
use vibra_workspace::{Discovery, WorkspaceCapture, resolve_input};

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
/// query answers no index (a capture fault, a module that does not parse),
/// with the identity of every declaration of the local package resolution
/// lists, the members of `impl` blocks included.
fn index(root: &Path) -> Option<(Json, BTreeSet<String>)> {
    let capture = WorkspaceCapture::capture(root, Discovery::Exact);
    let options = QueryOptions {
        include: vec![Include::Index],
        expand: Vec::<Expand>::new(),
    };
    let payload = query(&capture, "@workspace", &options).ok()?.payload();
    let index = field(field(&payload, "metadata")?, "index")?;
    field(index, "format")?;
    let snapshot = capture.snapshot()?;
    let local = snapshot
        .units()
        .iter()
        .filter(|unit| unit.package().is_none())
        .flat_map(|unit| unit.modules().iter().map(|module| module.source_id()))
        .collect::<BTreeSet<_>>();
    let resolution = resolve(&resolve_input(snapshot).ok()?);
    let declared = resolution
        .declarations()
        .iter()
        .filter(|declaration| local.contains(declaration.source_id()))
        .map(|declaration| declaration.identity().as_str().to_owned())
        .collect();
    Some((index.clone(), declared))
}

/// Whether `text` is spelled as an identity: `sha256:`, 64 hex digits, and
/// for a member of an `impl` block `.` and a name.
fn is_identity(text: &str) -> bool {
    text.strip_prefix("sha256:").is_some_and(|rest| {
        let (digest, name) = rest.split_once('.').unwrap_or((rest, "x"));
        digest.len() == 64
            && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
            && !name.is_empty()
    })
}

/// Every identity-valued field of `value`, as `(path, identity)`, walked
/// with a stack of its own: every string spelled as an identity, except
/// the fields that identify no declaration, the `revision` of the index and
/// a facts record's `claimIdentity` and `witnessIdentity`, which name a
/// claim and a witness.
fn identities(value: &Json) -> Vec<(String, String)> {
    const NOT_DECLARATIONS: [&str; 3] =
        ["revision", "claimIdentity", "witnessIdentity"];
    let mut found = Vec::new();
    let mut stack = vec![(String::new(), value)];
    while let Some((path, value)) = stack.pop() {
        match value {
            Json::String(text) if is_identity(text) => {
                found.push((path, text.clone()));
            }
            Json::Array(items) => {
                stack.extend(items.iter().map(|item| (path.clone(), item)));
            }
            Json::Object(fields) => stack.extend(
                fields
                    .iter()
                    .filter(|(name, _)| !NOT_DECLARATIONS.contains(&name.as_str()))
                    .map(|(name, value)| (format!("{path}.{name}"), value)),
            ),
            _ => {}
        }
    }
    found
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

/// The findings of the index of `root`, whose local package declares
/// `declared`: each entry of an implementation's `members` whose `id` is
/// not its block's `id`, `.`, and a name; each reference whose `from` no
/// record states, as `<from> <source>:<start>-<end> <written>`; and each
/// other identity-valued field that names a declaration of the local
/// package no record states, as `<path> <identity>`.
fn findings(root: &Path, index: &Json, declared: &BTreeSet<String>) -> Vec<String> {
    let mut found = Vec::new();
    for record in list(index, "implementations") {
        let block = string(record, "id");
        for entry in list(record, "members") {
            let id = string(entry, "id");
            let joined =
                block
                    .as_deref()
                    .zip(id.as_deref())
                    .is_some_and(|(block, id)| {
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
    let mut other = identities(index)
        .into_iter()
        .filter(|(path, identity)| {
            !path.ends_with(".from")
                && declared.contains(identity)
                && !stated.contains(identity)
        })
        .map(|(path, identity)| format!("{}: {path} {identity}", root.display()))
        .collect::<Vec<_>>();
    other.sort();
    other.dedup();
    found.extend(other);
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
/// inside an `impl` block, the `dispatch.selected` fields, and the findings.
#[derive(Default)]
struct Seen {
    indexes: usize,
    inside_blocks: usize,
    selected: usize,
    findings: Vec<String>,
}

/// The walk of one worker: the trees of `trees` it takes from `next`.
fn walk(trees: &[PathBuf], next: &AtomicUsize) -> Seen {
    let mut seen = Seen::default();
    while let Some(root) = trees.get(next.fetch_add(1, Ordering::Relaxed)) {
        let Some((index, declared)) = index(root) else {
            continue;
        };
        seen.indexes += 1;
        seen.selected += identities(&index)
            .iter()
            .filter(|(path, _)| path.ends_with(".selected"))
            .count();
        seen.inside_blocks += list(&index, "references")
            .iter()
            .filter(|reference| {
                string(reference, "from").is_some_and(|from| from.contains('.'))
            })
            .count();
        seen.findings.extend(findings(root, &index, &declared));
    }
    seen
}

/// `V2-TOOL-index-referential-integrity`: in the index of every corpus tree
/// that has one and of `examples/gate`, every reference's `from` is an
/// identity a record of the same index states, inside an `impl` block as
/// everywhere else; every other identity-valued field that names a
/// declaration of the local package, `dispatch.selected` included, is one
/// too; and each entry of an implementation's `members` is a member of its
/// block by identity.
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
            seen.selected += part.selected;
            seen.findings.extend(part.findings);
        }
    });
    seen.findings.sort();
    eprintln!(
        "{} trees, {} indexes read; {} references inside an impl block; {} selected",
        trees.len(),
        seen.indexes,
        seen.inside_blocks,
        seen.selected
    );
    assert!(seen.indexes > 1, "no index was read");
    assert!(
        seen.inside_blocks > 0,
        "no reference lies inside an impl block"
    );
    assert!(seen.selected > 0, "no application states what it selected");
    assert!(
        seen.findings.is_empty(),
        "{} findings:\n{}",
        seen.findings.len(),
        seen.findings.join("\n")
    );
}
