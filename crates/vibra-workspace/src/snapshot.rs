//! The confined source snapshot.
//!
//! `docs/spec/04-programs-and-packages.md`, "Discovery and the source
//! snapshot", in the order this module applies it:
//!
//! 1. Unit names and target roots. A target or dependency named `tests`,
//!    `std`, or `workspace` is `@project.reservedUnitName`. A root is a
//!    non-empty relative path without `.` or `..` parts whose canonical
//!    directory exists inside the canonical project root, and is not itself a
//!    link (`@project.invalidTargetRoot`). A file belongs to the package of
//!    the nearest `project.vibon` above it, so a root at or beneath a
//!    directory inside the project root that holds another `project.vibon`
//!    is `@project.invalidTargetRoot` at its `root` value, related to that
//!    marker, decided by one kind per directory from the project root down to
//!    the target root. The optional `tests/` root follows the same rules.
//! 2. Overlap. Canonical roots are pairwise disjoint, the later one is
//!    `@project.overlappingTargetRoots`, and every target root is disjoint
//!    from `tests/`. These checks finish before any source directory is
//!    listed.
//! 3. The walk. A link below a root resolves inside the project root and its
//!    own root (`@module.pathEscape` otherwise, and for a directory cycle); a
//!    dangling or unreadable entry is `@module.ioError`. A canonical
//!    directory is walked once and a linked file is admitted once, at its
//!    first path in sorted order. A regular file is a module only with the
//!    exact extension `.vib`; every name on its path is an identifier that is
//!    not a reserved word (`@module.invalidSegment`). Paths that differ only
//!    by case are `@module.caseCollision`, and `text.vib` beside `text/` is
//!    `@module.fileDirectoryCollision`. The layout is a function of the
//!    module files: a directory with no module beneath it is no part of it
//!    and collides with nothing. A `project.vibon` in a directory the walk
//!    lists is `@project.invalidTargetRoot` at the root's `root` value,
//!    decided when that directory is listed.
//! 4. Dependencies. After the root's own checks pass, [`crate::dependencies`]
//!    reads the dependency graph; each dependency's unit is walked under the
//!    same rules, with its package's directory as its project root.
//! 5. The bytes. No source byte is read before the walk's checks pass; the
//!    bytes are then copied exactly, sorted by project-relative path. One
//!    source identity in two units is `@module.sourceIdCollision`.
//! 6. Nesting. Each module is measured against the source nesting limit
//!    ([`crate::nesting_fault`]); a module nested past it is kept, with its fault
//!    in [`SourceSnapshot::limit_faults`], so that its text can be shown.
//!
//! [`SourceSnapshot::capture`] reads through one [`FileTree`] and through
//! nothing else, inside the acquisition loop of Q56: it acquires the
//! invoked root, discovers, and starts again with the larger set when the
//! dependency graph names a package not held, at most
//! [`coordination::ROUNDS`] times. The [`Hold`] it returns belongs to the
//! caller.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_syntax::{is_reserved_word, parse_source};

use crate::dependencies::{Dependencies, name_faults};
use crate::discovery::{DiscoveredProject, Discovery, load, locate};
use crate::edit::coordination::{self, Hold, Mode};
use crate::nesting::{SOURCE_NESTING, nesting_fault};
use crate::project::{PROJECT_FILE_NAME, Package, TargetKind};
use crate::revision::{RevisionKind, RevisionRecord, embedded_toolchain_record};
use crate::tree::{EntryKind, FileTree};

/// The name of the test unit's root directory, and its source identity.
pub const TESTS_ROOT: &str = "tests";

/// The kind of a unit of the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnitKind {
    /// A binary target.
    Bin,
    /// A library target.
    Lib,
    /// The reserved test unit.
    Tests,
    /// The library target of another package, bound by a dependency.
    Dependency,
}

impl UnitKind {
    /// The atom, `@` included.
    #[must_use]
    pub const fn as_atom(self) -> &'static str {
        match self {
            Self::Bin => "@bin",
            Self::Lib => "@lib",
            Self::Tests => "@tests",
            Self::Dependency => "@dependency",
        }
    }
}

/// One captured module.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    source_id: String,
    path: String,
    bytes: Vec<u8>,
}

impl SourceFile {
    /// The project-relative path with `/` separators.
    #[must_use]
    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    /// The module identity: the unit, then the root-relative path without the
    /// extension, separated by dots.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The exact bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// One unit and its modules, sorted by project-relative path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceUnit {
    name: String,
    kind: UnitKind,
    root: String,
    modules: Vec<SourceFile>,
    package: Option<Package>,
    dependencies: Vec<String>,
}

impl SourceUnit {
    /// The unit name, an atom with its `@`.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The kind.
    #[must_use]
    pub const fn kind(&self) -> UnitKind {
        self.kind
    }

    /// The directory of the unit's modules as a path from the workspace
    /// root with `/` separators: the `root` of its target, as the project
    /// file that declares the target writes it (a dependency's from the
    /// dependency's directory), or `tests`. It is known whether or not the
    /// unit holds a module.
    #[must_use]
    pub fn root(&self) -> &str {
        &self.root
    }

    /// The modules, sorted by project-relative path.
    #[must_use]
    pub fn modules(&self) -> &[SourceFile] {
        &self.modules
    }

    /// The package of a dependency's unit; `None` for a local unit.
    #[must_use]
    pub const fn package(&self) -> Option<&Package> {
        self.package.as_ref()
    }

    /// The dependency units its modules may name: the dependencies its
    /// project declares, `@` included.
    #[must_use]
    pub fn dependencies(&self) -> &[String] {
        &self.dependencies
    }
}

/// The immutable capture of one project: its marker and every module.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceSnapshot {
    project: DiscoveredProject,
    units: Vec<SourceUnit>,
    /// Each dependency's project file, by its path from the project root.
    dependency_files: Vec<(String, Vec<u8>)>,
    /// The revision records of the approval documents, which
    /// [`crate::approval::capture`] reads.
    approvals: Vec<RevisionRecord>,
    unavailable: Vec<Diagnostic>,
    /// `@tool.limitExceeded` for each module nested past the source nesting
    /// limit, in module order.
    limit_faults: Vec<Diagnostic>,
}

/// What one capture gives: the project when discovery found it, the snapshot
/// or every fault that stopped it, and the hold the command now owns.
#[derive(Debug)]
pub struct Captured {
    /// The discovered project, when discovery succeeded.
    pub project: Option<DiscoveredProject>,
    /// The root discovery located, when it located one.
    pub root: Option<PathBuf>,
    /// The snapshot, or the faults of discovery, of the walk, or
    /// `@project.busy`.
    pub snapshot: Result<SourceSnapshot, Vec<Diagnostic>>,
    /// When the walk failed, the bytes of each input document it decoded
    /// (an approval, a dependency's project file), by source identity: the
    /// text the faults' spans are in. Empty when the capture succeeded.
    pub documents: Vec<(String, Vec<u8>)>,
    /// The locks the capture took, which the caller releases; `None` when
    /// it took none.
    pub hold: Option<Hold>,
    /// The local packages the capture read, the root's first: the set a
    /// command must hold for what it read.
    pub packages: Vec<PathBuf>,
}

