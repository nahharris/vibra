//! The symbols and relocations of the emitted object, and the descriptor
//! decoded back from its data sections.

use std::collections::BTreeSet;
use std::mem::{align_of, offset_of, size_of};

use object::{
    BinaryFormat, Object, ObjectSection, ObjectSymbol, RelocationFlags,
    RelocationTarget, elf, macho, pe,
};
use vibra_codegen::Target;
use vibra_exec::{Constant, MAX_SLOTS, Program, Terminator, verified};
use vibra_nexus_bridge::{
    ABI_VERSION, CONSTANT_ATOM, CONSTANT_BYTES, CONSTANT_STR, MAX_FRAME_SLOTS,
    PROGRAM_SYMBOL, ROUTINES, VibraConstant, VibraFunction, VibraParam, VibraProgram,
    VibraTable, VibraType, launch_data,
};

use crate::admitted::read_descriptor;
use crate::image::{self, Image, Place};
use crate::programs::{self, block, function, program, ret, scalar};
use crate::{TARGETS, baseline, emitted, inputs};

fn routine_names() -> BTreeSet<&'static str> {
    ROUTINES.iter().map(|routine| routine.name).collect()
}

#[test]
fn the_object_defines_exactly_the_expected_symbols() {
    for (name, program) in programs::all() {
        for target in TARGETS {
            let object = emitted(&program, &target);
            let file = image::parse(object.as_bytes());
            let context = format!("{name} for {}", target.triple());

            assert_eq!(
                image::defined_globals(&file),
                BTreeSet::from([PROGRAM_SYMBOL.to_owned()]),
                "{context}: `vibra_program` is the only global definition"
            );

            let routines = routine_names();
            let undefined = image::undefined(&file);
            for symbol in &undefined {
                assert!(
                    routines.contains(symbol.as_str()),
                    "{context}: `{symbol}` is undefined and is no routine of the bridge"
                );
            }

            let functions = (0..program.functions.len())
                .map(|index| format!("vibra_fn_{index}"))
                .collect::<BTreeSet<_>>();
            let locals = image::locals(&file);
            assert!(
                functions.is_subset(&locals),
                "{context}: every function is a local symbol"
            );
            for local in &locals {
                // On COFF, Cranelift reaches an imported routine through a
                // pointer slot named `.refptr.<symbol>` in read-only data, and
                // reaches the operand lists and the reply shapes the same way.
                let slot = local.strip_prefix(".refptr.");
                assert!(
                    local.starts_with("vibra_")
                        || slot.is_some_and(|data| routines.contains(data)
                            || data.starts_with("vibra_list_")
                            || data.starts_with("vibra_shape_")),
                    "{context}: unexpected local `{local}`"
                );
            }
        }
    }
}

/// The undefined symbols of the object in `bytes`, and those of them that are
/// no routine of the bridge's list.
fn imports(bytes: &[u8]) -> (BTreeSet<String>, BTreeSet<String>) {
    let routines = routine_names();
    let undefined = image::undefined(&image::parse(bytes));
    let foreign = undefined
        .iter()
        .filter(|symbol| !routines.contains(symbol.as_str()))
        .cloned()
        .collect();
    (undefined, foreign)
}

/// An object for `triple` that imports the functions `names` and defines
/// nothing, written with the object writer the generator uses.
fn object_importing(triple: &str, names: &[&str]) -> Vec<u8> {
    use cranelift_codegen::{isa, settings};
    use cranelift_module::{Linkage, Module, default_libcall_names};
    use cranelift_object::{ObjectBuilder, ObjectModule};

    let flags = settings::Flags::new(settings::builder());
    let isa = isa::lookup_by_name(triple)
        .expect("a triple Cranelift knows")
        .finish(flags)
        .expect("a target");
    let builder =
        ObjectBuilder::new(isa, "imports", default_libcall_names()).expect("a writer");
    let mut module = ObjectModule::new(builder);
    let signature = module.make_signature();
    for name in names {
        module
            .declare_function(name, Linkage::Import, &signature)
            .expect("an import");
    }
    module.finish().emit().expect("an object")
}

