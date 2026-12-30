//! The parity inventory (`conformance/native-parity.tsv`) and the gap
//! inventory (`conformance/native-gaps.tsv`).
//!
//! `docs/spec/07-diagnostics-and-conformance.md`, "Differential execution":
//! the parity inventory has one row per executable case (an `interpret`,
//! `workspaceRun`, or `workspaceTest` case whose program the check accepts,
//! however its run ends), with tab-separated columns `case`, `stepper`,
//! `windows`, `linux`, and `macos`. Each cell is either `matched` or
//! `pending <owner>`.
//!
//! The gap inventory has one row per element of each list that says what
//! native code could be asked for: a [`GapKind`], a name, a cell per platform,
//! and the milestone that owes the gap. [`Inventory::conflicts_with`] holds the
//! first to the second: a case is `matched` on a platform only if nothing it
//! uses is a gap there.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use vibra_build::Target;
use vibra_ir::{Body, CheckedProgram, FunctionBody, HostBinding};

use vibra_workspace::identity::build::{reachable_symbols, required_symbols};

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

/// The milestone that owns `vibra build`.
pub const NATIVE_BUILD_OWNER: &str = "v0.0.3-m3";

/// The milestone responsible for the syntax migration.
pub const SYNTAX_OWNER: &str = "v0.0.3-m4";

/// The milestones that may own a gap.
pub const GAP_OWNERS: &[&str] = &[
    NATIVE_WINDOWS_OWNER,
    NATIVE_POSIX_OWNER,
    NATIVE_BUILD_OWNER,
    SYNTAX_OWNER,
];

/// The file name of the gap inventory in the conformance root.
pub const GAPS_FILE_NAME: &str = "native-gaps.tsv";

/// The line of the gap inventory that names its columns.
pub const GAPS_HEADER: &str = "kind\tname\twindows\tlinux\tmacos\towner";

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

    /// The column of native code on the platform this crate is built for, or
    /// nothing on a platform that is none of the three.
    ///
    /// It says which cell native code answers for, and not that this build has
    /// native code to ask: `vibra_build::native_target` does.
    #[must_use]
    pub const fn host() -> Option<Self> {
        if cfg!(target_os = "windows") {
            Some(Self::Windows)
        } else if cfg!(target_os = "linux") {
            Some(Self::Linux)
        } else if cfg!(target_os = "macos") {
            Some(Self::Macos)
        } else {
            None
        }
    }

    /// The column of native code for the target `triple`, or nothing for a
    /// triple that is none of the three supported ones.
    #[must_use]
    pub fn of_target(triple: &str) -> Option<Self> {
        [
            (Target::WINDOWS_X64, Self::Windows),
            (Target::LINUX_X64, Self::Linux),
            (Target::MACOS_ARM64, Self::Macos),
        ]
        .into_iter()
        .find_map(|(target, column)| (target.triple() == triple).then_some(column))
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

/// The workspace's gap inventory path: `conformance/native-gaps.tsv`.
#[must_use]
pub fn gaps_path() -> PathBuf {
    workspace_root().join("conformance").join(GAPS_FILE_NAME)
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
    let Some(entry) = case.manifest().inputs.entry.as_deref() else {
        return false;
    };
    matches!(
        vibra_types::interpret_program(source_id, &source, entry),
        Ok((_, Some(_)))
    )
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
        match Column::host() {
            Some(column) => Some(self.cell(column)),
            None => None,
        }
    }
}

/// A decoding failure of the parity inventory or of the gap inventory.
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
        /// The inventory's file name.
        file: &'static str,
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
            Self::Invalid {
                file,
                line,
                message,
            } => write!(formatter, "{file} line {line}: {message}"),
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

/// What one executable case uses of the lists of the gap inventory.
type Uses = BTreeSet<(GapKind, String)>;

/// Precomputed check-based executability for every case of a [`Corpus`].
///
/// It also keeps what each case it was asked about uses, which
/// depends on the case alone: an inventory is checked against many gap
/// inventories, and each case is lowered once for all of them.
#[derive(Debug)]
pub struct ExecutableIndex<'c> {
    by_id: BTreeMap<&'c str, (&'c Case, bool)>,
    uses: Mutex<BTreeMap<&'c str, Arc<Uses>>>,
}