/// How a capture holds the packages it reads (Q56).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Holding {
    /// It acquires its set in `mode`, starting from the invoked root and
    /// `also`, and returns the hold to the caller.
    Acquire {
        /// How the packages are held.
        mode: Mode,
        /// Packages known to be in the set before discovery.
        also: Vec<PathBuf>,
    },
    /// It reads inside a hold its caller already owns, such as the staged
    /// capture of a plan, and takes no lock.
    Inside,
}

/// What stopped a walk: every fault, and the bytes of each input document
/// the walk decoded, by source identity, so that a fault's span is
/// rendered against the text it was computed from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CaptureFault {
    /// Every fault of the walk.
    pub diagnostics: Vec<Diagnostic>,
    /// The bytes of each input document the walk decoded.
    pub documents: Vec<(String, Vec<u8>)>,
}

impl From<Vec<Diagnostic>> for CaptureFault {
    fn from(diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            diagnostics,
            documents: Vec::new(),
        }
    }
}

/// One round of the acquisition loop.
enum Round {
    /// The capture is complete under the hold, with the packages read.
    Done(Box<Result<SourceSnapshot, CaptureFault>>, Vec<PathBuf>),
    /// The dependency graph names packages the hold does not cover.
    Grow(Vec<PathBuf>),
}

/// `@project.busy`: a package another vibra command holds.
fn busy(package: &Path) -> Vec<Diagnostic> {
    vec![Diagnostic::new(
        DiagnosticCode::ProjectBusy,
        ByteSpan::empty_at(0),
        format!(
            "another vibra command holds the package at {}; nothing was read or changed",
            package.display()
        ),
    )]
}

impl SourceSnapshot {
    /// Discovers the project of `start` and captures its snapshot through
    /// `tree`, holding its package set in `mode`: the root is located,
    /// acquired, and its marker read; the unit names and roots are checked;
    /// the dependency graph is read, and when it names a package the hold
    /// does not cover, the hold is released and the round starts again with
    /// the larger set; then every root and `tests/` is walked, the modules'
    /// bytes are copied, and the approval documents are read. The hold is
    /// returned and never released here.
    pub fn capture(
        tree: &dyn FileTree,
        start: &Path,
        discovery: Discovery,
        mode: Mode,
    ) -> Captured {
        Self::capture_with(
            tree,
            start,
            discovery,
            &Holding::Acquire {
                mode,
                also: Vec::new(),
            },
        )
    }

    /// [`Self::capture`], holding the packages as `holding` says. A reader
    /// that found a package with no coordination file looks again after its
    /// last read, and begins again when the file has appeared, at most
    /// [`coordination::ROUNDS`] times (Q56).
    pub fn capture_with(
        tree: &dyn FileTree,
        start: &Path,
        discovery: Discovery,
        holding: &Holding,
    ) -> Captured {
        let root = match locate(tree, start, discovery) {
            Ok(root) => root,
            Err(diagnostics) => {
                return Captured {
                    project: None,
                    root: None,
                    snapshot: Err(diagnostics),
                    documents: Vec::new(),
                    hold: None,
                    packages: Vec::new(),
                };
            }
        };
        let mut known = vec![root.clone()];
        if let Holding::Acquire { also, .. } = holding {
            known.extend(also.iter().cloned());
        }
        let (mut grown, mut retried) = (0, 0);
        while grown < coordination::ROUNDS && retried <= coordination::ROUNDS {
            let hold = match holding {
                Holding::Inside => None,
                Holding::Acquire { mode, .. } => {
                    match coordination::acquire(&root, &known, *mode) {
                        Ok(hold) => Some(hold),
                        Err(blocked) => {
                            return Captured {
                                project: None,
                                root: None,
                                snapshot: Err(blocked.diagnostics()),
                                documents: Vec::new(),
                                hold: None,
                                packages: Vec::new(),
                            };
                        }
                    }
                }
            };
            let found = match load(tree, &root) {
                Ok(found) => found,
                Err(diagnostics) => {
                    // The marker's bytes, which the faults' spans are in:
                    // what the route back of an edit plan starts from (Q45).
                    let documents = tree
                        .read(&root.join(crate::project::PROJECT_FILE_NAME))
                        .map(|bytes| {
                            vec![(crate::project::PROJECT_FILE_NAME.to_owned(), bytes)]
                        })
                        .unwrap_or_default();
                    if let Some(held) = &hold
                        && held.mode() == Mode::Shared
                        && retried < coordination::ROUNDS
                        && held.recheck() == coordination::Released::Retry
                    {
                        retried += 1;
                        if let Some(hold) = hold {
                            coordination::release(hold);
                        }
                        continue;
                    }
                    return Captured {
                        project: None,
                        root: Some(root.clone()),
                        snapshot: Err(diagnostics),
                        documents,
                        hold,
                        packages: known,
                    };
                }
            };
            let held = match holding {
                Holding::Inside => None,
                Holding::Acquire { .. } => Some(known.as_slice()),
            };
            match Self::round(tree, &found, held) {
                Round::Done(snapshot, packages) => {
                    coordination::hook::reach(
                        &known,
                        &coordination::hook::Point::Captured,
                    );
                    // A reader looks once more at every package it found
                    // with no coordination file: one that appeared means a
                    // writer started, and the capture begins again (Q56).
                    if let Some(held) = &hold
                        && held.mode() == Mode::Shared
                        && retried < coordination::ROUNDS
                        && held.recheck() == coordination::Released::Retry
                    {
                        retried += 1;
                        if let Some(hold) = hold {
                            coordination::release(hold);
                        }
                        continue;
                    }
                    let (snapshot, documents) = match *snapshot {
                        Ok(snapshot) => (Ok(snapshot), Vec::new()),
                        Err(fault) => (Err(fault.diagnostics), fault.documents),
                    };
                    return Captured {
                        project: Some(found),
                        root: Some(root),
                        snapshot,
                        documents,
                        hold,
                        packages,
                    };
                }
                Round::Grow(packages) => {
                    if let Some(hold) = hold {
                        coordination::release(hold);
                    }
                    known.extend(packages);
                    grown += 1;
                }
            }
        }
        // No project and no revision: a package another command holds
        // leaves nothing read (Q56).
        Captured {
            project: None,
            root: None,
            snapshot: Err(busy(&root)),
            documents: Vec::new(),
            hold: None,
            packages: Vec::new(),
        }
    }
    /// One round of [`Self::capture`] over the discovered `project`,
    /// whose packages `held` are held; `None` inside a caller's hold, where
    /// the set never grows.
    fn round(
        tree: &dyn FileTree,
        project: &DiscoveredProject,
        held: Option<&[PathBuf]>,
    ) -> Round {
        let root = vec![project.root().to_path_buf()];
        let mut roots = match validate_roots(tree, project) {
            Ok(roots) => roots,
            Err(diagnostics) => {
                return Round::Done(Box::new(Err(diagnostics.into())), root);
            }
        };
        let loaded = crate::dependencies::load(tree, project);
        let outside = loaded
            .packages
            .iter()
            .filter(|package| held.is_some_and(|held| !held.contains(package)))
            .cloned()
            .collect::<Vec<_>>();
        if !outside.is_empty() {
            return Round::Grow(outside);
        }
        let packages = loaded.packages;
        let dependencies = match loaded.dependencies {
            Ok(dependencies) => dependencies,
            Err(diagnostics) => {
                return Round::Done(
                    Box::new(Err(CaptureFault {
                        diagnostics,
                        documents: loaded.documents,
                    })),
                    packages,
                );
            }
        };
        add_dependency_roots(&mut roots, &dependencies);
        Round::Done(
            Box::new(Self::read(tree, project.clone(), &roots, &dependencies)),
            packages,
        )
    }

