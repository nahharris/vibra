//! The descriptor of an emitted object, read back whole and admitted by the
//! runtime's one admission.

use std::mem::{offset_of, size_of};

use vibra_codegen::{EmitError, Inputs, Target, emit};
use vibra_exec::{EntryParam, Program, verified};
use vibra_nexus_bridge::{
    ARCHIVE_BASELINE, ARCHIVE_TRIPLE, Admitted, Fact, NexusContext, OwnedProgram,
    PROGRAM_SYMBOL, STATUS_WAIT, VibraConstant, VibraFunction, VibraImplementation,
    VibraParam, VibraProgram, VibraTable, VibraType, launch_data,
};

use crate::image::{self, Image, Place};
use crate::programs;
use crate::{ARGS, NOTES, TARGETS, baseline, emitted, inputs, record};

/// `place`, `offset` bytes on.
fn on(place: Place, offset: usize) -> Place {
    (place.0, place.1 + u64::try_from(offset).expect("small"))
}

/// The bytes the byte table at `place` addresses.
fn content(image: &Image, place: Place) -> Vec<u8> {
    let (at, len) = image.table(place);
    at.map_or_else(Vec::new, |at| image.bytes(at, len).to_vec())
}

/// The places of the rows of the table at `place`, each of `size` bytes.
fn rows(image: &Image, place: Place, size: usize) -> Vec<Place> {
    let (at, len) = image.table(place);
    (0..len)
        .map(|index| on(at.expect("a table with rows"), index * size))
        .collect()
}

/// Stands for a step the object has.
extern "C" fn present(_ctx: *mut NexusContext, _resume: u32) -> u32 {
    STATUS_WAIT
}

