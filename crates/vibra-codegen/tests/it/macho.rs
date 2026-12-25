//! What Apple's linker reads of the Mach-O object besides its symbols and the
//! kinds of its relocations. No linker reads it here, so each fact is asserted
//! as it is written, and a change of the object writer is seen before a Mac.

use std::collections::BTreeSet;

use object::read::macho::{MachHeader, MachOFile64, Nlist, Section};
use object::{LittleEndian as LE, Object, ObjectSection, macho};
use vibra_codegen::{Target, emit_with_listing};
use vibra_exec::verified;

use crate::{emitted, image, inputs, programs};

/// Calls `check` with the name and the object of each program of the suite.
fn each(check: impl Fn(&str, &MachOFile64<'_, LE>)) {
    for (name, program) in programs::all() {
        let object = emitted(&program, &Target::MACOS_ARM64);
        check(
            name,
            &MachOFile64::parse(object.as_bytes()).expect("Mach-O"),
        );
    }
}

/// The platform is stated as `LC_BUILD_VERSION`, and with no version of the
/// system or of its SDK. Every symbol begins a part the linker may move.
#[test]
fn the_header_names_the_platform_and_no_version() {
    each(|name, file| {
        let header = file.macho_header();
        assert_eq!(header.cputype(LE), macho::CPU_TYPE_ARM64, "{name}");
        assert_eq!(header.cpusubtype(LE).0, 0, "{name}: every arm64");
        assert_eq!(header.filetype(LE), macho::MH_OBJECT, "{name}");
        assert_eq!(
            header.flags(LE),
            macho::MH_SUBSECTIONS_VIA_SYMBOLS,
            "{name}"
        );

        let mut commands = file.macho_load_commands().expect("commands");
        let mut found = Vec::new();
        while let Some(command) = commands.next().expect("a command") {
            found.push(command.cmd());
        }
        assert_eq!(
            found,
            [
                macho::LC_SEGMENT_64,
                macho::LC_BUILD_VERSION,
                macho::LC_SYMTAB,
                macho::LC_DYSYMTAB,
            ],
            "{name}"
        );
        let (version, tools) = file
            .build_version()
            .expect("a command")
            .expect("a build version");
        assert_eq!(version.platform.get(LE), macho::PLATFORM_MACOS, "{name}");
        assert_eq!(version.minos.get(LE).0, 0, "{name}: the system");
        assert_eq!(version.sdk.get(LE).0, 0, "{name}: the SDK");
        assert!(tools.is_empty(), "{name}");
    });
}

/// Code is instructions alone, at four bytes. What holds pointers is outside
/// `__TEXT`, which is mapped without write access, and has their alignment.
#[test]
fn each_section_has_its_type_and_alignment() {
    each(|name, file| {
        for section in file.sections() {
            let raw = section.macho_section();
            let segment = section.segment_name().expect("a segment");
            let context = format!("{name}: {segment:?},{:?}", section.name());
            let instructions: macho::SectionFlags = macho::S_REGULAR
                | macho::S_ATTR_PURE_INSTRUCTIONS
                | macho::S_ATTR_SOME_INSTRUCTIONS;
            let (flags, align) = match (segment, section.name()) {
                (Some("__TEXT"), Ok("__text")) => (instructions, 4),
                (Some("__TEXT"), Ok("__const")) => (macho::S_REGULAR.into(), 4),
                (Some("__DATA"), Ok("__const")) => (macho::S_REGULAR.into(), 8),
                _ => panic!("{context}: unexpected"),
            };
            assert_eq!(raw.flags(LE), flags, "{context}");
            assert_eq!(section.align(), align, "{context}");
            assert_eq!(section.address() % align, 0, "{context}");
        }
    });
}

/// Every symbol is one of the C name with `_` before it, and has neither the
/// prefix `L` nor `l`, which the linker drops. The exported descriptor is not
/// private, and nothing is weak.
#[test]
fn each_symbol_has_its_type() {
    each(|name, file| {
        for symbol in file.macho_symbol_table().iter() {
            let text = symbol
                .name(LE, file.macho_symbol_table().strings())
                .expect("a name");
            let text = std::str::from_utf8(text).expect("UTF-8");
            let expected: macho::SymbolFlags = match text {
                "_vibra_program" => macho::N_SECT | macho::N_EXT,
                _ if text.starts_with("_nexus_") => macho::N_UNDF | macho::N_EXT,
                _ => {
                    assert!(text.starts_with("_vibra_"), "{name}: `{text}`");
                    macho::N_SECT.into()
                }
            };
            assert_eq!(symbol.n_type(), expected, "{name}: `{text}`");
            assert_eq!(symbol.n_desc(LE).0, 0, "{name}: `{text}`");
        }
    });
}

/// Code reaches a symbol by the two instructions the linker knows how to
/// change: `adrp x, page` and `ldr x, [x, offset]`, to one symbol, with no
/// addend. The table is in descending order, because Apple's linker is known to
/// fail on another. A pointer of data is aligned and has no addend either.
#[test]
fn each_relocation_is_at_the_instruction_or_the_pointer_it_is_for() {
    let pairs = std::cell::Cell::new(0);
    each(|name, file| {
        for section in file.sections() {
            let data = section.data().expect("data");
            let relocations = section
                .macho_relocations()
                .expect("relocations")
                .iter()
                .map(|relocation| relocation.info(LE))
                .collect::<Vec<_>>();
            let at = |address: u32, len: usize| {
                let start = usize::try_from(address).expect("small");
                data.get(start..start + len).expect("inside the section")
            };
            assert!(
                relocations
                    .windows(2)
                    .all(|pair| pair[0].r_address > pair[1].r_address),
                "{name}: descending"
            );
            assert!(relocations.iter().all(|it| it.r_extern), "{name}");
            if section.kind() != object::SectionKind::Text {
                for pointer in relocations {
                    let place = section.address() + u64::from(pointer.r_address);
                    assert_eq!(place % 8, 0, "{name}");
                    assert_eq!(at(pointer.r_address, 8), [0; 8], "{name}");
                }
                continue;
            }
            let word = |address: u32| {
                u32::from_le_bytes(at(address, 4).try_into().expect("four bytes"))
            };
            let (chunks, rest) = relocations.as_chunks::<2>();
            assert!(rest.is_empty(), "{name}");
            for [offset, page] in chunks {
                assert_eq!(page.r_type, macho::ARM64_RELOC_GOT_LOAD_PAGE21);
                assert_eq!(offset.r_type, macho::ARM64_RELOC_GOT_LOAD_PAGEOFF12);
                assert_eq!(page.r_symbolnum, offset.r_symbolnum, "{name}");
                assert_eq!(page.r_address + 4, offset.r_address, "{name}");
                let (adrp, ldr) = (word(page.r_address), word(offset.r_address));
                let register = adrp & 0x1f;
                // `adrp` and a 64-bit `ldr`, each with a zero immediate, the
                // second from the register the first writes.
                assert_eq!(adrp & !0x1f, 0x9000_0000, "{name}: {adrp:08x}");
                assert_eq!(ldr & !0x1f, 0xf940_0000 | register << 5, "{name}");
                pairs.set(pairs.get() + 1);
            }
        }
    });
    assert!(pairs.get() > 0);
}

/// Every function has Apple's convention and takes and returns integers of 32
/// or 64 bits alone, as each routine it calls does.
#[test]
fn every_signature_is_of_apples_convention_and_has_wide_integers() {
    let mut conventions = BTreeSet::new();
    for (name, program) in programs::all() {
        let proof = verified(&program).expect("verified");
        let (_, listing) =
            emit_with_listing(proof, &Target::MACOS_ARM64, &inputs(&program))
                .expect("listing");
        for text in &listing.functions {
            for line in text.lines() {
                let line = line.trim().trim_end_matches(" {");
                let signature = match line.split_once(" = (") {
                    Some((left, rest)) if left.starts_with("sig") => rest,
                    _ => match line.strip_prefix("function ") {
                        Some(rest) => rest.split_once('(').expect("parameters").1,
                        None => continue,
                    },
                };
                let (parameters, rest) =
                    signature.split_once(") -> ").expect("a result");
                let (result, convention) = rest.split_once(' ').expect("a convention");
                for ty in parameters.split(", ").chain([result]) {
                    assert!(matches!(ty, "i32" | "i64"), "{name}: {line}");
                }
                conventions.insert(convention.to_owned());
            }
        }
    }
    assert_eq!(conventions, BTreeSet::from(["apple_aarch64".to_owned()]));
}

/// The reading of a name fails for a symbol of Mach-O without its `_`.
#[test]
#[should_panic(expected = "has no leading `_`")]
fn a_symbol_without_its_underscore_is_a_failure() {
    let program = programs::demo(1, false);
    let mut bytes = emitted(&program, &Target::MACOS_ARM64).into_bytes();
    let at = bytes
        .windows(12)
        .position(|window| window == b"_nexus_trap\0")
        .expect("the symbol");
    bytes[at] = b'x';
    image::undefined(&image::parse(&bytes));
}
