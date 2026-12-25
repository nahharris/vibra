//! The descriptor of an emitted object, read back from its bytes: the sections,
//! symbols, and 64-bit absolute relocations it needs, and the tables of the
//! bridge's `VibraProgram`. An address is an offset in the file, so that a test
//! can write to one.

use std::collections::HashMap;
use std::mem::{offset_of, size_of};

use object::{
    BinaryFormat, File, Object, ObjectSection, ObjectSymbol, RelocationKind,
    RelocationTarget, Symbol,
};
use vibra_nexus_bridge::{
    ABI_VERSION, NexusContext, OwnedProgram, PROGRAM_SYMBOL, STATUS_WAIT,
    VibraConstant, VibraFunction, VibraImplementation, VibraParam, VibraProgram,
    VibraTable, VibraType,
};

/// The bytes of an object. Every address below is an offset in them, and
/// `pointers` gives the address each relocated field holds.
struct Image<'a> {
    bytes: &'a [u8],
    pointers: HashMap<usize, usize>,
}

impl Image<'_> {
    fn field<const N: usize>(&self, at: usize) -> [u8; N] {
        self.bytes[at..at + N].try_into().expect("a field")
    }

    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.field(at))
    }

    fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.field(at))
    }

    /// The addresses of the rows of the table at `at`, each of `size` bytes.
    fn rows(&self, at: usize, size: usize) -> Vec<usize> {
        let len = self.u64(at + offset_of!(VibraTable<u8>, len));
        let base = self.pointers.get(&at);
        assert_eq!(base.is_some(), len > 0, "a table with rows has an address");
        (0..usize::try_from(len).expect("a count"))
            .map(|index| base.expect("an address") + index * size)
            .collect()
    }

    fn data(&self, at: usize) -> Vec<u8> {
        let rows = self.rows(at, 1);
        rows.first()
            .map_or_else(Vec::new, |&at| self.bytes[at..at + rows.len()].to_vec())
    }
}

/// The address in the file of the place `symbol` names, for one defined in a
/// section. A function of the runtime has no address before the link.
fn place(file: &File<'_>, symbol: &Symbol<'_, '_>) -> Option<u64> {
    let section = file.section_by_index(symbol.section_index()?).ok()?;
    let (start, _) = section.file_range()?;
    Some(start + (symbol.address() - section.address()))
}

/// Reads the object, and finds the address of the descriptor in it. Nothing
/// here asks for the format: what differs between two is the reader's to know,
/// but for the `_` a Mach-O object writes before each name.
fn read(bytes: &[u8]) -> (Image<'_>, usize) {
    let file = File::parse(bytes).expect("an object file");
    let mut image = Image {
        bytes,
        pointers: HashMap::new(),
    };
    let address = |at: u64| usize::try_from(at).expect("an address");
    for section in file.sections() {
        let Some((start, _)) = section.file_range() else {
            continue;
        };
        for (offset, relocation) in section.relocations() {
            if relocation.size() != 64 || relocation.kind() != RelocationKind::Absolute
            {
                continue;
            }
            let target = match relocation.target() {
                RelocationTarget::Symbol(index) => {
                    place(&file, &file.symbol_by_index(index).expect("a symbol"))
                }
                RelocationTarget::Section(index) => file
                    .section_by_index(index)
                    .expect("a section")
                    .file_range()
                    .map(|(start, _)| start),
                _ => None,
            };
            let at = address(start + offset);
            // COFF and Mach-O keep the addend in the field, and ELF beside it.
            let in_field = if relocation.has_implicit_addend() {
                i64::try_from(image.u64(at)).expect("an addend")
            } else {
                0
            };
            if let Some(target) = target {
                let addend = relocation.addend() + in_field;
                let target = target.checked_add_signed(addend).expect("an address");
                image.pointers.insert(at, address(target));
            }
        }
    }
    let descriptor = file
        .symbols()
        .find(|symbol| {
            let name = symbol.name().expect("a name");
            let written = match file.format() {
                BinaryFormat::MachO => name.strip_prefix('_'),
                _ => Some(name),
            };
            written == Some(PROGRAM_SYMBOL) && symbol.is_definition()
        })
        .expect("the object defines a descriptor");
    let at = place(&file, &descriptor).expect("the descriptor is defined");
    (image, address(at))
}