impl<'c> ExecutableIndex<'c> {
    /// Checks every candidate case of `corpus` in parallel and indexes each
    /// case's executability.
    #[must_use]
    pub fn from_corpus(corpus: &'c Corpus) -> Self {
        let cases = corpus.cases();
        let flags = crate::parallel::in_order(cases, is_executable_case);
        let by_id = cases
            .iter()
            .zip(flags)
            .map(|(case, flag)| (case.manifest().id.as_str(), (case, flag)))
            .collect();
        Self {
            by_id,
            uses: Mutex::new(BTreeMap::new()),
        }
    }

    /// What each of `cases` uses, in their order. A case not asked about
    /// before is lowered now, all of them in parallel.
    fn uses_of(&self, cases: &[&'c Case]) -> Vec<Arc<Uses>> {
        let missing: Vec<&'c Case> = {
            let known = self.uses.lock().unwrap_or_else(PoisonError::into_inner);
            let mut missing: Vec<&'c Case> = cases
                .iter()
                .copied()
                .filter(|case| !known.contains_key(case.manifest().id.as_str()))
                .collect();
            missing.sort_by_key(|case| case.manifest().id.as_str());
            missing.dedup_by_key(|case| case.manifest().id.as_str());
            missing
        };
        let found = crate::parallel::in_order(&missing, |case| Arc::new(uses(case)));
        let mut all = self.uses.lock().unwrap_or_else(PoisonError::into_inner);
        for (case, uses) in missing.iter().zip(found) {
            all.entry(case.manifest().id.as_str()).or_insert(uses);
        }
        cases
            .iter()
            .map(|case| {
                all.get(case.manifest().id.as_str())
                    .cloned()
                    .unwrap_or_else(|| Arc::new(uses(case)))
            })
            .collect()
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
                file: PARITY_FILE_NAME,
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
                file: PARITY_FILE_NAME,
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

    /// Reports every `matched` platform cell of a case that uses something
    /// `gaps` marks a gap there, or does not list.
    ///
    /// The stepper is no platform and has no cell in the gap inventory, so its
    /// column is not read. A row that names no executable case is
    /// [`Self::completeness_gaps_with`]'s to report.
    #[must_use]
    pub fn conflicts_with(
        &self,
        gaps: &Gaps,
        index: &ExecutableIndex<'_>,
    ) -> Vec<GapConflict> {
        let mut checked = Vec::new();
        for (case_id, row) in &self.rows {
            let matched: Vec<Column> = Column::ALL
                .iter()
                .copied()
                .filter(|&column| {
                    column != Column::Stepper && row.cell(column).is_matched()
                })
                .collect();
            let Some(&(case, true)) = index.by_id.get(case_id.as_str()) else {
                continue;
            };
            if matched.is_empty() {
                continue;
            }
            checked.push((case_id, case, matched));
        }
        let cases: Vec<&Case> = checked.iter().map(|&(_, case, _)| case).collect();
        let mut conflicts = Vec::new();
        for ((case_id, _, matched), uses) in
            checked.into_iter().zip(index.uses_of(&cases))
        {
            for (kind, name) in uses.iter().cloned() {
                let used = gaps.get(kind, &name);
                for &column in &matched {
                    let support = used.and_then(|row| row.cell(column));
                    if support != Some(Support::Supported) {
                        conflicts.push(GapConflict {
                            case_id: case_id.clone(),
                            column,
                            kind,
                            name: name.clone(),
                            listed: used.is_some(),
                        });
                    }
                }
            }
        }
        conflicts
    }
}

/// What an executable `case` uses of the lists the gap inventory has rows
/// for: its operation and, for a prepared target, the forms, the `@compiler`
/// rows and the host operations its program reaches, and the interface, the
/// provider and the resource kind of each grant leaf.
///
/// An `interpret` case uses its operation and what its root reaches: the
/// forms, the `@compiler` rows and the host operations of the program the
/// operation runs. A root has no grant leaf. A `workspaceTest` case uses its
/// operation and what its table of tests reaches, as [`test_uses`] says.
fn uses(case: &Case) -> Uses {
    let operation = case.manifest().operation;
    let mut uses =
        BTreeSet::from([(GapKind::Operation, operation.as_str().to_owned())]);
    if operation == ConformanceOperation::Interpret {
        uses.extend(root_uses(case));
        return uses;
    }
    if operation == ConformanceOperation::WorkspaceTest {
        if let Some(evidence) = test_uses(case) {
            uses.extend(evidence);
        } else {
            // An executable, matched case must have supplied a checked table.
            // No capability row can discharge missing preparation evidence.
            uses.insert((
                GapKind::Operation,
                "workspaceTest (missing checked table)".into(),
            ));
        }
        return uses;
    }
    if operation != ConformanceOperation::WorkspaceRun {
        return uses;
    }
    let Ok(Ok(snapshot)) = case.snapshot() else {
        return uses;
    };
    let Ok(target) = vibra_workspace::run::prepare_target(
        &snapshot,
        None,
        &vibra_workspace::Expectations::default(),
    ) else {
        return uses;
    };
    let program = vibra_lower::uses(&target.program);
    uses.extend(
        program
            .forms
            .into_iter()
            .map(|form| (GapKind::Form, form.to_owned())),
    );
    uses.extend(
        program
            .intrinsics
            .into_iter()
            .map(|row| (GapKind::Intrinsic, row.symbol())),
    );
    uses.extend(
        required_symbols(&target.program, target.plan())
            .into_iter()
            .map(|symbol| (GapKind::HostOperation, symbol.to_owned())),
    );
    for leaf in &target.plan().leaves {
        uses.extend([
            (GapKind::Interface, leaf.interface.owner().path()),
            (GapKind::Provider, leaf.provider.atom().to_owned()),
            (GapKind::Provider, leaf.resource.kind().atom().to_owned()),
        ]);
    }
    uses
}

/// What the root of an `interpret` case reaches: nothing for a case whose
/// source does not read or whose check accepts no program, which is no
/// executable case.
fn root_uses(case: &Case) -> BTreeSet<(GapKind, String)> {
    let mut uses = BTreeSet::new();
    let Some(source_id) = case.manifest().inputs.source.as_deref() else {
        return uses;
    };
    let Ok(source) = case.read_file(source_id) else {
        return uses;
    };
    let Some(entry) = case.manifest().inputs.entry.as_deref() else {
        return uses;
    };
    let Ok((_, Some(root))) = vibra_types::interpret_program(source_id, &source, entry)
    else {
        return uses;
    };
    let program = vibra_lower::uses(&root);
    uses.extend(
        program
            .forms
            .into_iter()
            .map(|form| (GapKind::Form, form.to_owned())),
    );
    uses.extend(
        program
            .intrinsics
            .into_iter()
            .map(|row| (GapKind::Intrinsic, row.symbol())),
    );
    uses.extend(
        reachable_symbols(&root)
            .into_iter()
            .map(|symbol| (GapKind::HostOperation, symbol.to_owned())),
    );
    uses
}

/// What the table of tests of a `workspaceTest` case reaches: the tests the
/// runner selects and checks, as one program whose roots they are, with the
/// forms and the `@compiler` rows the lowering of a table walks, the host
/// operations and the operations of the test world. A test the check makes
/// unavailable adds nothing: it makes the case unavailable whole.
fn test_uses(case: &Case) -> Option<BTreeSet<(GapKind, String)>> {
    let mut uses = BTreeSet::new();
    let snapshot = case.snapshot().ok()?.ok()?;
    let selection = vibra_workspace::run_tests_with(
        &snapshot,
        None,
        &vibra_workspace::Expectations::default(),
        |suite| {
            let functions = suite
                .tests
                .iter()
                .map(|test| match test.planned {
                    vibra_workspace::Planned::Run(function) => Some(function),
                    vibra_workspace::Planned::Unavailable(_) => None,
                })
                .collect::<Option<Vec<_>>>();
            let evidence = functions.and_then(|roots| {
                if roots.is_empty() {
                    return Some(None);
                }
                CheckedProgram::for_roots(Arc::clone(suite.set?), &roots)
                    .ok()
                    .map(Some)
            });
            Err::<Vec<vibra_workspace::Executed>, _>(evidence)
        },
    )
    .ok()?
    .err()??;
    let Some(program) = selection else {
        return Some(uses);
    };
    let reached = vibra_lower::test_uses(&program);
    uses.extend(
        reached
            .forms
            .into_iter()
            .map(|form| (GapKind::Form, form.to_owned())),
    );
    uses.extend(
        reached
            .intrinsics
            .into_iter()
            .map(|row| (GapKind::Intrinsic, row.symbol())),
    );
    uses.extend(
        reachable_symbols(&program)
            .into_iter()
            .chain(world_symbols(&program))
            .map(|symbol| (GapKind::HostOperation, symbol.to_owned())),
    );
    Some(uses)
}

/// The operations of the test world that `program` reaches.
fn world_symbols(program: &CheckedProgram) -> BTreeSet<&'static str> {
    let functions = program.module_set().functions();
    program
        .reachable()
        .into_iter()
        .filter_map(|body| match body {
            Body::Function(index) => match &functions.get(index)?.body {
                FunctionBody::Host(HostBinding::TestWorld(op)) => Some(op.symbol()),
                _ => None,
            },
            Body::Global(_) | Body::Closure(_) => None,
        })
        .collect()
}

