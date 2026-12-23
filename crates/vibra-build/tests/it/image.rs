//! The descriptor of an emitted Windows object, read back from its bytes: the
//! COFF sections, symbols, and 64-bit absolute relocations it needs, and the
//! tables of the bridge's `VibraProgram`.

use std::collections::HashMap;
use std::mem::{offset_of, size_of};

use vibra_nexus_bridge::{
    ABI_VERSION, NexusContext, OwnedProgram, PROGRAM_SYMBOL, STATUS_WAIT,
    VibraConstant, VibraFunction, VibraImplementation, VibraParam, VibraProgram,
    VibraTable, VibraType,
};

/// `IMAGE_REL_AMD64_ADDR64`: the 64-bit address of the symbol plus the value
/// that stands in the field.
const ADDR64: u16 = 1;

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

    fn u16(&self, at: usize) -> u16 {
        u16::from_le_bytes(self.field(at))
    }

    fn u32(&self, at: usize) -> u32 {
        u32::from_le_bytes(self.field(at))
    }

    fn u64(&self, at: usize) -> u64 {
        u64::from_le_bytes(self.field(at))
    }

    fn size(&self, at: usize) -> usize {
        usize::try_from(self.u32(at)).expect("an offset")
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

/// Reads the object, and finds the address of the descriptor in it.
fn read(bytes: &[u8]) -> (Image<'_>, usize) {
    let mut image = Image {
        bytes,
        pointers: HashMap::new(),
    };
    assert_eq!(image.u16(0), 0x8664, "an object for x86-64");
    let headers = 20 + usize::from(image.u16(16));
    let sections = (0..usize::from(image.u16(2)))
        .map(|index| headers + 40 * index)
        .collect::<Vec<_>>();
    let symbols = image.size(8);
    let strings = symbols + 18 * image.size(12);

    // The address a symbol names, for one defined in a section.
    let place = |image: &Image<'_>, index: usize| {
        let symbol = symbols + 18 * index;
        let section = usize::from(image.u16(symbol + 12)).checked_sub(1)?;
        Some(image.size(*sections.get(section)? + 20) + image.size(symbol + 8))
    };

    let mut pointers = HashMap::new();
    for &section in &sections {
        let (base, relocations) = (image.size(section + 20), image.size(section + 24));
        let count = image.u16(section + 32);
        assert!(count < u16::MAX, "the count is in the header");
        for index in 0..usize::from(count) {
            let relocation = relocations + 10 * index;
            if image.u16(relocation + 8) != ADDR64 {
                continue;
            }
            let at = base + image.size(relocation);
            // A function of the runtime has no address before the link.
            if let Some(target) = place(&image, image.size(relocation + 4)) {
                let addend = usize::try_from(image.u64(at)).expect("an addend");
                pointers.insert(at, target + addend);
            }
        }
    }
    image.pointers = pointers;

    let mut index = 0;
    while symbols + 18 * index < strings {
        let symbol = symbols + 18 * index;
        let name = if image.u32(symbol) == 0 {
            let at = strings + image.size(symbol + 4);
            bytes[at..].split(|byte| *byte == 0).next()
        } else {
            bytes[symbol..symbol + 8].split(|byte| *byte == 0).next()
        };
        if name == Some(PROGRAM_SYMBOL.as_bytes()) {
            let at = place(&image, index).expect("the descriptor is defined");
            return (image, at);
        }
        index += 1 + usize::from(bytes[symbol + 17]);
    }
    panic!("the object defines no descriptor")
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
