//! The commit of a plan: the one write path of the engine.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans" ("Applying a
//! plan", "Coordination"), and `docs/roadmap/v0.0.2/m3/spec-questions.md`,
//! Q15, Q17, Q47, Q50, Q51, Q52, Q54, Q56, Q58, Q63. [`apply`] does
//! everything inside one exclusive hold over the command's package set, in
//! this order, stopping at the first refusal with nothing written:
//!
//! 1. the holds of every package of the set ([`coordination::acquire`]),
//!    the set grown and acquired again when the staged capture read a
//!    package the hold does not cover, and the capture;
//! 2. the expected revision against the capture's (none when the capture
//!    failed, which no expected revision equals), else `@tool.stalePlan`;
//! 3. the pin admitted on the pre-state, else `@project.staleApproval` or
//!    `@grant.invalidBinding`: the expected revision and the pin are
//!    preconditions on the capture alone, decided together before anything
//!    else, and every one that does not hold is stated in the one refusal
//!    ([`Applied::Unmet`]);
//! 4. the plan computed on the capture by the caller's planner: a syntax
//!    rejection, an invalid plan, or an invalid subject answers here;
//! 5. the largest result the write can end with, rendered by the caller's
//!    bound ([`Worst`]): an oversized one is [`Applied::Exhausted`];
//! 6. the pin admitted on the staged result, else `@tool.actionDenied`;
//! 7. every destination decided by the destination rule, reached from the
//!    root one real name at a time, and preflighted;
//! 8. every observation of both captures replayed against the live tree,
//!    then each destination's bytes against the plan's revision and each
//!    edit's fingerprint;
//! 9. the directories a created document needs, then every reserved file
//!    `.<leaf>.vibra-publish` created, written, and flushed;
//! 10. the moves in path order, each followed by the identity check of its
//!     destination and by its directory's flush, `written` and `durable`
//!     set once each returned;
//! 11. the tree read again under the hold, the revision of the result;
//! 12. the holds released.
//!
//! [`preview`] is the same command without its moves: items 1 to 8 under a
//! shared hold, as a reader, so it creates nothing, and its answer is the
//! one the write gives before its first move (`docs/spec/05-tooling.md`,
//! "Command surface"). No decision exists in one arm only.
//!
//! Nothing is created but the directories a plan needs, the reserved files,
//! and a coordination file; nothing removed but a reserved file and a
//! destination the plan removes; nothing renamed but a reserved file over or
//! into its destination. No move is retried and none undone.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, Level};
use vibra_fs_scope::{RenameMode, ScopeError, ScopedDir, ScopedFile, ScopedParent};
use vibra_syntax::DocumentMode;

use super::coordination::{self, Mode, hook, hook::Point};
use super::plan::{
    Change, Edit, EditPlan, PlanBuilder, PlanDocument, Planned as Built, Voided, digest,
};
use super::staged::StagedTree;
use super::{Planned, Proposal};
use crate::approval::{self, ApprovalState, Expectations, pin};
use crate::discovery::Discovery;
use crate::format_plan::{FormatPlan, WorkspaceCapture};
use crate::project::PROJECT_FILE_NAME;
use crate::semantic::check_snapshot;
use crate::tree::{FileTree, Observation, RealTree};

/// The longest reason a failure record of a write carries, in bytes: the
/// bound of its one record of bounded size (Q58).
pub const REASON_LIMIT: usize = 1024;

/// The suffix of a reserved file's name: `.<leaf>.vibra-publish` beside the
/// destination `<leaf>`.
pub const RESERVED_SUFFIX: &str = ".vibra-publish";

/// The directory of the approval documents.
pub const APPROVALS: &str = "approvals";

/// The lock of a project's dependencies (`docs/spec/04-programs-and-packages.md`).
const LOCK: &str = "project-lock.vibon";

/// The workspace's directory of vendored trees, `vibra project sync`'s
/// (`docs/spec/04-programs-and-packages.md`, "Dependencies and lock").
const VENDOR: &str = "dep";

/// The reserved name of the destination leaf `leaf`.
#[must_use]
pub fn reserved_name(leaf: &str) -> String {
    format!(".{leaf}{RESERVED_SUFFIX}")
}

/// The destinations a write admits besides the modules and project files
/// of the captured snapshot (Q17, Q63, Q7b).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destinations {
    /// Modules of the local units, modules to create under their roots, and
    /// project files of the local packages: an edit plan.
    Source,
    /// Those, and one confined `.vib` or `.vibon` file that is no module, no
    /// project file, no approval, no lock, and no reserved name, whose
    /// package is held: `fmt --write`.
    SyntaxOnly,
    /// The one approval document of the target, `approvals/<name>.vibon`,
    /// and nothing else: `approve --write`.
    Approval(String),
}

/// The largest result a write can end with, which the caller renders into
/// its bounded sink before the first move (Q58): the plan with every
/// document's bits, a revision, and one failure record of bounded size.
#[derive(Debug)]
pub struct Worst<'a> {
    /// The capture the plan was computed against.
    pub capture: &'a WorkspaceCapture,
    /// The plan, its bits as a preview has them; the caller renders each
    /// at its longest.
    pub proposal: &'a Proposal,
    /// The failure record at its largest: the plan's longest document path
    /// and a reason of [`REASON_LIMIT`] bytes that each render at their
    /// longest.
    pub failure: Diagnostic,
    /// The approval states the envelope states, those of the capture
    /// ([`Outcome::approvals`]).
    pub approvals: &'a [ApprovalState],
}

/// A write that moved at least one document, or every one.
#[derive(Clone, Debug)]
pub struct Written {
    /// The plan, its `written` and `durable` bits set by the moves and the
    /// flushes; after an installed object that is not the staged one, its
    /// facts emptied and its resulting diagnostics those of the tree as it
    /// is, and so after a tree read again that is not the plan's result.
    pub proposal: Proposal,
    /// The revision of the tree the write left, read again under the hold
    /// after the last move or the stop: `None` when that tree has no
    /// snapshot.
    pub resulting_revision: Option<String>,
}

