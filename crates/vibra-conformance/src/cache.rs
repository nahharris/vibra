//! Content-addressed cache of corpus observations.
//!
//! A rerun observes again only the cases whose inputs or executors changed.
//! Keys hash file contents, never modification times. A hit replays the
//! stored observation through the same comparison as a miss, so a stale
//! expectation still fails. Entries live under `target/conformance-cache/`.
//! `--no-cache` and `VIBRA_CONFORMANCE_NO_CACHE` bypass the cache.
//! Public builds always bypass it because they observe the installed
//! toolchain and verify the selected files on each invocation.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, DocumentRevision, Fix};
use vibra_exec::HOST_ROWS;
use vibra_host::launch::Dispatch;

use crate::HandlerError;
use crate::corpus::{Case, workspace_root};
use crate::differential::{Observation, Observed, Process, Quota, Turns};
use crate::manifest::Verdict;
use crate::profile::{CaseObservation, ConformanceOperation, ConformanceProfile};
use crate::rules::RuleIndex;
use crate::standard::DispatchResult;

/// Environment switch that disables the cache, for `cargo test` and CI.
pub const NO_CACHE_ENV: &str = "VIBRA_CONFORMANCE_NO_CACHE";

/// Cache format tag stored in every entry.
const FORMAT: &str = "vibraConformanceCache.v1";

/// Hits and misses of one executor, or of the corpus runner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CacheCounts {
    /// Observations replayed from a stored entry.
    pub hits: u64,
    /// Observations that ran because no valid entry was found.
    pub misses: u64,
}

impl fmt::Display for CacheCounts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} hits, {} misses", self.hits, self.misses)
    }
}

/// Hits and misses of one corpus run, by observer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CacheReport {
    /// Whether the cache was consulted.
    pub enabled: bool,
    /// The corpus runner (profile handlers).
    pub runner: CacheCounts,
    /// Counts per differential executor spelling.
    pub executors: BTreeMap<String, CacheCounts>,
}

impl CacheReport {
    /// Lines printed in the runner summary.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        if !self.enabled {
            return vec!["cache: disabled".to_owned()];
        }
        let mut lines = vec![format!("cache runner: {}", self.runner)];
        for name in ["interpreter", "stepper", "native"] {
            let counts = self.executors.get(name).copied().unwrap_or_default();
            lines.push(format!("cache {name}: {counts}"));
        }
        lines
    }
}

struct Counters {
    runner_hits: AtomicU64,
    runner_misses: AtomicU64,
    interpreter_hits: AtomicU64,
    interpreter_misses: AtomicU64,
    stepper_hits: AtomicU64,
    stepper_misses: AtomicU64,
    native_hits: AtomicU64,
    native_misses: AtomicU64,
}

impl Counters {
    const fn new() -> Self {
        Self {
            runner_hits: AtomicU64::new(0),
            runner_misses: AtomicU64::new(0),
            interpreter_hits: AtomicU64::new(0),
            interpreter_misses: AtomicU64::new(0),
            stepper_hits: AtomicU64::new(0),
            stepper_misses: AtomicU64::new(0),
            native_hits: AtomicU64::new(0),
            native_misses: AtomicU64::new(0),
        }
    }

    fn hit(&self, observer: &str) {
        self.pair(observer).0.fetch_add(1, Ordering::Relaxed);
    }

    fn miss(&self, observer: &str) {
        self.pair(observer).1.fetch_add(1, Ordering::Relaxed);
    }

    fn pair(&self, observer: &str) -> (&AtomicU64, &AtomicU64) {
        match observer {
            "interpreter" => (&self.interpreter_hits, &self.interpreter_misses),
            "stepper" => (&self.stepper_hits, &self.stepper_misses),
            "native" => (&self.native_hits, &self.native_misses),
            _ => (&self.runner_hits, &self.runner_misses),
        }
    }

    fn counts(&self, observer: &str) -> CacheCounts {
        let (hits, misses) = self.pair(observer);
        CacheCounts {
            hits: hits.load(Ordering::Relaxed),
            misses: misses.load(Ordering::Relaxed),
        }
    }
}

