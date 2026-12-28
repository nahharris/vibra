//! Chapter 05 publication. Staging needs no slot lock. Once a generation
//! is complete, one writer rotates selections and retires displaced pairs.
//! Only a verified selection can give a reader a generation hold.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

#[cfg(test)]
use std::cell::{Cell, RefCell};

use sha2::{Digest, Sha256};
use vibra_fs_scope::{LockMode, RenameMode, ScopeError, ScopedDir, ScopedFile};
use vibra_workspace::{RevisionKind, SourceSnapshot};

use crate::{BuildError, StagedPair, Target, manifest};

mod directory;
mod retirement;
mod selection;

use directory::Directory;
use selection::{Record, Selection, generation_name};

const ROOT: &str = ".vibra-build";
const LOCK: &str = "publish.lock";
const CURRENT: &str = "current.vibon";
const PREVIOUS: &str = "previous.vibon";
const MANIFEST: &str = "program.build.vibon";

type Outcome<T> = Result<T, BuildError>;

#[cfg(test)]
type Callback = Box<dyn Fn(&str) -> Outcome<()>>;

#[cfg(test)]
thread_local! {
    static HOOK: RefCell<Option<Callback>> = const { RefCell::new(None) };
    static NEXT: Cell<Option<String>> = const { Cell::new(None) };
}

#[cfg(test)]
fn hook(callback: impl Fn(&str) -> Outcome<()> + 'static) {
    HOOK.with(|cell| cell.replace(Some(Box::new(callback))));
}

#[cfg(test)]
fn force_generation(name: &str) {
    NEXT.set(Some(name.to_owned()));
}

fn event(_name: &str) -> Outcome<()> {
    #[cfg(test)]
    HOOK.with(|cell| match cell.borrow().as_ref() {
        Some(call) => call(_name),
        None => Ok(()),
    })?;
    Ok(())
}

fn before(_name: &str) -> Outcome<()> {
    #[cfg(test)]
    event(&format!("before.{_name}"))?;
    Ok(())
}

/// One binary and platform under a held project directory.
#[derive(Clone, Debug)]
pub struct Slot {
    parsed: Arc<manifest::LastManifest>,
    root: Arc<ScopedDir>,
    project: PathBuf,
    path: PathBuf,
    key: String,
    target: String,
    triple: String,
    program: &'static str,
}

/// A selected generation, held until release. A bare path has no such hold.
#[derive(Debug)]
pub struct Reader {
    slot: Slot,
    executable: PathBuf,
    generation: String,
    hold: Option<ScopedFile>,
}

impl Reader {
    /// The selected executable. Keep this reader through its last use.
    #[must_use]
    pub fn executable(&self) -> &Path {
        &self.executable
    }

    /// Drop the generation hold and retry any pending retirement.
    ///
    /// # Errors
    ///
    /// Reports coordination and cleanup failures. The next writer retries.
    pub fn release(mut self) -> Result<(), BuildError> {
        self.finish()
    }

    fn finish(&mut self) -> Outcome<()> {
        if let Some(hold) = self.hold.take() {
            drop(hold);
            self.slot.release(&self.generation)?;
        }
        Ok(())
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

impl Slot {
    /// Bind the publication destination to the original captured inputs.
    /// Release package coordination before publishing or reading the slot.
    ///
    /// # Errors
    ///
    /// Refuses an unsupported platform, unsafe root or input overlap.
    pub fn for_snapshot(
        snapshot: &SourceSnapshot,
        target: &str,
        triple: &str,
    ) -> Result<Self, BuildError> {
        let root = snapshot.project().root();
        let mut protected = snapshot
            .units()
            .iter()
            .map(|unit| root.join(unit.root()))
            .collect::<Vec<_>>();
        for record in snapshot.revision_records() {
            if record.kind() == RevisionKind::Toolchain {
                continue;
            }
            let mut path = root.join(record.source_id());
            if record.kind() == RevisionKind::Dependency {
                path.pop();
            }
            protected.push(path);
        }
        Self::new(root, target, triple, &protected)
    }

    fn new(
        root: &Path,
        target: &str,
        triple: &str,
        protected: &[PathBuf],
    ) -> Outcome<Self> {
        let target_profile = Target::new(triple)
            .map_err(|_| BuildError::Mismatch("invalid publication triple".into()))?;
        let output = root.join(ROOT);
        let failure = |message: String| BuildError::Io {
            target: target.to_owned(),
            triple: triple.to_owned(),
            action: "open the publication root",
            path: output.clone(),
            message,
        };
        if !root.is_absolute()
            || protected.iter().any(|path| {
                output.starts_with(path)
                    || path.starts_with(&output)
                    || path
                        .strip_prefix(root)
                        .ok()
                        .and_then(|rest| rest.iter().next())
                        .and_then(|first| first.to_str())
                        .is_some_and(|first| first.eq_ignore_ascii_case(ROOT))
            })
        {
            return Err(failure("unsafe root or overlap with a build input".into()));
        }
        let key = format!("vibraBuildSlotV1\0{target}\0{triple}");
        let key = format!("{:x}", Sha256::digest(key.as_bytes()));
        let held = ScopedDir::open_root(root).map_err(|e| failure(e.to_string()))?;
        Ok(Self {
            parsed: Arc::default(),
            root: Arc::new(held),
            project: root.to_owned(),
            path: output.join(&key),
            key,
            target: target.to_owned(),
            triple: triple.to_owned(),
            program: if target_profile == Target::WINDOWS_X64 {
                "program.exe"
            } else {
                "program"
            },
        })
    }

    /// The directory that holds selections and generations for this slot.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    fn error(&self, message: impl ToString) -> BuildError {
        BuildError::Io {
            target: self.target.clone(),
            triple: self.triple.clone(),
            action: "access the build slot",
            path: self.path.clone(),
            message: message.to_string(),
        }
    }

    fn io<T, E: std::fmt::Display>(&self, result: Result<T, E>) -> Outcome<T> {
        result.map_err(|error| self.error(error))
    }

    fn fresh_name(&self) -> Outcome<String> {
        #[cfg(test)]
        if let Some(name) = NEXT.take() {
            if !generation_name(&name) {
                return Err(self.error("invalid generation name"));
            }
            return Ok(name);
        }
        Ok(format!("g{}", self.io(super::nonce())?))
    }

    fn directory(&self, create: bool) -> Outcome<Option<Directory<'_>>> {
        let project = Directory::project(self)?;
        let Some(root) = project.child(ROOT, create.then_some("root"))? else {
            return Ok(None);
        };
        root.child(&self.key, create.then_some("slot"))
    }