/// What a write did.
#[derive(Clone, Debug)]
pub enum Applied {
    /// No hold was taken: `@project.busy`, or a coordination file that is
    /// no regular file with one link (`@project.ioError`). Nothing read.
    Blocked(Vec<Diagnostic>),
    /// The planner answered no writable plan: the answer, as a preview
    /// answers it. Nothing written.
    Unplanned(Planned),
    /// A destination of `fmt --write` the command does not hold or may not
    /// write: invalid input, and why. Nothing written.
    Invalid(String),
    /// The largest result does not fit the output bound: the exhausted
    /// envelope with `applied: false`. Nothing written.
    Exhausted(Box<Proposal>),
    /// The preconditions on the snapshot read first, decided together before
    /// the plan ([`pin::preconditions`]): every one that does not hold, the
    /// expected revision (`@tool.stalePlan`) and the pin
    /// (`@project.staleApproval` or `@grant.invalidBinding`), in the
    /// envelope's order. No plan, nothing written.
    Unmet(Vec<Diagnostic>),
    /// An observation or a destination's bytes differ: `@tool.stalePlan`.
    /// Nothing written.
    Stale(Box<Proposal>, Diagnostic),
    /// The pin refuses the staged result: `@tool.actionDenied`. Nothing
    /// written.
    Denied(Box<Proposal>, Diagnostic),
    /// A preview that passed every decision of its write: the plan, nothing
    /// staged and nothing written ([`preview`]).
    Previewed(Box<Proposal>),
    /// A destination the rule or the preflight refuses, or a staging that
    /// failed, or a first move that failed: `@module.ioError` or
    /// `@project.ioError`. Nothing written.
    Failed(Box<Proposal>, Diagnostic),
    /// A move, a flush, or an identity check failed after a move, or the
    /// tree read again after the last move is not the plan's result, changed
    /// behind the tool after the replay (`@tool.stalePlan`): the documents'
    /// bits say what was written and durable.
    Interrupted(Box<Written>, Diagnostic),
    /// Every document written and durable.
    Applied(Box<Written>),
}

/// A write's outcome with the capture it was planned against.
#[derive(Clone, Debug)]
pub struct Outcome {
    /// The capture under the hold.
    pub capture: WorkspaceCapture,
    /// The state of every approval of the capture, the snapshot the command
    /// read first, which its envelope states: as the check the command ran
    /// on it decided (the check of a pin, or the planner's), so a current
    /// approval reads `@current` as `check` states it; from the bytes alone
    /// when the command ran no check of it. Empty when no snapshot was read.
    pub approvals: Vec<ApprovalState>,
    /// What the write did.
    pub applied: Applied,
}

/// What a writer asks of [`apply`].
pub struct Request<'a> {
    /// The directory the command was invoked in.
    pub workspace: &'a Path,
    /// How the project is found from it.
    pub discovery: Discovery,
    /// The caller's expected revision and pin.
    pub expectations: &'a Expectations,
    /// The destinations the write admits.
    pub destinations: Destinations,
    /// Whether the largest result fits the output bound.
    pub fits: &'a dyn Fn(&Worst<'_>) -> bool,
    /// The plan of the capture under the hold.
    pub plan: &'a dyn Fn(&WorkspaceCapture) -> Planned,
}

impl std::fmt::Debug for Request<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Request")
            .field("workspace", &self.workspace)
            .field("destinations", &self.destinations)
            .finish_non_exhaustive()
    }
}

/// Commits the plan `request` computes, inside one exclusive hold of the
/// command's package set, which it releases after its last flush or at its
/// refusal.
#[must_use]
pub fn apply(request: &Request<'_>) -> Outcome {
    run(request, Arm::Write)
}

/// The preview of the plan `request` computes: every decision [`apply`]
/// makes before its first move, in the same order, under a shared hold of
/// the command's package set, as a reader. It creates nothing (I6), and it
/// answers [`Applied::Previewed`] where the write would stage, or the
/// refusal the write would give.
#[must_use]
pub fn preview(request: &Request<'_>) -> Outcome {
    run(request, Arm::Preview)
}

/// Whether a command writes or previews.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Arm {
    /// `--write`: an exclusive hold, and the moves after the gate.
    Write,
    /// A preview: a shared hold, and nothing after the gate.
    Preview,
}

/// What one round of a command decided under its hold.
enum Round {
    /// The staged capture read packages the hold does not cover.
    Grow(Vec<PathBuf>),
    /// The command's answer, and the approval states of the capture
    /// ([`Outcome::approvals`]).
    Answer(Applied, Vec<ApprovalState>),
}

/// The command of `request` in `arm`: the holds, grown and acquired again
/// a bounded number of times, and the decisions under them.
fn run(request: &Request<'_>, arm: Arm) -> Outcome {
    let mode = match arm {
        Arm::Write => Mode::Exclusive,
        Arm::Preview => Mode::Shared,
    };
    let mut also: Vec<PathBuf> = Vec::new();
    let mut last = None;
    for _ in 0..coordination::ROUNDS {
        let (capture, hold) = WorkspaceCapture::capture_holding_also(
            request.workspace,
            request.discovery,
            mode,
            &also,
        );
        let Some(hold) = hold else {
            let blocked = capture
                .diagnostics()
                .iter()
                .filter(|diagnostic| is_coordination_fault(diagnostic))
                .cloned()
                .collect::<Vec<_>>();
            let (approvals, applied) = if blocked.is_empty() {
                let planned = (request.plan)(&capture);
                (
                    ran(&capture, None, Some(&planned)),
                    Applied::Unplanned(planned),
                )
            } else {
                (Vec::new(), Applied::Blocked(blocked))
            };
            return Outcome {
                capture,
                approvals,
                applied,
            };
        };
        match decide(request, arm, &capture, hold.packages()) {
            Round::Grow(missing) => {
                // The staged project reads a package the hold does not
                // cover: everything is released and acquired again with it
                // (Q56).
                hold.release();
                also.extend(missing);
                last = Some(capture);
            }
            Round::Answer(applied, approvals) => match arm {
                Arm::Write => {
                    hold.release();
                    return Outcome {
                        capture,
                        approvals,
                        applied,
                    };
                }
                Arm::Preview => {
                    // A writer that started while the reader held nothing
                    // makes it begin again (Q56).
                    if hold.finish() == coordination::Released::Retry {
                        last = Some(capture);
                        continue;
                    }
                    return Outcome {
                        capture,
                        approvals,
                        applied,
                    };
                }
            },
        }
    }
    let capture = last.unwrap_or_else(|| {
        WorkspaceCapture::capture_in(&NoTree, request.workspace, request.discovery)
    });
    let busy = coordination::Busy::new(request.workspace).diagnostic();
    Outcome {
        capture,
        approvals: Vec::new(),
        applied: Applied::Blocked(vec![busy]),
    }
}

/// The approval states of `capture` the command states ([`Outcome::approvals`]):
/// those of the check of the pin, `checked`, or of the check the planner ran
/// for `planned`; from the bytes alone when the command ran neither. No
/// check runs here.
fn ran(
    capture: &WorkspaceCapture,
    checked: Option<Vec<ApprovalState>>,
    planned: Option<&Planned>,
) -> Vec<ApprovalState> {
    let planner = match planned {
        Some(Planned::Plan(proposal) | Planned::Invalid(proposal, _)) => {
            proposal.approvals.clone()
        }
        _ => None,
    };
    checked.or(planner).unwrap_or_else(|| {
        capture
            .snapshot()
            .map(|snapshot| approval::state(snapshot, None))
            .unwrap_or_default()
    })
}

