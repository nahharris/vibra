//! Public builds use a fresh tree and the actual installed CLI. The
//! selected generation is evidence for this invocation only. Never execute it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use vibra_build::{
    BuildSlot, LinkSources, LinkTools, Profile, checked_archive, manifest,
};
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_fmt::format_document;
use vibra_schema::DiagnosticDocument;
use vibra_syntax::parse_data;
use vibra_workspace::run::{PreparedTarget, prepare_observing};
use vibra_workspace::{
    Discovery, Expectations, SourceSnapshot, WorkspaceCapture, is_target_atom,
    library_source,
};

use crate::process;
use crate::{
    BuildFacts, Case, CaseObservation, ConformanceOperation, HandlerError,
    ProfileHandler, Verdict,
};

#[cfg(test)]
mod controls;

type Checked<T> = Result<T, HandlerError>;

fn error(reason: impl std::fmt::Display) -> HandlerError {
    HandlerError::new(reason.to_string())
}

fn require(ok: bool, message: &str) -> Checked<()> {
    if ok { Ok(()) } else { Err(error(message)) }
}

struct Installation {
    cli: PathBuf,
    profile: &'static Profile,
    archive: String,
}

impl Installation {
    fn locate() -> Checked<Self> {
        let runner = std::env::current_exe().map_err(error)?;
        let mut bin = runner.parent().ok_or_else(|| error("runner directory"))?;
        // Cargo integration test binaries live in debug/deps.
        if bin.ends_with("deps") {
            bin = bin.parent().ok_or_else(|| error("CLI directory"))?;
        }
        Self::from_dir(bin)
    }

    fn from_dir(bin: &Path) -> Checked<Self> {
        let cli = bin.join(format!("vibra{}", std::env::consts::EXE_SUFFIX));
        require(cli.is_file(), "missing installed vibra executable")?;
        let sources = LinkSources::from_machine().map_err(error)?;
        let profile = sources.profile;
        let triple = profile.target.triple();
        LinkTools::select(triple, &sources, Some(&profile.pins())).map_err(error)?;
        let package = bin.join("vibra-toolchain").join(triple);
        let pin = fs::read(package.join("archive.vibon")).map_err(error)?;
        let bytes = fs::read(package.join(profile.archive_file)).map_err(error)?;
        let archive = checked_archive(profile, Some(&pin), &bytes).map_err(error)?;
        Ok(Self {
            cli,
            profile,
            archive,
        })
    }
}

struct CopyTree(PathBuf);

impl CopyTree {
    fn new(case: &Case) -> Checked<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let base = std::env::temp_dir().canonicalize().map_err(error)?;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        let root = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = base.join(format!("vibra-case-{}-{id}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => break Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(error(e)),
            }
        };
        let source = case.tree()?;
        let mut todo = vec![(source.clone(), root.0.clone())];
        while let Some((from, to)) = todo.pop() {
            for entry in fs::read_dir(&from).map_err(error)? {
                let entry = entry.map_err(error)?;
                let kind = entry.file_type().map_err(error)?;
                let path = entry.path();
                let dest = to.join(entry.file_name());
                require(
                    !kind.is_symlink()
                        && path.canonicalize().map_err(error)?.starts_with(&source),
                    "case contains a link or escaped the input tree",
                )?;
                if kind.is_dir() {
                    fs::create_dir(&dest).map_err(error)?;
                    todo.push((path, dest));
                } else {
                    require(kind.is_file(), "non-regular case input")?;
                    fs::copy(path, dest).map_err(error)?;
                }
            }
        }
        Ok(root)
    }
}

impl Drop for CopyTree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn build_command(
    inputs: &crate::CaseInputs,
    installed: &Installation,
    root: &Path,
) -> Command {
    let mut command = Command::new(&installed.cli);
    command
        .current_dir(root)
        .args(["--format", "json", "build"]);
    if let Some(target) = &inputs.target {
        command.arg(target);
    }
    if let Some(triple) = inputs.triple.as_deref() {
        command.arg("--target").arg(if triple == "host" {
            installed.profile.target.triple()
        } else {
            triple
        });
    }
    command
}