/// 06 Native execution: "Generated code names slots and calls runtime
/// routines." Row I30: the undefined symbols of the object of every program
/// of the suite are routines of the bridge's list, and an object with one
/// more undefined symbol is seen.
#[test]
fn atk_native_imports_closed() {
    // The programs of the suite, and the example the execution IR gives for
    // each kind the generator emits.
    let mut suite = programs::all()
        .into_iter()
        .map(|(name, program)| (name.to_owned(), program))
        .collect::<Vec<_>>();
    for kind in vibra_codegen::GENERATED {
        suite.push((format!("the example of {}", kind.name()), kind.example()));
    }
    let mut imported = BTreeSet::new();
    for (name, program) in &suite {
        for target in TARGETS {
            let object = emitted(program, &target);
            let (undefined, foreign) = imports(object.as_bytes());
            let context = format!("{name} for {}", target.triple());
            assert_eq!(foreign, BTreeSet::new(), "{context}");
            // The reading sees imports: every step calls the trap of a block
            // it has no code for.
            assert!(undefined.contains("nexus_trap"), "{context}");
            imported.extend(undefined);
        }
    }
    // Together the suite imports every routine of the list.
    let routines = routine_names()
        .into_iter()
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    assert_eq!(imported, routines);

    // The protection: an object the test writes, with a routine and one more
    // undefined symbol.
    for target in TARGETS {
        let closed = object_importing(target.triple(), &["nexus_ret"]);
        let (undefined, foreign) = imports(&closed);
        assert_eq!(undefined, BTreeSet::from(["nexus_ret".to_owned()]));
        assert_eq!(foreign, BTreeSet::new(), "{}", target.triple());

        let open = object_importing(target.triple(), &["nexus_ret", "nexus_extra"]);
        let (undefined, foreign) = imports(&open);
        assert_eq!(
            undefined,
            BTreeSet::from(["nexus_extra".to_owned(), "nexus_ret".to_owned()])
        );
        assert_eq!(
            foreign,
            BTreeSet::from(["nexus_extra".to_owned()]),
            "{}",
            target.triple()
        );
    }
}

/// The routines the instructions and terminators of `program` need, and the
/// trap every step uses for a block it has no code for.
fn needed_routines(program: &Program) -> BTreeSet<&'static str> {
    let mut needed = BTreeSet::from(["nexus_trap"]);
    for function in &program.functions {
        for block in &function.blocks {
            for inst in &block.insts {
                needed.insert(crate::clif::inst_routine(inst));
            }
            needed.extend(crate::clif::terminator_routine(&block.term));
        }
    }
    needed
}

#[test]
fn the_undefined_symbols_are_exactly_the_routines_the_program_needs() {
    for (name, program) in programs::all() {
        for target in TARGETS {
            let object = emitted(&program, &target);
            let file = image::parse(object.as_bytes());
            let undefined = image::undefined(&file);
            let needed = needed_routines(&program)
                .into_iter()
                .map(str::to_owned)
                .collect::<BTreeSet<_>>();
            assert_eq!(undefined, needed, "{name} for {}", target.triple());
        }
    }
}

#[test]
fn no_generated_function_calls_another_generated_function() {
    for (name, program) in programs::all() {
        for target in TARGETS {
            let object = emitted(&program, &target);
            let file = image::parse(object.as_bytes());
            let routines = routine_names();
            let mut to_routines = 0;
            let mut to_data = 0;
            for section in image::code_sections(&file) {
                for (_, relocation) in section.relocations() {
                    match relocation.target() {
                        RelocationTarget::Symbol(index) => {
                            let symbol = file.symbol_by_index(index).expect("a symbol");
                            let name_of = image::name_of(&file, &symbol);
                            if symbol.is_undefined() {
                                assert!(
                                    routines.contains(name_of.as_str()),
                                    "{name}: code relocates to `{name_of}`, which is no routine"
                                );
                                to_routines += 1;
                            } else {
                                let object::SymbolSection::Section(index) =
                                    symbol.section()
                                else {
                                    panic!("{name}: `{name_of}` has no section");
                                };
                                let kind = file
                                    .section_by_index(index)
                                    .expect("section")
                                    .kind();
                                assert_ne!(
                                    kind,
                                    object::SectionKind::Text,
                                    "{name}: code relocates to the code symbol `{name_of}`"
                                );
                                // On COFF a routine is reached through the
                                // pointer slot `.refptr.<routine>`.
                                if name_of
                                    .strip_prefix(".refptr.")
                                    .is_some_and(|routine| routines.contains(routine))
                                {
                                    to_routines += 1;
                                } else {
                                    to_data += 1;
                                }
                            }
                        }
                        RelocationTarget::Section(index) => {
                            let kind =
                                file.section_by_index(index).expect("section").kind();
                            assert_ne!(
                                kind,
                                object::SectionKind::Text,
                                "{name}: code relocates to a code section"
                            );
                            to_data += 1;
                        }
                        other => {
                            panic!("{name}: unexpected relocation target {other:?}")
                        }
                    }
                }
            }
            assert!(to_routines > 0, "{name}: code calls the routines");
            // Operand lists are read-only data. Every program here has a call
            // or a build, except none; `deep` and the others do.
            assert!(to_data > 0, "{name}: operand lists are data symbols");
        }
    }
}

