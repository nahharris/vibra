//! The format plan: one confined document, formatted by its extension.
//!
//! `docs/spec/05-tooling.md`, "Formatting" and the `PATH` operand of
//! "Command surface":
//!
//! 1. The extension selects the grammar: `.vib` is source, `.vibon` is
//!    VIBON, and any other path is invalid input before anything is read.
//! 2. `PATH` is workspace-relative and decided as a destination of an edit
//!    is (Q17): the file is reached from the workspace root one real name at
//!    a time through the scoped adapter and read through that handle, so
//!    nothing is read through a link. A `..` is `@module.pathEscape`; a
//!    symbolic link, a junction, another volume, a component whose real name
//!    differs, and an absent or unreadable file are `@module.ioError`; each
//!    at offset 0 of the path, in a preview as with `--write`. The path a
//!    plan names is then the file's real path.
//! 3. A VIBON document gets the source-preserving formatter. A source
//!    document that is not a captured module is formatted by syntax alone.
//!    A captured module is formatted, and the candidate text is checked in
//!    place of the captured bytes. When the check of the module is
//!    unavailable (`@tool.unavailable`), formatting proceeds from syntax
//!    alone and the incomplete check reports nothing.
//! 4. A document the reader recovered from is kept byte for byte. A
//!    document that is not UTF-8 plans no edit and has no text: it is never
//!    decoded lossily.
//!
//! The plan is a preview. `fmt --write` publishes it through the commit of
//! an edit plan when the text changed and no error diagnostic is present.

use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, Level};
use vibra_fmt::format_document;
use vibra_fs_scope::{ScopeError, ScopedDir};
use vibra_syntax::{DocumentMode, parse};

use crate::approval::{self, ApprovalState, Expectations, pin};
use crate::discovery::{DiscoveredProject, Discovery};
use crate::edit::apply::is_coordination_fault;
use crate::edit::coordination::{Hold, Mode};
use crate::nesting::SOURCE_NESTING;
use crate::revision::workspace_revision;
use crate::semantic::check_snapshot;
use crate::snapshot::{Captured, Holding, SourceSnapshot};
use crate::tree::{FileTree, RealTree};

/// The project found for a workspace, captured once.
#[derive(Clone, Debug)]
pub struct WorkspaceCapture {
    project: Option<DiscoveredProject>,
    root: Option<PathBuf>,
    observations: Vec<crate::tree::Observation>,
    snapshot: Option<SourceSnapshot>,
    diagnostics: Vec<Diagnostic>,
    documents: Vec<(String, Vec<u8>)>,
    revision: Option<String>,
    packages: Vec<PathBuf>,
}

impl WorkspaceCapture {
    /// Discovers the project of `workspace` and captures its snapshot as a
    /// reading command does, releasing its hold once the capture is
    /// complete.
    #[must_use]
    pub fn capture(workspace: &Path, discovery: Discovery) -> Self {
        let (capture, hold) = Self::capture_holding(workspace, discovery, Mode::Shared);
        if let Some(hold) = hold {
            hold.release();
        }
        capture
    }

    /// Discovers the project of `workspace` and captures its snapshot,
    /// holding its packages in `mode`, and returns the hold, which the caller
    /// releases.
    ///
    /// The revision is that of the snapshot; when discovery or the walk
    /// fails there is none (Q61).
    pub fn capture_holding(
        workspace: &Path,
        discovery: Discovery,
        mode: Mode,
    ) -> (Self, Option<Hold>) {
        Self::capture_holding_also(workspace, discovery, mode, &[])
    }

    /// [`Self::capture_holding`], with `also` in the set from the start: the
    /// packages a staged capture read, which a command holds when it begins
    /// again with the larger set (Q56).
    pub fn capture_holding_also(
        workspace: &Path,
        discovery: Discovery,
        mode: Mode,
        also: &[PathBuf],
    ) -> (Self, Option<Hold>) {
        Self::capture_through(
            &RealTree::new(),
            workspace,
            discovery,
            &Holding::Acquire {
                mode,
                also: also.to_vec(),
            },
        )
    }

