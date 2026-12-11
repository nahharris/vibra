//! Project discovery.
//!
//! `docs/spec/04-programs-and-packages.md`, "Discovery and the source
//! snapshot": discovery starts at a directory, or at a file's parent, and
//! examines that directory and each ancestor. The first directory with a
//! regular file named exactly `project.vibon` is the project root. No such
//! file is `@project.notFound`. A nearest marker that cannot be read or
//! decoded is that failure, and no older ancestor is tried. A marker that is
//! a symbolic link or junction is `@project.ioError`.
//!
//! Discovery is two steps, so that the capture's acquisition loop can take
//! the root's lock between them: [`locate`] finds the root from the kinds of
//! the markers it asks for, and [`load`] reads and decodes the root's marker.
//! Both read through a [`FileTree`] and through nothing else.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};

use crate::project::{PROJECT_FILE_NAME, Project, decode_project};
use crate::tree::{FileTree, RealTree};

/// How the project of a workspace is found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Discovery {
    /// The nearest `project.vibon` at or above the workspace root.
    Search,
    /// The `project.vibon` of exactly the workspace root: a confined tree.
    Exact,
}

/// A project root and its decoded marker.
#[derive(Clone, Debug, PartialEq)]
pub struct DiscoveredProject {
    root: PathBuf,
    bytes: Vec<u8>,
    project: Project,
}

impl DiscoveredProject {
    /// The canonical project root.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// The exact bytes of `project.vibon`.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The decoded project.
    #[must_use]
    pub const fn project(&self) -> &Project {
        &self.project
    }
}

fn not_found() -> Vec<Diagnostic> {
    vec![Diagnostic::new(
        DiagnosticCode::ProjectNotFound,
        ByteSpan::empty_at(0),
        "no `project.vibon` at or above the workspace",
    )]
}

fn io_error(message: String) -> Vec<Diagnostic> {
    vec![
        Diagnostic::new(
            DiagnosticCode::ProjectIoError,
            ByteSpan::empty_at(0),
            message,
        )
        .with_source_id(PROJECT_FILE_NAME),
    ]
}

/// Whether `directory` holds a marker: a regular `project.vibon` that is not
/// a link. A directory or another entry of that name is no marker.
fn has_marker(tree: &dyn FileTree, directory: &Path) -> Result<bool, Vec<Diagnostic>> {
    let marker = directory.join(PROJECT_FILE_NAME);
    match tree.kind(&marker) {
        Ok(Some(kind)) if kind.is_link() => Err(io_error(format!(
            "the project marker {} is a link",
            marker.display()
        ))),
        Ok(Some(kind)) => Ok(kind.is_plain_file()),
        Ok(None) => Ok(false),
        Err(error) => Err(io_error(format!(
            "cannot inspect {}: {error}",
            marker.display()
        ))),
    }
}

/// The canonical project root of `start`: with [`Discovery::Search`] the
/// nearest directory at or above it (a directory, or a file whose parent
/// starts the search) that holds a marker, and with [`Discovery::Exact`]
/// `start` itself when it holds one.
///
/// # Errors
///
/// `@project.notFound` when no directory holds a marker, and
/// `@project.ioError` when an entry cannot be inspected or the nearest
/// marker is a link.
pub fn locate(
    tree: &dyn FileTree,
    start: &Path,
    discovery: Discovery,
) -> Result<PathBuf, Vec<Diagnostic>> {
    // A start that does not exist is not found by a search, and cannot be
    // resolved as the exact root a confined tree names.
    let missing = || match discovery {
        Discovery::Search => not_found(),
        Discovery::Exact => io_error(format!("cannot resolve {}", start.display())),
    };
    let kind = match tree.kind(start) {
        Ok(Some(kind)) => kind,
        Ok(None) => return Err(missing()),
        Err(error) => {
            return Err(io_error(format!(
                "cannot resolve {}: {error}",
                start.display()
            )));
        }
    };
    let Some(canonical) = kind.canonical().map(Path::to_path_buf) else {
        return Err(missing());
    };
    if discovery == Discovery::Exact {
        return if has_marker(tree, &canonical)? {
            Ok(canonical)
        } else {
            Err(not_found())
        };
    }
    let mut directory = if kind.is_directory() {
        canonical
    } else {
        match canonical.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return Err(not_found()),
        }
    };
    loop {
        if has_marker(tree, &directory)? {
            return Ok(directory);
        }
        match directory.parent() {
            Some(parent) if parent != directory => directory = parent.to_path_buf(),
            _ => return Err(not_found()),
        }
    }
}

/// Reads and decodes the marker of the project root `root`.
///
/// # Errors
///
/// `@project.ioError` when the marker cannot be read, and the faults of
/// [`decode_project`].
pub fn load(
    tree: &dyn FileTree,
    root: &Path,
) -> Result<DiscoveredProject, Vec<Diagnostic>> {
    let marker = root.join(PROJECT_FILE_NAME);
    let bytes = tree.read(&marker).map_err(|error| {
        if error.kind() == ErrorKind::NotFound {
            not_found()
        } else {
            io_error(format!("cannot read {}: {error}", marker.display()))
        }
    })?;
    let project = decode_project(PROJECT_FILE_NAME, &bytes)?;
    Ok(DiscoveredProject {
        root: root.to_path_buf(),
        bytes,
        project,
    })
}

/// Finds the nearest `project.vibon` at or above `start` (a directory, or a
/// file whose parent starts the search) and decodes it.
///
/// # Errors
///
/// The faults of [`locate`] and [`load`].
pub fn discover_project(
    start: impl AsRef<Path>,
) -> Result<DiscoveredProject, Vec<Diagnostic>> {
    let tree = RealTree::new();
    let root = locate(&tree, start.as_ref(), Discovery::Search)?;
    load(&tree, &root)
}

/// Decodes the `project.vibon` of exactly the directory `root`, searching no
/// ancestor: the form a confined tree uses.
///
/// # Errors
///
/// The faults of [`locate`] and [`load`].
pub fn discover_project_at(
    root: impl AsRef<Path>,
) -> Result<DiscoveredProject, Vec<Diagnostic>> {
    let tree = RealTree::new();
    let root = locate(&tree, root.as_ref(), Discovery::Exact)?;
    load(&tree, &root)
}