    /// Acquire the lock on the object still named by the slot. A reader
    /// never creates the coordination file, even on the first build.
    fn acquire(
        &self,
        dir: &Directory<'_>,
        mode: LockMode,
        create: bool,
    ) -> Outcome<Option<ScopedFile>> {
        let start = super::clock();
        let bound = Duration::from_secs(2);
        loop {
            if start.elapsed() >= bound {
                return Err(self.error("publication lock timed out"));
            }
            before("lock.opened")?;
            let file = match dir.file(LOCK)? {
                Some(file) => file,
                None if create => {
                    before("lock.created")?;
                    dir.check()?;
                    match dir.held.create_new(LOCK) {
                        Ok(file) => {
                            event("lock.created")?;
                            before("lock.synced")?;
                            dir.check_file(&file, LOCK)?;
                            dir.flush()?;
                            event("lock.synced")?;
                            file
                        }
                        Err(ScopeError::AlreadyExists) => continue,
                        Err(error) => return Err(self.error(error)),
                    }
                }
                None => {
                    let selected =
                        dir.file(CURRENT)?.is_some() || dir.file(PREVIOUS)?.is_some();
                    if dir.file(LOCK)?.is_some() {
                        continue;
                    }
                    if selected {
                        return Err(self.error("a selection has no publication lock"));
                    }
                    return Ok(None);
                }
            };
            event("lock.opened")?;
            if file.size() != 0 {
                return Err(self.error("unexpected contents in publication lock"));
            }
            before("lock.acquired")?;
            match file.lock(mode) {
                Ok(()) => {
                    event("lock.acquired")?;
                    dir.check()?;
                    if self.io(file.is_still(&dir.held, LOCK))? {
                        return Ok(Some(file));
                    }
                }
                Err(ScopeError::Busy) => {}
                Err(error) => return Err(self.error(error)),
            }
            drop(file);
            let left = bound.saturating_sub(start.elapsed());
            std::thread::sleep(left.min(Duration::from_millis(25)));
        }
    }

    fn writer(&self, dir: &Directory<'_>, create: bool) -> Outcome<ScopedFile> {
        before("writer.locked")?;
        let file = self
            .acquire(dir, LockMode::Exclusive, create)?
            .ok_or_else(|| self.error("missing publication lock"))?;
        event("writer.locked")?;
        dir.check_file(&file, LOCK)?;
        Ok(file)
    }

    /// Read current with verified previous as fallback, or reopen exactly
    /// the requested generation while it is still current or previous.
    ///
    /// # Errors
    ///
    /// A confinement, lock or file failure stops the read. A missing,
    /// expired or corrupt pair yields no reader.
    pub fn read(&self, generation: Option<&str>) -> Result<Option<Reader>, BuildError> {
        let Some(dir) = self.directory(false)? else {
            return Ok(None);
        };
        let Some(lock) = self.acquire(&dir, LockMode::Shared, false)? else {
            return Ok(None);
        };
        for name in [CURRENT, PREVIOUS] {
            let Record::Valid(selection) = dir.record(name)? else {
                continue;
            };
            if generation.is_some_and(|wanted| wanted != selection.generation) {
                continue;
            }
            before("reader.verified")?;
            let Some((executable, hold)) = dir.verify(&selection)? else {
                continue;
            };
            event("reader.verified")?;
            self.io(hold.lock(LockMode::Shared))?;
            event("reader.held")?;
            dir.check_file(&lock, LOCK)?;
            let pair = dir.required(&selection.generation)?;
            pair.check_file(&executable, self.program)?;
            pair.check_file(&hold, MANIFEST)?;
            if !self.io(executable.owner_executable())? {
                return Err(self.error("generation lost execute permission"));
            }
            return Ok(Some(Reader {
                slot: self.clone(),
                executable: self.path.join(&selection.generation).join(self.program),
                generation: selection.generation,
                hold: Some(hold),
            }));
        }
        dir.check_file(&lock, LOCK)?;
        Ok(None)
    }