/// Items 2 to 11 of the command, on `capture`, under the hold of
/// `packages`: the expected revision and the pin on the pre-state, which
/// need the capture alone; then the plan; then the commit's gate and, for a
/// write, its moves.
fn decide(
    request: &Request<'_>,
    arm: Arm,
    capture: &WorkspaceCapture,
    packages: &[PathBuf],
) -> Round {
    let expectations = request.expectations;
    // The pin is decided on a check of the pre-state, so a current approval
    // reads `@current` (Q40).
    let checked = pin::requested(expectations).then(|| {
        capture
            .snapshot()
            .map(|snapshot| {
                check_snapshot(snapshot, None, &Expectations::default())
                    .approvals()
                    .to_vec()
            })
            .unwrap_or_default()
    });
    // The expected revision and the pin, together: each that does not hold
    // is stated.
    let pinned = match pin::preconditions(
        expectations,
        capture.revision(),
        capture.snapshot(),
        checked.as_deref().unwrap_or_default(),
        None,
    ) {
        Ok(pinned) => pinned,
        Err(unmet) => {
            let approvals = ran(capture, checked, None);
            return Round::Answer(Applied::Unmet(unmet), approvals);
        }
    };
    let planned = (request.plan)(capture);
    let approvals = ran(capture, checked, Some(&planned));
    let proposal = match planned {
        Planned::Plan(proposal) => proposal,
        other => return Round::Answer(Applied::Unplanned(other), approvals),
    };
    let staged = staged_capture(capture, &proposal);
    let missing = staged
        .packages()
        .iter()
        .filter(|package| !packages.contains(package))
        .cloned()
        .collect::<Vec<_>>();
    if !missing.is_empty() {
        return Round::Grow(missing);
    }
    let commit = Commit {
        request,
        capture,
        staged: &staged,
        proposal: *proposal,
    };
    let applied = commit.run(arm, packages, &approvals, pinned.as_ref());
    Round::Answer(applied, approvals)
}

/// A tree with nothing in it: the capture of a command whose set never
/// settled reads nothing.
struct NoTree;

impl FileTree for NoTree {
    fn read(&self, _: &Path) -> io::Result<Vec<u8>> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }

    fn list(&self, _: &Path) -> io::Result<Vec<std::ffi::OsString>> {
        Err(io::Error::from(io::ErrorKind::NotFound))
    }

    fn kind(&self, _: &Path) -> io::Result<Option<crate::tree::Kind>> {
        Ok(None)
    }

    fn observations(&self) -> Vec<Observation> {
        Vec::new()
    }
}

/// Publishes the source documents of a plan: [`apply`] with the source
/// destinations, or the syntax-only one of `fmt --write`.
#[must_use]
pub fn publish_source(request: &Request<'_>) -> Outcome {
    apply(request)
}

/// Publishes the one approval document of `target`, `approvals/<name>.vibon`
/// derived from the target's name alone, through every item of [`apply`]:
/// the arm step 20's `write_approval` calls.
#[must_use]
pub fn publish_approval(request: &Request<'_>, target: &str) -> Outcome {
    run(&approval_request(request, target), Arm::Write)
}

/// The preview of [`publish_approval`]: every decision of its write before
/// the move, under a shared hold ([`preview`]).
#[must_use]
pub fn preview_approval(request: &Request<'_>, target: &str) -> Outcome {
    run(&approval_request(request, target), Arm::Preview)
}

/// `request` with the one destination of the approval of `target`.
fn approval_request<'a>(request: &Request<'a>, target: &str) -> Request<'a> {
    Request {
        workspace: request.workspace,
        discovery: request.discovery,
        expectations: request.expectations,
        destinations: Destinations::Approval(approval_path(target)),
        fits: request.fits,
        plan: request.plan,
    }
}

/// The path of the approval document of `target`, an atom: `@gate` is
/// `approvals/gate.vibon`.
#[must_use]
pub fn approval_path(target: &str) -> String {
    format!(
        "{APPROVALS}/{}{}",
        target.strip_prefix('@').unwrap_or(target),
        ".vibon"
    )
}

/// The one-document plan of `fmt --write`: the whole of `format`'s document
/// replaced by its formatted text, against `capture`, with the approvals the
/// write voids, which the pinned set alone decides (`docs/spec/05-tooling.md`,
/// "Formatting"). Invalid input when there is nothing to write: the text did
/// not change, an error prevents writing, or the file was never read.
#[must_use]
pub fn format_proposal(capture: &WorkspaceCapture, format: &FormatPlan) -> Planned {
    let nothing = || Planned::InvalidInput("nothing to write".to_owned());
    let (Some(root), Some(file), Some(text)) =
        (capture.root(), format.file(), format.text())
    else {
        return nothing();
    };
    if !format.changed() || format.has_errors() {
        return nothing();
    }
    let Some(path) = file
        .strip_prefix(root)
        .ok()
        .and_then(|relative| {
            relative
                .components()
                .map(|component| match component {
                    std::path::Component::Normal(part) => part.to_str(),
                    _ => None,
                })
                .collect::<Option<Vec<_>>>()
        })
        .map(|parts| parts.join("/"))
    else {
        return nothing();
    };
    let kind = if DocumentMode::from_path(&path) == Some(DocumentMode::Data) {
        "@data"
    } else {
        "@source"
    };
    let bytes = format.bytes();
    let Some(edit) = Edit::of_document(
        path.clone(),
        ByteSpan::new(0, bytes.len()),
        text,
        kind,
        bytes,
    ) else {
        return nothing();
    };
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    tree.write(under(root, &path), text.as_bytes().to_vec());
    let staged = WorkspaceCapture::capture_in(&tree, root, Discovery::Exact);
    let mut observations = capture.observations().to_vec();
    observations.extend(tree.observations());
    let mut builder = PlanBuilder::new(
        env!("CARGO_PKG_VERSION"),
        capture.revision().map(str::to_owned),
    )
    .captured(path.clone(), bytes)
    .edit(edit);
    match (capture.snapshot(), staged.snapshot()) {
        (Some(base), Some(after)) => {
            if !approval::state(base, None).is_empty() {
                let before = check_snapshot(base, None, &Expectations::default());
                for voided in approval::voided(before.approvals(), after, None) {
                    builder = builder.voided(Voided {
                        target: voided.target,
                        identity: voided.identity,
                        causes: voided.causes,
                    });
                }
            }
        }
        _ => {
            builder = builder
                .diagnostics(staged.diagnostics().to_vec())
                .incomplete();
        }
    }
    let mut overlay = BTreeMap::new();
    overlay.insert(path, Some(text.as_bytes().to_vec()));
    match builder.build() {
        Built::Plan(plan) => Planned::Plan(Box::new(Proposal {
            plan,
            observations,
            overlay,
            texts: BTreeMap::new(),
            approvals: None,
        })),
        Built::Invalid(_, diagnostic) => Planned::Ambiguous(diagnostic),
    }
}