/// A `matched` cell of the parity inventory whose case uses what the gap
/// inventory does not support on the cell's platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GapConflict {
    /// The case identity.
    pub case_id: String,
    /// The platform whose cell is `matched`.
    pub column: Column,
    /// The kind of what the case uses.
    pub kind: GapKind,
    /// Its name.
    pub name: String,
    /// Whether the gap inventory has a row for it.
    pub listed: bool,
}

impl fmt::Display for GapConflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            case_id,
            column,
            kind,
            name,
            listed,
        } = self;
        write!(
            formatter,
            "{PARITY_FILE_NAME} row `{case_id}` column `{column}` is matched, \
             and the case uses the {kind} `{name}`, which {GAPS_FILE_NAME} {}",
            if *listed {
                "marks a gap there"
            } else {
                "does not list"
            }
        )
    }
}

/// The list a row of the gap inventory is an element of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GapKind {
    /// A name of the lowering's closed vocabulary, `vibra_lower::form`.
    Form,
    /// A row of the `@compiler` registry.
    Intrinsic,
    /// A row of the native registry: a routine of the library.
    NativeRow,
    /// An operation of the host registry.
    HostOperation,
    /// A standard operation interface.
    Interface,
    /// A provider of the provider table, or a resource kind it accepts.
    Provider,
    /// A requirement of item 13 of chapter 07's required coverage.
    Coverage,
    /// A case operation an executor runs.
    Operation,
    /// A command that makes a native executable.
    Command,
    /// A test of the remainder list that has no successor.
    Suite,
}

