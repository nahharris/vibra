//! Human and JSON rendering of one response.
//!
//! `docs/spec/05-tooling.md`, "Streams": in JSON format the tool writes
//! exactly one envelope to standard output and its logs to standard error. In
//! human format the usage text, a format preview, and the test report go to
//! standard output, and each diagnostic is one line on standard error.
//!
//! "Versioned envelope and results": a JSON envelope is bounded by
//! [`OUTPUT_LIMIT`], the limit [`OUTPUT_LIMIT_NAME`] of the published limit
//! profile. The renderer counts the document into a sink that keeps nothing
//! and stops at the bound ([`fits`]); an envelope that does not fit is
//! replaced by its exhausted envelope, so no truncated JSON is ever written
//! (Q28).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::Write;

use serde_json::Value as Json;
use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode, LineIndex};
use vibra_schema::{
    ApprovalCause, ApprovalCauseKind, ApprovalRecord, ApprovalState as StateAtom,
    CommandOutcome, DiagnosticDocument, Envelope, Limits, Payload, SchemaViolation,
    SpanDocument, Status, TestPayload, TestResult,
};
use vibra_workspace::approval::{ApprovalStatus, CauseKind};
use vibra_workspace::{
    ApprovalState, LimitProfile, RevisionKind, SourceOrigin, SourceSnapshot,
    WorkspaceCapture, library_source,
};

use crate::args::OutputFormat;
use crate::exit_code;

/// The bound on one JSON envelope, its final newline included: 16 MiB, the
/// limit `outputBytes` of `m1Default` (Q28).
pub const OUTPUT_LIMIT: u64 = 16 * 1024 * 1024;

/// The name `limits.reached` gives [`OUTPUT_LIMIT`].
pub const OUTPUT_LIMIT_NAME: &str = "outputBytes";

thread_local! {
    /// The bound of the commands this thread runs; see [`with_output_limit`].
    static LIMIT: Cell<u64> = const { Cell::new(OUTPUT_LIMIT) };
}

/// The bound on one JSON envelope the commands of this thread answer under:
/// [`OUTPUT_LIMIT`], unless a test lowered it with [`with_output_limit`].
#[must_use]
pub fn output_limit() -> u64 {
    LIMIT.get()
}

/// The test seam of the output bound: runs `body` with `limit` as the bound
/// of every command this thread runs, the command's own thread included,
/// and restores the bound it found. The published bound is [`OUTPUT_LIMIT`]
/// and no command lowers it; a test lowers it so that a result past the
/// bound is a few kilobytes and not 16 MiB of generated input.
pub fn with_output_limit<T>(limit: u64, body: impl FnOnce() -> T) -> T {
    /// Restores the bound when dropped, a panic of `body` included.
    struct Restore(u64);
    impl Drop for Restore {
        fn drop(&mut self) {
            LIMIT.set(self.0);
        }
    }
    let _restore = Restore(LIMIT.replace(limit));
    body()
}

/// A sink that counts the bytes written to it, keeps none, and fails the
/// write that would pass its bound, so a serializer stops there.
struct Counting {
    /// The bytes counted so far.
    count: u64,
    /// The most it admits.
    bound: u64,
}