/// Whether `diagnostic` refused a hold: `@project.busy`, or `@project.ioError`
/// at a coordination file.
pub(crate) fn is_coordination_fault(diagnostic: &Diagnostic) -> bool {
    diagnostic.code() == DiagnosticCode::ProjectBusy
        || (diagnostic.code() == DiagnosticCode::ProjectIoError
            && diagnostic
                .source_id()
                .is_some_and(|source| source.ends_with(coordination::COORDINATION)))
}

/// The capture of the plan's result: the staged tree over the live tree,
/// captured inside the writer's hold.
pub(crate) fn staged_capture(
    capture: &WorkspaceCapture,
    proposal: &Proposal,
) -> WorkspaceCapture {
    let Some(root) = capture.root() else {
        return capture.clone();
    };
    let real = RealTree::new();
    let mut tree = StagedTree::new(&real);
    for (path, bytes) in &proposal.overlay {
        let at = under(root, path);
        match bytes {
            Some(bytes) => tree.write(at, bytes.clone()),
            None => tree.remove(at),
        }
    }
    WorkspaceCapture::capture_in(&tree, root, Discovery::Exact)
}

/// The workspace path `path` beneath `root`.
fn under(root: &Path, path: &str) -> PathBuf {
    path.split('/')
        .fold(root.to_path_buf(), |at, part| at.join(part))
}

/// A refusal before the first move, as the commit answers it.
enum Stop {
    Exhausted,
    Stale(Box<Diagnostic>),
    Denied(Box<Diagnostic>),
    Failed(Box<Diagnostic>),
    Invalid(String),
}

impl Stop {
    fn stale(diagnostic: Diagnostic) -> Self {
        Self::Stale(Box::new(diagnostic))
    }

    fn denied(diagnostic: Diagnostic) -> Self {
        Self::Denied(Box::new(diagnostic))
    }

    fn failed(diagnostic: Diagnostic) -> Self {
        Self::Failed(Box::new(diagnostic))
    }
}
/// One destination of a plan, decided by the destination rule.
struct Destination {
    document: PlanDocument,
    names: Vec<String>,
    /// Whether a failure here is `@project.ioError`: a project file or an
    /// approval.
    project: bool,
    bytes: Option<Vec<u8>>,
}

impl Destination {
    fn leaf(&self) -> &str {
        self.names.last().map_or("", String::as_str)
    }

    fn directories(&self) -> &[String] {
        self.names
            .split_last()
            .map_or(&[], |(_, directories)| directories)
    }

    fn fault(&self, message: impl Into<String>) -> Diagnostic {
        io_fault(self.project, &self.document.path, message)
    }
}

/// `@module.ioError`, or `@project.ioError` when `project`, at offset 0 of
/// `path`, its message cut to [`REASON_LIMIT`] bytes.
fn io_fault(project: bool, path: &str, message: impl Into<String>) -> Diagnostic {
    let code = if project {
        DiagnosticCode::ProjectIoError
    } else {
        DiagnosticCode::ModuleIoError
    };
    Diagnostic::new(code, ByteSpan::empty_at(0), cut(message.into()))
        .with_source_id(path)
}

/// `message` cut to at most [`REASON_LIMIT`] bytes, on a character boundary.
#[must_use]
pub fn cut(mut message: String) -> String {
    if message.len() > REASON_LIMIT {
        let mut end = REASON_LIMIT;
        while !message.is_char_boundary(end) {
            end -= 1;
        }
        message.truncate(end);
    }
    message
}

/// `@tool.stalePlan` with `message`.
fn stale(message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::ToolStalePlan,
        ByteSpan::empty_at(0),
        message.into(),
    )
}

/// The reason of a scope error, for a person: the one wording of a refused
/// destination, which `fmt` gives its refused path too.
pub(crate) fn reason(error: &ScopeError) -> String {
    match error {
        ScopeError::Io(error) => error.to_string(),
        ScopeError::DeniedReparse => {
            "a link, a junction, or another volume is in the way".to_owned()
        }
        ScopeError::DeniedName => "the path is not the entry's real name".to_owned(),
        ScopeError::Denied => "the destination has more than one link".to_owned(),
        ScopeError::ReadOnly => "the destination is read-only".to_owned(),
        ScopeError::NotAFile => "the destination is not a regular file".to_owned(),
        ScopeError::NotADirectory => {
            "a directory of the path is not a directory".to_owned()
        }
        ScopeError::AlreadyExists => "the name exists already".to_owned(),
        other => other.to_string(),
    }
}

/// The commit of one plan under the writer's hold.
struct Commit<'r> {
    request: &'r Request<'r>,
    capture: &'r WorkspaceCapture,
    staged: &'r WorkspaceCapture,
    proposal: Proposal,
}

