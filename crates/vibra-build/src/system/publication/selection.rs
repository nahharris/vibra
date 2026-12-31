//! A selection binds both raw digests to one validated generation name.
//! Missing and malformed records have distinct cleanup semantics.

use sha2::{Digest, Sha256};
use vibra_fmt::format_document;
use vibra_syntax::{FieldSchema, Schema, Slot as Field, decode, parse_data};

use super::{
    BuildError, Directory, LOCK, MANIFEST, Outcome, RenameMode, ScopedFile, Slot,
    before, event,
};

pub(super) fn digest(data: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(data))
}

fn hex(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

pub(super) fn generation_name(text: &str) -> bool {
    text.strip_prefix('g').is_some_and(|digits| hex(digits, 32))
}

fn hash_field(text: &str) -> Option<&'static str> {
    let valid = text.strip_prefix("sha256:").is_some_and(|s| hex(s, 64));
    (!valid).then_some("expected a digest")
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Record {
    Missing,
    Damaged,
    Valid(Selection),
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Selection {
    pub(super) generation: String,
    pub(super) executable: String,
    pub(super) manifest: String,
}

impl Selection {
    pub(super) fn new(generation: String, executable: &[u8], file: &[u8]) -> Self {
        Self {
            generation,
            executable: digest(executable),
            manifest: digest(file),
        }
    }

    pub(super) fn retired(&self) -> String {
        format!("retired-{}.vibon", self.generation)
    }

    fn layout(&self, slot: &Slot) -> Option<String> {
        let text = format!(
            "{{format = @buildSelection.v1 target = {} triple = \"{}\" \
             generation = \"{}\" executableDigest = \"{}\" manifestDigest = \"{}\"}}",
            slot.target, slot.triple, self.generation, self.executable, self.manifest
        );
        format_document(&parse_data(None, text.as_bytes()))
    }

    pub(super) fn decode(slot: &Slot, data: &[u8]) -> Option<Self> {
        let required = FieldSchema::required;
        let schema = Schema::new(
            "@buildSelection.v1",
            vec![
                required("target", Field::Atom(None)),
                required("triple", Field::Str(None)),
                required("generation", Field::Str(None)),
                required("executableDigest", Field::Str(Some(hash_field))),
                required("manifestDigest", Field::Str(Some(hash_field))),
            ],
        );
        let document = decode(&schema, None, data).into_parts().0?;
        let root = document.root();
        let generation = root.get("generation")?.as_str()?;
        if !generation_name(generation)
            || root.get("target")?.as_atom()? != slot.target
            || root.get("triple")?.as_str()? != slot.triple
        {
            return None;
        }
        let record = Self {
            generation: generation.to_owned(),
            executable: root.get("executableDigest")?.as_str()?.to_owned(),
            manifest: root.get("manifestDigest")?.as_str()?.to_owned(),
        };
        (record.layout(slot)?.as_bytes() == data).then_some(record)
    }
}

impl Directory<'_> {
    pub(super) fn record(&self, name: &str) -> Outcome<Record> {
        let Some(mut file) = self.file(name)? else {
            return Ok(Record::Missing);
        };
        let bytes = self.read(&mut file, name)?;
        Ok(match Selection::decode(self.slot, &bytes) {
            Some(record) => Record::Valid(record),
            None => Record::Damaged,
        })
    }

    pub(super) fn selected(&self, name: &str) -> Outcome<Option<Selection>> {
        if let Record::Valid(selection) = self.record(name)?
            && self.verify(&selection)?.is_some()
        {
            return Ok(Some(selection));
        }
        Ok(None)
    }

    /// Keep both verified handles until the caller has acquired its hold
    /// and rechecked the names under the slot lock.
    pub(super) fn verify(
        &self,
        record: &Selection,
    ) -> Outcome<Option<(ScopedFile, ScopedFile)>> {
        let Some(dir) = self.child(&record.generation, None)? else {
            return Ok(None);
        };
        let program = self.slot.program;
        let Some(mut executable) = dir.file(program)? else {
            return Ok(None);
        };
        let Some(mut file) = dir.file(MANIFEST)? else {
            return Ok(None);
        };
        if dir.entries()?.len() != 2 {
            return Err(self.slot.error("unexpected generation entry"));
        }
        if !self.slot.io(executable.owner_executable())? {
            return Ok(None);
        }
        let bytes = dir.read(&mut executable, program)?;
        let data = dir.read(&mut file, MANIFEST)?;
        if digest(&data) != record.manifest
            || digest(&bytes) != record.executable
            || self
                .slot
                .parsed
                .verify(&data, &bytes, &self.slot.target, &self.slot.triple)
                .is_err()
        {
            return Ok(None);
        }
        dir.check_file(&executable, program)?;
        dir.check_file(&file, MANIFEST)?;
        Ok(Some((executable, file)))
    }

    pub(super) fn require_pair(&self, record: &Selection) -> Outcome<()> {
        if self.verify(record)?.is_none() {
            return Err(BuildError::Mismatch(
                "generation failed verification".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn install(
        &self,
        record: &Selection,
        label: &str,
        name: &str,
        mode: RenameMode,
        lock: &ScopedFile,
    ) -> Outcome<()> {
        let slot = self.slot;
        let bytes = record
            .layout(slot)
            .ok_or_else(|| BuildError::Mismatch("invalid selection".into()))?;
        // Hold any object that may be replaced. If there was none, a
        // concurrent arrival must survive even on the first publication.
        let destination = self.file(name)?;
        let temp = format!("stage-{}.vibon", slot.io(super::super::nonce())?);
        let staged = format!("{label}.staged");
        before(&staged)?;
        self.check_file(lock, LOCK)?;
        let mut file = slot.io(self.held.create_for_publish(&temp))?;
        self.check_file(&file, &temp)?;
        slot.io(file.write_all(bytes.as_bytes()))?;
        event(&staged)?;

        let flushed = format!("{label}.flushed");
        before(&flushed)?;
        slot.io(file.flush())?;
        event(&flushed)?;

        let renamed = format!("{label}.renamed");
        before(&renamed)?;
        // An intact generation at staging time is insufficient. A fault
        // during the selection write must not displace a usable selection.
        self.require_pair(record)?;
        let mut staged = self
            .file(&temp)?
            .ok_or_else(|| slot.error("lost staged selection"))?;
        if self.read(&mut staged, &temp)? != bytes.as_bytes() {
            return Err(BuildError::Mismatch("changed staged selection".into()));
        }
        drop(staged);
        self.check_file(lock, LOCK)?;
        self.check_file(&file, &temp)?;
        let mode = if let Some(old) = destination {
            self.check_file(&old, name)?;
            mode
        } else {
            RenameMode::NoReplace
        };
        slot.io(self.held.preflight(name))?;
        slot.io(file.rename_into(&self.held, name, mode))?;
        event(&renamed)?;
        self.check_file(&file, name)?;

        let synced = format!("{label}.synced");
        before(&synced)?;
        self.flush()?;
        event(&synced)?;

        let reopened = format!("{label}.reopened");
        before(&reopened)?;
        self.check_file(lock, LOCK)?;
        if self.selected(name)?.as_ref() != Some(record) {
            return Err(BuildError::Mismatch("installed selection changed".into()));
        }
        self.check_file(&file, name)?;
        event(&reopened)
    }
}
