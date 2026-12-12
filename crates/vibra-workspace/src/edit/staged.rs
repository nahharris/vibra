//! The staged tree of a plan: a [`FileTree`] that answers from the plan's
//! overlay over the base tree.
//!
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q45 and Q51. The overlay maps
//! a path to the bytes the plan writes there or to its removal; the
//! directories a created document needs and the base lacks are virtual. A
//! capture through the staged tree discovers, lays out, and checks the
//! proposed workspace by the code that captures a real one. The staged tree
//! records only what the base answered, for the replay of the commit: the
//! digest of a file read, a listing, a kind, an absence. A listing the overlay
//! extends is answered merged and recorded as the base listing; an
//! observation the overlay answered whole is not recorded.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use crate::tree::{EntryKind, FileTree, Kind, Observation};

use super::plan::digest;

/// The base tree with a plan's additions, replacements, and removals laid
/// over it.
pub struct StagedTree<'a> {
    base: &'a dyn FileTree,
    overlay: BTreeMap<PathBuf, Option<Vec<u8>>>,
    observations: RefCell<Vec<Observation>>,
}

impl std::fmt::Debug for StagedTree<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StagedTree")
            .field("overlay", &self.overlay.keys().collect::<Vec<_>>())
            .field("observations", &self.observations.borrow().len())
            .finish_non_exhaustive()
    }
}

impl<'a> StagedTree<'a> {
    /// The base tree `base` with nothing laid over it.
    #[must_use]
    pub fn new(base: &'a dyn FileTree) -> Self {
        Self {
            base,
            overlay: BTreeMap::new(),
            observations: RefCell::new(Vec::new()),
        }
    }

    /// The file at `path` holds `bytes`: created, or replaced.
    pub fn write(&mut self, path: impl Into<PathBuf>, bytes: Vec<u8>) {
        self.overlay.insert(path.into(), Some(bytes));
    }

    /// The file at `path` is removed.
    pub fn remove(&mut self, path: impl Into<PathBuf>) {
        self.overlay.insert(path.into(), None);
    }

    /// The overlay: each path with the bytes the plan writes there, or
    /// `None` for a removal.
    #[must_use]
    pub const fn overlay(&self) -> &BTreeMap<PathBuf, Option<Vec<u8>>> {
        &self.overlay
    }

    fn record(&self, observation: Observation) {
        self.observations.borrow_mut().push(observation);
    }

    /// Whether `path` is a directory only the overlay makes: an ancestor of
    /// a file it writes.
    fn is_virtual_directory(&self, path: &Path) -> bool {
        self.overlay.iter().any(|(file, bytes)| {
            bytes.is_some() && file != path && file.starts_with(path)
        })
    }

    /// The names the overlay adds to and removes from the directory `path`.
    fn changes_of(&self, path: &Path) -> (BTreeSet<OsString>, BTreeSet<OsString>) {
        let mut added = BTreeSet::new();
        let mut removed = BTreeSet::new();
        for (file, bytes) in &self.overlay {
            let Ok(rest) = file.strip_prefix(path) else {
                continue;
            };
            let mut components = rest.components();
            let Some(first) = components.next() else {
                continue;
            };
            let name = first.as_os_str().to_owned();
            let direct = components.next().is_none();
            match bytes {
                Some(_) => {
                    added.insert(name);
                }
                None if direct => {
                    removed.insert(name);
                }
                None => {}
            }
        }
        (added, removed)
    }

    /// The canonical path a file or directory the overlay makes would have:
    /// the canonical path of its nearest ancestor the base holds, with the
    /// rest of the path after it. The base is asked, and nothing recorded:
    /// the capture did not ask it.
    fn canonical_of(&self, path: &Path) -> io::Result<PathBuf> {
        let mut rest = Vec::new();
        let mut ancestor = path;
        loop {
            if !self.overlay.contains_key(ancestor)
                && !self.is_virtual_directory(ancestor)
                && let Some(kind) = self.base.kind(ancestor)?
                && let Some(canonical) = kind.canonical()
            {
                let mut canonical = canonical.to_path_buf();
                for name in rest.iter().rev() {
                    canonical.push(name);
                }
                return Ok(canonical);
            }
            let (Some(parent), Some(name)) = (ancestor.parent(), ancestor.file_name())
            else {
                return Ok(path.to_path_buf());
            };
            rest.push(name.to_owned());
            ancestor = parent;
        }
    }
}

impl FileTree for StagedTree<'_> {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match self.overlay.get(path) {
            Some(Some(bytes)) => return Ok(bytes.clone()),
            Some(None) => {
                return Err(io::Error::new(
                    ErrorKind::NotFound,
                    format!("the plan removes {}", path.display()),
                ));
            }
            None => {}
        }
        match self.base.read(path) {
            Ok(bytes) => {
                self.record(Observation::Read {
                    path: path.to_path_buf(),
                    digest: digest(&bytes),
                });
                Ok(bytes)
            }
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    self.record(Observation::Absent {
                        path: path.to_path_buf(),
                    });
                }
                Err(error)
            }
        }
    }

    fn list(&self, path: &Path) -> io::Result<Vec<OsString>> {
        let (added, removed) = self.changes_of(path);
        if self.is_virtual_directory(path) && !added.is_empty() {
            // A directory the base may hold: its listing, merged.
            let base = match self.base.list(path) {
                Ok(entries) => {
                    self.record(Observation::Listing {
                        path: path.to_path_buf(),
                        entries: entries.clone(),
                    });
                    entries
                }
                // A virtual directory: the overlay answers whole.
                Err(error) if error.kind() == ErrorKind::NotFound => Vec::new(),
                Err(error) => return Err(error),
            };
            let mut names = base
                .into_iter()
                .filter(|name| !removed.contains(name))
                .collect::<BTreeSet<_>>();
            names.extend(added);
            return Ok(names.into_iter().collect());
        }
        let entries = match self.base.list(path) {
            Ok(entries) => entries,
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    self.record(Observation::Absent {
                        path: path.to_path_buf(),
                    });
                }
                return Err(error);
            }
        };
        self.record(Observation::Listing {
            path: path.to_path_buf(),
            entries: entries.clone(),
        });
        Ok(entries
            .into_iter()
            .filter(|name| !removed.contains(name))
            .collect())
    }

    fn kind(&self, path: &Path) -> io::Result<Option<Kind>> {
        match self.overlay.get(path) {
            Some(Some(_)) => {
                let canonical = self.canonical_of(path)?;
                return Ok(Some(Kind::new(
                    false,
                    Some(EntryKind::File),
                    Some(canonical),
                )));
            }
            Some(None) => return Ok(None),
            None => {}
        }
        let kind = match self.base.kind(path)? {
            Some(kind) => kind,
            None if self.is_virtual_directory(path) => {
                // A virtual directory: the overlay answers whole.
                let canonical = self.canonical_of(path)?;
                return Ok(Some(Kind::new(
                    false,
                    Some(EntryKind::Directory),
                    Some(canonical),
                )));
            }
            None => {
                self.record(Observation::Absent {
                    path: path.to_path_buf(),
                });
                return Ok(None);
            }
        };
        self.record(Observation::Kind {
            path: path.to_path_buf(),
            kind: kind.clone(),
        });
        Ok(Some(kind))
    }

    fn observations(&self) -> Vec<Observation> {
        self.observations.borrow().clone()
    }
}