impl Commit<'_> {
    /// Runs the gate of the commit and, for a write, its moves, under the
    /// caller's hold of `packages`, which the caller releases: the tree is
    /// read again before it is.
    fn run(
        self,
        arm: Arm,
        packages: &[PathBuf],
        before: &[ApprovalState],
        pinned: Option<&pin::Pinned>,
    ) -> Applied {
        let Some(root) = self.capture.root().map(Path::to_path_buf) else {
            return Applied::Unplanned(Planned::InvalidInput(
                "the workspace has no project".to_owned(),
            ));
        };
        hook::reach(packages, &Point::Planned);
        let mut proposal = self.proposal.clone();
        let refused = match self.gate(packages, &root, before, pinned) {
            Ok(gated) => gated,
            Err(stop) => return stopped(stop, proposal),
        };
        let Gated {
            directory,
            mut destinations,
        } = refused;
        if arm == Arm::Preview {
            drop(destinations);
            let _ = directory.close();
            return Applied::Previewed(Box::new(proposal));
        }
        let answer =
            self.publish(packages, &directory, &mut destinations, &mut proposal);
        drop(destinations);
        let _ = directory.close();
        match answer {
            Ok(()) => {
                // Item 11: the tree read again under the hold. A result is
                // read, never predicted: the revision is the tree's, and a
                // tree that is not the plan's result, changed behind the
                // tool after the replay, is answered as one.
                let tree = WorkspaceCapture::capture_in(
                    &RealTree::new(),
                    &root,
                    Discovery::Exact,
                );
                let resulting_revision = tree.revision().map(str::to_owned);
                if resulting_revision.as_deref() == self.staged.revision() {
                    return Applied::Applied(Box::new(Written {
                        proposal,
                        resulting_revision,
                    }));
                }
                // A revision is named only where one exists (Q61): a tree
                // whose capture failed has none.
                let after = resulting_revision.as_deref().map_or_else(
                    || "has no revision, since its capture failed".to_owned(),
                    |revision| format!("is at revision `{revision}`"),
                );
                let result = self.staged.revision().map_or_else(
                    || "the plan's result".to_owned(),
                    |revision| {
                        format!("the revision `{revision}` of the plan's result")
                    },
                );
                let diagnostic = stale(format!(
                    "the tree after the write {after}, not {result}: it changed behind the \
                     tool after the replay"
                ));
                as_installed(&mut proposal, &tree);
                Applied::Interrupted(
                    Box::new(Written {
                        proposal,
                        resulting_revision,
                    }),
                    diagnostic,
                )
            }
            Err(Moved::Before(stop)) => stopped(stop, proposal),
            Err(Moved::After(diagnostic, installed)) => {
                let tree = WorkspaceCapture::capture_in(
                    &RealTree::new(),
                    &root,
                    Discovery::Exact,
                );
                // One rule for every written result: the revision of the
                // tree as it is.
                let resulting_revision = tree.revision().map(str::to_owned);
                if installed {
                    as_installed(&mut proposal, &tree);
                }
                Applied::Interrupted(
                    Box::new(Written {
                        proposal,
                        resulting_revision,
                    }),
                    *diagnostic,
                )
            }
        }
    }

    /// Items 5 to 8 of the command: the render of the worst result, the pin
    /// on the staged result, the destination rule and the preflight, and the
    /// replay of every observation.
    fn gate(
        &self,
        packages: &[PathBuf],
        root: &Path,
        before: &[ApprovalState],
        pinned: Option<&pin::Pinned>,
    ) -> Result<Gated, Stop> {
        let plan = &self.proposal.plan;
        let worst = Worst {
            capture: self.capture,
            proposal: &self.proposal,
            failure: worst_failure(plan),
            approvals: before,
        };
        if !(self.request.fits)(&worst) {
            return Err(Stop::Exhausted);
        }
        hook::reach(packages, &Point::Rendered);
        if let Some(pinned) = pinned {
            self.admit_result(pinned)?;
        }
        let directory = ScopedDir::open_root(root).map_err(|error| {
            Stop::failed(io_fault(
                true,
                PROJECT_FILE_NAME,
                format!("cannot hold the workspace root: {}", reason(&error)),
            ))
        })?;
        let destinations = match self.destinations(packages, &directory) {
            Ok(destinations) => destinations,
            Err(stop) => {
                let _ = directory.close();
                return Err(stop);
            }
        };
        let gated = Gated {
            directory,
            destinations,
        };
        replay(packages, &self.proposal.observations)?;
        gated.check_bytes(plan)?;
        Ok(gated)
    }

    /// The pin, admitted on the pre-state before the plan, admitted on the
    /// staged result (Q40).
    fn admit_result(&self, pinned: &pin::Pinned) -> Result<(), Stop> {
        let plan = &self.proposal.plan;
        // A write never replaces the approval it is pinned to: a renewal is
        // done without the pin, by whoever then moves it (Q40).
        let replaced = approval_path(pinned.target());
        if plan
            .documents
            .iter()
            .any(|document| document.path == replaced)
        {
            return Err(Stop::denied(
                Diagnostic::new(
                    DiagnosticCode::ToolActionDenied,
                    ByteSpan::empty_at(0),
                    format!(
                        "the write would replace the pinned approval `{}` of `{}`",
                        pinned.identity(),
                        pinned.target()
                    ),
                )
                .with_related_source(
                    replaced,
                    ByteSpan::empty_at(0),
                    "the pinned approval this write would replace".to_owned(),
                ),
            ));
        }
        let staged = self.staged.snapshot();
        match staged {
            Some(staged) if plan.complete => {
                let after = check_snapshot(staged, None, &Expectations::default());
                pin::admit_result(pinned, staged, after.approvals())
                    .map_err(|refusal| Stop::denied(*refusal))
            }
            _ => {
                // The tool cannot show the pin would hold: refused, related
                // to the capture fault (Q45).
                let mut denied = Diagnostic::new(
                    DiagnosticCode::ToolActionDenied,
                    ByteSpan::empty_at(0),
                    format!(
                        "the plan's facts are unavailable, so the pinned approval `{}` of `{}` cannot be shown to hold",
                        pinned.identity(),
                        pinned.target()
                    ),
                );
                for fault in plan
                    .resulting_diagnostics
                    .iter()
                    .filter(|diagnostic| diagnostic.level() == Level::Error)
                {
                    denied = match fault.source_id() {
                        Some(source) => denied.with_related_source(
                            source,
                            fault.primary_span(),
                            fault.message(),
                        ),
                        None => {
                            denied.with_related(fault.primary_span(), fault.message())
                        }
                    };
                }
                Err(Stop::denied(denied))
            }
        }
    }

    /// Every destination of the plan, decided by the destination rule from
    /// the snapshots captured under the hold, reached from the root one real
    /// name at a time, and preflighted.
    fn destinations(
        &self,
        packages: &[PathBuf],
        directory: &ScopedDir,
    ) -> Result<Vec<Destination>, Stop> {
        let mut destinations = Vec::new();
        for document in &self.proposal.plan.documents {
            let project = self.rule(packages, directory, document)?;
            let names = document
                .path
                .split('/')
                .map(str::to_owned)
                .collect::<Vec<_>>();
            let bytes = match self.proposal.overlay.get(&document.path) {
                Some(bytes) => bytes.clone(),
                None => {
                    return Err(Stop::failed(io_fault(
                        project,
                        &document.path,
                        "the plan holds no bytes for the document",
                    )));
                }
            };
            let destination = Destination {
                document: document.clone(),
                names,
                project,
                bytes,
            };
            preflight(directory, &destination)?;
            destinations.push(destination);
        }
        Ok(destinations)
    }

    /// The destination rule (Q17, Q44, Q63, Q7b): whether `document` may be
    /// written, and whether it is a project file or an approval.
    fn rule(
        &self,
        packages: &[PathBuf],
        directory: &ScopedDir,
        document: &PlanDocument,
    ) -> Result<bool, Stop> {
        let path = document.path.as_str();
        let names = path.split('/').collect::<Vec<_>>();
        let escapes = path.is_empty()
            || path.starts_with('/')
            || path.contains('\\')
            || path.contains(':')
            || names.iter().any(|name| matches!(*name, "" | "." | ".."));
        if escapes {
            return Err(Stop::failed(
                Diagnostic::new(
                    DiagnosticCode::ModulePathEscape,
                    ByteSpan::empty_at(0),
                    "the path leaves the workspace root".to_owned(),
                )
                .with_source_id(path),
            ));
        }
        let leaf = names.last().copied().unwrap_or_default();
        let not_destination = |why: &str| {
            Stop::failed(io_fault(
                leaf == PROJECT_FILE_NAME,
                path,
                format!("`{path}` is no destination of this write: {why}"),
            ))
        };
        if let Destinations::Approval(approval) = &self.request.destinations {
            return if path == approval {
                Ok(true)
            } else {
                Err(not_destination("an approval write writes its one approval"))
            };
        }
        let modules = |capture: &WorkspaceCapture| {
            capture
                .snapshot()
                .map(|snapshot| {
                    snapshot
                        .modules()
                        .map(|module| module.source_id().to_owned())
                        .collect::<BTreeSet<_>>()
                })
                .unwrap_or_default()
        };
        let reserved =
            leaf.ends_with(RESERVED_SUFFIX) || leaf == coordination::COORDINATION;
        if reserved {
            return Err(not_destination("a reserved name"));
        }
        match document.change {
            Change::Changed | Change::Removed
                if modules(self.capture).contains(path) =>
            {
                return Ok(false);
            }
            Change::Created if modules(self.staged).contains(path) => return Ok(false),
            _ => {}
        }
        if leaf == PROJECT_FILE_NAME {
            let package = names
                .split_last()
                .map(|(_, directories)| directories.join("/"))
                .unwrap_or_default();
            let held = self
                .capture
                .root()
                .map(|root| under(root, &package))
                .is_some_and(|package| {
                    packages.iter().any(|held| same_path(held, &package))
                });
            return if held && document.change == Change::Changed {
                Ok(true)
            } else {
                Err(not_destination(
                    "not the project file of a package this command holds",
                ))
            };
        }
        if self.request.destinations == Destinations::SyntaxOnly
            && document.change == Change::Changed
        {
            return self.syntax_only(packages, directory, path, &names);
        }
        Err(not_destination(
            "not a module, a module to create, or a project file of the captured snapshot",
        ))
    }

    /// The syntax-only destination of `fmt --write` (Q63): a confined `.vib`
    /// or `.vibon` file that is no module, no project file, no approval, no
    /// lock, no reserved name, and not under the workspace's `approvals/`,
    /// whose package, the nearest `project.vibon` above it, is held. Under
    /// the workspace's `dep/` that package is one a project file declares by
    /// `@path`, never the root package (Q64).
    fn syntax_only(
        &self,
        packages: &[PathBuf],
        directory: &ScopedDir,
        path: &str,
        names: &[&str],
    ) -> Result<bool, Stop> {
        let invalid =
            |why: &str| Stop::Invalid(format!("`{path}` cannot be written: {why}"));
        let leaf = names.last().copied().unwrap_or_default();
        if !(leaf.ends_with(".vib") || leaf.ends_with(".vibon")) {
            return Err(invalid("it is neither a `.vib` nor a `.vibon` file"));
        }
        if leaf == LOCK {
            return Err(invalid("it is the lock"));
        }
        // The workspace's own `approvals/` is closed (Q63); a directory of
        // that name elsewhere is an ordinary directory.
        if names.first().is_some_and(|name| *name == APPROVALS) {
            return Err(invalid("the approvals are never written by `fmt`"));
        }
        let Some(root) = self.capture.root() else {
            return Err(invalid("the workspace has no project"));
        };
        // The nearest marker above the file names its package.
        let directories = names.split_last().map_or(&[][..], |(_, rest)| rest);
        for depth in (0..=directories.len()).rev() {
            let prefix = directories.get(..depth).unwrap_or_default();
            let mut marker = prefix.to_vec();
            marker.push(PROJECT_FILE_NAME);
            if directory.stat(&marker).is_ok() {
                let package = under(root, &prefix.join("/"));
                if !packages.iter().any(|held| same_path(held, &package)) {
                    return Err(invalid(
                        "it belongs to a package this command does not hold",
                    ));
                }
                // The workspace's own `dep/` is where vendored trees go
                // (Q64): what a package declared by `@path` holds there is
                // local, and the root package holds nothing there. Without
                // a lock no vendored tree is told from another, so the rest
                // is closed.
                if depth == 0 && names.first().is_some_and(|name| *name == VENDOR) {
                    return Err(invalid(
                        "no package declared by `@path` holds it under the workspace's `dep/`, where vendored trees go",
                    ));
                }
                return Ok(false);
            }
        }
        Err(invalid("no package holds it"))
    }

    /// Items 8 and 9: the directories, the staging, and the moves.
    fn publish(
        &self,
        packages: &[PathBuf],
        directory: &ScopedDir,
        destinations: &mut [Destination],
        proposal: &mut Proposal,
    ) -> Result<(), Moved> {
        let at = |point: &Point<'_>| hook::at(packages, point);
        for destination in destinations.iter() {
            make_directories(directory, destination, &at)?;
        }
        let mut parents = Vec::with_capacity(destinations.len());
        for destination in destinations.iter() {
            let parent = directory
                .open_parent(&names_of(destination.directories()))
                .map_err(|walk| {
                    Moved::Before(Stop::failed(destination.fault(format!(
                        "cannot hold the destination's directory: {}",
                        reason(&walk.error)
                    ))))
                })?;
            if parent.real_names() != destination.directories() {
                return Err(Moved::Before(Stop::failed(destination.fault(
                    "the destination's directory is not reached by its real names",
                ))));
            }
            parents.push(parent);
        }
        let mut staged: Vec<Option<ScopedFile>> =
            Vec::with_capacity(destinations.len());
        for (destination, parent) in destinations.iter().zip(&parents) {
            match stage(parent, destination, &at) {
                Ok(file) => staged.push(file),
                Err(failure) => {
                    unstage(&parents, destinations, staged);
                    return Err(failure);
                }
            }
        }
        let mut files = staged.into_iter().map(Some).collect::<Vec<_>>();
        for (index, (destination, parent)) in
            destinations.iter().zip(&parents).enumerate()
        {
            let path = destination.document.path.as_str();
            let leaf = destination.leaf();
            let file = files.get_mut(index).and_then(Option::take).flatten();
            let mut file = file;
            let result = match at(&Point::Move(path)) {
                Err(error) => Err(ScopeError::Io(error)),
                Ok(()) => match (&mut file, destination.document.change) {
                    (Some(file), Change::Changed) => {
                        file.rename_into(parent, leaf, RenameMode::Replace)
                    }
                    (Some(file), Change::Created) => {
                        file.rename_into(parent, leaf, RenameMode::NoReplace)
                    }
                    (None, Change::Removed) => parent.remove_file(leaf),
                    _ => Err(ScopeError::NotFound),
                },
            };
            if let Err(error) = result {
                // The failed document's reserved file is disposable: removed,
                // its handle closed first, with every later one.
                if file.take().is_some() {
                    let reserved = reserved_name(leaf);
                    let _ = parent.remove_file(&reserved);
                }
                unstage_from(&parents, destinations, &mut files, index + 1);
                let diagnostic = destination
                    .fault(format!("the move of `{path}` failed: {}", reason(&error)));
                return Err(if index == 0 {
                    Moved::Before(Stop::failed(diagnostic))
                } else {
                    Moved::after(diagnostic, false)
                });
            }
            proposal.plan.record_move(path);
            let mut installed = false;
            if let Some(file) = &file {
                hook::reach(packages, &Point::Identity(path));
                installed = !matches!(file.is_still(parent, leaf), Ok(true));
            }
            drop(file);
            let flushed = match at(&Point::Flush(path)) {
                Err(error) => Err(ScopeError::Io(error)),
                Ok(()) => parent.flush(),
            };
            if let Err(error) = flushed {
                unstage_from(&parents, destinations, &mut files, index + 1);
                let folder = destination.directories().join("/");
                let folder = if folder.is_empty() {
                    ".".to_owned()
                } else {
                    folder
                };
                return Err(Moved::after(
                    io_fault(
                        destination.project,
                        &folder,
                        format!(
                            "the flush of `{folder}` after the move of `{path}` failed, so the entry's durability is not established: {}",
                            reason(&error)
                        ),
                    ),
                    installed,
                ));
            }
            proposal.plan.record_flush(path);
            if installed {
                unstage_from(&parents, destinations, &mut files, index + 1);
                return Err(Moved::after(
                    destination
                        .fault("the destination does not hold the staged document"),
                    true,
                ));
            }
        }
        Ok(())
    }
}