/// The descriptor of the object in `bytes`: every field the runtime reads, as
/// the object states it.
pub fn read_descriptor(bytes: &[u8]) -> OwnedProgram {
    let file = image::parse(bytes);
    let image = Image::new(&file);
    let base = image::symbol_place(&file, PROGRAM_SYMBOL).expect("the descriptor");
    let word = |offset: usize| image.u32(on(base, offset));
    let wide = |offset: usize| image.u64(on(base, offset));
    let data = |offset: usize| content(&image, on(base, offset));
    let table = |offset: usize, size: usize| rows(&image, on(base, offset), size);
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
        functions: table(
            offset_of!(VibraProgram, functions),
            size_of::<VibraFunction>(),
        )
        .into_iter()
        .map(|row| VibraFunction {
            step: image
                .pointer(on(row, offset_of!(VibraFunction, step)))
                .and(Some(present)),
            slots: image.u32(on(row, offset_of!(VibraFunction, slots))),
            params: image.u32(on(row, offset_of!(VibraFunction, params))),
            env: image.u32(on(row, offset_of!(VibraFunction, env))),
            blocks: image.u32(on(row, offset_of!(VibraFunction, blocks))),
        })
        .collect(),
        globals: table(offset_of!(VibraProgram, globals), size_of::<u32>())
            .into_iter()
            .map(|row| image.u32(row))
            .collect(),
        constants: table(
            offset_of!(VibraProgram, constants),
            size_of::<VibraConstant>(),
        )
        .into_iter()
        .map(|row| {
            let constant = VibraConstant {
                kind: image.u32(on(row, offset_of!(VibraConstant, kind))),
                reserved: image.u32(on(row, offset_of!(VibraConstant, reserved))),
                data: VibraTable::EMPTY,
            };
            (
                constant,
                content(&image, on(row, offset_of!(VibraConstant, data))),
            )
        })
        .collect(),
        symbols: table(
            offset_of!(VibraProgram, symbols),
            size_of::<VibraTable<u8>>(),
        )
        .into_iter()
        .map(|row| content(&image, row))
        .collect(),
        triple: data(offset_of!(VibraProgram, triple)),
        baseline: data(offset_of!(VibraProgram, baseline)),
        origins_digest: data(offset_of!(VibraProgram, origins_digest)),
        origins: data(offset_of!(VibraProgram, origins)),
        launch_record: data(offset_of!(VibraProgram, launch_record)),
        params: table(offset_of!(VibraProgram, params), size_of::<VibraParam>())
            .into_iter()
            .map(|row| {
                let param = VibraParam {
                    leaf: VibraTable::EMPTY,
                    optional: image.u32(on(row, offset_of!(VibraParam, optional))),
                    some: image.u32(on(row, offset_of!(VibraParam, some))),
                    none: image.u32(on(row, offset_of!(VibraParam, none))),
                    reserved: image.u32(on(row, offset_of!(VibraParam, reserved))),
                };
                (
                    param,
                    content(&image, on(row, offset_of!(VibraParam, leaf))),
                )
            })
            .collect(),
        types: table(offset_of!(VibraProgram, types), size_of::<VibraType>())
            .into_iter()
            .map(|row| VibraType {
                form: image.u32(on(row, offset_of!(VibraType, form))),
                head: image.u32(on(row, offset_of!(VibraType, head))),
                first: image.u32(on(row, offset_of!(VibraType, first))),
                count: image.u32(on(row, offset_of!(VibraType, count))),
            })
            .collect(),
        type_components: table(
            offset_of!(VibraProgram, type_components),
            size_of::<u32>(),
        )
        .into_iter()
        .map(|row| image.u32(row))
        .collect(),
        implementations: table(
            offset_of!(VibraProgram, implementations),
            size_of::<VibraImplementation>(),
        )
        .into_iter()
        .map(|row| {
            let field = |offset: usize| image.u32(on(row, offset));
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
        implementation_words: table(
            offset_of!(VibraProgram, implementation_words),
            size_of::<u32>(),
        )
        .into_iter()
        .map(|row| image.u32(row))
        .collect(),
    }
}

/// The descriptor of `bytes`, emitted for `target`, as the runtime of this
/// host reads it. The archive of the target itself admits what was emitted
/// for it. Any other refuses it at the target, after every fact before that
/// one held, and the test goes on with the archive's own names there.
fn for_this_host(bytes: &[u8], target: &Target) -> OwnedProgram {
    let mut descriptor = read_descriptor(bytes);
    assert_eq!(descriptor.triple, target.triple().as_bytes());
    assert_eq!(descriptor.baseline, baseline(target));
    if target.triple() != ARCHIVE_TRIPLE {
        let refusal = descriptor.admit().expect_err("another target");
        assert_eq!(refusal.fact(), Fact::Target, "{refusal}");
        descriptor.triple = ARCHIVE_TRIPLE.as_bytes().to_vec();
        descriptor.baseline = ARCHIVE_BASELINE.as_bytes().to_vec();
    }
    descriptor
}

/// Holds what was admitted to what was encoded: the plan, the shape, the
/// origins, and the entry's parameters.
fn check(label: &str, program: &Program, given: &Inputs, admitted: &Admitted) {
    let (saved, plan, shape) =
        launch_data::decode(&given.launch_record).expect("a launch record");
    assert_eq!(admitted.plan(), &plan, "{label}");
    assert_eq!(admitted.shape(), &shape, "{label}");
    assert_eq!(admitted.launch_record(), &saved, "{label}");
    assert_eq!(admitted.origins(), program.origins, "{label}");
    assert_eq!(admitted.globals(), program.globals.len(), "{label}");
    // The type table admission keeps is the one the stepper installs.
    let stepped = vibra_nexus_eval::type_table(program).expect("a canonical table");
    assert_eq!(admitted.types(), &stepped, "{label}");
    assert_eq!(admitted.types().len(), program.types.len(), "{label}");

    let leaves = program
        .entry_params
        .iter()
        .map(|param| (param.leaf.as_str(), param.optional.is_some()))
        .collect::<Vec<_>>();
    let shape = admitted
        .shape()
        .leaves
        .iter()
        .map(|leaf| (leaf.name.as_str(), leaf.optional))
        .collect::<Vec<_>>();
    assert_eq!(shape, leaves, "{label}");
    let plan = admitted
        .plan()
        .leaves
        .iter()
        .map(|leaf| (leaf.name.as_str(), leaf.optional))
        .collect::<Vec<_>>();
    assert_eq!(plan, leaves, "{label}");
    let params = admitted
        .entry_params()
        .iter()
        .map(|param| (param.leaf.as_str(), param.optional))
        .collect::<Vec<_>>();
    let stated = program
        .entry_params
        .iter()
        .map(|param| (param.leaf.as_str(), param.optional))
        .collect::<Vec<_>>();
    assert_eq!(params, stated, "{label}");
}

/// Questions, Q8: the generator's object is what admission takes. The program
/// of every row of the suite is admitted with the launch record of its own
/// leaves, which are none for most, and a program with leaves is refused with
/// a record of none.
#[test]
fn the_emitted_descriptor_is_admitted() {
    let mut without_leaves = 0;
    let mut with_leaves = 0;
    for (name, program) in programs::all() {
        for target in TARGETS {
            let label = format!("{name} for {}", target.triple());
            let given = inputs(&program);
            let object = emitted(&program, &target);
            let descriptor = for_this_host(object.as_bytes(), &target);
            let admitted = descriptor
                .admit()
                .unwrap_or_else(|refusal| panic!("{label}: {refusal}"));
            check(&label, &program, &given, &admitted);

            if program.entry_params.is_empty() {
                assert_eq!(given.launch_record, record(&[]), "{label}");
                without_leaves += 1;
                continue;
            }
            with_leaves += 1;
            let none = Inputs {
                launch_record: record(&[]),
                ..given
            };
            let proof = verified(&program).expect("verified");
            let object = emit(proof, &target, &none).expect("an object");
            let refusal = for_this_host(object.as_bytes(), &target)
                .admit()
                .expect_err("a leaf the record lacks");
            assert_eq!(refusal.fact(), Fact::EntryShape, "{label}: {refusal}");
        }
    }
    assert!(without_leaves > 0 && with_leaves > 0);
}

/// The type table of a built object is what `Fact::Types` holds to the
/// canonical rules: the tables of an emitted object, read back from its
/// bytes and changed in one row, are refused as the type table, with the
/// node, the value found and the value wanted.
#[test]
fn a_changed_type_table_of_a_built_object_is_refused() {
    type Change = fn(&mut OwnedProgram);
    let program = programs::typed();
    let changes: [(Change, &str); 12] = [
        (
            |it| it.types[0].form = 25,
            "the form of type 0: found 25, wanted a code below 25",
        ),
        (
            |it| it.types[1].first += 1,
            "the first component of type 1: found 1, which leaves a gap, wanted 0",
        ),
        (
            |it| it.types[2].first -= 1,
            "the first component of type 2: found 0, which overlaps the type \
             before it, wanted 1",
        ),
        (
            |it| it.types[1].count = 9_999,
            "the component count of type 1: found 9999 from 0, wanted an end \
             within the 12 components",
        ),
        (
            |it| it.type_components.push(0),
            "the component table: found 13 components, wanted the 12 of its types",
        ),
        (
            |it| it.type_components[0] = 1,
            "a component of type 1: found type 1, wanted a type below 1",
        ),
        (
            |it| it.type_components[0] = 2,
            "a component of type 1: found type 2, wanted a type below 1",
        ),
        (
            |it| it.type_components[0] = 9_999,
            "a component of type 1: found type 9999, wanted a type below 1",
        ),
        (
            |it| it.types[2].head = 3,
            "the head of type 2: found 3, wanted 2",
        ),
        (
            |it| it.types[0].head = 1,
            "the head of type 0: found 1, wanted 0",
        ),
        (
            |it| {
                let last = it.types.len() - 1;
                it.types[last] = VibraType {
                    first: it.types[last].first,
                    ..it.types[0]
                };
            },
            "type 16: found a type equal to an earlier one, wanted a type of its own",
        ),
        (
            |it| {
                // The list takes the tuple's first component, which becomes the
                // element again.
                it.type_components[1] = 0;
                it.types[1].count = 2;
                it.types[2].first += 1;
                it.types[2].count -= 1;
                it.types[2].head -= 1;
            },
            "the component count of type 1: found 2, wanted 1",
        ),
    ];
    for target in TARGETS {
        let object = emitted(&program, &target);
        let whole = for_this_host(object.as_bytes(), &target);
        // `{List(I32) List(I32)}` is the first type interned.
        let forms = whole.types.iter().map(|row| row.form).collect::<Vec<_>>();
        assert_eq!(forms[..3], [2, 16, 17], "{}", target.triple());
        assert_eq!((whole.types.len(), whole.type_components.len()), (17, 12));
        whole.admit().expect("the object as it was emitted");
        for (change, line) in changes {
            let mut changed = for_this_host(object.as_bytes(), &target);
            change(&mut changed);
            let refusal = changed.admit().expect_err(line);
            assert_eq!(refusal.fact(), Fact::Types, "{refusal}");
            assert_eq!(refusal.to_string(), format!("type table: {line}"));
        }
    }
}

/// The two leaves of the slice, whose second recipe has a policy and is bound
/// after the first: the decoded plan holds each recipe under its identity.
#[test]
fn the_leaves_of_the_slice_are_admitted_with_their_recipes() {
    let program = programs::entry_of_two_leaves("@args", ("@notes", 1, 0));
    for target in TARGETS {
        let given = Inputs {
            // Startup reads the arguments for the second leaf.
            symbols: vec!["env.readArgs"],
            launch_record: record(&[
                ("@args", "@std.env.EnvReadArgs", false, ARGS),
                ("@notes", "@std.fs.DirReadText", true, NOTES),
            ]),
            ..inputs(&program)
        };
        let proof = verified(&program).expect("verified");
        let object = emit(proof, &target, &given).expect("an object");
        let admitted = for_this_host(object.as_bytes(), &target)
            .admit()
            .unwrap_or_else(|refusal| panic!("{}: {refusal}", target.triple()));
        check("the slice", &program, &given, &admitted);
        let [args, notes] = admitted.plan().leaves.as_slice() else {
            panic!("two leaves");
        };
        assert_eq!(args.provider.atom(), "@host.env.args");
        assert_eq!(args.recipe_identity, ARGS.1);
        assert!(args.policy.is_none() && args.after.is_empty());
        assert_eq!(notes.provider.atom(), "@host.fs.directory");
        assert_eq!(notes.recipe_identity, NOTES.1);
        assert!(notes.policy.is_some());
        assert_eq!(notes.after, std::slice::from_ref(&args.name));
    }
}

/// 06 Registry versioning: "The symbols a build requires are the host
/// operations of the members reachable from its entry and those its startup
/// plan performs." A list that lacks an operation of a body, whichever it is,
/// makes no object. A list may hold more: startup's are in no body.
#[test]
fn a_list_that_lacks_an_operation_of_a_body_is_refused() {
    let program = programs::host_transfers();
    let proof = verified(&program).expect("verified");
    let whole = inputs(&program);
    let performed = [
        "env.readArgs",
        "fs.readText",
        "fs.writeText",
        "random.generateBytes",
    ];
    assert_eq!(whole.symbols, performed);
    let with = |symbols: Vec<&'static str>| Inputs {
        symbols,
        ..whole.clone()
    };
    for target in TARGETS {
        for lacking in performed {
            let mut list = performed.to_vec();
            list.retain(|symbol| *symbol != lacking);
            assert_eq!(
                emit(proof, &target, &with(list)).err(),
                Some(EmitError::UnlistedOperation(lacking))
            );
        }
        // The first that is missing, in byte order.
        assert_eq!(
            emit(proof, &target, &with(vec!["io.stdoutText"])).err(),
            Some(EmitError::UnlistedOperation("env.readArgs"))
        );
        let more = [&performed[..], &["io.stdoutText"]].concat();
        let object = emit(proof, &target, &with(more)).expect("an object");
        for_this_host(object.as_bytes(), &target)
            .admit()
            .unwrap_or_else(|refusal| panic!("{}: {refusal}", target.triple()));
    }
    assert_eq!(
        EmitError::UnlistedOperation("fs.readText").to_string(),
        "the required host symbols lack `fs.readText`, which the program asks for"
    );
}