#[test]
fn the_object_is_in_the_format_of_its_target() {
    let program = programs::demo(1, false);
    let formats = [BinaryFormat::Coff, BinaryFormat::Elf, BinaryFormat::MachO];
    for (target, format) in TARGETS.iter().zip(formats) {
        let object = emitted(&program, target);
        assert_eq!(image::parse(object.as_bytes()).format(), format);
    }
}

/// The name of a relocation the objects may hold. Any other fails the test that
/// reads it: what a linker does with it has not been looked at.
fn relocation_kind(flags: RelocationFlags) -> &'static str {
    match flags {
        RelocationFlags::Coff { typ } => match typ {
            pe::IMAGE_REL_AMD64_ADDR64 => return "ADDR64",
            pe::IMAGE_REL_AMD64_REL32 => return "REL32",
            _ => {}
        },
        RelocationFlags::Elf { r_type } => match r_type {
            elf::R_X86_64_64 => return "64",
            elf::R_X86_64_GOTPCREL => return "GOTPCREL",
            _ => {}
        },
        // The width is a power of two of bytes: an instruction, or a pointer.
        RelocationFlags::MachO {
            r_type,
            r_pcrel,
            r_length,
        } => match (r_type, r_pcrel, r_length) {
            (macho::ARM64_RELOC_UNSIGNED, false, 3) => return "UNSIGNED",
            (macho::ARM64_RELOC_GOT_LOAD_PAGE21, true, 2) => {
                return "GOT_LOAD_PAGE21";
            }
            (macho::ARM64_RELOC_GOT_LOAD_PAGEOFF12, false, 2) => {
                return "GOT_LOAD_PAGEOFF12";
            }
            _ => {}
        },
        _ => {}
    }
    panic!("an unknown relocation kind: {flags:?}")
}

/// The relocations of each object, by name: those of code reach a routine or a
/// list through a pointer, and those of data are pointers.
#[test]
fn the_relocation_kinds_of_each_target_are_known() {
    let expected: [(&[&str], &[&str]); 3] = [
        (&["REL32"], &["ADDR64"]),
        (&["GOTPCREL"], &["64"]),
        (&["GOT_LOAD_PAGE21", "GOT_LOAD_PAGEOFF12"], &["UNSIGNED"]),
    ];
    for (target, (in_code, in_data)) in TARGETS.iter().zip(expected) {
        let (mut code, mut data) = (BTreeSet::new(), BTreeSet::new());
        for (_, program) in programs::all() {
            let object = emitted(&program, target);
            let file = image::parse(object.as_bytes());
            for section in file.sections() {
                let kinds = match section.kind() {
                    object::SectionKind::Text => &mut code,
                    _ => &mut data,
                };
                kinds.extend(
                    section
                        .relocations()
                        .map(|(_, relocation)| relocation_kind(relocation.flags())),
                );
            }
        }
        let context = target.triple();
        assert_eq!(code, in_code.iter().copied().collect(), "{context}");
        assert_eq!(data, in_data.iter().copied().collect(), "{context}");
    }
}

#[test]
#[should_panic(expected = "an unknown relocation kind")]
fn an_unknown_relocation_kind_is_a_failure() {
    relocation_kind(RelocationFlags::MachO {
        r_type: macho::ARM64_RELOC_BRANCH26,
        r_pcrel: true,
        r_length: 2,
    });
}