    /// Publish the producer's verified bytes, after budgeting the response
    /// for the actual path. No selection changes until the callback accepts.
    ///
    /// # Errors
    ///
    /// Refuses changed staging bytes, unsafe destinations, failed budgeting
    /// and unsuccessful installation or cleanup. A failure after the current
    /// rename does not roll back that rename.
    pub fn publish(
        &self,
        pair: &StagedPair,
        budget: impl FnOnce(&Path) -> Result<(), BuildError>,
    ) -> Result<PathBuf, BuildError> {
        let stage = pair
            .executable
            .parent()
            .ok_or_else(|| self.error("missing staging directory"))?;
        if !stage.is_absolute()
            || stage.join(self.program) != pair.executable
            || stage.join(MANIFEST) != pair.manifest
        {
            return Err(self.error("unexpected staging paths"));
        }
        let root = self.io(ScopedDir::open_root(stage))?;
        let parent = self.io(root.open_parent(&[]))?;
        let read = |leaf: &str| {
            let mut file = self.io(root.open_read(&[leaf]))?;
            if file.real_names() != [leaf]
                || file.links() != 1
                || !self.io(file.is_still(&parent, leaf))?
                || (leaf == self.program && !self.io(file.owner_executable())?)
            {
                return Err(self.error("unsafe staged file"));
            }
            let bytes = self.io(file.read_at_most(file.size().saturating_add(1)))?;
            if !self.io(file.is_still(&parent, leaf))? {
                return Err(self.error("staged file was replaced"));
            }
            Ok(bytes)
        };
        let executable = read(self.program)?;
        let manifest = read(MANIFEST)?;
        if selection::digest(&executable) != pair.artifact_identity
            || selection::digest(&manifest) != pair.manifest_digest
        {
            return Err(BuildError::Mismatch("changed staged pair".into()));
        }
        self.publish_bytes(&executable, &manifest, budget)
    }

    fn publish_bytes(
        &self,
        executable: &[u8],
        manifest: &[u8],
        budget: impl FnOnce(&Path) -> Outcome<()>,
    ) -> Outcome<PathBuf> {
        self.parsed
            .verify(manifest, executable, &self.target, &self.triple)
            .map_err(|why| BuildError::Mismatch(why.into()))?;
        let dir = self
            .directory(true)?
            .ok_or_else(|| self.error("missing build slot"))?;
        let next = Selection::new(self.fresh_name()?, executable, manifest);
        if dir.file(&next.retired())?.is_some() {
            return Err(self.error("generation reserved for retirement"));
        }
        let pair = dir
            .child(&next.generation, Some("generation"))?
            .ok_or_else(|| self.error("missing generation"))?;
        pair.write(self.program, executable, "executable")?;
        pair.write(MANIFEST, manifest, "manifest")?;
        before("pair.synced")?;
        pair.flush()?;
        event("pair.synced")?;
        before("pair.verified")?;
        dir.require_pair(&next)?;
        event("pair.verified")?;
        let output = self.path.join(&next.generation).join(self.program);
        before("budget.checked")?;
        budget(&output)?;
        event("budget.checked")?;

        let lock = self.writer(&dir, true)?;
        pair.check()?;
        dir.require_pair(&next)?;
        dir.cleanup(&lock, None)?;
        let current = dir.selected(CURRENT)?;
        let previous = dir.selected(PREVIOUS)?;
        if let Some(current) = current {
            if let Some(previous) = previous
                && previous.generation != current.generation
            {
                dir.retire(&previous, &lock)?;
            }
            dir.install(&current, "previous", PREVIOUS, RenameMode::Replace, &lock)?;
        }
        pair.check()?;
        dir.require_pair(&next)?;
        dir.install(&next, "current", CURRENT, RenameMode::Replace, &lock)?;
        before("writer.reopened")?;
        pair.check()?;
        if dir.selected(CURRENT)?.as_ref() != Some(&next) {
            return Err(BuildError::Mismatch("lost new selection".into()));
        }
        dir.check_file(&lock, LOCK)?;
        event("writer.reopened")?;
        dir.cleanup(&lock, None)?;
        event("writer.cleaned")?;
        dir.check_file(&lock, LOCK)?;
        drop(lock);
        event("writer.released")?;
        Ok(output)
    }

    fn release(&self, generation: &str) -> Outcome<()> {
        let dir = self
            .directory(false)?
            .ok_or_else(|| self.error("lost build slot"))?;
        // Even when coordinating retirement a reader cannot replace
        // missing coordination. Only a publisher creates the lock.
        let lock = self.writer(&dir, false)?;
        dir.cleanup(&lock, Some(generation))
    }
}

#[cfg(test)]
#[path = "../../tests/publication/mod.rs"]
mod tests;
