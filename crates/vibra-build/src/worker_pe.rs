//! Direct PE32+ emission for the two compiler-owned COFF inputs of a
//! development worker. No archive search, general symbol resolution or CRT.
//! The Windows loader binds the pinned bridge DLL in the private directory.
use object::{
    Architecture, BinaryFormat, File, Object, ObjectSection, ObjectSymbol,
    RelocationKind, RelocationTarget, pe,
    write::pe::{NtHeaders, Writer},
};
use std::collections::{BTreeMap, BTreeSet};

const BASE: u64 = 0x0001_4000_0000;
// Leave ample headroom for relative branches, alignments and base relocations.
const LIMIT: usize = 512 * 1024 * 1024;

#[derive(Clone, Copy)]
struct Part {
    code: bool,
    offset: usize,
    len: usize,
}

#[derive(Default)]
struct Image {
    code: Vec<u8>,
    data: Vec<u8>,
    parts: BTreeMap<(usize, usize), Part>,
    imports: BTreeMap<String, u32>,
}

impl Image {
    fn collect(&mut self, id: usize, file: &File<'_>) -> Option<()> {
        if file.format() != BinaryFormat::Coff
            || file.architecture() != Architecture::X86_64
        {
            return None;
        }
        for section in file.sections() {
            if section.size() == 0 {
                continue;
            }
            let bytes = section.data().ok()?;
            let code = match section.name().ok()? {
                ".text" => true,
                ".rdata" | ".rdata$.refptr" => false,
                _ => return None,
            };
            let align = usize::try_from(section.align()).ok()?;
            if !align.is_power_of_two() || align > 4096 {
                return None;
            }
            let region = if code { &mut self.code } else { &mut self.data };
            let offset = region.len().next_multiple_of(align);
            if offset.checked_add(bytes.len())? > LIMIT {
                return None;
            }
            region.resize(offset, 0);
            region.extend_from_slice(bytes);
            self.parts.insert(
                (id, section.index().0),
                Part {
                    code,
                    offset,
                    len: bytes.len(),
                },
            );
        }
        for sym in file.symbols().filter(ObjectSymbol::is_undefined) {
            let name = sym.name().ok()?;
            if id == 1 && name == "vibra_program" {
                continue;
            }
            if !((id == 0 && name.starts_with("nexus_"))
                || (id == 1 && name == "vibra_dev_launch"))
                || name.len() > 256
            {
                return None;
            }
            self.imports.insert(name.to_owned(), 0);
        }
        (self.imports.len() <= 4096).then_some(())
    }

    fn address<'a>(
        &self,
        id: usize,
        sym: &impl ObjectSymbol<'a>,
        bases: Bases,
    ) -> Option<u32> {
        let part = self.parts.get(&(id, sym.section_index()?.0))?;
        let offset = usize::try_from(sym.address()).ok()?;
        if offset >= part.len {
            return None;
        }
        Some(bases.at(*part) + u32::try_from(offset).ok()?)
    }

    fn relocate(
        &mut self,
        id: usize,
        file: &File<'_>,
        bases: Bases,
        program: u32,
        fixups: &mut BTreeSet<u32>,
    ) -> Option<()> {
        for section in file.sections().filter(|s| s.size() != 0) {
            let part = *self.parts.get(&(id, section.index().0))?;
            for (offset, r) in section.relocations() {
                let RelocationTarget::Symbol(index) = r.target() else {
                    return None;
                };
                let sym = file.symbol_by_index(index).ok()?;
                let target = if sym.is_undefined() {
                    match sym.name().ok()? {
                        "vibra_program" if id == 1 => program,
                        name => *self.imports.get(name)?,
                    }
                } else {
                    self.address(id, &sym, bases)?
                };
                let offset = usize::try_from(offset).ok()?;
                let region = if part.code {
                    &mut self.code
                } else {
                    &mut self.data
                };
                let patch = region
                    .get_mut(part.offset..part.offset + part.len)?
                    .get_mut(offset..)?;
                let site = bases.at(part) + u32::try_from(offset).ok()?;
                match (r.kind(), r.size()) {
                    (RelocationKind::Relative, 32) => {
                        // object includes the COFF instruction-end bias in addend.
                        let field = patch.first_chunk_mut::<4>()?;
                        let delta = i64::from(target) - i64::from(site)
                            + r.addend()
                            + i64::from(i32::from_le_bytes(*field));
                        *field = i32::try_from(delta).ok()?.to_le_bytes();
                    }
                    (RelocationKind::Absolute, 64) => {
                        let field = patch.first_chunk_mut::<8>()?;
                        let ptr = (BASE + u64::from(target))
                            .checked_add_signed(r.addend())?
                            .checked_add_signed(i64::from_le_bytes(*field))?;
                        *field = ptr.to_le_bytes();
                        if !fixups.insert(site) {
                            return None;
                        }
                    }
                    _ => return None,
                }
            }
        }
        Some(())
    }
}

