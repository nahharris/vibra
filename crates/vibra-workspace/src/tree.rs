//! The one view of the filesystem a capture reads through.
//!
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q51: every read a capture
//! makes goes through a recording view, and the commit of a plan replays each
//! recorded observation against the live tree before its first move. A
//! [`FileTree`] answers four questions, the bytes of a file, the listing of a
//! directory, the kind of an entry, and what it observed, and discovery, the
//! dependency graph, the walk, and the approval documents read through it and
//! through nothing else. [`RealTree`] reads the filesystem; the staged tree of
//! a plan, which step 17 adds, answers from an overlay over the base tree, so
//! a capture over it sees exactly what a capture of the written tree would.

use std::cell::RefCell;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// What an entry is, after any link is followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind {
    /// A regular file.
    File,
    /// A directory.
    Directory,
    /// Anything else: a device, a socket, a pipe.
    Other,
}

/// The kind of an entry that exists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kind {
    link: bool,
    followed: Option<EntryKind>,
    canonical: Option<PathBuf>,
}

impl Kind {
    /// A kind of its parts: whether the entry itself is a symbolic link or a
    /// junction, what it is once followed (`None` for a link whose target
    /// does not exist), and its canonical path (`None` exactly when
    /// `followed` is).
    #[must_use]
    pub const fn new(
        link: bool,
        followed: Option<EntryKind>,
        canonical: Option<PathBuf>,
    ) -> Self {
        Self {
            link,
            followed,
            canonical,
        }
    }

    /// Whether the entry itself is a symbolic link or a junction.
    #[must_use]
    pub const fn is_link(&self) -> bool {
        self.link
    }

    /// What the entry is once followed; `None` for a dangling link.
    #[must_use]
    pub const fn followed(&self) -> Option<EntryKind> {
        self.followed
    }

    /// The canonical path; `None` for a dangling link.
    #[must_use]
    pub fn canonical(&self) -> Option<&Path> {
        self.canonical.as_deref()
    }

    /// Whether the entry is a regular file that is not a link.
    #[must_use]
    pub fn is_plain_file(&self) -> bool {
        !self.link && self.followed == Some(EntryKind::File)
    }

    /// Whether the entry is a directory once followed.
    #[must_use]
    pub fn is_directory(&self) -> bool {
        self.followed == Some(EntryKind::Directory)
    }
}

/// One observation a tree made, in the order it made them: what the commit
/// of a plan repeats against the live tree (Q51).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// A file was read: its path and the digest of its bytes, `sha256:` and
    /// the lower-case hexadecimal SHA-256.
    Read {
        /// The path read.
        path: PathBuf,
        /// The digest of the bytes read.
        digest: String,
    },
    /// A directory was listed: its path and its entry names, sorted.
    Listing {
        /// The directory listed.
        path: PathBuf,
        /// The names of its entries, sorted.
        entries: Vec<OsString>,
    },
    /// The kind of an existing entry was asked.
    Kind {
        /// The entry.
        path: PathBuf,
        /// What it was.
        kind: Kind,
    },
    /// A path was found absent, by a read, a listing, or a kind.
    Absent {
        /// The path that does not exist.
        path: PathBuf,
    },
}

/// The one view of the filesystem a capture reads through.
pub trait FileTree {
    /// The bytes of the file at `path`.
    ///
    /// # Errors
    ///
    /// The error of the read; `NotFound` for an absent path.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;

    /// The names of the entries of the directory at `path`, sorted.
    ///
    /// # Errors
    ///
    /// The error of the listing; `NotFound` for an absent path.
    fn list(&self, path: &Path) -> io::Result<Vec<OsString>>;

    /// The kind of the entry at `path`, or `None` when nothing is there.
    ///
    /// # Errors
    ///
    /// The error of an inspection that failed for another reason than
    /// absence.
    fn kind(&self, path: &Path) -> io::Result<Option<Kind>>;

