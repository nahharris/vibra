//! The parity inventory (`conformance/native-parity.tsv`).
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution":
//! the parity inventory has one row per executable case (an `interpret`,
//! `workspaceRun`, or `workspaceTest` case whose program the check accepts,
//! however its run ends), with tab-separated columns `case`, `stepper`,
//! `windows`, `linux`, and `macos`. Each cell is either `matched` or
//! `pending <owner>`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::corpus::{Case, Corpus, workspace_root};
use crate::manifest::Verdict;
use crate::profile::ConformanceOperation;

/// The file name of the parity inventory in the conformance root.
pub const PARITY_FILE_NAME: &str = "native-parity.tsv";

/// The header line of the parity inventory.
pub const PARITY_HEADER: &str = "case\tstepper\twindows\tlinux\tmacos";

/// The case identity prefix of the v0.0.2 M4 native slice cases.
pub const SLICE_CASE_PREFIX: &str = "V2-RUNTIME-slice-";

/// The milestone that owns matching the M4 slice cases on the stepper and
/// Windows.
pub const M4_SLICE_OWNER: &str = "v0.0.2-m4";

/// The milestone that owns matching non-slice executable cases on the stepper
/// and Windows.
pub const NATIVE_WINDOWS_OWNER: &str = "v0.0.3-m1";

/// The milestone that owns matching executable cases on Linux and macOS.
pub const NATIVE_POSIX_OWNER: &str = "v0.0.3-m2";

/// The four target columns of `conformance/native-parity.tsv`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    /// The execution-IR stepper.
    Stepper,
    /// A linked native executable on Windows.
    Windows,
    /// A linked native executable on Linux.
    Linux,
    /// A linked native executable on macOS.
    Macos,
}

impl Column {
    /// Every column, in inventory order.
    pub const ALL: &'static [Self] =
        &[Self::Stepper, Self::Windows, Self::Linux, Self::Macos];

    /// The column header spelling.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stepper => "stepper",
            Self::Windows => "windows",
            Self::Linux => "linux",
            Self::Macos => "macos",
        }
    }
}

impl fmt::Display for Column {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// The milestone that owns a `pending` cell for `case_id` in `column`.
///
/// The M4 slice cases (`V2-RUNTIME-slice-*`) are owned by `v0.0.2-m4` on
/// `stepper` and `windows`; every other executable case is owned by
/// `v0.0.3-m1` on `stepper` and `windows`; `linux` and `macos` are owned by
/// `v0.0.3-m2`.
#[must_use]
pub fn pending_owner(case_id: &str, column: Column) -> &'static str {
    match column {
        Column::Stepper | Column::Windows => {
            if case_id.starts_with(SLICE_CASE_PREFIX) {
                M4_SLICE_OWNER
            } else {
                NATIVE_WINDOWS_OWNER
            }
        }
        Column::Linux | Column::Macos => NATIVE_POSIX_OWNER,
    }
}

/// The workspace's parity inventory path: `conformance/native-parity.tsv`.
#[must_use]
pub fn parity_path() -> PathBuf {
    workspace_root().join("conformance").join(PARITY_FILE_NAME)
}

/// Whether `case` is an executable case of the corpus: an `interpret`,
/// `workspaceRun`, or `workspaceTest` case whose program the check accepts,
/// however its run ends.
///
/// Membership is derived strictly from the check, never from the case's
/// expected verdict or snapshot.
#[must_use]
pub fn is_executable_case(case: &Case) -> bool {
    match case.manifest().operation {
        ConformanceOperation::Interpret => interpret_check_accepts(case),
        ConformanceOperation::WorkspaceRun => workspace_run_check_accepts(case),
        ConformanceOperation::WorkspaceTest => workspace_test_check_accepts(case),
        _ => false,
    }
}

fn interpret_check_accepts(case: &Case) -> bool {
    let Some(source_id) = case.manifest().inputs.source.as_deref() else {
        return false;
    };
    let Ok(source) = case.read_file(source_id) else {
        return false;
    };
    let check = vibra_types::check_source(source_id, &source);
    !check.has_errors() && check.module_set().is_some() && check.entry().is_some()
}

fn workspace_run_check_accepts(case: &Case) -> bool {
    let Ok(Ok(snapshot)) = case.snapshot() else {
        return false;
    };
    vibra_workspace::run::prepare_target(
        &snapshot,
        None,
        &vibra_workspace::Expectations::default(),
    )
    .is_ok()
}