fn invoke(
    inputs: &crate::CaseInputs,
    installed: &Installation,
    root: &Path,
) -> Checked<Value> {
    let mut command = build_command(inputs, installed, root);
    let ended =
        process::run(&mut command, &[], process::Limits::default()).map_err(error)?;
    let output = &ended.stdout.bytes;
    require(
        ended.stdout.is_whole()
            && ended.stderr.is_whole()
            && ended.stderr.bytes.is_empty()
            && output.ends_with(b"\n")
            && output.iter().filter(|byte| **byte == b'\n').count() == 1,
        "expected one complete command envelope",
    )?;
    let doc: Value = serde_json::from_slice(output).map_err(error)?;
    vibra_schema::validate_command_result(&doc).map_err(error)?;
    require(
        doc.get("command").and_then(Value::as_str) == Some("build"),
        "wrong command",
    )?;
    let code = match doc.get("result").and_then(Value::as_str) {
        Some("@command.ok") => 0,
        Some("@command.diagnostics") => 1,
        Some("@command.invalidInput") => 2,
        Some("@command.operationalFailure") => 3,
        _ => return Err(error(format!("unexpected build ending: {doc}"))),
    };
    require(
        ended.exit_status().map_err(error)? == code,
        "wrong exit code",
    )?;
    Ok(doc)
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn verify_pair(
    installed: &Installation,
    snapshot: &SourceSnapshot,
    prepared: &PreparedTarget,
    payload: &Value,
) -> Checked<()> {
    let target = &prepared.plan().target;
    let triple = installed.profile.target.triple();
    let root = snapshot.project().root();
    let key = Sha256::digest(format!("vibraBuildSlotV1\0{target}\0{triple}"));
    let slot_dir = root.join(".vibra-build").join(format!("{key:x}"));
    let slot = BuildSlot::for_snapshot(snapshot, target, triple).map_err(error)?;
    require(slot.path() == slot_dir, "wrong slot")?;
    let held = slot
        .read(None)
        .map_err(error)?
        .ok_or_else(|| error("no selected pair"))?;
    let path = held.executable();
    let relative = path
        .strip_prefix(root)
        .map_err(error)?
        .to_string_lossy()
        .replace('\\', "/");
    require(payload["executable"] == relative, "wrong executable path")?;
    let generation = path
        .parent()
        .and_then(Path::file_name)
        .and_then(|s| s.to_str())
        .ok_or_else(|| error("bad generation"))?;
    let bytes = fs::read(path).map_err(error)?;
    let file = fs::read(path.with_file_name("program.build.vibon")).map_err(error)?;
    let artifact = digest(&bytes);
    let manifest_hash = digest(&file);
    let record = format!(
        "{{format = @buildSelection.v1 target = {target} triple = \"{triple}\" \
         generation = \"{generation}\" executableDigest = \"{artifact}\" \
         manifestDigest = \"{manifest_hash}\"}}"
    );
    let selection = format_document(&parse_data(None, record.as_bytes()))
        .ok_or_else(|| error("cannot lay out selection"))?;
    require(
        fs::read(slot_dir.join("current.vibon")).map_err(error)?
            == selection.as_bytes()
            && !slot_dir
                .join("previous.vibon")
                .try_exists()
                .map_err(error)?,
        "fresh build did not select exactly the verified generation",
    )?;
    let manifest = manifest::read(&file).map_err(error)?;
    let (identity, evidence) = prepared.build_evidence(snapshot).map_err(error)?;
    let platform = manifest
        .slice("platform")
        .ok_or_else(|| error("platform"))?;
    let expected = manifest::assemble(
        &identity.record,
        &identity.semantic_identity,
        &evidence,
        platform,
        triple,
        &bytes,
    )
    .map_err(error)?;
    let pins = installed.profile.pins();
    require(
        file == expected.as_bytes()
            && payload["manifest"] == manifest.canonical()
            && payload["semanticIdentity"] == identity.semantic_identity
            && payload["artifactIdentity"] == artifact
            && manifest.text("platform.sdk") == Some(pins.sdk.as_str())
            && manifest.text("platform.compiler") == Some(pins.compiler.as_str())
            && manifest.text("platform.linker") == Some(pins.linker.as_str())
            && manifest.archive_digest() == Some(installed.archive.as_str()),
        "manifest, installed pins or selected bytes disagree with the checked target",
    )?;
    held.release().map_err(error)
}

fn no_selection(root: &Path) -> Checked<()> {
    let output = root.join(".vibra-build");
    if output.try_exists().map_err(error)? {
        for slot in fs::read_dir(output).map_err(error)? {
            let slot = slot.map_err(error)?.path();
            for record in ["current.vibon", "previous.vibon"] {
                require(
                    !slot.join(record).try_exists().map_err(error)?,
                    "refusal selected a pair",
                )?;
            }
        }
    }
    Ok(())
}

fn verify_diagnostics(
    capture: &WorkspaceCapture,
    observed: &Value,
    diagnostics: &[Diagnostic],
) -> Checked<()> {
    let mut sources = BTreeMap::new();
    if let Some(snapshot) = capture.snapshot() {
        for record in snapshot.revision_records() {
            sources.insert(
                record.source_id().to_owned(),
                String::from_utf8_lossy(record.bytes()).into_owned(),
            );
        }
        for source in snapshot.modules() {
            sources.insert(
                source.source_id().to_owned(),
                String::from_utf8_lossy(source.bytes()).into_owned(),
            );
        }
    }
    if let Some(project) = capture.project() {
        sources.insert(
            project.project().source_id().to_owned(),
            String::from_utf8_lossy(project.bytes()).into_owned(),
        );
    }
    for (name, bytes) in capture.documents() {
        sources.insert(name.clone(), String::from_utf8_lossy(bytes).into_owned());
    }
    let mut indexes = sources
        .iter()
        .map(|(name, text)| (name.clone(), LineIndex::new(text)))
        .collect::<BTreeMap<_, _>>();
    let mut documents = Vec::new();
    let empty = LineIndex::new("");
    for diagnostic in diagnostics {
        for name in diagnostic.source_id().into_iter().chain(
            diagnostic
                .related()
                .iter()
                .filter_map(|item| item.source_id.as_deref()),
        ) {
            indexes
                .entry(name.to_owned())
                .or_insert_with(|| LineIndex::new(library_source(name).unwrap_or("")));
        }
        let primary = diagnostic
            .source_id()
            .and_then(|name| indexes.get(name))
            .unwrap_or(&empty);
        documents.push(
            DiagnosticDocument::render_with_source_indexes(
                diagnostic, primary, &indexes,
            )
            .map_err(error)?,
        );
    }
    require(
        *observed == json!(documents),
        "diagnostics differ from the workspace or driver",
    )
}

fn approvals(states: &[vibra_workspace::approval::ApprovalState]) -> Value {
    Value::Array(
        states
            .iter()
            .map(|item| {
                let causes: Vec<_> = item
                    .causes
                    .iter()
                    .map(|cause| {
                        json!({
                            "kind": cause.kind.as_atom(),
                            "subject": cause.subject,
                        })
                    })
                    .collect();
                json!({
                    "target": item.target,
                    "identity": item.identity,
                    "state": item.state.as_atom(),
                    "causes": causes,
                })
            })
            .collect(),
    )
}

fn ending(
    doc: &Value,
    capture: &WorkspaceCapture,
    result: &str,
    status: &str,
    diagnostics: Vec<Diagnostic>,
    limits: &[String],
) -> Checked<CaseObservation> {
    require(
        doc["result"] == result && doc["status"] == status,
        "wrong result or status",
    )?;
    require(
        doc["limits"]
            == json!({
                "profile": "m1Default", "complete": limits.is_empty(), "reached": limits,
            }),
        "wrong build limits",
    )?;
    verify_diagnostics(capture, &doc["diagnostics"], &diagnostics)?;
    let verdict = match (result, status) {
        ("@command.ok", "passed") => Verdict::Accepted,
        ("@command.invalidInput", _) | (_, "refuted") => Verdict::Refuted,
        _ => Verdict::Unknown,
    };
    let mut observation = CaseObservation::new(verdict);
    let field = |name: &str| {
        doc.get("payload")?
            .get(name)?
            .as_str()
            .filter(|_| verdict == Verdict::Accepted)
            .map(str::to_owned)
    };
    observation.build = Some(BuildFacts {
        command_result: result.to_owned(),
        target: field("target"),
        semantic_identity: field("semanticIdentity"),
    });
    observation.diagnostics = diagnostics;
    Ok(observation)
}

fn unselected(
    doc: &Value,
    capture: &WorkspaceCapture,
    root: &Path,
    invalid: bool,
) -> Checked<CaseObservation> {
    no_selection(root)?;
    require(
        doc["workspaceRevision"].is_null()
            && doc["payload"] == json!({})
            && doc["approvals"] == json!([]),
        "unselected build leaked snapshot or output",
    )?;
    if invalid {
        return ending(
            doc,
            capture,
            "@command.invalidInput",
            "unknown",
            Vec::new(),
            &[],
        );
    }
    let limits = capture.limits_reached();
    ending(
        doc,
        capture,
        "@command.diagnostics",
        if limits.is_empty() {
            "refuted"
        } else {
            "unknown"
        },
        capture.diagnostics().to_vec(),
        &limits,
    )
}

fn refusal(doc: &Value, target: &str, triple: &str, root: &Path) -> Checked<()> {
    no_selection(root)?;
    require(
        doc["payload"]
            == json!({
                "target": target, "triple": triple, "manifest": null,
                "artifactIdentity": null, "semanticIdentity": null, "executable": null,
            }),
        "wrong refusal payload",
    )
}

/// Validate the observed driver diagnostic against its registry and the
/// requested platform. The exact message can vary with the host.
fn driver_error(doc: &Value, target: &str, triple: &str) -> Checked<Diagnostic> {
    let last = doc["diagnostics"]
        .as_array()
        .and_then(|list| list.last())
        .ok_or_else(|| error("missing driver error"))?;
    let message = last["message"]
        .as_str()
        .ok_or_else(|| error("driver message"))?;
    let pin = vibra_workspace::embedded_toolchain_record()
        .ok_or_else(|| error("toolchain record"))?;
    let toolchain = std::str::from_utf8(pin.bytes()).map_err(error)?;
    require(
        last["primarySpan"].get("sourceId") == Some(&Value::Null)
            && message.contains(target)
            && message.contains(triple)
            && message.contains(toolchain),
        "driver diagnostic must be unlocated and identify the build",
    )?;
    let code = last["code"]
        .as_str()
        .and_then(|name| name.parse::<DiagnosticCode>().ok())
        .filter(|code| {
            matches!(
                code,
                DiagnosticCode::ToolUnsupportedTarget
                    | DiagnosticCode::ToolBuildFileFailed
                    | DiagnosticCode::ToolLimitExceeded
                    | DiagnosticCode::ToolLinkFailed
                    | DiagnosticCode::ToolIncompatibleArtifact
            )
        })
        .ok_or_else(|| error(format!("unexpected driver error: {last}")))?;
    Ok(Diagnostic::new(code, ByteSpan::empty_at(0), message))
}

fn observe(
    case: &Case,
    installed: &Installation,
    root: &Path,
    capture: &WorkspaceCapture,
    doc: &Value,
) -> Checked<CaseObservation> {
    let inputs = &case.manifest().inputs;
    let target = inputs.target.as_deref();
    if target.is_some_and(|name| !is_target_atom(name)) {
        return unselected(doc, capture, root, true);
    }
    let Some(snapshot) = capture.snapshot() else {
        return unselected(doc, capture, root, false);
    };
    let host = installed.profile.target.triple();
    let triple = match inputs.triple.as_deref() {
        None | Some("host") => host,
        Some(value) => value,
    };
    let mut warnings = Vec::new();
    let mut states = json!([]);
    let mut unknown = false;
    let result =
        prepare_observing(snapshot, target, &Expectations::default(), |check| {
            warnings = check.diagnostics().to_vec();
            states = approvals(check.approvals());
            if let Some(facts) = check.check() {
                let has = |status: &str| {
                    facts
                        .obligations()
                        .iter()
                        .any(|obligation| obligation.status().atom() == status)
                };
                unknown = has("unknown") && !has("refuted");
            }
        });
    if result.as_ref().is_err_and(|failed| failed.target.is_none()) {
        return unselected(doc, capture, root, true);
    }
    require(
        doc["workspaceRevision"] == json!(capture.revision())
            && doc["approvals"] == states,
        "wrong workspace revision or approval facts",
    )?;
    let prepared = match result {
        Ok(prepared) => prepared,
        Err(failed) => {
            let selected = failed.target.ok_or_else(|| error("no selected target"))?;
            refusal(doc, &selected, triple, root)?;
            let status = if unknown || !failed.limits_reached.is_empty() {
                "unknown"
            } else {
                "refuted"
            };
            return ending(
                doc,
                capture,
                "@command.diagnostics",
                status,
                failed.diagnostics,
                &failed.limits_reached,
            );
        }
    };
    let selected = &prepared.plan().target;
    if doc["result"] == "@command.ok" {
        require(
            triple == host
                && doc.pointer("/payload/target").and_then(Value::as_str)
                    == Some(selected.as_str())
                && doc.pointer("/payload/triple").and_then(Value::as_str) == Some(host),
            "wrong selection or platform",
        )?;
        verify_pair(installed, snapshot, &prepared, &doc["payload"])?;
        return ending(doc, capture, "@command.ok", "passed", warnings, &[]);
    }
    refusal(doc, selected, triple, root)?;
    let diagnostic = driver_error(doc, selected, triple)?;
    let code = diagnostic.code();
    require(
        (code == DiagnosticCode::ToolUnsupportedTarget) == (triple != host),
        "platform refusal precedence",
    )?;
    warnings.push(diagnostic);
    if code == DiagnosticCode::ToolLimitExceeded {
        return ending(
            doc,
            capture,
            "@command.diagnostics",
            "unknown",
            warnings,
            &["nativeBuildSize".into()],
        );
    }
    ending(
        doc,
        capture,
        "@command.operationalFailure",
        "unknown",
        warnings,
        &[],
    )
}

/// The installed command adapter for `nativeV1` build cases.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorkspaceBuildHandler;

impl ProfileHandler for WorkspaceBuildHandler {
    fn can_run(&self, case: &Case) -> bool {
        case.manifest().operation == ConformanceOperation::WorkspaceBuild
    }

    fn run(&self, case: &Case) -> Checked<CaseObservation> {
        run_installed(case, Installation::locate())
    }
}

fn run_installed(
    case: &Case,
    installation: Checked<Installation>,
) -> Checked<CaseObservation> {
    let installed = installation.map_err(|e| {
        HandlerError::unavailable(format!("public build prerequisites: {e}"))
    })?;
    let tree = CopyTree::new(case)?;
    let capture = WorkspaceCapture::capture(&tree.0, Discovery::Exact);
    let doc = invoke(&case.manifest().inputs, &installed, &tree.0)?;
    observe(case, &installed, &tree.0, &capture, &doc)
}