/// The sections of each object, by name. None holds unwind data (`.pdata` and
/// `.xdata`, `.eh_frame`, `__compact_unwind` and `__eh_frame`): no panic crosses
/// a step function.
#[test]
fn the_sections_of_each_object_are_known_and_none_holds_unwind_data() {
    let expected: [&[&str]; 3] = [
        &[".rdata", ".rdata$.refptr", ".text"],
        &[
            ".data.rel.ro",
            ".note.GNU-stack",
            ".rela.data.rel.ro",
            ".rela.text",
            ".rodata",
            ".shstrtab",
            ".strtab",
            ".symtab",
            ".text",
        ],
        &["__DATA,__const", "__TEXT,__const", "__TEXT,__text"],
    ];
    for (target, expected) in TARGETS.iter().zip(expected) {
        for (name, program) in programs::all() {
            let object = emitted(&program, target);
            let file = image::parse(object.as_bytes());
            let found = file
                .sections()
                .map(|section| {
                    let name = section.name().expect("a name");
                    match section.segment_name().expect("a segment") {
                        Some(segment) => format!("{segment},{name}"),
                        None => name.to_owned(),
                    }
                })
                .collect::<BTreeSet<_>>();
            let expected = expected.iter().map(|name| (*name).to_owned()).collect();
            assert_eq!(found, expected, "{name} for {}", target.triple());
        }
    }
}

/// Apple's convention differs from that of the architecture for integers
/// narrower than 32 bits, for variable arguments, and for arguments on the
/// stack, which begin with the ninth. No routine has any.
#[test]
fn the_routines_have_no_parameter_on_which_the_conventions_differ() {
    for routine in ROUTINES {
        let text = routine.signature;
        let (head, rest) = text.split_once('(').expect("a parameter list");
        let returned = head.split_whitespace().next();
        assert!(matches!(returned, Some("uint32_t" | "uint64_t")), "{text}");
        let parameters = rest.strip_suffix(')').expect("its end");
        let parameters = parameters.split(',').map(str::trim).collect::<Vec<_>>();
        assert!(parameters.len() <= 8, "{text}");
        for parameter in parameters {
            let integer = ["uint32_t ", "uint64_t "]
                .iter()
                .any(|integer| parameter.starts_with(integer));
            assert!(integer || parameter.contains('*'), "{text}: `{parameter}`");
        }
    }
}

#[test]
fn the_descriptor_layout_is_the_bridges() {
    assert_eq!(size_of::<VibraProgram>(), 256);
    assert_eq!(size_of::<VibraFunction>(), 24);
    assert_eq!(size_of::<VibraConstant>(), 24);
    assert_eq!(size_of::<VibraParam>(), 32);
    assert_eq!(size_of::<VibraTable<u8>>(), 16);
    assert_eq!((size_of::<VibraType>(), align_of::<VibraType>()), (16, 4));
    let program = programs::demo(1, false);
    for target in TARGETS {
        let object = emitted(&program, &target);
        let file = image::parse(object.as_bytes());
        let place = image::symbol_place(&file, PROGRAM_SYMBOL).expect("placed");
        assert_eq!(place.1 % 8, 0, "the descriptor is 8-aligned");
        let image = Image::new(&file);
        assert_eq!(image.bytes(place, size_of::<VibraProgram>()).len(), 256);
    }
}

fn data(image: &Image, table: (Option<Place>, usize)) -> Vec<u8> {
    match table {
        (Some(place), len) => image.bytes(place, len).to_vec(),
        (None, _) => Vec::new(),
    }
}