    /// Discovers the project of `workspace` and captures its snapshot
    /// through `tree`, inside the hold of the command that captured before
    /// it, taking no lock: the staged tree of an edit plan, whose capture is
    /// that of the written tree (Q45), and the tree as it is after a write
    /// stopped.
    #[must_use]
    pub fn capture_in(
        tree: &dyn FileTree,
        workspace: &Path,
        discovery: Discovery,
    ) -> Self {
        Self::capture_through(tree, workspace, discovery, &Holding::Inside).0
    }

    fn capture_through(
        tree: &dyn FileTree,
        workspace: &Path,
        discovery: Discovery,
        holding: &Holding,
    ) -> (Self, Option<Hold>) {
        let Captured {
            project,
            root,
            snapshot,
            documents,
            hold,
            packages,
        } = SourceSnapshot::capture_with(tree, workspace, discovery, holding);
        let observations = tree.observations();
        let Some(project) = project else {
            let capture = Self {
                project: None,
                root,
                observations,
                snapshot: None,
                diagnostics: snapshot.err().unwrap_or_default(),
                documents,
                revision: None,
                packages,
            };
            return (capture, hold);
        };
        let capture = match snapshot {
            Ok(snapshot) => {
                let revision = workspace_revision(&snapshot.revision_records()).ok();
                Self {
                    project: Some(project),
                    root,
                    observations,
                    snapshot: Some(snapshot),
                    diagnostics: Vec::new(),
                    documents,
                    revision,
                    packages,
                }
            }
            // A revision names a captured input set: a capture that failed
            // has none, and a revision of the records it did read would name
            // something smaller than the tree (Q61).
            Err(diagnostics) => Self {
                revision: None,
                project: Some(project),
                root,
                observations,
                snapshot: None,
                diagnostics,
                documents,
                packages,
            },
        };
        (capture, hold)
    }

    /// The local packages the capture read, the root's first: the set its
    /// command holds (Q56).
    #[must_use]
    pub fn packages(&self) -> &[PathBuf] {
        &self.packages
    }
    /// The discovered project, when discovery succeeded.
    #[must_use]
    pub const fn project(&self) -> Option<&DiscoveredProject> {
        self.project.as_ref()
    }

    /// The root discovery located: the project's, or the directory of a
    /// marker that does not decode; `None` when discovery found no marker.
    #[must_use]
    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Every observation the capture's tree made, in order: what the commit
    /// of a plan made against it replays (Q51).
    #[must_use]
    pub fn observations(&self) -> &[crate::tree::Observation] {
        &self.observations
    }

    /// The snapshot, when discovery and the walk succeeded.
    #[must_use]
    pub const fn snapshot(&self) -> Option<&SourceSnapshot> {
        self.snapshot.as_ref()
    }

    /// The faults of discovery or of the walk.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// When the walk failed, the bytes of each input document it decoded
    /// (an approval, a dependency's project file), by source identity: the
    /// text the faults' spans are computed from.
    #[must_use]
    pub fn documents(&self) -> &[(String, Vec<u8>)] {
        &self.documents
    }

    /// The limits the capture reached, by the name `limits.reached` gives
    /// them: the snapshot's ([`SourceSnapshot::limits_reached`]), and
    /// `sourceNesting` when a project file is nested past the source nesting
    /// limit, the only limit capture measures.
    #[must_use]
    pub fn limits_reached(&self) -> Vec<String> {
        if let Some(snapshot) = &self.snapshot {
            return snapshot.limits_reached();
        }
        if self
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code() == DiagnosticCode::ToolLimitExceeded)
        {
            vec![SOURCE_NESTING.to_owned()]
        } else {
            Vec::new()
        }
    }

    /// The workspace revision of the snapshot, `None` when no snapshot was
    /// taken: discovery or the walk failed.
    #[must_use]
    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    /// Whether the capture was refused its hold: `@project.busy`, or
    /// `@project.ioError` at a coordination file. Nothing was read, so
    /// nothing is decided against the capture.
    #[must_use]
    pub fn hold_refused(&self) -> bool {
        self.diagnostics.iter().any(is_coordination_fault)
    }

    /// What a command that reports the capture's faults answers beside the
    /// preconditions `unmet` of its line that do not hold on the capture: the
    /// capture's faults ([`Self::diagnostics`], none when a snapshot was
    /// taken) and `unmet`, in the envelope's order. A capture refused its
    /// hold read nothing, so it answers its refusal alone and decides no
    /// precondition ([`Self::hold_refused`]).
    #[must_use]
    pub fn faults_with(&self, unmet: Vec<Diagnostic>) -> Vec<Diagnostic> {
        let mut faults = self.diagnostics.clone();
        if unmet.is_empty() || self.hold_refused() {
            return faults;
        }
        faults.extend(unmet);
        crate::snapshot::sorted(faults)
    }
}