impl Write for Counting {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let more = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        match self.count.checked_add(more) {
            Some(count) if count <= self.bound => {
                self.count = count;
                Ok(bytes.len())
            }
            _ => Err(std::io::Error::other("the output bound is reached")),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Whether `envelope`, rendered as one line of JSON with its newline, fits
/// under [`output_limit`]. It renders into a sink that keeps nothing and
/// stops at the bound, so it holds no buffer and writes nothing; a writer
/// asks it of the largest result its write can end with before its first
/// move (Q58).
#[must_use]
pub fn fits(envelope: &Envelope) -> bool {
    let mut sink = Counting {
        count: 0,
        // The final newline.
        bound: output_limit().saturating_sub(1),
    };
    serde_json::to_writer(&mut sink, envelope).is_ok()
}

/// Whether the envelope of `response` renders and fits under the bound: what
/// a writer asks of the largest result its write can end with (Q58).
#[must_use]
pub(crate) fn response_fits(response: &Response) -> bool {
    envelope(response).is_ok_and(|envelope| fits(&envelope))
}

/// `envelope` when it fits under the bound and is not `exhausted`, else its
/// exhausted envelope.
///
/// # Errors
///
/// A defect of the toolchain: the diagnostic cannot be rendered, or the
/// exhausted envelope does not fit either.
fn bounded(envelope: Envelope, exhausted: bool) -> Result<Envelope, String> {
    if !exhausted && fits(&envelope) {
        return Ok(envelope);
    }
    // A writing command, its preview included, sizes the largest result its
    // write can end with (Q58), and says so.
    let limit = output_limit();
    let message = if exhausted && envelope.command == "build" {
        format!("publication would exceed `{OUTPUT_LIMIT_NAME}`, {limit} bytes")
    } else if exhausted {
        format!(
            "the largest result the write can end with would exceed \
             `{OUTPUT_LIMIT_NAME}`, {limit} bytes, so nothing is written \
             and a preview answers as its write would"
        )
    } else {
        format!("the envelope would exceed `{OUTPUT_LIMIT_NAME}`, {limit} bytes")
    };
    let diagnostic = Diagnostic::new(
        DiagnosticCode::ToolLimitExceeded,
        ByteSpan::empty_at(0),
        message,
    );
    let document = DiagnosticDocument::render(&diagnostic, &LineIndex::new(""))
        .map_err(|error| error.to_string())?;
    let exhausted = envelope.exhausted(OUTPUT_LIMIT_NAME, document);
    if fits(&exhausted) {
        Ok(exhausted)
    } else {
        Err("the exhausted envelope exceeds the output bound".to_owned())
    }
}

/// The result of one command, before it is rendered.
#[derive(Clone, Debug)]
pub struct Response {
    /// The output format of the response.
    pub format: OutputFormat,
    /// The recognized command name, or the empty string.
    pub command: String,
    /// The command result.
    pub result: CommandOutcome,
    /// The status of the observation.
    pub status: Status,
    /// The workspace revision, `None` when no snapshot was taken.
    pub workspace_revision: Option<String>,
    /// The diagnostics, once each.
    pub diagnostics: Vec<Diagnostic>,
    /// The text of each captured source a diagnostic names, by source
    /// identity, from which display positions are derived. An embedded
    /// library module is not listed: its text is the toolchain's.
    pub sources: BTreeMap<String, String>,
    /// The payload.
    pub payload: Payload,
    /// A line for a person when the response carries no diagnostic to show.
    pub notice: Option<String>,
    /// The lines of the tool's log, written to standard error in either
    /// format (05 "Streams").
    pub log: Vec<String>,
    /// The limit profile, the limits reached, and whether the observation is
    /// complete.
    pub limits: Limits,
    /// The state of every approval document of the snapshot the command took;
    /// empty when it took none (05 "Versioned envelope and results"; Q61).
    pub approvals: Vec<ApprovalRecord>,
    /// Whether the response is answered by its exhausted envelope whatever
    /// its size: a write whose largest result did not fit wrote nothing and
    /// says so (Q58).
    pub exhausted: bool,
}

impl Response {
    /// A response with the status `result` fixes, no snapshot, no
    /// diagnostic, and no notice.
    #[must_use]
    pub fn new(
        format: OutputFormat,
        command: impl Into<String>,
        result: CommandOutcome,
        payload: Payload,
    ) -> Self {
        Self {
            format,
            command: command.into(),
            result,
            status: status_for(result),
            workspace_revision: None,
            diagnostics: Vec::new(),
            sources: BTreeMap::new(),
            payload,
            notice: None,
            log: Vec::new(),
            limits: limits(),
            approvals: Vec::new(),
            exhausted: false,
        }
    }