impl GapKind {
    /// Every kind, in inventory order.
    pub const ALL: &'static [Self] = &[
        Self::Form,
        Self::Intrinsic,
        Self::NativeRow,
        Self::HostOperation,
        Self::Interface,
        Self::Provider,
        Self::Coverage,
        Self::Operation,
        Self::Command,
        Self::Suite,
    ];

    /// The spelling of the `kind` column.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Form => "form",
            Self::Intrinsic => "intrinsic",
            Self::NativeRow => "nativeRow",
            Self::HostOperation => "hostOperation",
            Self::Interface => "interface",
            Self::Provider => "provider",
            Self::Coverage => "coverage",
            Self::Operation => "operation",
            Self::Command => "command",
            Self::Suite => "suite",
        }
    }
}

impl fmt::Display for GapKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One platform cell of the gap inventory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    /// Native code supports the row on the platform.
    Supported,
    /// It does not.
    Gap,
}

impl Support {
    /// The spelling of the cell.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Supported => "supported",
            Self::Gap => "gap",
        }
    }
}

impl fmt::Display for Support {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// One row of the gap inventory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GapRow {
    /// The list the row is an element of.
    pub kind: GapKind,
    /// The element's name in that list.
    pub name: String,
    /// Support on Windows.
    pub windows: Support,
    /// Support on Linux.
    pub linux: Support,
    /// Support on macOS.
    pub macos: Support,
    /// The milestone that owes the row's gap, one of [`GAP_OWNERS`]. A row
    /// has one exactly when it has a gap: a row supported on every platform
    /// leaves the field empty, keeping its tab.
    pub owner: Option<&'static str>,
}