/// Why a path is not a document `fmt` formats: invalid input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InvalidPath {
    reason: String,
}

impl InvalidPath {
    /// What is wrong with the path.
    #[must_use]
    pub fn reason(&self) -> &str {
        &self.reason
    }
}

impl std::fmt::Display for InvalidPath {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.reason)
    }
}

impl std::error::Error for InvalidPath {}

/// One formatted document, before anything is written.
#[derive(Clone, Debug)]
pub struct FormatPlan {
    path: String,
    file: Option<PathBuf>,
    bytes: Vec<u8>,
    changed: bool,
    text: Option<String>,
    diagnostics: Vec<Diagnostic>,
    revision: Option<String>,
    approvals: Vec<ApprovalState>,
    path_refused: bool,
}

impl FormatPlan {
    /// Whether the path was refused as the destination of an edit is (Q17):
    /// a symbolic link, a junction, another volume, or a component whose
    /// real name differs on it, or a root that cannot be held. Nothing was
    /// read through it, and the command answers it as an edit answers a
    /// refused destination, `@command.operationalFailure`, in a preview as
    /// with `--write`.
    #[must_use]
    pub const fn refuses_its_path(&self) -> bool {
        self.path_refused
    }

    /// The state of every approval document of the captured snapshot: from
    /// the bytes alone ([crate::approval::state] with no check), @stale
    /// with the causes the bytes decide or @unchecked, unless a pin was
    /// named, which is decided on a check of the snapshot as captured.
    #[must_use]
    pub fn approvals(&self) -> &[ApprovalState] {
        &self.approvals
    }

    /// The file the path names, beneath the canonical workspace root, when
    /// it was reached by its real names.
    #[must_use]
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The bytes the plan formatted: the captured module's, or the file's as
    /// read; empty when the file was never read.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The workspace-relative path, written with `/`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Whether the input bytes differ from the formatted bytes.
    #[must_use]
    pub const fn changed(&self) -> bool {
        self.changed
    }

    /// The formatted text, or the planned text when diagnostics prevent
    /// writing; the file's bytes unchanged when the reader recovered.
    /// `None` when the file was never read or is not UTF-8. Every span of
    /// [`Self::diagnostics`] that names the path is an offset into it.
    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    /// The diagnostics of the document, in order.
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Whether any diagnostic is an error.
    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.level() == Level::Error)
    }

    /// The workspace revision of the captured snapshot, `None` when no
    /// snapshot was taken.
    #[must_use]
    pub fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }
}

/// The grammar of `path` by its extension.
///
/// # Errors
///
/// Any other extension is invalid input.
pub fn format_mode(path: &str) -> Result<DocumentMode, InvalidPath> {
    DocumentMode::from_path(path).ok_or_else(|| InvalidPath {
        reason: format!("`{path}` is neither a `.vib` nor a `.vibon` file"),
    })
}