fn workspace_test_check_accepts(case: &Case) -> bool {
    let Ok(Ok(snapshot)) = case.snapshot() else {
        return false;
    };
    !vibra_workspace::check_snapshot(
        &snapshot,
        None,
        &vibra_workspace::Expectations::default(),
    )
    .has_errors()
}

/// One cell of the parity inventory for a single executor or platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    /// The executor agrees with the case's expectation.
    Matched,
    /// Not yet matched, with the milestone or owner responsible for the gap.
    Pending {
        /// The owner named after `pending`.
        owner: String,
    },
}

impl Cell {
    /// Whether this cell is `matched`.
    #[must_use]
    pub const fn is_matched(&self) -> bool {
        matches!(self, Self::Matched)
    }

    /// The owner of a `pending` cell, or `None` when matched.
    #[must_use]
    pub fn owner(&self) -> Option<&str> {
        match self {
            Self::Matched => None,
            Self::Pending { owner } => Some(owner),
        }
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Matched => formatter.write_str("matched"),
            Self::Pending { owner } => write!(formatter, "pending {owner}"),
        }
    }
}

/// One row of the parity inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The executable case identity.
    pub case: String,
    /// Status on the execution-IR stepper.
    pub stepper: Cell,
    /// Status of a linked native executable on Windows.
    pub windows: Cell,
    /// Status of a linked native executable on Linux.
    pub linux: Cell,
    /// Status of a linked native executable on macOS.
    pub macos: Cell,
}

impl Row {
    /// The cell for `column`.
    #[must_use]
    pub const fn cell(&self, column: Column) -> &Cell {
        match column {
            Column::Stepper => &self.stepper,
            Column::Windows => &self.windows,
            Column::Linux => &self.linux,
            Column::Macos => &self.macos,
        }
    }

    /// The native platform cell for the host operating system, when the host
    /// is one of the three published platforms.
    #[must_use]
    pub const fn host_native_cell(&self) -> Option<&Cell> {
        if cfg!(target_os = "windows") {
            Some(&self.windows)
        } else if cfg!(target_os = "linux") {
            Some(&self.linux)
        } else if cfg!(target_os = "macos") {
            Some(&self.macos)
        } else {
            None
        }
    }
}

/// A parity inventory decoding failure.
#[derive(Debug)]
pub enum ParityError {
    /// The inventory file could not be read.
    Io {
        /// The path that was read.
        path: PathBuf,
        /// The underlying failure.
        source: std::io::Error,
    },
    /// The inventory violates its tabular format; `line` is one-based.
    Invalid {
        /// The offending line.
        line: usize,
        /// What is wrong with it.
        message: String,
    },
}

impl fmt::Display for ParityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "cannot read {}: {source}", path.display())
            }
            Self::Invalid { line, message } => {
                write!(formatter, "{PARITY_FILE_NAME} line {line}: {message}")
            }
        }
    }
}

impl std::error::Error for ParityError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Invalid { .. } => None,
        }
    }
}

/// One discrepancy between a parity inventory and a corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CompletenessGap {
    /// An executable case in the corpus has no row in the inventory.
    MissingExecutable {
        /// The missing case identity.
        case_id: String,
    },
    /// A row in the inventory names a case that is not in the corpus.
    UnknownCase {
        /// The unknown case identity.
        case_id: String,
    },
    /// A row in the inventory names a corpus case that is not executable.
    NonExecutableCase {
        /// The non-executable case identity.
        case_id: String,
        /// The case's operation.
        operation: ConformanceOperation,
        /// The case's expected verdict.
        verdict: Verdict,
    },
    /// A pending cell names an owner other than [`pending_owner`].
    WrongOwner {
        /// The case identity.
        case_id: String,
        /// The column whose owner differs.
        column: Column,
        /// The derived owner for `(case_id, column)`.
        expected: &'static str,
        /// The owner written in the inventory.
        actual: String,
    },
}

impl CompletenessGap {
    /// The case identity named by this gap.
    #[must_use]
    pub fn case_id(&self) -> &str {
        match self {
            Self::MissingExecutable { case_id }
            | Self::UnknownCase { case_id }
            | Self::NonExecutableCase { case_id, .. }
            | Self::WrongOwner { case_id, .. } => case_id,
        }
    }
}