    /// Walks every root and copies the modules' bytes.
    fn read(
        tree: &dyn FileTree,
        project: DiscoveredProject,
        roots: &[Root],
        dependencies: &Dependencies,
    ) -> Result<Self, CaptureFault> {
        let mut diagnostics = Vec::new();
        let mut walks = Vec::with_capacity(roots.len());
        for root in roots {
            let mut walk = Walk::new(
                tree,
                root.project_root.as_deref().unwrap_or(project.root()),
                root,
            );
            walk.run();
            walk.collisions();
            diagnostics.append(&mut walk.diagnostics);
            walks.push(walk.candidates());
        }
        if !diagnostics.is_empty() {
            return Err(sorted(diagnostics).into());
        }
        let mut units = Vec::with_capacity(roots.len());
        for (root, candidates) in roots.iter().zip(walks) {
            let mut modules = Vec::with_capacity(candidates.len());
            for candidate in candidates {
                match tree.read(&candidate.canonical) {
                    Ok(bytes) => modules.push(SourceFile {
                        source_id: candidate.source_id,
                        path: module_path(&root.name, &candidate.segments),
                        bytes,
                    }),
                    Err(error) => diagnostics.push(module_fault(
                        DiagnosticCode::ModuleIoError,
                        &candidate.source_id,
                        format!("cannot read the module: {error}"),
                    )),
                }
            }
            units.push(SourceUnit {
                name: root.name.clone(),
                kind: root.kind,
                root: root.relative.trim_end_matches('/').to_owned(),
                modules,
                package: root.package.clone(),
                dependencies: root.dependencies.clone(),
            });
        }
        if !diagnostics.is_empty() {
            return Err(sorted(diagnostics).into());
        }
        if !units.iter().any(|unit| unit.kind == UnitKind::Tests) {
            units.push(SourceUnit {
                name: "@tests".to_owned(),
                kind: UnitKind::Tests,
                root: TESTS_ROOT.to_owned(),
                modules: Vec::new(),
                package: None,
                dependencies: dependencies.root().to_vec(),
            });
        }
        let collisions = source_id_collisions(&units);
        if !collisions.is_empty() {
            return Err(collisions.into());
        }
        let approvals = crate::approval::capture(tree, &project)?;
        let limit_faults = limit_faults(&units);
        Ok(Self {
            project,
            units,
            dependency_files: dependencies.files().to_vec(),
            approvals,
            unavailable: dependencies.unavailable().to_vec(),
            limit_faults,
        })
    }
    /// `@tool.unavailable` at each `@git` dependency entry of every project
    /// file read: a valid construct outside this release.
    #[must_use]
    pub fn unavailable(&self) -> &[Diagnostic] {
        &self.unavailable
    }

    /// `@tool.limitExceeded` at the first token past the source nesting limit
    /// of each module nested deeper ([`crate::nesting_fault`]), in module order.
    /// When there is one, no later stage reads the snapshot: the check, the
    /// tests, and the run report these alone.
    #[must_use]
    pub fn limit_faults(&self) -> &[Diagnostic] {
        &self.limit_faults
    }

    /// The limits the capture reached, by the name `limits.reached` gives
    /// them: `sourceNesting` when a module is nested past the source nesting
    /// limit, the only limit the snapshot measures.
    #[must_use]
    pub fn limits_reached(&self) -> Vec<String> {
        if self.limit_faults.is_empty() {
            Vec::new()
        } else {
            vec![SOURCE_NESTING.to_owned()]
        }
    }

    /// The discovered project.
    #[must_use]
    pub const fn project(&self) -> &DiscoveredProject {
        &self.project
    }

    /// The target units in project order, then the dependency units in
    /// discovery order, then `@tests`, which is always present.
    #[must_use]
    pub fn units(&self) -> &[SourceUnit] {
        &self.units
    }

    /// Every module, unit by unit.
    pub fn modules(&self) -> impl Iterator<Item = &SourceFile> {
        self.units.iter().flat_map(|unit| unit.modules.iter())
    }

    /// The project file of each `@path` dependency read, by its path from
    /// the workspace root, with its bytes.
    pub(crate) fn dependency_files(&self) -> &[(String, Vec<u8>)] {
        &self.dependency_files
    }

    /// The `approval` records of the approval documents read.
    pub(crate) fn approval_records(&self) -> &[RevisionRecord] {
        &self.approvals
    }

    /// This snapshot with the bytes of the module `source_id` replaced by
    /// `bytes`, or `None` when no module has that source identity.
    #[must_use]
    pub fn with_module_bytes(&self, source_id: &str, bytes: &[u8]) -> Option<Self> {
        let mut replaced = self.clone();
        let module = replaced
            .units
            .iter_mut()
            .flat_map(|unit| unit.modules.iter_mut())
            .find(|module| module.source_id == source_id)?;
        module.bytes = bytes.to_vec();
        replaced.limit_faults = limit_faults(&replaced.units);
        Some(replaced)
    }

    /// The records of the workspace revision: the `project` and `source`
    /// records over the exact captured bytes, and the one `toolchain`
    /// record of this toolchain.
    #[must_use]
    pub fn revision_records(&self) -> Vec<RevisionRecord> {
        let mut records = self.input_records();
        records.extend(embedded_toolchain_record());
        records
    }

    /// The records of the workspace revision with `toolchain` as the one
    /// `toolchain` record, as a toolchain embedding another library has.
    #[must_use]
    pub fn revision_records_with(
        &self,
        toolchain: RevisionRecord,
    ) -> Vec<RevisionRecord> {
        let mut records = self.input_records();
        records.push(toolchain);
        records
    }

