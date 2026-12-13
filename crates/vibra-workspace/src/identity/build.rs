//! Portable semantic inputs of a checked target (chapter 04, “Build products”).
//! The snapshot and the program it produced stay paired until serialization.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};
use vibra_host::recipe::{BindingPlan, recipe_bytes};
use vibra_host::trace::TraceHeader;
use vibra_ir::external::host::{HOST_REGISTRY_MAJOR, host_row};
use vibra_ir::{Callable, CheckedProgram, FunctionBody, HostBinding, Row};
use vibra_syntax::{canonical_string, parse_source, source};

use crate::approval::digest;
use crate::project::PROJECT_FILE_NAME;
use crate::revision::{RevisionKind, workspace_revision};
use crate::snapshot::{SourceSnapshot, SourceUnit, UnitKind};

/// The semantic inputs of one successful target preparation. Pass the
/// original snapshot and the corresponding fields of the same checked
/// target. The identity layer has no dependency on the launch machinery.
#[derive(Debug)]
pub struct PreparedBuild<'a> {
    /// The closed snapshot supplied to target preparation.
    pub snapshot: &'a SourceSnapshot,
    /// Its checked target and revision.
    pub header: &'a TraceHeader,
    /// The validated bindings of that target.
    pub plan: &'a BindingPlan,
    /// The target's admission ceiling, including startup.
    pub ceiling: Row,
    /// The program rooted at the target's checked entry.
    pub program: &'a CheckedProgram,
}

/// The canonical preimage and its domain-separated digest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildIdentity {
    /// Canonical `@buildIdentity.v2` text, without a trailing newline.
    pub record: String,
    /// The `semanticIdentity` of that record.
    pub semantic_identity: String,
}

/// Host operation symbols required by the checked entry, in byte order.
/// Follow the module set's flow edges, including those of guards, module
/// initializers and callables created as values. A startup read or a ceiling
/// alone creates no such edge.
#[must_use]
pub fn reachable_symbols(program: &CheckedProgram) -> Vec<&'static str> {
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    enum Body {
        Global(usize),
        Callable(Callable),
    }

    let set = program.module_set();
    let flow = set.flow();
    let mut pending = vec![Body::Callable(Callable::Function(program.entry()))];
    let mut seen = BTreeSet::new();
    let mut symbols = BTreeSet::new();
    while let Some(body) = pending.pop() {
        if !seen.insert(body) {
            continue;
        }
        let facts = match body {
            Body::Global(index) => flow.globals.get(index),
            Body::Callable(Callable::Closure(index)) => {
                flow.closures.get(index).map(|(_, facts)| facts)
            }
            Body::Callable(Callable::Function(index)) => {
                if let Some(FunctionBody::Host(HostBinding::Operation(op))) =
                    set.functions().get(index).map(|function| &function.body)
                {
                    symbols.insert(op.symbol());
                }
                flow.functions.get(index)
            }
        };
        if let Some(facts) = facts {
            pending.extend(facts.reads.iter().copied().map(Body::Global));
            pending.extend(
                facts
                    .calls
                    .iter()
                    .map(|&i| Body::Callable(Callable::Function(i))),
            );
            pending
                .extend(facts.values.iter().map(|&(value, _)| Body::Callable(value)));
        }
    }
    symbols.into_iter().collect()
}

// A dependency's tree contains its own marker and the modules of the
// selected library only. Walk ancestors of the portable source id to find
// the nearest marker, even for nested packages or an empty library.
fn content_hash(
    unit: &SourceUnit,
    markers: &BTreeMap<&str, &[u8]>,
) -> Result<String, &'static str> {
    let mut root = unit.root();
    let (prefix, project) = loop {
        let (parent, _) = root.rsplit_once('/').ok_or("missing dependency project")?;
        let prefix = format!("{parent}/");
        if let Some(bytes) = markers.get(prefix.as_str()) {
            break (prefix, *bytes);
        }
        root = parent;
    };
    let mut files = BTreeMap::from([(PROJECT_FILE_NAME, project)]);
    for module in unit.modules() {
        let path = module
            .source_id()
            .strip_prefix(&prefix)
            .ok_or("module outside dependency")?;
        files.insert(path, module.bytes());
    }
    let mut hash = Sha256::new();
    hash.update(b"vibraContentHashV2\0");
    hash.update((files.len() as u64).to_be_bytes());
    for (path, bytes) in files {
        for field in [path.as_bytes(), bytes] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field);
        }
    }
    Ok(format!("sha256:{:x}", hash.finalize()))
}