impl fmt::Display for CompletenessGap {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingExecutable { case_id } => {
                write!(
                    formatter,
                    "executable case `{case_id}` is missing from {PARITY_FILE_NAME}"
                )
            }
            Self::UnknownCase { case_id } => {
                write!(
                    formatter,
                    "{PARITY_FILE_NAME} lists `{case_id}`, which is not in the corpus"
                )
            }
            Self::NonExecutableCase {
                case_id,
                operation,
                verdict,
            } => write!(
                formatter,
                "{PARITY_FILE_NAME} lists non-executable case `{case_id}` \
                 (operation `{operation}`, verdict `{verdict}`)"
            ),
            Self::WrongOwner {
                case_id,
                column,
                expected,
                actual,
            } => write!(
                formatter,
                "{PARITY_FILE_NAME} row `{case_id}` column `{column}` has \
                 owner `{actual}`, expected `{expected}`"
            ),
        }
    }
}

/// Precomputed check-based executability for every case of a [`Corpus`].
#[derive(Debug)]
pub struct ExecutableIndex<'c> {
    by_id: BTreeMap<&'c str, (&'c Case, bool)>,
}

impl<'c> ExecutableIndex<'c> {
    /// Checks every candidate case of `corpus` in parallel and indexes each
    /// case's executability.
    #[must_use]
    pub fn from_corpus(corpus: &'c Corpus) -> Self {
        const WORKER_STACK_BYTES: usize = 64 * 1024 * 1024;
        let cases = corpus.cases();
        let workers = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(cases.len().max(1));
        let next = std::sync::atomic::AtomicUsize::new(0);
        let flags: Vec<std::sync::atomic::AtomicBool> = cases
            .iter()
            .map(|_| std::sync::atomic::AtomicBool::new(false))
            .collect();
        std::thread::scope(|scope| {
            for _ in 0..workers {
                let work = || {
                    loop {
                        let position =
                            next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let (Some(case), Some(slot)) =
                            (cases.get(position), flags.get(position))
                        else {
                            break;
                        };
                        if is_executable_case(case) {
                            slot.store(true, std::sync::atomic::Ordering::Relaxed);
                        }
                    }
                };
                let _ = std::thread::Builder::new()
                    .stack_size(WORKER_STACK_BYTES)
                    .spawn_scoped(scope, work);
            }
        });
        let by_id = cases
            .iter()
            .zip(flags)
            .map(|(case, flag)| {
                (
                    case.manifest().id.as_str(),
                    (case, flag.load(std::sync::atomic::Ordering::Relaxed)),
                )
            })
            .collect();
        Self { by_id }
    }

    /// Whether `case_id` is executable in the indexed corpus.
    #[must_use]
    pub fn is_executable(&self, case_id: &str) -> bool {
        self.by_id
            .get(case_id)
            .is_some_and(|&(_, executable)| executable)
    }

    /// Every executable case in corpus order.
    pub fn executable_cases(&self) -> impl Iterator<Item = &'c Case> + '_ {
        self.by_id
            .values()
            .filter_map(|&(case, executable)| executable.then_some(case))
    }
}

/// The decoded parity inventory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    rows: BTreeMap<String, Row>,
}

impl Inventory {
    /// Decodes the text of a parity inventory.
    ///
    /// The first line must be [`PARITY_HEADER`]. Every following line holds
    /// five tab-separated fields: `case`, `stepper`, `windows`, `linux`, and
    /// `macos`. Duplicate cases, unknown cells, and `pending` cells without
    /// an owner are rejected.
    ///
    /// # Errors
    ///
    /// Returns [`ParityError::Invalid`] on a malformed header, row, duplicate
    /// case, or cell.
    pub fn parse(text: &str) -> Result<Self, ParityError> {
        let body = text.strip_suffix('\n').unwrap_or(text);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let mut lines = body.split('\n').enumerate();
        let header = lines
            .next()
            .map(|(_, line)| line.strip_suffix('\r').unwrap_or(line));
        if header != Some(PARITY_HEADER) {
            return Err(ParityError::Invalid {
                line: 1,
                message: format!(
                    "the header must be `{}`",
                    PARITY_HEADER.escape_debug()
                ),
            });
        }
        let mut rows = BTreeMap::new();
        let mut first_line = BTreeMap::<String, usize>::new();
        for (index, raw_line) in lines {
            let line_number = index + 1;
            let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
            let invalid = |message: String| ParityError::Invalid {
                line: line_number,
                message,
            };
            let fields: Vec<&str> = line.split('\t').collect();
            let [case, stepper, windows, linux, macos] = fields.as_slice() else {
                return Err(invalid(format!(
                    "a row has five tab-separated fields, not {}",
                    fields.len()
                )));
            };
            if case.is_empty() {
                return Err(invalid("the case column is empty".to_owned()));
            }
            if let Some(earlier) = first_line.get(*case) {
                return Err(invalid(format!(
                    "duplicate case `{case}` (first listed at line {earlier})"
                )));
            }
            let row = Row {
                case: (*case).to_owned(),
                stepper: parse_cell("stepper", stepper).map_err(&invalid)?,
                windows: parse_cell("windows", windows).map_err(&invalid)?,
                linux: parse_cell("linux", linux).map_err(&invalid)?,
                macos: parse_cell("macos", macos).map_err(&invalid)?,
            };
            first_line.insert(row.case.clone(), line_number);
            rows.insert(row.case.clone(), row);
        }
        Ok(Self { rows })
    }