    /// The `project`, `dependency`, and `source` records, over the exact
    /// captured bytes: one `dependency` record for each dependency's project
    /// file, by its path from the project root.
    fn input_records(&self) -> Vec<RevisionRecord> {
        let mut records = vec![RevisionRecord::new(
            RevisionKind::Project,
            PROJECT_FILE_NAME,
            self.project.bytes(),
        )];
        records.extend(self.dependency_files.iter().map(|(source_id, bytes)| {
            RevisionRecord::new(
                RevisionKind::Dependency,
                source_id.clone(),
                bytes.clone(),
            )
        }));
        records.extend(self.modules().map(|module| {
            RevisionRecord::new(
                RevisionKind::Source,
                module.source_id.clone(),
                module.bytes.clone(),
            )
        }));
        records.extend(self.approvals.iter().cloned());
        records
    }
}

/// The nesting fault of each module of `units` read past the limit.
fn limit_faults(units: &[SourceUnit]) -> Vec<Diagnostic> {
    units
        .iter()
        .flat_map(|unit| unit.modules.iter())
        .filter_map(|module| {
            nesting_fault(&parse_source(Some(&module.source_id), &module.bytes))
        })
        .collect()
}

fn module_path(unit: &str, segments: &[String]) -> String {
    let mut path = unit.to_owned();
    for segment in segments {
        path.push('.');
        path.push_str(segment);
    }
    path
}

/// `diagnostics` in the envelope's order: by source, primary start and end,
/// then registry order.
pub(crate) fn sorted(mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    diagnostics.sort_by(|left, right| {
        (
            left.source_id(),
            left.primary_span().start(),
            left.primary_span().end(),
            left.code(),
        )
            .cmp(&(
                right.source_id(),
                right.primary_span().start(),
                right.primary_span().end(),
                right.code(),
            ))
    });
    diagnostics
}

fn module_fault(
    code: DiagnosticCode,
    source_id: &str,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic::new(code, ByteSpan::empty_at(0), message).with_source_id(source_id)
}

fn project_fault(
    code: DiagnosticCode,
    span: ByteSpan,
    message: impl Into<String>,
) -> Diagnostic {
    Diagnostic::new(code, span, message).with_source_id(PROJECT_FILE_NAME)
}

/// One checked root.
#[derive(Clone, Debug)]
struct Root {
    name: String,
    kind: UnitKind,
    /// The project-relative path as written, `tests` for the test root.
    relative: String,
    canonical: PathBuf,
    /// The span of the target's `root` value; `None` for `tests/`.
    span: Option<ByteSpan>,
    /// The source identity of the project file that writes the `root`
    /// value; `tests` for `tests/`.
    span_source: String,
    /// The canonical directory of a dependency's package, its project root
    /// for the walk; `None` for the root project's units.
    project_root: Option<PathBuf>,
    /// The package of a dependency's unit.
    package: Option<Package>,
    /// The dependency units its modules may name.
    dependencies: Vec<String>,
}

/// Gives the root project's units its dependencies, and adds the units of
/// `dependencies` before `@tests`, which `roots` ends with when present.
fn add_dependency_roots(roots: &mut Vec<Root>, dependencies: &Dependencies) {
    for root in roots.iter_mut() {
        root.dependencies = dependencies.root().to_vec();
    }
    let at = roots
        .iter()
        .position(|root| root.kind == UnitKind::Tests)
        .unwrap_or(roots.len());
    let units = dependencies.units().iter().map(|unit| Root {
        name: unit.name().to_owned(),
        kind: UnitKind::Dependency,
        relative: unit.root().to_owned(),
        canonical: unit.canonical_root().to_path_buf(),
        span: Some(unit.root_span().1),
        span_source: unit.root_span().0.to_owned(),
        project_root: Some(unit.package_root().to_path_buf()),
        package: Some(unit.package().clone()),
        dependencies: unit.dependencies().to_vec(),
    });
    let tail = roots.split_off(at);
    roots.extend(units);
    roots.extend(tail);
}

/// `@module.sourceIdCollision` at offset 0 of each source identity that two
/// units of the snapshot capture: a file reached through a dependency that
/// another unit also holds.
fn source_id_collisions(units: &[SourceUnit]) -> Vec<Diagnostic> {
    let mut seen = BTreeSet::new();
    let mut reported = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for module in units.iter().flat_map(|unit| unit.modules.iter()) {
        if !seen.insert(module.source_id.as_str())
            && reported.insert(module.source_id.as_str())
        {
            diagnostics.push(module_fault(
                DiagnosticCode::ModuleSourceIdCollision,
                &module.source_id,
                "two units capture one source identity",
            ));
        }
    }
    sorted(diagnostics)
}

/// Whether `name` is a reserved unit name: `tests`, `std`, or
/// `workspace`, exactly.
pub(crate) fn is_reserved_unit(name: &str) -> bool {
    matches!(name, "tests" | "std" | "workspace")
}

/// Whether `value` is a non-empty relative path without `.` or `..` parts.
pub(crate) fn lexically_relative(value: &str) -> bool {
    let path = Path::new(value);
    !value.is_empty()
        && !value.starts_with(['/', '\\'])
        && !path.is_absolute()
        && !value
            .split(['/', '\\'])
            .any(|part| part == "." || part == "..")
        && path
            .components()
            .all(|component| matches!(component, Component::Normal(_)))
}

/// The canonical directory of `relative` below `project_root`, or the code of
/// the fault and its reason.
pub(crate) fn canonical_root(
    tree: &dyn FileTree,
    project_root: &Path,
    relative: &str,
) -> Result<Option<PathBuf>, (DiagnosticCode, String)> {
    let lexical = project_root.join(relative);
    let kind = match tree.kind(&lexical) {
        Ok(Some(kind)) => kind,
        Ok(None) => return Ok(None),
        Err(error) => {
            return Err((
                DiagnosticCode::ProjectIoError,
                format!("cannot inspect the root: {error}"),
            ));
        }
    };
    if kind.is_link() {
        return Err((
            DiagnosticCode::ProjectInvalidTargetRoot,
            "a source root is not a link".to_owned(),
        ));
    }
    let Some(canonical) = kind.canonical().map(Path::to_path_buf) else {
        return Err((
            DiagnosticCode::ProjectIoError,
            "cannot resolve the root".to_owned(),
        ));
    };
    if !kind.is_directory() {
        return Err((
            DiagnosticCode::ProjectInvalidTargetRoot,
            "a source root is a directory".to_owned(),
        ));
    }
    if !canonical.starts_with(project_root) {
        return Err((
            DiagnosticCode::ProjectInvalidTargetRoot,
            "a source root is inside the project root".to_owned(),
        ));
    }
    Ok(Some(canonical))
}