// A binary can import a sibling library. Only the modules it imports,
// transitively, contribute. A dependency key instead binds a whole unit.
// All source identities and bytes here are those of the revision records.
fn source_ids<'a>(snapshot: &'a SourceSnapshot, name: &str) -> BTreeSet<&'a str> {
    let mut ids = BTreeSet::new();
    let mut libraries = BTreeMap::new();
    let mut pending = Vec::new();
    for unit in snapshot.units() {
        match unit.kind() {
            UnitKind::Bin if unit.name() == name => pending.extend(unit.modules()),
            UnitKind::Dependency => {
                ids.extend(unit.modules().iter().map(|m| m.source_id()))
            }
            UnitKind::Lib => {
                libraries.extend(unit.modules().iter().map(|m| (m.path(), m)))
            }
            UnitKind::Bin | UnitKind::Tests => {}
        }
    }
    while let Some(file) = pending.pop() {
        if !ids.insert(file.source_id()) || libraries.is_empty() {
            continue;
        }
        let document = parse_source(Some(file.source_id()), file.bytes());
        if let Some(module) = source::module(&document) {
            for import in module.uses() {
                if let Some(path) = import.locator().and_then(|atom| atom.canonical()) {
                    // An import names a module or a declaration in it.
                    let mut prefix = path.as_str();
                    while let Some((parent, _)) = prefix.rsplit_once('.') {
                        if let Some(file) = libraries.get(prefix) {
                            pending.push(*file);
                            break;
                        }
                        prefix = parent;
                    }
                }
            }
        }
    }
    ids
}

fn grants(plan: &BindingPlan) -> String {
    // Binding validation walks the typed dict in canonical key order.
    let leaves = &plan.leaves;
    if leaves.is_empty() {
        return "[:]".to_owned();
    }
    let bindings = leaves
        .iter()
        .map(|leaf| {
            let binding = recipe_bytes(
                leaf.provider,
                &leaf.resource,
                leaf.policy.as_ref(),
                &leaf.limits,
                &leaf.after,
            );
            format!("{}: {binding}", leaf.name)
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!("[{bindings}]")
}

/// Forms the canonical record and its identity from the prepared inputs.
/// No emitted file, build directory or platform participates.
///
/// # Errors
///
/// A required input is missing, or the prepared header names a different
/// target or snapshot.
pub fn build_identity(
    prepared: &PreparedBuild<'_>,
) -> Result<BuildIdentity, &'static str> {
    let name = &prepared.plan.target;
    if prepared.header.target.as_ref() != Some(name) {
        return Err("target does not match the binding plan");
    }
    let records = prepared.snapshot.revision_records();
    let revision =
        workspace_revision(&records).map_err(|_| "invalid revision records")?;
    if revision != prepared.header.revision {
        return Err("target was checked against a different snapshot");
    }
    let toolchain = records
        .iter()
        .find(|r| r.kind() == RevisionKind::Toolchain)
        .and_then(|r| std::str::from_utf8(r.bytes()).ok())
        .ok_or("missing toolchain")?;
    let markers = records
        .iter()
        .filter(|r| r.kind() == RevisionKind::Dependency)
        .filter_map(|r| {
            Some((r.source_id().strip_suffix(PROJECT_FILE_NAME)?, r.bytes()))
        })
        .collect::<BTreeMap<_, _>>();
    let selected = source_ids(prepared.snapshot, name);
    let sources = records
        .iter()
        .filter(|r| {
            r.kind() == RevisionKind::Source && selected.contains(r.source_id())
        })
        .map(|r| (r.source_id(), digest(r.bytes())))
        .collect::<BTreeMap<_, _>>();
    let mut dependencies = BTreeMap::new();
    for unit in prepared.snapshot.units() {
        if unit.kind() == UnitKind::Dependency {
            let key = unit
                .name()
                .strip_prefix('@')
                .ok_or("missing dependency name")?;
            dependencies.insert(key, content_hash(unit, &markers)?);
        }
    }
    let sources = sources
        .into_iter()
        .map(|(id, digest)| {
            format!(
                "{{sourceId: {} digest: \"{digest}\"}}",
                canonical_string(id)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let dependencies = dependencies
        .into_iter()
        .map(|(name, hash)| {
            format!(
                "{{name: {} contentHash: \"{hash}\"}}",
                canonical_string(name)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    let effects = prepared
        .ceiling
        .roots()
        .iter()
        .map(|root| format!("{{path: @{} seed: \"{}\"}}", root.path(), root.seed()))
        .collect::<Vec<_>>()
        .join(" ");
    let grants = grants(prepared.plan);
    let symbols = reachable_symbols(prepared.program);
    let minor = symbols
        .iter()
        .filter_map(|symbol| host_row(symbol))
        .map(|row| row.since)
        .max()
        .unwrap_or(0);
    let symbols = symbols
        .into_iter()
        .map(canonical_string)
        .collect::<Vec<_>>()
        .join(" ");
    let record = format!(
        "{{format: @buildIdentity.v2 toolchain: {toolchain} revision: \"{revision}\" target: {name} \
         sources: [{sources}] dependencies: [{dependencies}] effects: [{effects}] grants: {grants} \
         registry: {{major: {HOST_REGISTRY_MAJOR}u32 minor: {minor}u32 symbols: [{symbols}]}}}}"
    );
    let mut hash = Sha256::new();
    hash.update(b"vibraSemanticIdentityV2\0");
    hash.update(record.as_bytes());
    let semantic_identity = format!("sha256:{:x}", hash.finalize());
    Ok(BuildIdentity {
        record,
        semantic_identity,
    })
}