    /// A `@command.ok` response over `capture`: its workspace revision, and
    /// the text of its project file and of every module of its snapshot.
    pub(crate) fn captured(
        format: OutputFormat,
        command: impl Into<String>,
        capture: &WorkspaceCapture,
    ) -> Self {
        let mut response =
            Self::new(format, command, CommandOutcome::Ok, Payload::Empty {});
        response.workspace_revision = capture.revision().map(str::to_owned);
        if let Some(project) = capture.project() {
            response.sources.insert(
                project.project().source_id().to_owned(),
                String::from_utf8_lossy(project.bytes()).into_owned(),
            );
        }
        for module in capture
            .snapshot()
            .into_iter()
            .flat_map(SourceSnapshot::modules)
        {
            response.sources.insert(
                module.source_id().to_owned(),
                String::from_utf8_lossy(module.bytes()).into_owned(),
            );
        }
        // A walk that failed keeps the bytes of each document it decoded, so
        // a fault's span renders against the text it was computed from.
        for (source_id, bytes) in capture.documents() {
            response
                .sources
                .entry(source_id.clone())
                .or_insert_with(|| String::from_utf8_lossy(bytes).into_owned());
        }
        // Every other input a span may name: a dependency's project file, a
        // lock, a policy, an approval. The toolchain record is no document.
        for record in capture
            .snapshot()
            .into_iter()
            .flat_map(SourceSnapshot::revision_records)
            .filter(|record| record.kind() != RevisionKind::Toolchain)
        {
            response
                .sources
                .entry(record.source_id().to_owned())
                .or_insert_with(|| {
                    String::from_utf8_lossy(record.bytes()).into_owned()
                });
        }
        response
    }
}

/// The status an envelope reports for `result`.
///
/// The specification fixes two pairs: help that succeeds is `passed`, and an
/// unavailable command is `unsupported`. It states no status for the other
/// results; a response that established nothing is reported `unknown`.
#[must_use]
pub const fn status_for(result: CommandOutcome) -> Status {
    match result {
        CommandOutcome::Ok => Status::Passed,
        CommandOutcome::Diagnostics | CommandOutcome::TestFailed => Status::Refuted,
        CommandOutcome::Unavailable => Status::Unsupported,
        CommandOutcome::InvalidInput
        | CommandOutcome::OperationalFailure
        | CommandOutcome::Trap
        | CommandOutcome::ProgramFailed => Status::Unknown,
    }
}

/// The envelope records of the approval states `states`, in their order.
#[must_use]
pub fn approval_records(states: &[ApprovalState]) -> Vec<ApprovalRecord> {
    states
        .iter()
        .map(|approval| ApprovalRecord {
            target: approval.target.clone(),
            identity: approval.identity.clone(),
            state: match approval.state {
                ApprovalStatus::Current => StateAtom::Current,
                ApprovalStatus::Stale => StateAtom::Stale,
                ApprovalStatus::Unchecked => StateAtom::Unchecked,
            },
            causes: approval
                .causes
                .iter()
                .map(|cause| ApprovalCause {
                    kind: match cause.kind {
                        CauseKind::File => ApprovalCauseKind::File,
                        CauseKind::Binding => ApprovalCauseKind::Binding,
                        CauseKind::Claim => ApprovalCauseKind::Claim,
                        CauseKind::Selection => ApprovalCauseKind::Selection,
                        CauseKind::Toolchain => ApprovalCauseKind::Toolchain,
                    },
                    subject: cause.subject.clone(),
                })
                .collect(),
        })
        .collect()
}

/// Records the limits `reached`, by name, in `response`: a reached limit is
/// an unknown outcome and an incomplete observation (05 "Limits").
pub(crate) fn reach(response: &mut Response, reached: Vec<String>) {
    if reached.is_empty() {
        return;
    }
    for limit in reached {
        if !response.limits.reached.contains(&limit) {
            response.limits.reached.push(limit);
        }
    }
    response.limits.complete = false;
    if response.status != Status::Unsupported {
        response.status = Status::Unknown;
    }
}

fn limits() -> Limits {
    Limits {
        profile: LimitProfile::M1_DEFAULT.name.to_owned(),
        reached: Vec::new(),
        complete: true,
    }
}

/// Builds the envelope of `response`.
///
/// # Errors
///
/// Fails when a diagnostic cannot be rendered.
pub(crate) fn envelope(response: &Response) -> Result<Envelope, String> {
    let mut envelope = Envelope::new(
        env!("CARGO_PKG_VERSION"),
        response.command.clone(),
        response.status,
        response.result,
        response.limits.clone(),
    );
    envelope
        .workspace_revision
        .clone_from(&response.workspace_revision);
    envelope.diagnostics =
        diagnostic_documents(&response.diagnostics, &response.sources)?;
    envelope.payload = response.payload.clone();
    envelope.approvals.clone_from(&response.approvals);
    Ok(envelope)
}

/// The documents of `diagnostics`, each span rendered against the text
/// `sources` holds for its source: the one rendering of a diagnostic, the
/// envelope's and a plan's resulting diagnostics alike.
///
/// A span in an embedded library module is rendered against that module's
/// text, named by its module atom; a span in a document the command read no
/// text of, such as a pinned file that does not exist, against the empty
/// text, where offset 0 is line 1, column 1: no diagnostic is a trap.
///
/// # Errors
///
/// A span that does not lie in the text it is rendered against.
pub(crate) fn diagnostic_documents(
    diagnostics: &[Diagnostic],
    sources: &BTreeMap<String, String>,
) -> Result<Vec<DiagnosticDocument>, String> {
    let mut indexes = sources
        .iter()
        .map(|(source_id, text)| (source_id.clone(), LineIndex::new(text.as_str())))
        .collect::<BTreeMap<_, _>>();
    for source_id in diagnostics.iter().flat_map(|diagnostic| {
        diagnostic.source_id().into_iter().chain(
            diagnostic
                .related()
                .iter()
                .filter_map(|related| related.source_id.as_deref()),
        )
    }) {
        if !indexes.contains_key(source_id) {
            let text = library_source(source_id).unwrap_or("");
            indexes.insert(source_id.to_owned(), LineIndex::new(text));
        }
    }
    // A diagnostic with no location is at offset 0 of the empty document.
    let empty = LineIndex::new("");
    diagnostics
        .iter()
        .map(|diagnostic| {
            let index = diagnostic
                .source_id()
                .and_then(|source_id| indexes.get(source_id))
                .unwrap_or(&empty);
            DiagnosticDocument::render_with_source_indexes(diagnostic, index, &indexes)
                .map_err(|error| error.to_string())
        })
        .collect()
}

/// The text of the source source_id: a captured project document, or an
/// embedded library module named by its module atom; empty for a source
/// that was never read.
pub(crate) fn source_text<'r>(response: &'r Response, source_id: &str) -> &'r str {
    response
        .sources
        .get(source_id)
        .map(String::as_str)
        .or_else(|| library_source(source_id))
        .unwrap_or("")
}

