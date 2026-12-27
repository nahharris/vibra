//! A retirement record reserves a name before previous is displaced.
//! It is never consulted during selection. Cleanup advances only through
//! the prefix of removals that an earlier attempt could have completed.

use super::selection::digest;
use super::{
    CURRENT, Directory, LOCK, LockMode, MANIFEST, Outcome, PREVIOUS, Record, RenameMode,
    ScopeError, ScopedFile, Selection, before, event, generation_name, manifest,
};

impl Directory<'_> {
    pub(super) fn retire(&self, record: &Selection, lock: &ScopedFile) -> Outcome<()> {
        let name = record.retired();
        match self.record(&name)? {
            Record::Missing => {
                self.install(record, "retired", &name, RenameMode::NoReplace, lock)
            }
            Record::Valid(stored) if stored == *record => Ok(()),
            _ => Err(self.slot.error("conflicting retirement record")),
        }
    }

    pub(super) fn cleanup(&self, lock: &ScopedFile, only: Option<&str>) -> Outcome<()> {
        self.check_file(lock, LOCK)?;
        for name in self.entries()? {
            let Some(generation) = name
                .strip_prefix("retired-")
                .and_then(|rest| rest.strip_suffix(".vibon"))
                .filter(|value| generation_name(value))
            else {
                continue;
            };
            if only.is_some_and(|wanted| wanted != generation) {
                continue;
            }
            let Some(mut file) = self.file(&name)? else {
                return Err(self.slot.error("lost retirement record"));
            };
            let bytes = self.read(&mut file, &name)?;
            let record = Selection::decode(self.slot, &bytes)
                .filter(|record| record.generation == generation)
                .ok_or_else(|| self.slot.error("unsafe retirement record"))?;
            let current = self.record(CURRENT)?;
            let previous = self.record(PREVIOUS)?;
            if matches!(current, Record::Damaged) || matches!(previous, Record::Damaged)
            {
                continue;
            }
            let names = |record: &Record| {
                matches!(record, Record::Valid(s) if s.generation == generation)
            };
            if names(&current) {
                continue;
            }
            let mut authorize = || {
                self.check_file(lock, LOCK)?;
                if self.read(&mut file, &name)? != bytes
                    || self.record(CURRENT)? != current
                    || self.record(PREVIOUS)? != previous
                {
                    return Err(self.slot.error("retirement authority changed"));
                }
                Ok(())
            };
            if names(&previous) {
                if !matches!(&previous, Record::Valid(s) if *s == record) {
                    return Err(self.slot.error("conflicting retirement record"));
                }
                // Matching records prove the previous rename never happened.
                // Propagate I/O and confinement errors, but a damaged pair
                // cannot turn this abandoned intent into a pending removal.
                drop(self.verify(&record)?);
            } else if !self.remove_pair(&record, &mut authorize)? {
                continue;
            }
            before("retired.removed")?;
            authorize()?;
            self.slot.io(file.remove_held(&self.held, &name))?;
            event("retired.removed")?;
            before("retired.parent-synced")?;
            self.flush()?;
            event("retired.parent-synced")?;
        }
        Ok(())
    }

    /// False means a reader still holds the pair. Never wait for a
    /// generation lock while holding the writer lock.
    fn remove_pair(
        &self,
        record: &Selection,
        authorize: &mut impl FnMut() -> Outcome<()>,
    ) -> Outcome<bool> {
        let slot = self.slot;
        let name = &record.generation;
        let Some(dir) = self.child(name, None)? else {
            return Ok(true);
        };
        let program = slot.program;
        if let Some(mut file) = dir.file(MANIFEST)? {
            match file.lock(LockMode::Exclusive) {
                Ok(()) => {}
                Err(ScopeError::Busy) => return Ok(false),
                Err(error) => return Err(slot.error(error)),
            }
            let bytes = dir.read(&mut file, MANIFEST)?;
            let description = manifest::read(&bytes)
                .map_err(|_| slot.error("invalid retired manifest"))?;
            let artifact = description.text("artifactIdentity");
            if digest(&bytes) != record.manifest
                || description.text("target") != Some(slot.target.as_str())
                || description.text("triple") != Some(slot.triple.as_str())
                || artifact != Some(record.executable.as_str())
            {
                return Err(slot.error("retired manifest changed"));
            }
            if let Some(mut executable) = dir.file(program)? {
                before("executable.removed")?;
                authorize()?;
                if dir.entries()?.len() != 2
                    || dir.read(&mut file, MANIFEST)? != bytes
                    || !slot.io(executable.owner_executable())?
                    || digest(&dir.read(&mut executable, program)?) != record.executable
                {
                    return Err(slot.error("unsafe retired executable or extra entry"));
                }
                slot.io(executable.remove_held(&dir.held, program))?;
                event("executable.removed")?;
                before("executable.synced")?;
                dir.flush()?;
                event("executable.synced")?;
            }
            before("manifest.removed")?;
            authorize()?;
            if dir.entries()?.len() != 1 || dir.read(&mut file, MANIFEST)? != bytes {
                return Err(slot.error("unsafe retirement prefix"));
            }
            slot.io(file.remove_held(&dir.held, MANIFEST))?;
            event("manifest.removed")?;
            before("manifest.synced")?;
            dir.flush()?;
            event("manifest.synced")?;
        }
        before("generation.removed")?;
        authorize()?;
        if !dir.entries()?.is_empty() {
            return Err(slot.error("unexpected entry in retired generation"));
        }
        slot.io(self.held.remove_empty(name, dir.held))?;
        event("generation.removed")?;
        before("generation.parent-synced")?;
        self.flush()?;
        event("generation.parent-synced")?;
        Ok(true)
    }
}