    /// Every observation made so far, in the order made.
    fn observations(&self) -> Vec<Observation>;
}

/// `sha256:` and the lower-case hexadecimal SHA-256 of `bytes`.
fn digest(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

/// The filesystem, recording every observation it makes.
#[derive(Debug, Default)]
pub struct RealTree {
    observations: RefCell<Vec<Observation>>,
}

impl RealTree {
    /// A tree that has observed nothing yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn record(&self, observation: Observation) {
        self.observations.borrow_mut().push(observation);
    }

    fn absent(&self, path: &Path) {
        self.record(Observation::Absent {
            path: path.to_path_buf(),
        });
    }
}

/// What an entry's metadata says it is.
fn entry_kind(metadata: &std::fs::Metadata) -> EntryKind {
    if metadata.is_dir() {
        EntryKind::Directory
    } else if metadata.is_file() {
        EntryKind::File
    } else {
        EntryKind::Other
    }
}

impl FileTree for RealTree {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => {
                self.record(Observation::Read {
                    path: path.to_path_buf(),
                    digest: digest(&bytes),
                });
                Ok(bytes)
            }
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    self.absent(path);
                }
                Err(error)
            }
        }
    }

    fn list(&self, path: &Path) -> io::Result<Vec<OsString>> {
        let entries = match std::fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) => {
                if error.kind() == ErrorKind::NotFound {
                    self.absent(path);
                }
                return Err(error);
            }
        };
        let mut names = Vec::new();
        for entry in entries {
            names.push(entry?.file_name());
        }
        names.sort();
        self.record(Observation::Listing {
            path: path.to_path_buf(),
            entries: names.clone(),
        });
        Ok(names)
    }

    fn kind(&self, path: &Path) -> io::Result<Option<Kind>> {
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                self.absent(path);
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let link = metadata.file_type().is_symlink();
        let followed = if link {
            match std::fs::metadata(path) {
                Ok(followed) => Some(entry_kind(&followed)),
                Err(error) if error.kind() == ErrorKind::NotFound => None,
                Err(error) => return Err(error),
            }
        } else {
            Some(entry_kind(&metadata))
        };
        let canonical = match followed {
            Some(_) => Some(std::fs::canonicalize(path)?),
            None => None,
        };
        let kind = Kind::new(link, followed, canonical);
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

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::{EntryKind, FileTree, Observation, RealTree};
    use crate::test_tree::Tree;

    #[test]
    fn the_real_tree_records_each_observation_in_order() -> Result<(), String> {
        let tree = Tree::new(&[("a/b.vib", "x")])?;
        let root = tree.path();
        let view = RealTree::new();
        let kind = view
            .kind(&root.join("a"))
            .map_err(|error| error.to_string())?
            .ok_or("`a` is present")?;
        assert_eq!(kind.followed(), Some(EntryKind::Directory));
        let listing = view
            .list(&root.join("a"))
            .map_err(|error| error.to_string())?;
        assert_eq!(listing, [OsString::from("b.vib")]);
        let bytes = view
            .read(&root.join("a/b.vib"))
            .map_err(|error| error.to_string())?;
        assert_eq!(bytes, b"x");
        let missing = view
            .kind(&root.join("missing"))
            .map_err(|error| error.to_string())?;
        assert!(missing.is_none());
        assert!(view.read(&root.join("missing.vib")).is_err());
        let digest =
            "sha256:2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881";
        assert_eq!(
            view.observations(),
            [
                Observation::Kind {
                    path: root.join("a"),
                    kind
                },
                Observation::Listing {
                    path: root.join("a"),
                    entries: vec![OsString::from("b.vib")]
                },
                Observation::Read {
                    path: root.join("a/b.vib"),
                    digest: digest.to_owned()
                },
                Observation::Absent {
                    path: root.join("missing")
                },
                Observation::Absent {
                    path: root.join("missing.vib")
                },
            ]
        );
        Ok(())
    }
}