struct State {
    directory: PathBuf,
    executor_key: OnceLock<String>,
    counters: Counters,
    rules: Mutex<BTreeMap<PathBuf, RuleIndex>>,
}

static DISABLED: AtomicBool = AtomicBool::new(false);

fn state() -> &'static State {
    static STATE: OnceLock<State> = OnceLock::new();
    STATE.get_or_init(|| State {
        directory: cache_directory(),
        executor_key: OnceLock::new(),
        counters: Counters::new(),
        rules: Mutex::new(BTreeMap::new()),
    })
}

/// Disables the cache for the rest of this process, as `--no-cache` does.
pub fn disable_cache() {
    DISABLED.store(true, Ordering::Relaxed);
}

/// Whether this process reads and writes the cache.
#[must_use]
pub fn cache_enabled() -> bool {
    if DISABLED.load(Ordering::Relaxed) {
        return false;
    }
    !matches!(std::env::var(NO_CACHE_ENV), Ok(value) if !value.is_empty() && value != "0")
}

/// The directory that holds cache entries.
#[must_use]
pub fn cache_directory() -> PathBuf {
    workspace_root().join("target").join("conformance-cache")
}

/// Hits and misses recorded since the process started.
#[must_use]
pub fn cache_report() -> CacheReport {
    let state = state();
    let mut executors = BTreeMap::new();
    for name in ["interpreter", "stepper", "native"] {
        executors.insert(name.to_owned(), state.counters.counts(name));
    }
    CacheReport {
        enabled: cache_enabled(),
        runner: state.counters.counts("runner"),
        executors,
    }
}

/// SHA-256 of `bytes`, as 64 lower-case hexadecimal digits.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex_digest(Sha256::digest(bytes).as_slice())
}

fn hex_digest(digest: &[u8]) -> String {
    let mut text = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = fmt::Write::write_fmt(&mut text, format_args!("{byte:02x}"));
    }
    text
}