/// The path from `project_root`, `/` separated, of the first
/// `project.vibon` in a directory from `project_root`'s child on the path
/// `relative` down to `relative` itself: one kind per directory.
pub(crate) fn nested_marker(
    tree: &dyn FileTree,
    project_root: &Path,
    relative: &str,
) -> Result<Option<String>, (DiagnosticCode, String)> {
    let mut directory = project_root.to_path_buf();
    let mut path = String::new();
    for part in relative.split(['/', '\\']).filter(|part| !part.is_empty()) {
        directory.push(part);
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(part);
        let marker = format!("{path}/{PROJECT_FILE_NAME}");
        match tree.kind(&directory.join(PROJECT_FILE_NAME)) {
            Ok(Some(kind)) if kind.followed() == Some(EntryKind::File) => {
                return Ok(Some(marker));
            }
            Ok(_) => {}
            Err(error) => {
                return Err((
                    DiagnosticCode::ProjectIoError,
                    format!("cannot inspect {marker}: {error}"),
                ));
            }
        }
    }
    Ok(None)
}

/// `@project.invalidTargetRoot` at `span` of `source_id`, a root that lies
/// in the directory of the package whose project file is `marker`.
fn nested_root(source_id: &str, span: ByteSpan, marker: String) -> Diagnostic {
    Diagnostic::new(
        DiagnosticCode::ProjectInvalidTargetRoot,
        span,
        "a source root lies in no other package's directory",
    )
    .with_source_id(source_id)
    .with_related_source(
        marker,
        ByteSpan::empty_at(0),
        "the project file of another package",
    )
}

fn validate_roots(
    tree: &dyn FileTree,
    project: &DiscoveredProject,
) -> Result<Vec<Root>, Vec<Diagnostic>> {
    let project_root = project.root();
    let mut diagnostics = Vec::new();
    let mut roots = Vec::new();
    diagnostics.extend(name_faults(project.project(), PROJECT_FILE_NAME));
    for target in project.project().targets() {
        if !lexically_relative(target.root()) {
            diagnostics.push(project_fault(
                DiagnosticCode::ProjectInvalidTargetRoot,
                target.root_span(),
                "a target root is a non-empty relative path without `.` or `..` parts",
            ));
            continue;
        }
        match canonical_root(tree, project_root, target.root()) {
            Ok(Some(canonical)) => {
                match nested_marker(tree, project_root, target.root()) {
                    Ok(None) => roots.push(Root {
                        name: target.name().to_owned(),
                        kind: match target.kind() {
                            TargetKind::Bin => UnitKind::Bin,
                            TargetKind::Lib => UnitKind::Lib,
                        },
                        relative: target.root().replace('\\', "/"),
                        canonical,
                        span: Some(target.root_span()),
                        span_source: PROJECT_FILE_NAME.to_owned(),
                        project_root: None,
                        package: None,
                        dependencies: Vec::new(),
                    }),
                    Ok(Some(marker)) => diagnostics.push(nested_root(
                        PROJECT_FILE_NAME,
                        target.root_span(),
                        marker,
                    )),
                    Err((code, message)) => {
                        diagnostics.push(project_fault(
                            code,
                            target.root_span(),
                            message,
                        ));
                    }
                }
            }
            Ok(None) => diagnostics.push(project_fault(
                DiagnosticCode::ProjectInvalidTargetRoot,
                target.root_span(),
                "the target root does not exist",
            )),
            Err((code, message)) => {
                diagnostics.push(project_fault(code, target.root_span(), message));
            }
        }
    }

    let tests = match canonical_root(tree, project_root, TESTS_ROOT) {
        Ok(canonical) => canonical.map(|canonical| Root {
            name: "@tests".to_owned(),
            kind: UnitKind::Tests,
            relative: TESTS_ROOT.to_owned(),
            canonical,
            span: None,
            span_source: TESTS_ROOT.to_owned(),
            project_root: None,
            package: None,
            dependencies: Vec::new(),
        }),
        Err((code, message)) => {
            diagnostics.push(module_fault(code, TESTS_ROOT, message));
            None
        }
    };
    if !diagnostics.is_empty() {
        return Err(sorted(diagnostics));
    }
    for (index, later) in roots.iter().enumerate() {
        let overlaps = |other: &Path| {
            later.canonical.starts_with(other) || other.starts_with(&later.canonical)
        };
        let earlier = roots
            .iter()
            .take(index)
            .any(|earlier| overlaps(&earlier.canonical));
        let with_tests = tests
            .as_ref()
            .is_some_and(|tests| overlaps(&tests.canonical));
        if earlier || with_tests {
            diagnostics.push(project_fault(
                DiagnosticCode::ProjectOverlappingTargetRoots,
                later.span.unwrap_or(ByteSpan::empty_at(0)),
                if earlier {
                    "target roots are pairwise disjoint"
                } else {
                    "a target root is disjoint from `tests/`"
                },
            ));
        }
    }
    if !diagnostics.is_empty() {
        return Err(sorted(diagnostics));
    }
    roots.extend(tests);
    Ok(roots)
}

/// Whether `name` is a name the layout admits on a module's path: an
/// identifier of the source grammar that is not a reserved word.
pub(crate) fn is_segment(name: &str) -> bool {
    let mut characters = name.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.all(|character| character.is_ascii_alphanumeric())
        && !is_reserved_word(name)
}

/// A module found by the walk, before its bytes are read.
#[derive(Clone, Debug)]
struct Candidate {
    source_id: String,
    segments: Vec<String>,
    canonical: PathBuf,
}

/// The walk of one root.
struct Walk<'a> {
    tree: &'a dyn FileTree,
    project_root: &'a Path,
    root: &'a Root,
    candidates: Vec<Candidate>,
    /// Every directory below the root, by its root-relative segments, with
    /// its project-relative path.
    directories: BTreeMap<Vec<String>, String>,
    visited: BTreeSet<PathBuf>,
    active: Vec<PathBuf>,
    diagnostics: Vec<Diagnostic>,
}

/// One entry of a directory, as the walk sees it.
enum Entry {
    Directory(PathBuf),
    File(PathBuf),
    Other,
}

impl<'a> Walk<'a> {
    fn new(tree: &'a dyn FileTree, project_root: &'a Path, root: &'a Root) -> Self {
        Self {
            tree,
            project_root,
            root,
            candidates: Vec::new(),
            directories: BTreeMap::new(),
            visited: BTreeSet::new(),
            active: Vec::new(),
            diagnostics: Vec::new(),
        }
    }

    fn fault(
        &mut self,
        code: DiagnosticCode,
        source_id: &str,
        message: impl Into<String>,
    ) {
        self.diagnostics
            .push(module_fault(code, source_id, message));
    }

    fn inside(&self, canonical: &Path) -> bool {
        canonical.starts_with(self.project_root)
            && canonical.starts_with(&self.root.canonical)
    }

    fn run(&mut self) {
        let root = self.root.canonical.clone();
        let relative = self.root.relative.clone();
        self.directory(&root, root.clone(), &relative, &[]);
    }