/// Why the publication stopped.
enum Moved {
    /// Before the first move: nothing written.
    Before(Stop),
    /// After a move: the diagnostic, and whether the stop is an installed
    /// object that is not the staged one.
    After(Box<Diagnostic>, bool),
}

impl Moved {
    fn after(diagnostic: Diagnostic, installed: bool) -> Self {
        Self::After(Box::new(diagnostic), installed)
    }
}
/// The destinations decided, with the held root.
struct Gated {
    directory: ScopedDir,
    destinations: Vec<Destination>,
}

impl Gated {
    /// Each destination's bytes, read through its handle, against the plan's
    /// document revision and each edit's fingerprint.
    fn check_bytes(&self, plan: &EditPlan) -> Result<(), Stop> {
        for destination in &self.destinations {
            let document = &destination.document;
            if document.change == Change::Created {
                continue;
            }
            let names = names_of(&destination.names);
            let read = self
                .directory
                .open_read(&names)
                .map_err(|walk| walk.error)
                .and_then(|mut file| {
                    let size = file.size();
                    file.read_at_most(size.saturating_add(1))
                });
            let bytes = read.map_err(|error| {
                Stop::stale(stale(format!(
                    "`{}` cannot be read as the plan read it: {}",
                    document.path,
                    reason(&error)
                )))
            })?;
            let revision = digest(&bytes);
            if document
                .revision
                .as_ref()
                .is_some_and(|expected| expected.as_str() != revision)
            {
                return Err(Stop::stale(stale(format!(
                    "`{}` changed since the plan was computed",
                    document.path
                ))));
            }
            for edit in plan.edits.iter().filter(|edit| edit.path == document.path) {
                let replaced = bytes.get(edit.span.start()..edit.span.end());
                if replaced.map(digest).as_deref() != Some(edit.fingerprint.as_str()) {
                    return Err(Stop::stale(stale(format!(
                        "the bytes an edit of `{}` replaces are not those its fingerprint names",
                        document.path
                    ))));
                }
            }
        }
        Ok(())
    }
}

