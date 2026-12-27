//! Keep the directory handle through every mutation. A fresh walk from
//! the project must agree with both the spelling and the held object.

use vibra_fs_scope::{EntryKind, ScopedParent};

use super::{Outcome, ScopeError, ScopedDir, ScopedFile, Slot, before, event};

pub(super) struct Directory<'a> {
    pub(super) slot: &'a Slot,
    pub(super) held: ScopedParent<'a>,
}

impl<'a> Directory<'a> {
    pub(super) fn project(slot: &'a Slot) -> Outcome<Self> {
        let held = slot.io(slot.root.open_parent(&[]))?;
        let dir = Self { slot, held };
        dir.check()?;
        Ok(dir)
    }

    fn names(&self) -> Vec<&str> {
        self.held.real_names().iter().map(String::as_str).collect()
    }

    pub(super) fn check(&self) -> Outcome<()> {
        let slot = self.slot;
        let root = slot.io(ScopedDir::open_root(&slot.project))?;
        let anchor = slot.io(slot.root.open_parent(&[]))?;
        let project = slot.io(root.open_parent(&[]))?;
        if !slot.io(anchor.same_directory(&project))? {
            return Err(slot.error("project directory was replaced"));
        }
        let fresh = slot.io(root.open_parent(&self.names()))?;
        if fresh.real_names() != self.held.real_names()
            || !slot.io(self.held.same_directory(&fresh))?
        {
            return Err(slot.error("publication directory was replaced"));
        }
        Ok(())
    }

    pub(super) fn child(
        &self,
        leaf: &str,
        create: Option<&str>,
    ) -> Outcome<Option<Self>> {
        let slot = self.slot;
        self.check()?;
        let mut names = self.names();
        names.push(leaf);
        let mut made = None;
        if let Some(label) = create {
            let created = format!("{label}.created");
            before(&created)?;
            self.check()?;
            match self.held.create_directory(leaf) {
                Ok(()) => made = Some((label, created)),
                Err(ScopeError::AlreadyExists) if label != "generation" => {}
                Err(error) => return Err(slot.error(error)),
            }
        }
        let held = match slot.root.open_parent(&names) {
            Ok(dir) => dir,
            Err(error)
                if create.is_none() && matches!(error.error, ScopeError::NotFound) =>
            {
                self.check()?;
                return Ok(None);
            }
            Err(error) => return Err(slot.error(error)),
        };
        self.check()?;
        if held.real_names() != names {
            return Err(slot.error("directory alias in publication path"));
        }
        let child = Self { slot, held };
        if let Some((label, created)) = made {
            event(&created)?;
            let synced = format!("{label}.synced");
            before(&synced)?;
            self.flush()?;
            event(&synced)?;
            child.check()?;
        }
        Ok(Some(child))
    }

    pub(super) fn required(&self, leaf: &str) -> Outcome<Self> {
        self.child(leaf, None)?
            .ok_or_else(|| self.slot.error("lost generation directory"))
    }

    pub(super) fn entries(&self) -> Outcome<Vec<String>> {
        self.check()?;
        let listing = self.slot.io(self.slot.root.list(&self.names()))?;
        if listing.real_names() != self.held.real_names() {
            return Err(self.slot.error("directory alias during listing"));
        }
        let entries = self.slot.io(listing.entries())?;
        self.check()?;
        Ok(entries)
    }

    pub(super) fn check_file(&self, file: &ScopedFile, leaf: &str) -> Outcome<()> {
        self.check()?;
        if file.kind() != EntryKind::File
            || file.links() != 1
            || !self.slot.io(file.is_still(&self.held, leaf))?
        {
            return Err(self.slot.error(format!("unsafe publication file {leaf}")));
        }
        Ok(())
    }

    pub(super) fn file(&self, leaf: &str) -> Outcome<Option<ScopedFile>> {
        self.check()?;
        let mut names = self.names();
        names.push(leaf);
        let file = match self.slot.root.open_read(&names) {
            Ok(file) => file,
            Err(error) if matches!(error.error, ScopeError::NotFound) => {
                self.check()?;
                return Ok(None);
            }
            Err(error) => return Err(self.slot.error(error)),
        };
        if file.real_names() != names {
            return Err(self.slot.error(format!("alias of {leaf}")));
        }
        self.check_file(&file, leaf)?;
        Ok(Some(file))
    }

    pub(super) fn read(&self, file: &mut ScopedFile, leaf: &str) -> Outcome<Vec<u8>> {
        self.check_file(file, leaf)?;
        let size = file.size();
        let data = self.slot.io(file.read_at_most(size.saturating_add(1)))?;
        self.check_file(file, leaf)?;
        if data.len() as u64 != size {
            return Err(self.slot.error(format!("{leaf} changed while reading")));
        }
        Ok(data)
    }

    pub(super) fn flush(&self) -> Outcome<()> {
        self.check()?;
        self.slot.io(self.held.flush())
    }

    pub(super) fn write(&self, leaf: &str, bytes: &[u8], label: &str) -> Outcome<()> {
        let written = format!("{label}.written");
        before(&written)?;
        self.check()?;
        let mut file = self.slot.io(self.held.create_new(leaf))?;
        self.check_file(&file, leaf)?;
        self.slot.io(file.write_all(bytes))?;
        if leaf == self.slot.program {
            self.slot.io(file.make_executable())?;
        }
        event(&written)?;
        let flushed = format!("{label}.flushed");
        before(&flushed)?;
        self.check_file(&file, leaf)?;
        self.slot.io(file.flush())?;
        event(&flushed)
    }
}