    /// Walks the directory `lexical`, whose canonical path is `canonical`.
    fn directory(
        &mut self,
        lexical: &Path,
        canonical: PathBuf,
        relative: &str,
        segments: &[String],
    ) {
        if self.active.contains(&canonical) {
            self.fault(
                DiagnosticCode::ModulePathEscape,
                relative,
                "a directory link forms a cycle",
            );
            return;
        }
        if !self.visited.insert(canonical.clone()) {
            return;
        }
        let names = match self.tree.list(lexical) {
            Ok(names) => names,
            Err(error) => {
                self.fault(
                    DiagnosticCode::ModuleIoError,
                    relative,
                    format!("cannot list the directory: {error}"),
                );
                return;
            }
        };
        if names.iter().any(|name| name == PROJECT_FILE_NAME)
            && self.marker(&lexical.join(PROJECT_FILE_NAME), relative)
        {
            return;
        }
        self.active.push(canonical);
        for name in names {
            self.entry(lexical, relative, segments, &name);
        }
        self.active.pop();
    }

    /// Whether the entry `marker` of the directory `relative` is a project
    /// file, reporting the root that holds it.
    fn marker(&mut self, marker: &Path, relative: &str) -> bool {
        match self.tree.kind(marker) {
            Ok(Some(kind)) if kind.followed() == Some(EntryKind::File) => {
                let span = self.root.span.unwrap_or(ByteSpan::empty_at(0));
                let diagnostic = nested_root(
                    &self.root.span_source,
                    span,
                    format!("{relative}/{PROJECT_FILE_NAME}"),
                );
                self.diagnostics.push(diagnostic);
                true
            }
            Ok(_) => false,
            Err(error) => {
                self.fault(
                    DiagnosticCode::ModuleIoError,
                    &format!("{relative}/{PROJECT_FILE_NAME}"),
                    format!("cannot inspect the entry: {error}"),
                );
                true
            }
        }
    }

    fn classify(&mut self, path: &Path, relative: &str) -> Entry {
        let kind = match self.tree.kind(path) {
            Ok(Some(kind)) => kind,
            Ok(None) => {
                self.fault(
                    DiagnosticCode::ModuleIoError,
                    relative,
                    "cannot inspect the entry: it no longer exists",
                );
                return Entry::Other;
            }
            Err(error) => {
                self.fault(
                    DiagnosticCode::ModuleIoError,
                    relative,
                    format!("cannot inspect the entry: {error}"),
                );
                return Entry::Other;
            }
        };
        let (Some(canonical), Some(followed)) =
            (kind.canonical().map(Path::to_path_buf), kind.followed())
        else {
            self.fault(
                DiagnosticCode::ModuleIoError,
                relative,
                "the entry cannot be resolved: its link is dangling",
            );
            return Entry::Other;
        };
        if !self.inside(&canonical) {
            self.fault(
                DiagnosticCode::ModulePathEscape,
                relative,
                "the entry resolves outside its source root",
            );
            return Entry::Other;
        }
        match followed {
            EntryKind::Directory => Entry::Directory(canonical),
            EntryKind::File => Entry::File(canonical),
            EntryKind::Other => Entry::Other,
        }
    }

    fn entry(
        &mut self,
        directory: &Path,
        relative: &str,
        segments: &[String],
        name: &OsString,
    ) {
        let path = directory.join(name);
        let name = name.to_string_lossy().into_owned();
        let entry_relative = format!("{relative}/{name}");
        match self.classify(&path, &entry_relative) {
            Entry::Directory(canonical) => {
                let mut inner = segments.to_vec();
                inner.push(name);
                self.directories
                    .entry(inner.clone())
                    .or_insert_with(|| entry_relative.clone());
                self.directory(&path, canonical, &entry_relative, &inner);
            }
            Entry::File(canonical) => {
                let Some(stem) = name.strip_suffix(".vib") else {
                    return;
                };
                if stem.is_empty() {
                    return;
                }
                let mut module = segments.to_vec();
                module.push(stem.to_owned());
                if !module.iter().all(|segment| is_segment(segment)) {
                    self.fault(
                        DiagnosticCode::ModuleInvalidSegment,
                        &entry_relative,
                        "every name on a module's path is an identifier that is not a reserved word",
                    );
                    return;
                }
                self.candidates.push(Candidate {
                    source_id: entry_relative,
                    segments: module,
                    canonical,
                });
            }
            Entry::Other => {}
        }
    }

    /// The case and file-directory collisions of the modules found.
    fn collisions(&mut self) {
        self.candidates.sort_by(|left, right| {
            left.source_id.as_bytes().cmp(right.source_id.as_bytes())
        });
        for (code, source_id, message) in
            collision_faults(&self.candidates, &self.directories)
        {
            self.fault(code, &source_id, message);
        }
    }

    /// The modules, each linked file once at its first path in sorted order.
    fn candidates(self) -> Vec<Candidate> {
        let mut admitted = BTreeSet::new();
        self.candidates
            .into_iter()
            .filter(|candidate| admitted.insert(candidate.canonical.clone()))
            .collect()
    }
}