/// The generator copies what it is given: bytes that are no record, no origin
/// table, and no digest reach the descriptor as they are, and admission
/// refuses them.
#[test]
fn the_generator_copies_the_inputs_and_reads_none_of_them() {
    let program = programs::demo(5, false);
    let proof = verified(&program).expect("verified");
    for target in TARGETS {
        let given = Inputs {
            registry_minor: 77,
            symbols: vec!["env.readArgs", "no symbol"],
            launch_record: vec![0, 255, b'{'],
            origins: vec![254, 0],
            origins_digest: "no digest".to_owned(),
        };
        let object = emit(proof, &target, &given).expect("an object");
        let descriptor = read_descriptor(object.as_bytes());
        assert_eq!(descriptor.head.registry_minor, 77);
        assert_eq!(descriptor.symbols, [&b"env.readArgs"[..], b"no symbol"]);
        assert_eq!(descriptor.launch_record, given.launch_record);
        assert_eq!(descriptor.origins, given.origins);
        assert_eq!(
            descriptor.origins_digest,
            given.origins_digest.clone().into_bytes()
        );

        let whole = inputs(&program);
        for (fact, broken) in [
            (
                Fact::Registry,
                Inputs {
                    registry_minor: given.registry_minor,
                    ..whole.clone()
                },
            ),
            (
                Fact::Registry,
                Inputs {
                    symbols: given.symbols.clone(),
                    ..whole.clone()
                },
            ),
            (
                Fact::Origins,
                Inputs {
                    origins: given.origins.clone(),
                    ..whole.clone()
                },
            ),
            (
                Fact::Origins,
                Inputs {
                    origins_digest: given.origins_digest.clone(),
                    ..whole.clone()
                },
            ),
            (
                Fact::LaunchRecord,
                Inputs {
                    launch_record: given.launch_record.clone(),
                    ..whole.clone()
                },
            ),
            // What a build gives when it has no target to record.
            (
                Fact::LaunchRecord,
                Inputs {
                    launch_record: Vec::new(),
                    ..whole.clone()
                },
            ),
        ] {
            let object = emit(proof, &target, &broken).expect("an object");
            let mut descriptor = read_descriptor(object.as_bytes());
            descriptor.triple = ARCHIVE_TRIPLE.as_bytes().to_vec();
            descriptor.baseline = ARCHIVE_BASELINE.as_bytes().to_vec();
            let refusal = descriptor.admit().expect_err("a broken input");
            assert_eq!(refusal.fact(), fact, "{refusal}");
        }
    }
}