#[derive(Clone, Copy)]
struct Bases {
    code: u32,
    data: u32,
}
impl Bases {
    fn at(self, part: Part) -> u32 {
        (if part.code { self.code } else { self.data }) + part.offset as u32
    }
}

// One descriptor, a zero terminator, the import address table (also the
// lookup table before loading), the DLL name and even-aligned hint/name rows.
fn import_table(rva: u32, names: &BTreeMap<String, u32>) -> Vec<u8> {
    let dll = crate::pair::WORKER_DLL.as_bytes();
    let start = 40 + 8 * (names.len() + 1);
    let mut head = Vec::new();
    for word in [0, 0, 0, rva + start as u32, rva + 40] {
        head.extend(word.to_le_bytes());
    }
    head.resize(40, 0);
    let mut strings = dll.to_vec();
    strings.push(0);
    for name in names.keys() {
        if !strings.len().is_multiple_of(2) {
            strings.push(0);
        }
        head.extend(u64::from(rva + (start + strings.len()) as u32).to_le_bytes());
        strings.extend([0, 0]);
        strings.extend(name.as_bytes());
        strings.push(0);
    }
    head.extend([0; 8]);
    head.extend(strings);
    head
}

pub(crate) fn emit(program: &[u8], entry: &[u8], dll: &[u8]) -> Option<Vec<u8>> {
    let program = File::parse(program).ok()?;
    let entry = File::parse(entry).ok()?;
    let runtime = File::parse(dll).ok()?;
    if runtime.format() != BinaryFormat::Pe
        || runtime.architecture() != Architecture::X86_64
    {
        return None;
    }
    let mut image = Image::default();
    image.collect(0, &program)?;
    image.collect(1, &entry)?;
    if !image.imports.contains_key("vibra_dev_launch") {
        return None;
    }
    let mut exports = BTreeSet::new();
    for item in runtime.exports().ok()? {
        if let Some(name) = item.ok()?.name().name() {
            exports.insert(name.to_vec());
        }
    }
    if !image
        .imports
        .keys()
        .all(|name| exports.contains(name.as_bytes()))
    {
        return None;
    }
    let mut out = Vec::new();
    let mut writer = Writer::new(true, 4096, 512, &mut out);
    writer.reserve_dos_header_and_stub();
    writer.reserve_nt_headers(16);
    writer.reserve_section_headers(4);
    let text = writer
        .reserve_text_section((image.code.len() + 6 * image.imports.len()) as u32);
    let data = writer.reserve_rdata_section(image.data.len() as u32);
    let imports =
        writer.reserve_idata_section(import_table(0, &image.imports).len() as u32);
    let iat = imports.virtual_address + 40;
    writer.set_data_directory(
        pe::IMAGE_DIRECTORY_ENTRY_IAT,
        iat,
        8 * (image.imports.len() as u32 + 1),
    );
    let bases = Bases {
        code: text.virtual_address,
        data: data.virtual_address,
    };
    // Each external address points to an AMD64 jmp [rip + disp32].
    for (i, addr) in image.imports.values_mut().enumerate() {
        *addr = bases.code + image.code.len() as u32;
        let delta = i64::from(iat) + 8 * i as i64 - i64::from(*addr) - 6;
        image.code.extend([0xff, 0x25]);
        image.code.extend(i32::try_from(delta).ok()?.to_le_bytes());
    }
    let descriptor =
        image.address(0, &program.symbol_by_name("vibra_program")?, bases)?;
    let main = image.address(1, &entry.symbol_by_name("main")?, bases)?;
    if main >= bases.data || descriptor < bases.data {
        return None;
    }
    let mut fixups = BTreeSet::new();
    image.relocate(0, &program, bases, descriptor, &mut fixups)?;
    image.relocate(1, &entry, bases, descriptor, &mut fixups)?;
    if fixups.is_empty() {
        return None;
    }
    for site in fixups {
        writer.add_reloc(site, pe::IMAGE_REL_BASED_DIR64);
    }
    writer.reserve_reloc_section();
    writer.write_dos_header_and_stub().ok()?;
    writer.write_nt_headers(NtHeaders {
        machine: pe::IMAGE_FILE_MACHINE_AMD64,
        time_date_stamp: 0,
        characteristics: pe::IMAGE_FILE_EXECUTABLE_IMAGE
            | pe::IMAGE_FILE_LARGE_ADDRESS_AWARE,
        major_linker_version: 0,
        minor_linker_version: 0,
        address_of_entry_point: main,
        image_base: BASE,
        major_operating_system_version: 6,
        minor_operating_system_version: 0,
        major_image_version: 0,
        minor_image_version: 0,
        major_subsystem_version: 6,
        minor_subsystem_version: 0,
        subsystem: pe::IMAGE_SUBSYSTEM_WINDOWS_CUI,
        dll_characteristics: pe::IMAGE_DLLCHARACTERISTICS_NX_COMPAT
            | pe::IMAGE_DLLCHARACTERISTICS_DYNAMIC_BASE
            | pe::IMAGE_DLLCHARACTERISTICS_HIGH_ENTROPY_VA,
        size_of_stack_reserve: 1 << 20,
        size_of_stack_commit: 4096,
        size_of_heap_reserve: 1 << 20,
        size_of_heap_commit: 4096,
    });
    writer.write_section_headers();
    writer.write_section(text.file_offset, &image.code);
    writer.write_section(data.file_offset, &image.data);
    writer.write_section(
        imports.file_offset,
        &import_table(imports.virtual_address, &image.imports),
    );
    writer.write_reloc_section();
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_slots_are_aligned_and_terminated() {
        let names = BTreeMap::from([
            ("nexus_a".to_owned(), 0),
            ("vibra_dev_launch".to_owned(), 0),
        ]);
        let bytes = import_table(0x3000, &names);
        let (descriptors, rest) = bytes.split_at(40);
        assert!(descriptors.iter().skip(20).all(|v| *v == 0));
        assert_eq!(
            descriptors.get(16..20),
            Some(0x3028_u32.to_le_bytes().as_slice())
        );
        let mut slots = rest.chunks_exact(8);
        for name in names.keys() {
            let Some(slot) = slots.next().and_then(|s| s.first_chunk::<8>()) else {
                unreachable!()
            };
            let offset = u64::from_le_bytes(*slot) as usize - 0x3000;
            assert!(offset.is_multiple_of(2));
            let mut expected = vec![0, 0];
            expected.extend_from_slice(name.as_bytes());
            expected.push(0);
            assert_eq!(
                bytes.get(offset..offset + expected.len()),
                Some(expected.as_slice())
            );
        }
        assert_eq!(slots.next(), Some([0; 8].as_slice()));
    }
}