/// The `SpanDocument` of `span` in the source `source_id`, against its
/// captured text.
pub(crate) fn span_document(
    response: &Response,
    source_id: &str,
    span: ByteSpan,
) -> SpanDocument {
    let text = source_text(response, source_id);
    SpanDocument::render(span, &LineIndex::new(text), Some(source_id))
}

/// The JSON `SpanDocument` of `origin`, the span form of an audit event.
pub(crate) fn origin_json(response: &Response, origin: &SourceOrigin) -> Json {
    serde_json::to_value(span_document(response, origin.source_id(), origin.span()))
        .unwrap_or(Json::Null)
}

/// One line per diagnostic on standard error, with its location when it has
/// one.
fn write_diagnostics<E: Write>(response: &Response, stderr: &mut E) {
    for diagnostic in &response.diagnostics {
        let location = diagnostic.source_id().map(|source_id| {
            let text = source_text(response, source_id);
            let position =
                LineIndex::new(text).position(diagnostic.primary_span().start());
            format!("{source_id}:{}:{}: ", position.line, position.column)
        });
        let _ = writeln!(
            stderr,
            "{}{} {}: {}",
            location.unwrap_or_default(),
            diagnostic.level().as_atom(),
            diagnostic.code().as_atom(),
            diagnostic.message()
        );
    }
}