/// The path with `\` written as `/` and `.` parts removed, or `None` when it
/// is absolute or holds a `..`, which no real name is (Q17).
fn normalize(path: &str) -> Option<String> {
    let written = path.replace('\\', "/");
    if written.starts_with('/') || Path::new(path).is_absolute() {
        return None;
    }
    if Path::new(path)
        .components()
        .any(|component| matches!(component, Component::Prefix(_) | Component::RootDir))
    {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for part in written.split('/') {
        match part {
            "" | "." => {}
            ".." => return None,
            part => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

fn path_fault(code: DiagnosticCode, path: &str, message: String) -> Box<Diagnostic> {
    Box::new(Diagnostic::new(code, ByteSpan::empty_at(0), message).with_source_id(path))
}

/// The canonical path of the entry at `path`, inspected through `tree`;
/// `NotFound` for an absent entry or a dangling link.
fn canonical(tree: &RealTree, path: &Path) -> io::Result<PathBuf> {
    tree.kind(path)?
        .and_then(|kind| kind.canonical().map(Path::to_path_buf))
        .ok_or_else(|| io::Error::from(ErrorKind::NotFound))
}

/// Why a file was not reached: its diagnostic, and whether the path itself
/// was refused (a link, a junction, another volume, a component whose real
/// name differs, a root that cannot be held) rather than naming no file.
struct Unreached {
    diagnostic: Box<Diagnostic>,
    refused: bool,
}

/// The file at `relative` beneath the canonical `root` and its bytes: the
/// root held once, the file opened from it one real name at a time through
/// the scoped adapter, which follows no link and crosses no volume, its real
/// names compared with the path's, and its bytes read through that handle
/// (Q17). Any refusal is the fault, before anything is read through it.
fn reach(root: &Path, relative: &str) -> Result<(PathBuf, Vec<u8>), Unreached> {
    let fault = |message: String, refused: bool| Unreached {
        diagnostic: path_fault(DiagnosticCode::ModuleIoError, relative, message),
        refused,
    };
    let refused = |error: &ScopeError| match error {
        ScopeError::NotFound => fault("the file does not exist".to_owned(), false),
        other => fault(
            format!("the path is refused: {}", crate::edit::apply::reason(other)),
            true,
        ),
    };
    let names = relative.split('/').collect::<Vec<_>>();
    let directory = ScopedDir::open_root(root).map_err(|error| {
        fault(
            format!(
                "cannot hold the workspace root: {}",
                crate::edit::apply::reason(&error)
            ),
            true,
        )
    })?;
    let opened = directory.open_read(&names).map_err(|walk| walk.error);
    let read = opened.and_then(|mut file| {
        if file.real_names() != names.as_slice() {
            return Err(ScopeError::DeniedName);
        }
        let size = file.size();
        file.read_at_most(size.saturating_add(1))
    });
    let _ = directory.close();
    let bytes = read.map_err(|error| refused(&error))?;
    let file = names
        .iter()
        .fold(root.to_path_buf(), |at, name| at.join(name));
    Ok((file, bytes))
}

/// The project-relative source identity of the canonical `file`.
fn source_id_in(project: &DiscoveredProject, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(project.root()).ok()?;
    let parts = relative
        .components()
        .map(|component| match component {
            Component::Normal(part) => part.to_str(),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

/// Plans the format of `path`, a workspace-relative document, in the
/// workspace `capture` holds, whose root is `workspace`, under the
/// `expectations` of the command line.
///
/// # Errors
///
/// [`InvalidPath`] when the extension selects no grammar or the path is
/// empty.
pub fn plan_format(
    workspace: &Path,
    capture: &WorkspaceCapture,
    path: &str,
    expectations: &Expectations,
) -> Result<FormatPlan, InvalidPath> {
    let mode = format_mode(path)?;
    let revision = capture.revision().map(str::to_owned);
    // The approvals of the snapshot as captured, and the one decision of a
    // pin, before anything is read or formatted: a pin is decided on a
    // check of the captured snapshot, never on the candidate.
    let (approvals, refusal) = match capture.snapshot() {
        Some(snapshot) if pin::requested(expectations) => {
            let check = check_snapshot(snapshot, None, &Expectations::default());
            let approvals = check.approvals().to_vec();
            let refusal =
                pin::admit(expectations, Some(snapshot), &approvals, None).err();
            (approvals, refusal)
        }
        Some(snapshot) => (approval::state(snapshot, None), None),
        None => (Vec::new(), pin::admit(expectations, None, &[], None).err()),
    };
    let refused = |relative: &str, diagnostic: Box<Diagnostic>| FormatPlan {
        path: relative.to_owned(),
        file: None,
        bytes: Vec::new(),
        changed: false,
        text: None,
        diagnostics: vec![*diagnostic],
        revision: revision.clone(),
        approvals: approvals.clone(),
        path_refused: false,
    };
    let written = path.replace('\\', "/");
    if let Some(refusal) = refusal {
        return Ok(refused(&written, refusal));
    }
    let Some(relative) = normalize(path) else {
        return Ok(refused(
            &written,
            path_fault(
                DiagnosticCode::ModulePathEscape,
                &written,
                "the path leaves the workspace root".to_owned(),
            ),
        ));
    };
    // The root is the directory the command was invoked in; the document
    // is reached from it through the scoped adapter.
    let tree = RealTree::new();
    let root = match canonical(&tree, workspace) {
        Ok(root) => root,
        Err(error) => {
            return Ok(refused(
                &relative,
                path_fault(
                    DiagnosticCode::ModuleIoError,
                    &relative,
                    format!("cannot resolve the workspace root: {error}"),
                ),
            ));
        }
    };
    let (file, read) = match reach(&root, &relative) {
        Ok(reached) => reached,
        Err(unreached) => {
            return Ok(FormatPlan {
                path_refused: unreached.refused,
                ..refused(&relative, unreached.diagnostic)
            });
        }
    };
    let module = capture.snapshot().and_then(|snapshot| {
        let source_id = source_id_in(capture.project()?, &file)?;
        snapshot
            .modules()
            .find(|module| module.source_id() == source_id)
            .map(|module| (snapshot, source_id, module.bytes().to_vec()))
    });
    let bytes = match &module {
        Some((_, _, bytes)) if mode == DocumentMode::Source => bytes.clone(),
        _ => read,
    };
    let document = parse(mode, Some(&relative), &bytes);
    let mut diagnostics = document.diagnostics().to_vec();
    let text = format_document(&document)
        .or_else(|| std::str::from_utf8(&bytes).ok().map(str::to_owned));
    if mode == DocumentMode::Source
        && diagnostics.is_empty()
        && let Some((snapshot, source_id, _)) = &module
        && let Some(text) = &text
    {
        diagnostics.extend(check_candidate(snapshot, source_id, &relative, text));
    }
    Ok(FormatPlan {
        changed: text.as_ref().is_some_and(|text| bytes != text.as_bytes()),
        path: relative,
        file: Some(file),
        bytes,
        text,
        diagnostics,
        revision,
        approvals,
        path_refused: false,
    })
}

/// The diagnostics of the captured module `source_id` when `candidate`
/// replaces its bytes, named by `path`: none when the check of the module
/// is unavailable, or when a module of the snapshot is nested past the source
/// nesting limit, so that no check runs and the text is formatted by its
/// syntax alone.
fn check_candidate(
    snapshot: &SourceSnapshot,
    source_id: &str,
    path: &str,
    candidate: &str,
) -> Vec<Diagnostic> {
    let Some(replaced) = snapshot.with_module_bytes(source_id, candidate.as_bytes())
    else {
        return Vec::new();
    };
    if !replaced.limit_faults().is_empty() {
        return Vec::new();
    }
    let check = check_snapshot(&replaced, None, &Expectations::default());
    let own = check
        .diagnostics()
        .iter()
        .filter(|diagnostic| {
            diagnostic
                .source_id()
                .is_none_or(|owner| owner == source_id)
        })
        .collect::<Vec<_>>();
    if own
        .iter()
        .any(|diagnostic| diagnostic.code() == DiagnosticCode::ToolUnavailable)
    {
        return Vec::new();
    }
    own.into_iter()
        .map(|diagnostic| {
            if diagnostic.source_id().is_some() {
                diagnostic.clone().with_source_id(path)
            } else {
                diagnostic.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn a_path_is_normalized_or_refused() {
        assert_eq!(
            normalize("src/app/main.vib").as_deref(),
            Some("src/app/main.vib")
        );
        assert_eq!(
            normalize("src\\app/./main.vib").as_deref(),
            Some("src/app/main.vib")
        );
        // No real name is `..`, inside the root or not (Q17).
        assert_eq!(normalize("src\\..\\src/app/main.vib"), None);
        assert_eq!(normalize("src/app/../app/main.vib"), None);
        assert_eq!(normalize("../other/a.vib"), None);
        assert_eq!(normalize("src/../../a.vib"), None);
        assert_eq!(normalize("/a.vib"), None);
        assert_eq!(normalize("."), None);
    }
}