    /// Reads and decodes a parity inventory from `path`.
    ///
    /// # Errors
    ///
    /// Returns [`ParityError::Io`] if the file cannot be read, or
    /// [`ParityError::Invalid`] if its contents are malformed.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, ParityError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|source| ParityError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        Self::parse(&text)
    }

    /// Looks up the row for `case_id`.
    #[must_use]
    pub fn get(&self, case_id: &str) -> Option<&Row> {
        self.rows.get(case_id)
    }

    /// Every row, ordered by case identity.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.values()
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether the inventory has no row.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// Reports every discrepancy between this inventory and the executable
    /// cases of `corpus`.
    ///
    /// The inventory is complete when the returned list is empty: every
    /// executable case in `corpus` appears once, no gone or non-executable
    /// case is listed, and every pending cell names [`pending_owner`].
    #[must_use]
    pub fn completeness_gaps(&self, corpus: &Corpus) -> Vec<CompletenessGap> {
        let index = ExecutableIndex::from_corpus(corpus);
        self.completeness_gaps_with(&index)
    }

    /// Reports every discrepancy between this inventory and a precomputed
    /// [`ExecutableIndex`].
    #[must_use]
    pub fn completeness_gaps_with(
        &self,
        index: &ExecutableIndex<'_>,
    ) -> Vec<CompletenessGap> {
        let mut gaps = Vec::new();
        for (&id, &(_, executable)) in &index.by_id {
            if executable && !self.rows.contains_key(id) {
                gaps.push(CompletenessGap::MissingExecutable {
                    case_id: id.to_owned(),
                });
            }
        }
        for (case_id, row) in &self.rows {
            match index.by_id.get(case_id.as_str()) {
                None => gaps.push(CompletenessGap::UnknownCase {
                    case_id: case_id.clone(),
                }),
                Some(&(case, false)) => {
                    let manifest = case.manifest();
                    gaps.push(CompletenessGap::NonExecutableCase {
                        case_id: case_id.clone(),
                        operation: manifest.operation,
                        verdict: manifest.expectations.verdict,
                    });
                }
                Some(&(_, true)) => {
                    for &column in Column::ALL {
                        if let Cell::Pending { owner } = row.cell(column) {
                            let expected = pending_owner(case_id, column);
                            if owner != expected {
                                gaps.push(CompletenessGap::WrongOwner {
                                    case_id: case_id.clone(),
                                    column,
                                    expected,
                                    actual: owner.clone(),
                                });
                            }
                        }
                    }
                }
            }
        }
        gaps
    }
}

/// Reads and decodes the parity inventory at `path`.
///
/// # Errors
///
/// Returns [`ParityError`] if the file cannot be read or is malformed.
pub fn read(path: impl AsRef<Path>) -> Result<Inventory, ParityError> {
    Inventory::from_path(path)
}

/// Parses one cell of the parity inventory: `matched` or `pending <owner>`.
fn parse_cell(column: &str, text: &str) -> Result<Cell, String> {
    if text == "matched" {
        return Ok(Cell::Matched);
    }
    if text == "pending" {
        return Err(format!("column `{column}`: `pending` requires an owner"));
    }
    if let Some(rest) = text.strip_prefix("pending ") {
        if rest.is_empty() || rest.chars().any(char::is_whitespace) {
            return Err(format!(
                "column `{column}`: `pending` requires a single non-empty owner, got `{text}`"
            ));
        }
        return Ok(Cell::Pending {
            owner: rest.to_owned(),
        });
    }
    Err(format!(
        "column `{column}`: unknown cell `{text}`; expected `matched` or `pending <owner>`"
    ))
}