/// Reads every field of the descriptor in `bytes` and compares it with
/// `program`, its inputs, and `target`.
fn check_descriptor(label: &str, program: &Program, target: &Target, bytes: &[u8]) {
    let file = image::parse(bytes);
    let image = Image::new(&file);
    let base = image::symbol_place(&file, PROGRAM_SYMBOL).expect("the descriptor");
    let at = |offset: usize| (base.0, base.1 + u64::try_from(offset).expect("small"));
    let given = inputs(program);

    assert_eq!(
        image.u32(at(offset_of!(VibraProgram, abi))),
        ABI_VERSION,
        "{label}"
    );
    assert_eq!(
        image.u32(at(offset_of!(VibraProgram, registry_minor))),
        given.registry_minor,
        "{label}"
    );
    assert_eq!(
        image.u32(at(offset_of!(VibraProgram, entry))),
        program.entry.0,
        "{label}"
    );
    assert_eq!(
        image.u32(at(offset_of!(VibraProgram, registry_major))),
        2,
        "{label}"
    );
    let blocks: usize = program
        .functions
        .iter()
        .map(|function| function.blocks.len())
        .sum();
    for (offset, count) in [
        (
            offset_of!(VibraProgram, function_count),
            program.functions.len(),
        ),
        (offset_of!(VibraProgram, block_count), blocks),
    ] {
        assert_eq!(
            image.u64(at(offset)),
            u64::try_from(count).expect("small"),
            "{label}"
        );
    }

    // The functions.
    let (functions, count) = image.table(at(offset_of!(VibraProgram, functions)));
    assert_eq!(count, program.functions.len(), "{label}: function count");
    let functions = functions.expect("a function table");
    for (index, source) in program.functions.iter().enumerate() {
        let row = (
            functions.0,
            functions.1
                + u64::try_from(index * size_of::<VibraFunction>()).expect("small"),
        );
        let field =
            |offset: usize| (row.0, row.1 + u64::try_from(offset).expect("small"));
        assert_eq!(
            image.u32(field(offset_of!(VibraFunction, slots))),
            source.slots
        );
        assert_eq!(
            image.u32(field(offset_of!(VibraFunction, params))),
            source.params
        );
        assert_eq!(
            image.u32(field(offset_of!(VibraFunction, env))),
            u32::from(source.env)
        );
        assert_eq!(
            usize::try_from(image.u32(field(offset_of!(VibraFunction, blocks))))
                .expect("small"),
            source.blocks.len(),
            "{label}: the block count of function {index}"
        );
        assert!(
            source.slots <= MAX_SLOTS && source.slots <= MAX_FRAME_SLOTS,
            "{label}: the frame bound"
        );
        let step = image
            .pointer(field(offset_of!(VibraFunction, step)))
            .expect("a step pointer");
        let local = image::symbol_place(&file, &format!("vibra_fn_{index}"))
            .expect("the step function");
        assert_eq!(step, local, "{label}: the step of function {index}");
    }

    // The module values.
    let (globals, count) = image.table(at(offset_of!(VibraProgram, globals)));
    assert_eq!(count, program.globals.len(), "{label}");
    for (index, initializer) in program.globals.iter().enumerate() {
        let place = globals.expect("a table");
        assert_eq!(
            image.u32((place.0, place.1 + u64::try_from(index * 4).expect("small"))),
            initializer.0,
            "{label}: initializer {index}"
        );
    }

    // The constants.
    let (constants, count) = image.table(at(offset_of!(VibraProgram, constants)));
    assert_eq!(count, program.constants.len(), "{label}");
    for (index, source) in program.constants.iter().enumerate() {
        let place = constants.expect("a table");
        let row = (
            place.0,
            place.1 + u64::try_from(index * size_of::<VibraConstant>()).expect("small"),
        );
        let field =
            |offset: usize| (row.0, row.1 + u64::try_from(offset).expect("small"));
        let (kind, expected) = match source {
            Constant::Str(text) => (CONSTANT_STR, text.as_bytes().to_vec()),
            Constant::Bytes(bytes) => (CONSTANT_BYTES, bytes.clone()),
            Constant::Atom(text) => (CONSTANT_ATOM, text.as_bytes().to_vec()),
        };
        assert_eq!(
            image.u32(field(offset_of!(VibraConstant, kind))),
            kind,
            "{label}"
        );
        assert_eq!(
            image.u32(field(offset_of!(VibraConstant, reserved))),
            0,
            "{label}"
        );
        let bytes = data(&image, image.table(field(offset_of!(VibraConstant, data))));
        assert_eq!(bytes, expected, "{label}: constant {index}");
    }

    // The host symbols: those of the program's host transfers, sorted, each
    // once, and no table for a program with none.
    let (symbols, count) = image.table(at(offset_of!(VibraProgram, symbols)));
    let mut named = program
        .functions
        .iter()
        .flat_map(|function| &function.blocks)
        .filter_map(|block| match &block.term {
            Terminator::Host { op, .. } => Some(op.symbol()),
            _ => None,
        })
        .collect::<Vec<_>>();
    named.sort_unstable();
    named.dedup();
    assert_eq!(count, named.len(), "{label}");
    assert_eq!(symbols.is_none(), named.is_empty(), "{label}");
    for (index, symbol) in named.iter().enumerate() {
        let place = symbols.expect("a table");
        let row = index * size_of::<VibraTable<u8>>();
        let row = (place.0, place.1 + u64::try_from(row).expect("small"));
        let bytes = data(&image, image.table(row));
        assert_eq!(bytes, symbol.as_bytes(), "{label}: symbol {index}");
    }

    // The target, the origins with their digest, and the launch record.
    let descriptor = read_descriptor(bytes);
    assert_eq!(descriptor.triple, target.triple().as_bytes(), "{label}");
    assert_eq!(descriptor.baseline, baseline(target), "{label}");
    assert_eq!(descriptor.origins, given.origins, "{label}");
    assert_eq!(
        launch_data::decode_origins(&descriptor.origins).expect("an origin table"),
        program.origins,
        "{label}"
    );
    assert_eq!(
        descriptor.origins_digest,
        given.origins_digest.as_bytes(),
        "{label}"
    );
    assert_eq!(descriptor.launch_record, given.launch_record, "{label}");

    // The type table: a row for each node, in index order, and the component
    // lists end to end.
    let mut components = Vec::new();
    let nodes = program
        .types
        .iter()
        .map(|node| {
            let first = u32::try_from(components.len()).expect("small");
            components.extend(node.components.iter().map(|component| component.0));
            let count = u32::try_from(node.components.len()).expect("small");
            [node.form.code(), node.head, first, count]
        })
        .collect::<Vec<_>>();
    let rows = descriptor
        .types
        .iter()
        .map(|row| [row.form, row.head, row.first, row.count])
        .collect::<Vec<_>>();
    assert_eq!(rows, nodes, "{label}");
    assert_eq!(descriptor.type_components, components, "{label}");

    // The parameters of the entry.
    let params = descriptor
        .params
        .iter()
        .map(|(row, leaf)| {
            let leaf = String::from_utf8(leaf.clone()).expect("UTF-8");
            (leaf, [row.optional, row.some, row.none, row.reserved])
        })
        .collect::<Vec<_>>();
    let stated = program
        .entry_params
        .iter()
        .map(|param| {
            let row = match param.optional {
                Some((some, none)) => [1, some, none, 0],
                None => [0; 4],
            };
            (param.leaf.clone(), row)
        })
        .collect::<Vec<_>>();
    assert_eq!(params, stated, "{label}");

    // The descriptor has no reserved bytes: its four narrow and two wide
    // scalar fields and its fourteen tables account for all 256.
    assert_eq!(4 * 4 + 2 * 8 + 14 * 16, size_of::<VibraProgram>());
    assert_eq!(
        offset_of!(VibraProgram, implementation_words) + size_of::<VibraTable<u32>>(),
        size_of::<VibraProgram>()
    );
}

#[test]
fn the_descriptor_bytes_decode_to_the_program() {
    for (name, program) in programs::all() {
        for target in TARGETS {
            let object = emitted(&program, &target);
            check_descriptor(
                &format!("{name} for {}", target.triple()),
                &program,
                &target,
                object.as_bytes(),
            );
        }
    }
}

#[test]
fn a_frame_at_the_bound_is_emitted_and_a_frame_over_it_never_reaches_the_generator() {
    assert_eq!(MAX_SLOTS, MAX_FRAME_SLOTS);
    let at_bound = program(vec![function(
        "main",
        0,
        false,
        MAX_SLOTS,
        vec![block(vec![scalar(0, 0)], ret(0))],
    )]);
    for target in TARGETS {
        let object = emitted(&at_bound, &target);
        check_descriptor("at the bound", &at_bound, &target, object.as_bytes());
    }
    let over = program(vec![function(
        "main",
        0,
        false,
        MAX_SLOTS + 1,
        vec![block(vec![scalar(0, 0)], ret(0))],
    )]);
    assert!(
        verified(&over).is_err(),
        "`emit` takes a `Verified`, and an oversized frame cannot be one"
    );
}