/// The object in `bytes`, whose descriptor states the version of the runtime ABI
/// after the one this runtime has, and is the same in every other byte.
pub(crate) fn with_the_next_abi(mut bytes: Vec<u8>) -> Vec<u8> {
    let (image, base) = read(&bytes);
    let at = base + offset_of!(VibraProgram, abi);
    assert_eq!(image.u32(at), ABI_VERSION, "the version of the runtime");
    bytes[at..at + 4].copy_from_slice(&(ABI_VERSION + 1).to_le_bytes());
    bytes
}

/// Stands for a step the object has.
extern "C" fn present(_ctx: *mut NexusContext, _resume: u32) -> u32 {
    STATUS_WAIT
}

/// The descriptor of the object in `bytes`: every field the runtime reads, as
/// the object states it.
pub(crate) fn descriptor(bytes: &[u8]) -> OwnedProgram {
    let (image, base) = read(bytes);
    let word = |offset: usize| image.u32(base + offset);
    let wide = |offset: usize| image.u64(base + offset);
    let data = |offset: usize| image.data(base + offset);
    let rows = |offset: usize, size: usize| image.rows(base + offset, size);
    OwnedProgram {
        head: VibraProgram {
            abi: word(offset_of!(VibraProgram, abi)),
            registry_major: word(offset_of!(VibraProgram, registry_major)),
            registry_minor: word(offset_of!(VibraProgram, registry_minor)),
            entry: word(offset_of!(VibraProgram, entry)),
            function_count: wide(offset_of!(VibraProgram, function_count)),
            block_count: wide(offset_of!(VibraProgram, block_count)),
            functions: VibraTable::EMPTY,
            globals: VibraTable::EMPTY,
            constants: VibraTable::EMPTY,
            symbols: VibraTable::EMPTY,
            triple: VibraTable::EMPTY,
            baseline: VibraTable::EMPTY,
            origins_digest: VibraTable::EMPTY,
            origins: VibraTable::EMPTY,
            launch_record: VibraTable::EMPTY,
            params: VibraTable::EMPTY,
            types: VibraTable::EMPTY,
            type_components: VibraTable::EMPTY,
            implementations: VibraTable::EMPTY,
            implementation_words: VibraTable::EMPTY,
        },
        functions: rows(
            offset_of!(VibraProgram, functions),
            size_of::<VibraFunction>(),
        )
        .into_iter()
        .map(|row| VibraFunction {
            step: image
                .pointers
                .get(&(row + offset_of!(VibraFunction, step)))
                .and(Some(present)),
            slots: image.u32(row + offset_of!(VibraFunction, slots)),
            params: image.u32(row + offset_of!(VibraFunction, params)),
            env: image.u32(row + offset_of!(VibraFunction, env)),
            blocks: image.u32(row + offset_of!(VibraFunction, blocks)),
        })
        .collect(),
        globals: rows(offset_of!(VibraProgram, globals), size_of::<u32>())
            .into_iter()
            .map(|row| image.u32(row))
            .collect(),
        constants: rows(
            offset_of!(VibraProgram, constants),
            size_of::<VibraConstant>(),
        )
        .into_iter()
        .map(|row| {
            let constant = VibraConstant {
                kind: image.u32(row + offset_of!(VibraConstant, kind)),
                reserved: image.u32(row + offset_of!(VibraConstant, reserved)),
                data: VibraTable::EMPTY,
            };
            (constant, image.data(row + offset_of!(VibraConstant, data)))
        })
        .collect(),
        symbols: rows(
            offset_of!(VibraProgram, symbols),
            size_of::<VibraTable<u8>>(),
        )
        .into_iter()
        .map(|row| image.data(row))
        .collect(),
        triple: data(offset_of!(VibraProgram, triple)),
        baseline: data(offset_of!(VibraProgram, baseline)),
        origins_digest: data(offset_of!(VibraProgram, origins_digest)),
        origins: data(offset_of!(VibraProgram, origins)),
        launch_record: data(offset_of!(VibraProgram, launch_record)),
        params: rows(offset_of!(VibraProgram, params), size_of::<VibraParam>())
            .into_iter()
            .map(|row| {
                let param = VibraParam {
                    leaf: VibraTable::EMPTY,
                    optional: image.u32(row + offset_of!(VibraParam, optional)),
                    some: image.u32(row + offset_of!(VibraParam, some)),
                    none: image.u32(row + offset_of!(VibraParam, none)),
                    reserved: image.u32(row + offset_of!(VibraParam, reserved)),
                };
                (param, image.data(row + offset_of!(VibraParam, leaf)))
            })
            .collect(),
        types: rows(offset_of!(VibraProgram, types), size_of::<VibraType>())
            .into_iter()
            .map(|row| VibraType {
                form: image.u32(row + offset_of!(VibraType, form)),
                head: image.u32(row + offset_of!(VibraType, head)),
                first: image.u32(row + offset_of!(VibraType, first)),
                count: image.u32(row + offset_of!(VibraType, count)),
            })
            .collect(),
        type_components: rows(
            offset_of!(VibraProgram, type_components),
            size_of::<u32>(),
        )
        .into_iter()
        .map(|row| image.u32(row))
        .collect(),
        implementations: rows(
            offset_of!(VibraProgram, implementations),
            size_of::<VibraImplementation>(),
        )
        .into_iter()
        .map(|row| {
            let field = |at: usize| image.u32(row + at);
            VibraImplementation {
                interface: field(offset_of!(VibraImplementation, interface)),
                binders: field(offset_of!(VibraImplementation, binders)),
                receiver: field(offset_of!(VibraImplementation, receiver)),
                first: field(offset_of!(VibraImplementation, first)),
                arguments: field(offset_of!(VibraImplementation, arguments)),
                choices: field(offset_of!(VibraImplementation, choices)),
                members: field(offset_of!(VibraImplementation, members)),
                reserved: field(offset_of!(VibraImplementation, reserved)),
            }
        })
        .collect(),
        implementation_words: rows(
            offset_of!(VibraProgram, implementation_words),
            size_of::<u32>(),
        )
        .into_iter()
        .map(|row| image.u32(row))
        .collect(),
    }
}

/// The descriptor of each format is found, and the edit of its version changes
/// that word and no other byte. It reads and writes objects alone, so it holds
/// for every target on every host.
#[test]
fn the_version_of_an_object_is_edited_in_every_format() {
    let prepared = crate::targets::slice_case("V2-RUNTIME-slice-reads-twice");
    for triple in vibra_codegen::SUPPORTED_TRIPLES {
        let object = vibra_build::build_object(&prepared, triple).unwrap();
        let before = object.into_bytes();
        let after = with_the_next_abi(before.clone());
        assert_eq!(before.len(), after.len(), "{triple}");
        let (one, other) = (descriptor(&before), descriptor(&after));
        assert_eq!(one.head.abi, ABI_VERSION, "{triple}");
        assert_eq!(other.head.abi, ABI_VERSION + 1, "{triple}");
        assert_eq!(one.triple, triple.as_bytes());
        assert!(one.functions.iter().all(|row| row.step.is_some()));
        assert!(!one.functions.is_empty() && !one.launch_record.is_empty());
        let changed = (0..before.len()).filter(|&at| before[at] != after[at]);
        assert_eq!(changed.count(), 1, "{triple}");
    }
}