/// The human test report: one line per item with its selector and result
/// atom; under each item that did not pass, its diagnostics, its failure, or
/// its trap; and the passed, failed, and selected counts on the last line.
fn write_test_report<W: Write>(test: &TestPayload, stdout: &mut W) {
    for item in &test.tests {
        let _ = writeln!(stdout, "{} {}", item.name, item.result.as_atom());
        if item.result == TestResult::Passed {
            continue;
        }
        for code in &item.diagnostics {
            let _ = writeln!(stdout, "  diagnostic: {code}");
        }
        if let Some(failure) = &item.failure {
            let span = &failure.primary_span;
            let location = format!(
                "{}:{}:{}",
                span.source_id.as_deref().unwrap_or("<unknown>"),
                span.start_position.line,
                span.start_position.column
            );
            let assertion = failure.assertion.as_deref().unwrap_or("an assertion");
            let _ = match (
                &failure.observation_error,
                &failure.expected,
                &failure.actual,
            ) {
                (Some(_), _, _) => writeln!(
                    stdout,
                    "  failure: {assertion} could not observe an operand at {location}"
                ),
                (None, Some(expected), Some(actual)) => writeln!(
                    stdout,
                    "  failure: {assertion} expected {expected}, actual {actual} at {location}"
                ),
                (None, _, _) => {
                    writeln!(stdout, "  failure: {assertion} is false at {location}")
                }
            };
        }
        if let Some(trap) = &item.trap {
            let _ = writeln!(stdout, "  trap: {}", trap.trap_code);
        }
    }
    for approval in &test.approvals {
        let state = match approval.state {
            StateAtom::Current => "@current",
            StateAtom::Stale => "@stale",
            StateAtom::Unchecked => "@unchecked",
        };
        let _ = writeln!(
            stdout,
            "approval {} {} {state}, selection {}",
            approval.target,
            approval.identity,
            approval.selection.as_atom()
        );
    }
    let _ = writeln!(
        stdout,
        "passed {}, failed {}, selected {}",
        test.passed, test.failed, test.selected
    );
}

/// Writes `response` and returns the exit code.
///
/// `serialize` turns the envelope into its validated JSON text; a failure
/// there is a toolchain defect, so the response becomes `@command.trap`
/// (exit 5), and a trap that cannot itself be serialized writes nothing to
/// standard output.
pub fn emit<W: Write, E: Write>(
    response: &Response,
    stdout: &mut W,
    stderr: &mut E,
    serialize: &dyn Fn(&Envelope) -> Result<String, SchemaViolation>,
) -> i32 {
    for line in &response.log {
        let _ = writeln!(stderr, "{line}");
    }
    match response.format {
        OutputFormat::Json => {
            let built = envelope(response)
                .and_then(|envelope| bounded(envelope, response.exhausted))
                .and_then(|built| {
                    serialize(&built)
                        .map(|json| (json, built.result))
                        .map_err(|violation| violation.to_string())
                });
            match built {
                Ok((json, result)) => {
                    let _ = writeln!(stdout, "{json}");
                    exit_code(result)
                }
                Err(message) => trap(response, &message, stdout, stderr, serialize),
            }
        }
        OutputFormat::Human => {
            if response.command == "build" {
                let document = envelope(response)
                    .and_then(|value| bounded(value, response.exhausted))
                    .and_then(|value| {
                        serialize(&value)
                            .map(|_| value)
                            .map_err(|error| error.to_string())
                    });
                let value = match document {
                    Ok(value) => value,
                    Err(message) => {
                        let _ = writeln!(stderr, "internal error: {message}");
                        return exit_code(CommandOutcome::Trap);
                    }
                };
                if value
                    .limits
                    .reached
                    .iter()
                    .any(|name| name == OUTPUT_LIMIT_NAME)
                {
                    for diagnostic in value.diagnostics {
                        let _ = writeln!(
                            stderr,
                            "{}: {}",
                            diagnostic.code, diagnostic.message
                        );
                    }
                    return exit_code(value.result);
                }
            }
            match &response.payload {
                Payload::Build(pair) => {
                    if let Some(path) = &pair.executable {
                        let _ = writeln!(stdout, "{path}");
                    }
                }
                Payload::Help(help) => {
                    let _ = write!(stdout, "{}", help.usage);
                }
                Payload::Fmt(fmt)
                    if !fmt.written && response.diagnostics.is_empty() =>
                {
                    if let Some(text) = &fmt.text {
                        let _ = write!(stdout, "{text}");
                    }
                }
                Payload::Test(test) => write_test_report(test, stdout),
                Payload::Query(query) => crate::query::write_human(query, stdout),
                Payload::Eval(eval) => crate::eval::write_human(eval, stdout),
                Payload::Edit(edit) => {
                    crate::edit::plan::write_human(response, edit, stdout);
                }
                Payload::Approve(approve) => {
                    crate::approve::write_human(response, approve, stdout);
                }
                Payload::Lint(lint) => crate::lint::write_human(lint, stdout),
                Payload::Reference(reference) => {
                    let _ = write!(stdout, "{}", reference.text);
                }
                _ => {}
            }
            write_diagnostics(response, stderr);
            if let Some(notice) = &response.notice {
                let _ = writeln!(stderr, "{notice}");
            }
            exit_code(response.result)
        }
    }
}