/// An input or an entry no decoder of the runtime would take is refused by
/// the generator, and one at the bound is emitted.
#[test]
fn a_size_over_the_bound_of_its_decoder_is_not_emitted() {
    let program = programs::demo(5, false);
    let proof = verified(&program).expect("verified");
    let given = |record: usize, origins: usize| Inputs {
        launch_record: vec![b' '; record],
        origins: vec![b' '; origins],
        ..inputs(&program)
    };
    let target = &TARGETS[0];
    let (record, origins) =
        (launch_data::MAX_RECORD_BYTES, launch_data::MAX_ORIGIN_BYTES);
    assert!(emit(proof, target, &given(record, origins)).is_ok());
    assert_eq!(
        emit(proof, target, &given(record + 1, origins)),
        Err(EmitError::TooLarge("the launch record"))
    );
    assert_eq!(
        emit(proof, target, &given(record, origins + 1)),
        Err(EmitError::TooLarge("the encoded origin byte count"))
    );

    let entry = |count: usize| {
        let leaves = (0..count)
            .map(|index| EntryParam {
                leaf: format!("@leaf{index}"),
                optional: None,
            })
            .collect::<Vec<_>>();
        programs::entry_that_returns(leaves)
    };
    let most = entry(launch_data::MAX_LEAVES);
    let emitted = emit(verified(&most).expect("verified"), target, &inputs(&most));
    assert!(emitted.is_ok());
    let over = entry(launch_data::MAX_LEAVES + 1);
    assert_eq!(
        emit(verified(&over).expect("verified"), target, &inputs(&over)),
        Err(EmitError::TooLarge("the parameter table of the entry"))
    );
}