fn hash_bytes(hasher: &mut Sha256, bytes: &[u8]) {
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn hash_str(hasher: &mut Sha256, text: &str) {
    hash_bytes(hasher, text.as_bytes());
}

/// The case key: contents of every observation input, the rule row, profile,
/// operation and quota. Expectation snapshots and the `[expect]` table are
/// comparison inputs, so they are not hashed: a stale expectation still hits
/// and then fails the comparison.
#[must_use]
pub fn case_key(case: &Case, quota: Option<Quota>) -> String {
    let mut hasher = Sha256::new();
    hash_str(&mut hasher, "case.v1");
    hash_case_files(&mut hasher, case);
    hash_str(&mut hasher, &rule_row(case));
    hash_str(&mut hasher, case.manifest().profile.as_str());
    hash_str(&mut hasher, case.manifest().operation.as_str());
    hash_str(&mut hasher, quota.map_or("none", Quota::as_str));
    hex_digest(hasher.finalize().as_slice())
}

fn hash_case_files(hasher: &mut Sha256, case: &Case) {
    let snapshots: BTreeSet<String> = case
        .manifest()
        .expectations
        .snapshots()
        .into_iter()
        .map(|(_, path)| path.replace('\\', "/"))
        .collect();
    let mut files = Vec::new();
    collect_files(case.directory(), case.directory(), &mut files);
    files.sort();
    for relative in files {
        if snapshots.contains(&relative) {
            continue;
        }
        hash_str(hasher, &relative);
        let path = case.directory().join(&relative);
        let bytes = std::fs::read(&path).unwrap_or_default();
        if relative == crate::manifest::MANIFEST_FILE_NAME {
            hash_bytes(hasher, strip_expect_table(&bytes).as_bytes());
        } else {
            hash_bytes(hasher, &bytes);
        }
    }
}

fn strip_expect_table(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    let mut kept = String::new();
    let mut skipping = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            skipping = trimmed == "[expect]" || trimmed.starts_with("[expect.");
        }
        if !skipping {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

fn collect_files(root: &Path, directory: &Path, files: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if metadata.file_type().is_symlink() {
            continue;
        }
        if metadata.is_dir() {
            collect_files(root, &path, files);
        } else if metadata.is_file()
            && let Ok(relative) = path.strip_prefix(root)
        {
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn rule_row(case: &Case) -> String {
    let Some(conformance_root) = case
        .directory()
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
    else {
        return case.manifest().rule.clone();
    };
    // cases/<PREFIX>/<id> → conformance root is three parents up from the case
    // directory when the layout is conformance/cases/<PREFIX>/<id>. A scratch
    // corpus uses the same layout under a temporary root.
    let root = conformance_root;
    let mut cache = match state().rules.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if !cache.contains_key(root) {
        if let Ok(index) = RuleIndex::from_root(root) {
            cache.insert(root.to_path_buf(), index);
        } else {
            return case.manifest().rule.clone();
        }
    }
    cache
        .get(root)
        .and_then(|index| {
            index
                .rows()
                .find(|row| row.identity == case.manifest().rule)
        })
        .map(|row| format!("{}\t{}\t{}", row.identity, row.status, row.anchor))
        .unwrap_or_else(|| case.manifest().rule.clone())
}

/// The executor key: runner binary, both archives, `stdlib/`, toolchain and
/// target. Contents only.
#[must_use]
pub fn executor_key() -> String {
    state()
        .executor_key
        .get_or_init(compute_executor_key)
        .clone()
}

fn compute_executor_key() -> String {
    let mut hasher = Sha256::new();
    hash_str(&mut hasher, "executor.v1");
    hash_str(&mut hasher, &current_binary_digest());
    hash_str(
        &mut hasher,
        &archive_digest(vibra_build::ArchiveProfile::System),
    );
    hash_str(
        &mut hasher,
        &archive_digest(vibra_build::ArchiveProfile::Harness),
    );
    hash_stdlib(&mut hasher);
    hash_str(&mut hasher, &toolchain_version());
    hash_str(&mut hasher, &target_triple());
    hex_digest(hasher.finalize().as_slice())
}

fn current_binary_digest() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|path| std::fs::read(path).ok())
        .map(|bytes| sha256_hex(&bytes))
        .unwrap_or_else(|| "missing-binary".to_owned())
}

fn archive_digest(profile: vibra_build::ArchiveProfile) -> String {
    match vibra_build::archive(profile) {
        Ok(path) => std::fs::read(path)
            .map(|bytes| sha256_hex(&bytes))
            .unwrap_or_else(|_| "unreadable-archive".to_owned()),
        Err(_) => "absent-archive".to_owned(),
    }
}

fn hash_stdlib(hasher: &mut Sha256) {
    let root = workspace_root().join("stdlib");
    let mut files = Vec::new();
    collect_files(&root, &root, &mut files);
    files.sort();
    hash_str(hasher, "stdlib");
    for relative in files {
        hash_str(hasher, &relative);
        let bytes = std::fs::read(root.join(&relative)).unwrap_or_default();
        hash_bytes(hasher, &bytes);
    }
}

fn toolchain_version() -> String {
    std::fs::read_to_string(workspace_root().join("rust-toolchain.toml"))
        .unwrap_or_else(|_| "unknown-toolchain".to_owned())
}

fn target_triple() -> String {
    format!("{}-{}", std::env::consts::ARCH, std::env::consts::OS)
}

fn entry_path(
    case_key: &str,
    executor_key: &str,
    observer: &str,
    quota: &str,
) -> PathBuf {
    let mut hasher = Sha256::new();
    hash_str(&mut hasher, case_key);
    hash_str(&mut hasher, executor_key);
    hash_str(&mut hasher, observer);
    hash_str(&mut hasher, quota);
    let name = hex_digest(hasher.finalize().as_slice());
    state().directory.join(format!("{name}.json"))
}

/// The path of the cache entry for `case` observed by `observer` at `quota`.
#[must_use]
pub fn entry_file(case: &Case, observer: &str, quota: Option<Quota>) -> PathBuf {
    entry_path(
        &case_key(case, quota),
        &executor_key(),
        observer,
        quota.map_or("none", Quota::as_str),
    )
}

#[derive(Serialize, Deserialize)]
struct Entry {
    format: String,
    case_key: String,
    executor_key: String,
    observer: String,
    quota: String,
    payload: Payload,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind")]
enum Payload {
    Runner(Box<RunnerPayload>),
    Differential(DiffPayload),
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "result")]
enum RunnerPayload {
    Executed {
        required: String,
        provided: String,
        observation: Box<StoredCaseObservation>,
    },
    Unavailable {
        required: String,
        reason: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "result")]
enum DiffPayload {
    Observation(StoredObservation),
    Unavailable { reason: String },
    Missing { reason: String },
}

#[derive(Serialize, Deserialize)]
struct StoredCaseObservation {
    verdict: String,
    diagnostics: Vec<StoredDiagnostic>,
    tree: Option<String>,
    formatted: Option<String>,
    graph: Option<String>,
    resolved: Option<String>,
    types: Option<String>,
    result: Option<String>,
    test_run: Option<String>,
    target_run: Option<String>,
    query: Option<String>,
    index: Option<String>,
    eval: Option<String>,
    observation_error: Option<String>,
    edit: Option<String>,
    host_event: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct StoredObservation {
    verdict: String,
    host_event: Option<String>,
    diagnostics: Option<Vec<StoredDiagnostic>>,
    document: Option<String>,
    dispatches: Option<Vec<StoredDispatch>>,
    turns: Option<StoredTurns>,
    process: Option<StoredProcess>,
}

#[derive(Serialize, Deserialize)]
struct StoredDiagnostic {
    code: String,
    message: String,
    source_id: Option<String>,
    start: usize,
    end: usize,
    related: Vec<StoredRelated>,
    notes: Vec<String>,
    fixes: Vec<StoredFix>,
}

#[derive(Serialize, Deserialize)]
struct StoredRelated {
    source_id: Option<String>,
    start: usize,
    end: usize,
    message: String,
}

#[derive(Serialize, Deserialize)]
struct StoredFix {
    description: String,
    safe: bool,
    revision: String,
}

#[derive(Serialize, Deserialize)]
struct StoredDispatch {
    op: String,
    invocation: u64,
    room: u64,
}

#[derive(Serialize, Deserialize)]
struct StoredTurns {
    yields: u64,
    checkpoint: bool,
}

#[derive(Serialize, Deserialize)]
struct StoredProcess {
    status: i32,
    yields: Option<u64>,
    stderr: String,
}

fn parse_profile(text: &str) -> Option<ConformanceProfile> {
    ConformanceProfile::ALL
        .iter()
        .copied()
        .find(|profile| profile.as_str() == text)
}

fn parse_verdict(text: &str) -> Option<Verdict> {
    Verdict::ALL
        .iter()
        .copied()
        .find(|verdict| verdict.as_str() == text)
}

fn store_diagnostic(diagnostic: &Diagnostic) -> StoredDiagnostic {
    StoredDiagnostic {
        code: diagnostic.code().as_atom().to_owned(),
        message: diagnostic.message().to_owned(),
        source_id: diagnostic.source_id().map(str::to_owned),
        start: diagnostic.primary_span().start(),
        end: diagnostic.primary_span().end(),
        related: diagnostic
            .related()
            .iter()
            .map(|related| StoredRelated {
                source_id: related.source_id.clone(),
                start: related.span.start(),
                end: related.span.end(),
                message: related.message.clone(),
            })
            .collect(),
        notes: diagnostic.notes().to_vec(),
        fixes: diagnostic
            .fixes()
            .iter()
            .map(|fix| StoredFix {
                description: fix.description().to_owned(),
                safe: fix.is_safe(),
                revision: fix.expected_revision().as_str().to_owned(),
            })
            .collect(),
    }
}

fn load_diagnostic(stored: &StoredDiagnostic) -> Option<Diagnostic> {
    let code = stored.code.parse::<DiagnosticCode>().ok()?;
    let mut diagnostic = Diagnostic::new(
        code,
        ByteSpan::new(stored.start, stored.end),
        stored.message.clone(),
    );
    if let Some(source_id) = &stored.source_id {
        diagnostic = diagnostic.with_source_id(source_id.clone());
    }
    for related in &stored.related {
        diagnostic = match &related.source_id {
            Some(source_id) => diagnostic.with_related_source(
                source_id.clone(),
                ByteSpan::new(related.start, related.end),
                related.message.clone(),
            ),
            None => diagnostic.with_related(
                ByteSpan::new(related.start, related.end),
                related.message.clone(),
            ),
        };
    }
    for note in &stored.notes {
        diagnostic = diagnostic.with_note(note.clone());
    }
    for fix in &stored.fixes {
        let revision = DocumentRevision::new(fix.revision.clone());
        let built = if fix.safe {
            Fix::safe(fix.description.clone(), revision)
        } else {
            Fix::unsafe_to_apply(fix.description.clone(), revision)
        };
        diagnostic = diagnostic.with_fix(built);
    }
    Some(diagnostic)
}

fn store_case_observation(observation: &CaseObservation) -> StoredCaseObservation {
    StoredCaseObservation {
        verdict: observation.verdict.as_str().to_owned(),
        diagnostics: observation
            .diagnostics
            .iter()
            .map(store_diagnostic)
            .collect(),
        tree: observation.tree.clone(),
        formatted: observation.formatted.clone(),
        graph: observation.graph.clone(),
        resolved: observation.resolved.clone(),
        types: observation.types.clone(),
        result: observation.result.clone(),
        test_run: observation.test_run.clone(),
        target_run: observation.target_run.clone(),
        query: observation.query.clone(),
        index: observation.index.clone(),
        eval: observation.eval.clone(),
        observation_error: observation.observation_error.clone(),
        edit: observation.edit.clone(),
        host_event: observation.host_event.map(|code| code.as_atom().to_owned()),
    }
}

fn load_case_observation(stored: &StoredCaseObservation) -> Option<CaseObservation> {
    let mut diagnostics = Vec::with_capacity(stored.diagnostics.len());
    for item in &stored.diagnostics {
        diagnostics.push(load_diagnostic(item)?);
    }
    Some(CaseObservation {
        build: None,
        verdict: parse_verdict(&stored.verdict)?,
        diagnostics,
        tree: stored.tree.clone(),
        formatted: stored.formatted.clone(),
        graph: stored.graph.clone(),
        resolved: stored.resolved.clone(),
        types: stored.types.clone(),
        result: stored.result.clone(),
        test_run: stored.test_run.clone(),
        target_run: stored.target_run.clone(),
        query: stored.query.clone(),
        index: stored.index.clone(),
        eval: stored.eval.clone(),
        observation_error: stored.observation_error.clone(),
        edit: stored.edit.clone(),
        host_event: match &stored.host_event {
            Some(code) => Some(code.parse().ok()?),
            None => None,
        },
    })
}

fn store_observation(observation: &Observation) -> StoredObservation {
    StoredObservation {
        verdict: observation.verdict.as_str().to_owned(),
        host_event: observation.host_event.map(|code| code.as_atom().to_owned()),
        diagnostics: observation
            .diagnostics
            .as_ref()
            .map(|items| items.iter().map(store_diagnostic).collect()),
        document: observation.document.clone(),
        dispatches: observation.dispatches.as_ref().map(|items| {
            items
                .iter()
                .map(|dispatch| StoredDispatch {
                    op: dispatch.op.symbol().to_owned(),
                    invocation: dispatch.invocation,
                    room: dispatch.room,
                })
                .collect()
        }),
        turns: observation.turns.map(|turns| StoredTurns {
            yields: turns.yields,
            checkpoint: turns.checkpoint,
        }),
        process: observation.process.as_ref().map(|process| StoredProcess {
            status: process.status,
            yields: process.yields,
            stderr: process.stderr.clone(),
        }),
    }
}

fn load_observation(stored: &StoredObservation) -> Option<Observation> {
    let diagnostics = match &stored.diagnostics {
        Some(items) => {
            let mut loaded = Vec::with_capacity(items.len());
            for item in items {
                loaded.push(load_diagnostic(item)?);
            }
            Some(loaded)
        }
        None => None,
    };
    let dispatches = match &stored.dispatches {
        Some(items) => {
            let mut loaded = Vec::with_capacity(items.len());
            for item in items {
                let op = HOST_ROWS
                    .iter()
                    .copied()
                    .find(|op| op.symbol() == item.op)?;
                loaded.push(Dispatch {
                    op,
                    invocation: item.invocation,
                    room: item.room,
                });
            }
            Some(loaded)
        }
        None => None,
    };
    Some(Observation {
        verdict: parse_verdict(&stored.verdict)?,
        host_event: match &stored.host_event {
            Some(code) => Some(code.parse().ok()?),
            None => None,
        },
        diagnostics,
        document: stored.document.clone(),
        dispatches,
        turns: stored.turns.as_ref().map(|turns| Turns {
            yields: turns.yields,
            checkpoint: turns.checkpoint,
        }),
        process: stored.process.as_ref().map(|process| Process {
            status: process.status,
            yields: process.yields,
            stderr: process.stderr.clone(),
        }),
    })
}

fn read_entry(
    path: &Path,
    case_key: &str,
    executor_key: &str,
    observer: &str,
    quota: &str,
) -> Option<Payload> {
    let bytes = std::fs::read(path).ok()?;
    let entry: Entry = serde_json::from_slice(&bytes).ok()?;
    if entry.format != FORMAT
        || entry.case_key != case_key
        || entry.executor_key != executor_key
        || entry.observer != observer
        || entry.quota != quota
    {
        return None;
    }
    Some(entry.payload)
}

fn write_entry(
    path: &Path,
    case_key: &str,
    executor_key: &str,
    observer: &str,
    quota: &str,
    payload: Payload,
) {
    let entry = Entry {
        format: FORMAT.to_owned(),
        case_key: case_key.to_owned(),
        executor_key: executor_key.to_owned(),
        observer: observer.to_owned(),
        quota: quota.to_owned(),
        payload,
    };
    let Ok(bytes) = serde_json::to_vec(&entry) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    // Unique within the process: two threads may store one entry at a time.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let tmp = path.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&tmp, bytes).is_err() {
        return;
    }
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Looks up a stored runner dispatch, or `None` on a miss.
pub fn lookup_runner(case: &Case) -> Option<DispatchResult> {
    if case.manifest().operation == ConformanceOperation::WorkspaceBuild
        || !cache_enabled()
    {
        return None;
    }
    let case_key = case_key(case, None);
    let executor_key = executor_key();
    let path = entry_path(&case_key, &executor_key, "runner", "none");
    match read_entry(&path, &case_key, &executor_key, "runner", "none") {
        Some(Payload::Runner(payload)) => load_runner(*payload),
        _ => None,
    }
}

fn load_runner(payload: RunnerPayload) -> Option<DispatchResult> {
    match payload {
        RunnerPayload::Executed {
            required,
            provided,
            observation,
        } => Some(DispatchResult::Executed {
            required: parse_profile(&required)?,
            provided: parse_profile(&provided)?,
            observation: Box::new(load_case_observation(&observation)?),
        }),
        RunnerPayload::Unavailable { required, reason } => {
            Some(DispatchResult::Unavailable {
                required: parse_profile(&required)?,
                reason,
            })
        }
    }
}

fn executable_operation(case: &Case) -> bool {
    matches!(
        case.manifest().operation,
        ConformanceOperation::Interpret
            | ConformanceOperation::WorkspaceRun
            | ConformanceOperation::WorkspaceTest
    )
}

fn interpreter_observed(case: &Case, result: &DispatchResult) -> Option<Observed> {
    match result {
        DispatchResult::Executed { observation, .. } => {
            let mut observation = observation.as_ref().clone();
            let document = match case.manifest().operation {
                ConformanceOperation::WorkspaceRun => observation.target_run.take(),
                ConformanceOperation::Interpret => observation.result.take(),
                ConformanceOperation::WorkspaceTest => observation.test_run.take(),
                _ => None,
            };
            Some(Observed::Observation(Box::new(Observation {
                verdict: observation.verdict,
                host_event: observation.host_event,
                diagnostics: Some(observation.diagnostics),
                document,
                dispatches: None,
                turns: None,
                process: None,
            })))
        }
        DispatchResult::Unavailable { reason, .. } => {
            Some(Observed::Unavailable(reason.clone()))
        }
        DispatchResult::Failed { .. } => None,
    }
}

/// Records the interpreter observation of an executable case from the runner.
pub fn remember_interpreter(case: &Case, result: &DispatchResult, from_hit: bool) {
    if !executable_operation(case) {
        return;
    }
    if from_hit && lookup_observe(case, "interpreter", Quota::Unbounded).is_some() {
        note_observe("interpreter", true);
        return;
    }
    note_observe("interpreter", false);
    if let Some(observed) = interpreter_observed(case, result) {
        store_observe(case, "interpreter", Quota::Unbounded, &observed);
    }
}

/// Records a complete runner dispatch. Failures are not stored.
pub fn store_runner(case: &Case, result: &DispatchResult) {
    if case.manifest().operation == ConformanceOperation::WorkspaceBuild
        || !cache_enabled()
    {
        return;
    }
    let payload = match result {
        DispatchResult::Executed {
            required,
            provided,
            observation,
        } => RunnerPayload::Executed {
            required: required.as_str().to_owned(),
            provided: provided.as_str().to_owned(),
            observation: Box::new(store_case_observation(observation)),
        },
        DispatchResult::Unavailable { required, reason } => {
            RunnerPayload::Unavailable {
                required: required.as_str().to_owned(),
                reason: reason.clone(),
            }
        }
        DispatchResult::Failed { .. } => return,
    };
    let case_key = case_key(case, None);
    let executor_key = executor_key();
    let path = entry_path(&case_key, &executor_key, "runner", "none");
    write_entry(
        &path,
        &case_key,
        &executor_key,
        "runner",
        "none",
        Payload::Runner(Box::new(payload)),
    );
}

/// Records a runner hit or miss.
pub fn note_runner(hit: bool) {
    if hit && cache_enabled() {
        state().counters.hit("runner");
    } else {
        state().counters.miss("runner");
    }
}

/// Looks up a stored differential observation.
pub fn lookup_observe(case: &Case, observer: &str, quota: Quota) -> Option<Observed> {
    if !cache_enabled() {
        return None;
    }
    let case_key = case_key(case, Some(quota));
    let executor_key = executor_key();
    let quota_name = quota.as_str();
    let path = entry_path(&case_key, &executor_key, observer, quota_name);
    match read_entry(&path, &case_key, &executor_key, observer, quota_name) {
        Some(Payload::Differential(payload)) => load_diff(payload),
        _ => None,
    }
}

fn load_diff(payload: DiffPayload) -> Option<Observed> {
    match payload {
        DiffPayload::Observation(stored) => {
            Some(Observed::Observation(Box::new(load_observation(&stored)?)))
        }
        DiffPayload::Unavailable { reason } => Some(Observed::Unavailable(reason)),
        DiffPayload::Missing { reason } => Some(Observed::Missing(reason)),
    }
}

/// Records a complete differential observation. Errors are not stored.
pub fn store_observe(case: &Case, observer: &str, quota: Quota, observed: &Observed) {
    if !cache_enabled() {
        return;
    }
    let payload = match observed {
        Observed::Observation(observation) => {
            DiffPayload::Observation(store_observation(observation))
        }
        Observed::Unavailable(reason) => DiffPayload::Unavailable {
            reason: reason.clone(),
        },
        Observed::Missing(reason) => DiffPayload::Missing {
            reason: reason.clone(),
        },
    };
    let case_key = case_key(case, Some(quota));
    let executor_key = executor_key();
    let quota_name = quota.as_str();
    let path = entry_path(&case_key, &executor_key, observer, quota_name);
    write_entry(
        &path,
        &case_key,
        &executor_key,
        observer,
        quota_name,
        Payload::Differential(payload),
    );
}

/// Records a differential hit or miss.
pub fn note_observe(observer: &str, hit: bool) {
    if hit && cache_enabled() {
        state().counters.hit(observer);
    } else {
        state().counters.miss(observer);
    }
}

/// Observes `case` through the cache when it is enabled.
pub fn observe_cached(
    case: &Case,
    observer: &str,
    quota: Quota,
    observe: impl FnOnce() -> Result<Observed, HandlerError>,
) -> Result<Observed, HandlerError> {
    if let Some(hit) = lookup_observe(case, observer, quota) {
        note_observe(observer, true);
        return Ok(hit);
    }
    note_observe(observer, false);
    let observed = observe()?;
    store_observe(case, observer, quota, &observed);
    Ok(observed)
}