impl GapRow {
    /// The cell of the platform `column`; `None` for the stepper, which is no
    /// platform.
    #[must_use]
    pub const fn cell(&self, column: Column) -> Option<Support> {
        match column {
            Column::Stepper => None,
            Column::Windows => Some(self.windows),
            Column::Linux => Some(self.linux),
            Column::Macos => Some(self.macos),
        }
    }
}

/// The decoded gap inventory.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Gaps {
    rows: BTreeMap<(GapKind, String), GapRow>,
}

impl Gaps {
    /// Decodes the text of a gap inventory.
    ///
    /// The lines before [`GAPS_HEADER`] begin with `#` and are notes. Every
    /// line after it holds six tab-separated fields: `kind`, `name`,
    /// `windows`, `linux`, `macos`, and `owner`.
    ///
    /// # Errors
    ///
    /// Returns [`ParityError::Invalid`] on a malformed header or row, an
    /// unknown kind, cell or owner, a name listed twice under one kind, a
    /// gap without an owner, and an owner on a row without a gap.
    pub fn parse(text: &str) -> Result<Self, ParityError> {
        let mut rows = BTreeMap::new();
        let mut in_rows = false;
        for (index, line) in text.lines().enumerate() {
            let invalid = |message: String| ParityError::Invalid {
                file: GAPS_FILE_NAME,
                line: index + 1,
                message,
            };
            if in_rows {
                let row = parse_gap_row(line).map_err(invalid)?;
                let key = (row.kind, row.name.clone());
                if rows.contains_key(&key) {
                    return Err(invalid(format!(
                        "duplicate {} `{}`",
                        row.kind, row.name
                    )));
                }
                rows.insert(key, row);
            } else if line == GAPS_HEADER {
                in_rows = true;
            } else if !line.starts_with('#') {
                return Err(invalid(format!(
                    "expected a note or the header `{}`",
                    GAPS_HEADER.escape_debug()
                )));
            }
        }
        if !in_rows {
            return Err(ParityError::Invalid {
                file: GAPS_FILE_NAME,
                line: text.lines().count().max(1),
                message: format!(
                    "the header `{}` is missing",
                    GAPS_HEADER.escape_debug()
                ),
            });
        }
        Ok(Self { rows })
    }

    /// Reads and decodes a gap inventory from `path`.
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

    /// The row of `name` under `kind`.
    #[must_use]
    pub fn get(&self, kind: GapKind, name: &str) -> Option<&GapRow> {
        self.rows.get(&(kind, name.to_owned()))
    }

    /// Every row, ordered by kind and name.
    pub fn rows(&self) -> impl Iterator<Item = &GapRow> {
        self.rows.values()
    }
}

/// Decodes one row of the gap inventory.
fn parse_gap_row(line: &str) -> Result<GapRow, String> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [kind, name, windows, linux, macos, owner] = fields.as_slice() else {
        return Err(format!(
            "a row has six tab-separated fields, not {}",
            fields.len()
        ));
    };
    let kind = GapKind::ALL
        .iter()
        .copied()
        .find(|known| known.as_str() == *kind)
        .ok_or_else(|| format!("unknown kind `{kind}`"))?;
    if name.is_empty() {
        return Err("the name column is empty".to_owned());
    }
    let cell = |column: Column, text: &str| {
        [Support::Supported, Support::Gap]
            .into_iter()
            .find(|known| known.as_str() == text)
            .ok_or_else(|| {
                format!(
                    "column `{column}`: unknown cell `{text}`; expected `supported` \
                     or `gap`"
                )
            })
    };
    let windows = cell(Column::Windows, windows)?;
    let linux = cell(Column::Linux, linux)?;
    let macos = cell(Column::Macos, macos)?;
    let has_gap = [windows, linux, macos].contains(&Support::Gap);
    let owner = if owner.is_empty() {
        if has_gap {
            return Err(format!("the gap of {kind} `{name}` has no owner"));
        }
        None
    } else if !has_gap {
        return Err(format!(
            "{kind} `{name}` has no gap, so it names no owner, not `{owner}`"
        ));
    } else {
        let known = GAP_OWNERS.iter().copied().find(|known| known == owner);
        Some(known.ok_or_else(|| {
            format!("{kind} `{name}`: the owner `{owner}` is no milestone of v0.0.3")
        })?)
    };
    Ok(GapRow {
        kind,
        name: (*name).to_owned(),
        windows,
        linux,
        macos,
        owner,
    })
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