/// The names as the adapter takes them.
fn names_of(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// Whether two paths name one directory: both are spelled from the root the
/// capture located, so they compare component by component.
fn same_path(left: &Path, right: &Path) -> bool {
    left == right
}

/// The preflight of one destination: every directory that exists reached by
/// its real names, and the leaf refused when a move to it is known to fail.
fn preflight(directory: &ScopedDir, destination: &Destination) -> Result<(), Stop> {
    let directories = destination.directories();
    let mut depth = directories.len();
    let parent = loop {
        let names = names_of(directories.get(..depth).unwrap_or_default());
        match directory.open_parent(&names) {
            Ok(parent) => break parent,
            Err(walk)
                if destination.document.change == Change::Created
                    && walk.error_is_absent()
                    && depth > 0 =>
            {
                depth -= 1;
            }
            Err(walk) => {
                return Err(Stop::failed(destination.fault(format!(
                    "the destination's directory is refused: {}",
                    reason(&walk.error)
                ))));
            }
        }
    };
    if parent.real_names() != directories.get(..depth).unwrap_or_default() {
        return Err(Stop::failed(
            destination.fault("the path is not the real name of its directory"),
        ));
    }
    if depth < directories.len() {
        // The leaf's directory is created by the write; nothing to refuse.
        return Ok(());
    }
    let leaf = destination.leaf();
    parent.preflight(leaf).map_err(|error| {
        Stop::failed(
            destination
                .fault(format!("the destination is refused: {}", reason(&error))),
        )
    })?;
    if destination.document.change != Change::Created {
        let names = names_of(&destination.names);
        match directory.stat(&names) {
            Ok(metadata) if metadata.real_names == destination.names => {}
            Ok(_) => {
                return Err(Stop::failed(
                    destination
                        .fault("the path is not the real name of the destination"),
                ));
            }
            Err(walk) => {
                return Err(Stop::failed(destination.fault(format!(
                    "the destination is refused: {}",
                    reason(&walk.error)
                ))));
            }
        }
    }
    Ok(())
}

/// Whether a walk failed because an entry is absent.
trait Absent {
    fn error_is_absent(&self) -> bool;
}

impl Absent for vibra_fs_scope::WalkError {
    fn error_is_absent(&self) -> bool {
        matches!(self.error, ScopeError::NotFound)
    }
}

/// Every directory a created document needs, exclusively, outermost first,
/// each parent flushed; a directory that exists under the exact name is
/// reused and only the missing components are created (Q52).
fn make_directories(
    directory: &ScopedDir,
    destination: &Destination,
    at: &dyn Fn(&Point<'_>) -> io::Result<()>,
) -> Result<(), Moved> {
    if destination.document.change != Change::Created {
        return Ok(());
    }
    let directories = destination.directories();
    for depth in 0..directories.len() {
        let Some(name) = directories.get(depth) else {
            break;
        };
        let inner = names_of(directories.get(..=depth).unwrap_or_default());
        match directory.open_parent(&inner) {
            Ok(existing)
                if existing.real_names()
                    == directories.get(..=depth).unwrap_or_default() =>
            {
                continue;
            }
            Ok(_) => {
                return Err(Moved::Before(Stop::failed(destination.fault(
                    "a directory of the path is not reached by its real name",
                ))));
            }
            Err(walk) if walk.error_is_absent() => {}
            Err(walk) => {
                return Err(Moved::Before(Stop::failed(destination.fault(format!(
                    "a directory of the path is refused: {}",
                    reason(&walk.error)
                )))));
            }
        }
        let outer = names_of(directories.get(..depth).unwrap_or_default());
        let path = directories.get(..=depth).unwrap_or_default().join("/");
        let created = match at(&Point::CreateDirectory(&path)) {
            Err(error) => Err(ScopeError::Io(error)),
            Ok(()) => directory
                .open_parent(&outer)
                .map_err(|walk| walk.error)
                .and_then(|parent| {
                    parent.create_directory(name)?;
                    parent.flush()
                }),
        };
        if let Err(error) = created {
            return Err(Moved::Before(Stop::failed(destination.fault(format!(
                "the directory `{path}` cannot be created: {}",
                reason(&error)
            )))));
        }
    }
    Ok(())
}

/// The reserved file of one destination with new content, created
/// exclusively, written, flushed, and kept open; a leftover from a dead
/// writer is removed and created once more. A removal stages nothing.
fn stage(
    parent: &ScopedParent<'_>,
    destination: &Destination,
    at: &dyn Fn(&Point<'_>) -> io::Result<()>,
) -> Result<Option<ScopedFile>, Moved> {
    let Some(bytes) = &destination.bytes else {
        return Ok(None);
    };
    let path = destination.document.path.as_str();
    let reserved = reserved_name(destination.leaf());
    let fail = |step: &str, error: &ScopeError| {
        Moved::Before(Stop::failed(destination.fault(format!(
            "the reserved file of `{path}` cannot be {step}: {}",
            reason(error)
        ))))
    };
    let hooked = |point: &Point<'_>| at(point).map_err(ScopeError::Io);
    if let Err(error) = hooked(&Point::Stage(path)) {
        return Err(fail("created", &error));
    }
    let mut file = match parent.create_for_publish(&reserved) {
        Ok(file) => file,
        Err(ScopeError::AlreadyExists) => {
            // A leftover of a dead writer: disposable (Q15).
            parent
                .remove_file(&reserved)
                .and_then(|()| parent.create_for_publish(&reserved))
                .map_err(|error| fail("created", &error))?
        }
        Err(error) => return Err(fail("created", &error)),
    };
    let written = hooked(&Point::StageWrite(path)).and_then(|()| file.write_all(bytes));
    if let Err(error) = written {
        drop(file);
        let _ = parent.remove_file(&reserved);
        return Err(fail("written", &error));
    }
    let flushed = hooked(&Point::StageFlush(path)).and_then(|()| file.flush());
    if let Err(error) = flushed {
        drop(file);
        let _ = parent.remove_file(&reserved);
        return Err(fail("flushed", &error));
    }
    Ok(Some(file))
}

/// Removes every reserved file staged so far, each handle closed first.
fn unstage(
    parents: &[ScopedParent<'_>],
    destinations: &[Destination],
    staged: Vec<Option<ScopedFile>>,
) {
    let mut files = staged.into_iter().map(Some).collect::<Vec<_>>();
    unstage_from(parents, destinations, &mut files, 0);
}

/// Removes the reserved files from `from` on that were staged and not moved.
fn unstage_from(
    parents: &[ScopedParent<'_>],
    destinations: &[Destination],
    files: &mut [Option<Option<ScopedFile>>],
    from: usize,
) {
    for (index, slot) in files.iter_mut().enumerate().skip(from) {
        if let Some(Some(file)) = slot.take() {
            drop(file);
            if let (Some(parent), Some(destination)) =
                (parents.get(index), destinations.get(index))
            {
                let _ = parent.remove_file(&reserved_name(destination.leaf()));
            }
        }
    }
}

/// Every recorded observation of both captures replayed against the live
/// tree, once each (Q51): a difference is `@tool.stalePlan`.
fn replay(packages: &[PathBuf], observations: &[Observation]) -> Result<(), Stop> {
    let live = RealTree::new();
    let mut seen = BTreeMap::new();
    for observation in observations {
        let key = format!("{observation:?}");
        if seen.insert(key, ()).is_some() {
            continue;
        }
        hook::reach(packages, &Point::Replay(observation));
        let differs = match observation {
            Observation::Read { path, digest: read } => {
                (live.read(path).ok().map(|bytes| digest(&bytes)).as_ref()
                    != Some(read))
                .then(|| path.clone())
            }
            Observation::Listing { path, entries } => {
                (live.list(path).ok().as_ref() != Some(entries)).then(|| path.clone())
            }
            Observation::Kind { path, kind } => {
                (live.kind(path).ok().flatten().as_ref() != Some(kind))
                    .then(|| path.clone())
            }
            Observation::Absent { path } => {
                (!matches!(live.kind(path), Ok(None))).then(|| path.clone())
            }
        };
        if let Some(path) = differs {
            return Err(Stop::stale(stale(format!(
                "`{}` is not what the plan read",
                path.display()
            ))));
        }
    }
    Ok(())
}

/// The failure record at its largest for `plan`: the code that renders
/// longest, the plan's longest document path, and a reason of
/// [`REASON_LIMIT`] characters that each render at their longest.
fn worst_failure(plan: &EditPlan) -> Diagnostic {
    let path = plan
        .documents
        .iter()
        .map(|document| document.path.as_str())
        .max_by_key(|path| path.len())
        .unwrap_or_default();
    Diagnostic::new(
        DiagnosticCode::ProjectIoError,
        ByteSpan::empty_at(0),
        "\u{1}".repeat(REASON_LIMIT),
    )
    .with_source_id(path)
}

/// A plan whose installed object is not the staged one (Q47): its semantic
/// facts are unavailable, and its resulting diagnostics are those of the
/// tree as it is.
fn as_installed(proposal: &mut Proposal, tree: &WorkspaceCapture) {
    let plan = &mut proposal.plan;
    plan.postconditions.clear();
    plan.voids.clear();
    plan.complete = false;
    plan.resulting_diagnostics = match tree.snapshot() {
        Some(snapshot) => check_snapshot(snapshot, None, &Expectations::default())
            .diagnostics()
            .to_vec(),
        None => tree.diagnostics().to_vec(),
    };
    proposal.texts = tree
        .snapshot()
        .into_iter()
        .flat_map(crate::snapshot::SourceSnapshot::modules)
        .map(|module| {
            (
                module.source_id().to_owned(),
                String::from_utf8_lossy(module.bytes()).into_owned(),
            )
        })
        .collect();
}

/// The answer of a refusal before the first move.
fn stopped(stop: Stop, proposal: Proposal) -> Applied {
    let proposal = Box::new(proposal);
    match stop {
        Stop::Exhausted => Applied::Exhausted(proposal),
        Stop::Stale(diagnostic) => Applied::Stale(proposal, *diagnostic),
        Stop::Denied(diagnostic) => Applied::Denied(proposal, *diagnostic),
        Stop::Failed(diagnostic) => Applied::Failed(proposal, *diagnostic),
        Stop::Invalid(reason) => Applied::Invalid(reason),
    }
}