fn trap<W: Write, E: Write>(
    response: &Response,
    message: &str,
    stdout: &mut W,
    stderr: &mut E,
    serialize: &dyn Fn(&Envelope) -> Result<String, SchemaViolation>,
) -> i32 {
    let _ = writeln!(stderr, "internal error: {message}");
    let mut trapped = Envelope::new(
        env!("CARGO_PKG_VERSION"),
        response.command.clone(),
        status_for(CommandOutcome::Trap),
        CommandOutcome::Trap,
        limits(),
    );
    trapped
        .workspace_revision
        .clone_from(&response.workspace_revision);
    if let Ok(json) = serialize(&trapped) {
        let _ = writeln!(stdout, "{json}");
    }
    exit_code(CommandOutcome::Trap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response() -> Response {
        Response::new(
            OutputFormat::Json,
            "help",
            CommandOutcome::Ok,
            Payload::Empty {},
        )
    }

    #[test]
    fn build_budget_counts_escaped_utf8_and_the_final_lf() {
        let digest = format!("sha256:{}", "a".repeat(64));
        let mut success = Envelope::new(
            env!("CARGO_PKG_VERSION"),
            "build",
            status_for(CommandOutcome::Ok),
            CommandOutcome::Ok,
            limits(),
        );
        success.workspace_revision = Some(digest.clone());
        // Exercise the JSON boundary here. The manifest codec has its own
        // byte vectors. Quoting and UTF-8 both change the byte count.
        let text = "é".repeat(1024);
        success.payload = Payload::Build(Box::new(vibra_schema::BuildPayload {
            target: "@app".to_owned(),
            triple: "x86_64-unknown-linux-gnu".to_owned(),
            executable: Some(format!(
                ".vibra-build/{}/g{}/program",
                "a".repeat(64),
                "b".repeat(32)
            )),
            manifest: Some(format!("{{format = @build.v3 text = \"{text}\"}}")),
            semantic_identity: Some(digest.clone()),
            artifact_identity: Some(digest),
        }));
        let json = success.to_validated_json().expect("build envelope");
        let bytes = u64::try_from(json.len()).expect("small fixture") + 1;
        with_output_limit(bytes, || {
            assert!(fits(&success));
            let exact = bounded(success.clone(), false).expect("fits exactly");
            assert_eq!(exact.to_validated_json().expect("success"), json);
        });
        with_output_limit(bytes - 1, || {
            assert!(!fits(&success));
            let over = bounded(success, false).expect("exhausted envelope fits");
            let value = over.to_validated_value().expect("exhausted build");
            assert_eq!(value["result"], "@command.diagnostics");
            assert_eq!(value["diagnostics"][0]["code"], "@tool.limitExceeded");
            assert_eq!(value["limits"]["complete"], false);
            assert_eq!(value["payload"]["target"], "");
            assert_eq!(value["payload"]["triple"], "");
            assert!(value["payload"]["executable"].is_null());
            assert!(value["payload"]["manifest"].is_null());
            assert!(value["payload"]["semanticIdentity"].is_null());
            assert!(value["payload"]["artifactIdentity"].is_null());
        });
    }

    #[test]
    fn a_document_that_fails_its_schema_is_a_trap_with_exit_5() {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let code = emit(&response(), &mut stdout, &mut stderr, &|envelope| {
            envelope.to_validated_json()
        });
        // An empty payload for a successful help violates the schema.
        assert_eq!(code, 5);
        let output = String::from_utf8(stdout).expect("UTF-8");
        let value: serde_json::Value =
            serde_json::from_str(&output).expect("one JSON value");
        assert_eq!(value["result"], "@command.trap");
        assert_eq!(output.lines().count(), 1);
        assert!(!stderr.is_empty());
    }

    #[test]
    fn a_trap_that_cannot_be_serialized_writes_nothing_to_standard_output() {
        let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
        let code = emit(&response(), &mut stdout, &mut stderr, &|_| {
            Err(SchemaViolation::new(
                "command-result",
                vec!["always".to_owned()],
            ))
        });
        assert_eq!(code, 5);
        assert!(stdout.is_empty());
    }
}