/// The collisions among `candidates` (sorted by source identity) and the
/// directories of the layout: a module beside a directory of its name, and
/// two paths that differ only by ASCII case, each at the later path. The
/// layout is a function of the module files, so of `directories` only those
/// with a module beneath them take part.
fn collision_faults(
    candidates: &[Candidate],
    directories: &BTreeMap<Vec<String>, String>,
) -> Vec<(DiagnosticCode, String, &'static str)> {
    let mut holding = BTreeSet::new();
    for candidate in candidates {
        let mut prefix = candidate.segments.clone();
        while prefix.pop().is_some() && !prefix.is_empty() {
            if !holding.insert(prefix.clone()) {
                break;
            }
        }
    }
    let directories = directories
        .iter()
        .filter(|(segments, _)| holding.contains(*segments))
        .map(|(segments, relative)| (segments.clone(), relative.clone()))
        .collect::<BTreeMap<_, _>>();
    let directories = &directories;
    let mut faults = Vec::new();
    let lower = |segments: &[String]| {
        segments
            .iter()
            .map(|segment| segment.to_ascii_lowercase())
            .collect::<Vec<_>>()
    };
    let mut seen: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for candidate in candidates {
        if directories.contains_key(&candidate.segments) {
            faults.push((
                DiagnosticCode::ModuleFileDirectoryCollision,
                candidate.source_id.clone(),
                "a module file is beside a directory of the same name",
            ));
        }
        let folded = lower(&candidate.segments);
        let case_differs = directories.keys().any(|directory| {
            *directory != candidate.segments && lower(directory) == folded
        }) || seen
            .get(&folded)
            .is_some_and(|earlier| *earlier != candidate.segments);
        if case_differs {
            faults.push((
                DiagnosticCode::ModuleCaseCollision,
                candidate.source_id.clone(),
                "two paths under one root differ only by case",
            ));
        }
        seen.entry(folded)
            .or_insert_with(|| candidate.segments.clone());
    }
    let mut folded_directories: BTreeMap<Vec<String>, &Vec<String>> = BTreeMap::new();
    for (segments, relative) in directories {
        let folded = lower(segments);
        if folded_directories
            .get(&folded)
            .is_some_and(|earlier| *earlier != segments)
        {
            faults.push((
                DiagnosticCode::ModuleCaseCollision,
                relative.clone(),
                "two paths under one root differ only by case",
            ));
        }
        folded_directories.entry(folded).or_insert(segments);
    }
    faults
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::io;
    use std::path::{Path, PathBuf};

    use sha2::{Digest, Sha256};
    use vibra_diagnostics::{Diagnostic, DiagnosticCode};

    use super::{Candidate, Captured, SourceSnapshot, collision_faults};
    use crate::discovery::Discovery;
    use crate::edit::coordination::{self, Event, Mode};
    use crate::test_tree::Tree;
    use crate::tree::{FileTree, Kind, Observation, RealTree};

    /// A real tree that marks each read of a `project.vibon` among the
    /// coordination calls, by its path under `root` written with `/`.
    struct Marking {
        tree: RealTree,
        root: PathBuf,
    }

    impl FileTree for Marking {
        fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
            if path.file_name() == Some(super::PROJECT_FILE_NAME.as_ref()) {
                let relative = path.strip_prefix(&self.root).unwrap_or(path);
                let parts = relative
                    .components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>();
                coordination::mark(&format!("read {}", parts.join("/")));
            }
            self.tree.read(path)
        }

        fn list(&self, path: &Path) -> io::Result<Vec<OsString>> {
            self.tree.list(path)
        }

        fn kind(&self, path: &Path) -> io::Result<Option<Kind>> {
            self.tree.kind(path)
        }

        fn observations(&self) -> Vec<Observation> {
            self.tree.observations()
        }
    }

    const MONEY: &str = "{format = @project.v2 package = {name = \"money\" version = \"1.0.0\"} targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}";

    const AMOUNT: &str = "fn cents\n  takes {value: I32}\n  returns result: I32\n  visibility @public\n  do\n    return value\nendfn\n";

    /// The root `app` with one library target rooted at `root` and
    /// `dependencies`.
    fn app(root: &str, dependencies: &str) -> String {
        format!(
            "{{format = @project.v2 package = {{name = \"app\" version = \"0.1.0\"}} targets = [{{name = @app kind = @lib root = \"{root}\"}}] dependencies = {dependencies}}}"
        )
    }

    /// The canonical root of `tree`, as the capture names it.
    fn canonical(tree: &Tree) -> Result<PathBuf, String> {
        RealTree::new()
            .kind(tree.path())
            .map_err(|error| error.to_string())?
            .and_then(|kind| kind.canonical().map(Path::to_path_buf))
            .ok_or_else(|| "the tree's root exists".to_owned())
    }

    /// Captures `tree` through `view`, as a reading command does.
    fn capture(view: &dyn FileTree, tree: &Tree) -> Captured {
        SourceSnapshot::capture(view, tree.path(), Discovery::Exact, Mode::Shared)
    }

    /// The faults of a capture that failed.
    fn faults(captured: Captured) -> Result<Vec<Diagnostic>, String> {
        if let Some(hold) = captured.hold {
            hold.release();
        }
        match captured.snapshot {
            Ok(_) => Err("the capture fails".to_owned()),
            Err(faults) => Ok(faults),
        }
    }

    /// Q56: the root alone is held while its marker is read; the dependency
    /// graph names a package the hold does not cover, so the hold is
    /// released and the round starts again with both; the capture returns
    /// its hold, and only the command releases it.
    #[test]
    fn the_capture_holds_the_root_then_the_set_it_discovers() -> Result<(), String> {
        let root_text = app(
            "src/app",
            "[\"money\" = {kind = @path path = \"lib/money\"}]",
        );
        let tree = Tree::new(&[
            ("project.vibon", root_text.as_str()),
            ("src/app/main.vib", AMOUNT),
            ("lib/money/project.vibon", MONEY),
            ("lib/money/src/money/amount.vib", AMOUNT),
        ])?;
        let root = canonical(&tree)?;
        let money = root.join("lib").join("money");
        let view = Marking {
            tree: RealTree::new(),
            root: root.clone(),
        };
        let ((), events) = coordination::record(|| {
            let captured = capture(&view, &tree);
            coordination::mark("returned");
            assert!(captured.snapshot.is_ok(), "{:?}", captured.snapshot.err());
            if let Some(hold) = captured.hold {
                hold.release();
            }
        });
        let mut both = vec![root.clone(), money.clone()];
        both.sort_by(|left, right| {
            left.as_os_str()
                .as_encoded_bytes()
                .cmp(right.as_os_str().as_encoded_bytes())
        });
        let read = |label: &str| Event::Mark(format!("read {label}"));
        assert_eq!(
            events,
            [
                Event::Acquire(vec![root.clone()], Mode::Shared),
                read("project.vibon"),
                read("lib/money/project.vibon"),
                Event::Release(vec![root]),
                Event::Acquire(both.clone(), Mode::Shared),
                read("project.vibon"),
                read("lib/money/project.vibon"),
                Event::Mark("returned".to_owned()),
                Event::Release(both),
            ]
        );
        Ok(())
    }

    /// Q51: the capture reads through its tree and through nothing else, and
    /// the tree keeps every observation: a digest per file read, a listing
    /// per directory listed, a kind per kind asked, and each absence, the
    /// absent `approvals/` directory included.
    #[test]
    fn a_capture_records_every_observation_of_its_tree() -> Result<(), String> {
        let root_text = app("src/app", "[=]");
        let tree = Tree::new(&[
            ("project.vibon", root_text.as_str()),
            ("src/app/main.vib", AMOUNT),
        ])?;
        let root = canonical(&tree)?;
        let view = RealTree::new();
        let captured = capture(&view, &tree);
        if let Some(hold) = captured.hold {
            hold.release();
        }
        let snapshot = captured.snapshot.map_err(|faults| format!("{faults:?}"))?;
        let observations = view.observations();
        let digest = |text: &str| {
            let hex = Sha256::digest(text.as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            format!("sha256:{hex}")
        };
        let reads = observations
            .iter()
            .filter_map(|observation| match observation {
                Observation::Read { path, digest } => {
                    Some((path.clone(), digest.clone()))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let main = root.join("src").join("app").join("main.vib");
        assert_eq!(
            reads,
            [
                (root.join(super::PROJECT_FILE_NAME), digest(&root_text)),
                (main.clone(), digest(AMOUNT)),
            ]
        );
        assert_eq!(snapshot.modules().count(), 1);
        assert!(observations.contains(&Observation::Listing {
            path: root.join("src").join("app"),
            entries: vec![OsString::from("main.vib")],
        }));
        assert!(observations.iter().any(|observation| matches!(
            observation,
            Observation::Kind { path, kind } if *path == main && kind.is_plain_file()
        )));
        assert!(observations.contains(&Observation::Absent {
            path: root.join(crate::approval::APPROVALS),
        }));
        assert!(observations.contains(&Observation::Absent {
            path: root.join("tests"),
        }));
        Ok(())
    }

    /// 04 "Discovery and the source snapshot" and Q56: a target root inside
    /// another package's directory is `@project.invalidTargetRoot` at the
    /// root value, related to that `project.vibon` at offset 0, before any
    /// source directory is listed; the same directory declared as a
    /// dependency, with the root's target elsewhere, is accepted.
    #[test]
    fn a_target_root_under_a_nested_project_is_refused() -> Result<(), String> {
        let root_text = app("nested/src/lib", "[=]");
        let tree = Tree::new(&[
            ("project.vibon", root_text.as_str()),
            ("nested/project.vibon", MONEY),
            ("nested/src/lib/main.vib", AMOUNT),
        ])?;
        let view = RealTree::new();
        let faults = faults(capture(&view, &tree))?;
        let [fault] = faults.as_slice() else {
            return Err(format!("one fault: {faults:?}"));
        };
        assert_eq!(fault.code(), DiagnosticCode::ProjectInvalidTargetRoot);
        assert_eq!(fault.source_id(), Some(super::PROJECT_FILE_NAME));
        let value = root_text
            .find("\"nested/src/lib\"")
            .ok_or("the root value is written")?;
        assert_eq!(fault.primary_span().start(), value);
        let [related] = fault.related() else {
            return Err(format!("one related span: {fault:?}"));
        };
        assert_eq!(related.source_id.as_deref(), Some("nested/project.vibon"));
        assert_eq!(related.span.start(), 0);
        assert!(
            !view
                .observations()
                .iter()
                .any(|observation| matches!(observation, Observation::Listing { .. })),
            "no directory is listed"
        );
        let accepted = app("src/app", "[\"money\" = {kind = @path path = \"nested\"}]");
        let tree = Tree::new(&[
            ("project.vibon", accepted.as_str()),
            ("src/app/main.vib", AMOUNT),
            ("nested/project.vibon", MONEY),
            ("nested/src/money/amount.vib", AMOUNT),
        ])?;
        tree.snapshot().map(|_| ())
    }

    /// 04: a `project.vibon` found in a directory walked beneath a target
    /// root is `@project.invalidTargetRoot`, related to it, decided when its
    /// directory is listed; no source byte beneath it is read.
    #[test]
    fn a_marker_beneath_a_target_root_is_refused() -> Result<(), String> {
        let root_text = app("src/app", "[=]");
        let tree = Tree::new(&[
            ("project.vibon", root_text.as_str()),
            ("src/app/main.vib", AMOUNT),
            ("src/app/sub/project.vibon", MONEY),
            ("src/app/sub/inner.vib", AMOUNT),
        ])?;
        let root = canonical(&tree)?;
        let view = RealTree::new();
        let faults = faults(capture(&view, &tree))?;
        let [fault] = faults.as_slice() else {
            return Err(format!("one fault: {faults:?}"));
        };
        assert_eq!(fault.code(), DiagnosticCode::ProjectInvalidTargetRoot);
        let value = root_text
            .find("\"src/app\"")
            .ok_or("the root value is written")?;
        assert_eq!(fault.primary_span().start(), value);
        let [related] = fault.related() else {
            return Err(format!("one related span: {fault:?}"));
        };
        assert_eq!(
            related.source_id.as_deref(),
            Some("src/app/sub/project.vibon")
        );
        assert_eq!(related.span.start(), 0);
        let sub = root.join("src").join("app").join("sub");
        assert!(view.observations().iter().any(|observation| matches!(
            observation,
            Observation::Listing { path, .. } if *path == sub
        )));
        assert!(!view.observations().iter().any(|observation| matches!(
            observation,
            Observation::Read { path, .. } if path.starts_with(&sub)
        )));
        Ok(())
    }

    fn candidate(source_id: &str, segments: &[&str]) -> Candidate {
        Candidate {
            source_id: source_id.to_owned(),
            segments: segments
                .iter()
                .map(|segment| (*segment).to_owned())
                .collect(),
            canonical: PathBuf::from(source_id),
        }
    }

    #[test]
    fn paths_that_differ_only_by_case_collide_at_the_later_path() {
        let candidates = [
            candidate("src/app/A.vib", &["A"]),
            candidate("src/app/a.vib", &["a"]),
            candidate("src/app/b.vib", &["b"]),
        ];
        let faults = collision_faults(&candidates, &BTreeMap::new());
        assert_eq!(
            faults
                .iter()
                .map(|(code, source, _)| (*code, source.as_str()))
                .collect::<Vec<_>>(),
            [(DiagnosticCode::ModuleCaseCollision, "src/app/a.vib")]
        );
        let directories = BTreeMap::from([
            (vec!["Dir".to_owned()], "src/app/Dir".to_owned()),
            (vec!["dir".to_owned()], "src/app/dir".to_owned()),
        ]);
        let modules = [
            candidate("src/app/Dir/x.vib", &["Dir", "x"]),
            candidate("src/app/dir/y.vib", &["dir", "y"]),
        ];
        let faults = collision_faults(&modules, &directories);
        assert_eq!(
            faults
                .iter()
                .map(|(code, source, _)| (*code, source.as_str()))
                .collect::<Vec<_>>(),
            [(DiagnosticCode::ModuleCaseCollision, "src/app/dir")]
        );
    }

    /// Q52: the layout is a function of the module files, so a directory
    /// with no module beneath it collides with nothing.
    #[test]
    fn a_directory_without_a_module_is_no_part_of_the_layout() {
        let directories = BTreeMap::from([
            (vec!["Dir".to_owned()], "src/app/Dir".to_owned()),
            (vec!["dir".to_owned()], "src/app/dir".to_owned()),
            (vec!["text".to_owned()], "src/app/text".to_owned()),
        ]);
        let modules = [candidate("src/app/text.vib", &["text"])];
        assert!(collision_faults(&modules, &directories).is_empty());
        let nested = [
            candidate("src/app/text.vib", &["text"]),
            candidate("src/app/text/deep/child.vib", &["text", "deep", "child"]),
        ];
        let directories = BTreeMap::from([
            (vec!["text".to_owned()], "src/app/text".to_owned()),
            (
                vec!["text".to_owned(), "deep".to_owned()],
                "src/app/text/deep".to_owned(),
            ),
        ]);
        assert_eq!(
            collision_faults(&nested, &directories)
                .iter()
                .map(|(code, source, _)| (*code, source.as_str()))
                .collect::<Vec<_>>(),
            [(
                DiagnosticCode::ModuleFileDirectoryCollision,
                "src/app/text.vib"
            )]
        );
    }
}
