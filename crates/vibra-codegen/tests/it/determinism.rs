//! Emission depends on (program, target, inputs) and on nothing else.

use std::process::Command;

use vibra_codegen::{EmitError, Inputs, Target, emit};
use vibra_exec::verified;

use crate::programs;
use crate::{TARGETS, emitted, inputs};

#[test]
fn batched_emission_matches_serial_including_relocations_and_tail_batch() {
    let functions = (0..131)
        .map(|n| {
            programs::function(
                &format!("step{n}"),
                0,
                false,
                1,
                vec![programs::block(
                    vec![programs::scalar(0, n)],
                    programs::ret(0),
                )],
            )
        })
        .collect();
    let program = programs::program(functions);
    for target in TARGETS {
        let (serial, _) = vibra_codegen::emit_with_listing(
            verified(&program).unwrap(),
            &target,
            &inputs(&program),
        )
        .unwrap();
        let parallel = emitted(&program, &target);
        assert_eq!(
            serial.as_bytes(),
            parallel.as_bytes(),
            "{}",
            target.triple()
        );
    }
}

const CHILD: &str = "VIBRA_CODEGEN_DETERMINISM_CHILD";
const BEGIN: &str = "EMISSIONS-BEGIN";
const END: &str = "EMISSIONS-END";

/// FNV-1a, 64 bits: a digest that is the same in every process.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// One line for each program and target: its name, the length of its object,
/// and the digest of its bytes.
fn emissions() -> String {
    let mut text = String::new();
    for (name, program) in programs::all() {
        for target in TARGETS {
            let object = emitted(&program, &target);
            text.push_str(&format!(
                "{name} {} {} {:016x}\n",
                target.triple(),
                object.as_bytes().len(),
                digest(object.as_bytes())
            ));
        }
    }
    text
}

#[test]
fn emission_is_byte_identical_across_runs() {
    for (name, program) in programs::all() {
        for target in TARGETS {
            let first = emitted(&program, &target);
            // Another emission in between: nothing is shared between runs.
            for (_, other) in programs::all() {
                emitted(&other, &target);
            }
            let second = emitted(&program.clone(), &target);
            assert_eq!(first, second, "{name} for {}", target.triple());
            assert!(!first.as_bytes().is_empty());
        }
    }
}

#[test]
fn emission_is_byte_identical_across_processes() {
    if std::env::var_os(CHILD).is_some() {
        println!("{BEGIN}\n{}{END}", emissions());
        return;
    }
    let exe = std::env::current_exe().expect("the test binary");
    let output = Command::new(exe)
        .args([
            "--exact",
            "determinism::emission_is_byte_identical_across_processes",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .output()
        .expect("a second process");
    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).expect("text");
    let between = printed
        .split_once(BEGIN)
        .and_then(|(_, rest)| rest.split_once(END))
        .map(|(text, _)| text.trim().to_owned())
        .expect("the child printed its emissions");
    assert_eq!(between, emissions().trim());
}

#[test]
fn the_inputs_reach_the_object_and_only_they_and_the_program_and_target_do() {
    let program = programs::demo(5, false);
    let proof = verified(&program).expect("verified");
    let base = inputs(&program);
    let object = |inputs: &Inputs, target: &Target| {
        emit(proof, target, inputs).expect("an object").into_bytes()
    };
    let reference = object(&base, &Target::WINDOWS_X64);
    assert_eq!(reference, object(&base.clone(), &Target::WINDOWS_X64));
    let longer = |bytes: &[u8]| [bytes, b" "].concat();
    let changed = [
        Inputs {
            registry_minor: base.registry_minor + 1,
            ..base.clone()
        },
        Inputs {
            symbols: vec!["env.readArgs"],
            ..base.clone()
        },
        Inputs {
            launch_record: longer(&base.launch_record),
            ..base.clone()
        },
        Inputs {
            origins: longer(&base.origins),
            ..base.clone()
        },
        Inputs {
            origins_digest: format!("{} ", base.origins_digest),
            ..base.clone()
        },
    ];
    for inputs in &changed {
        assert_ne!(
            reference,
            object(inputs, &Target::WINDOWS_X64),
            "{inputs:?}"
        );
    }
    let [windows, linux, macos] = TARGETS.map(|target| object(&base, &target));
    assert_eq!(windows, reference);
    assert!(windows != linux && linux != macos && macos != windows);
}

#[test]
fn an_unsupported_triple_is_an_error() {
    for triple in [
        "x86_64-apple-darwin",
        "aarch64-unknown-linux-gnu",
        "i686-pc-windows-msvc",
        "",
    ] {
        assert_eq!(
            Target::new(triple),
            Err(EmitError::UnsupportedTarget(triple.to_owned()))
        );
    }
    for triple in vibra_codegen::SUPPORTED_TRIPLES {
        assert_eq!(Target::new(triple).expect("supported").triple(), *triple);
    }
}

/// Changing the first list shifts the data id used by later functions. Adding
/// a function shifts every imported routine. Change a literal in the middle
/// batch independently of either shift.
#[test]
fn cached_batches_match_clean_bytes_after_edits_and_renumbering() {
    use vibra_exec::ObjectKind;
    let make = |count: usize, reverse: bool, literal: u64| {
        programs::program(
            (0..count)
                .map(|n| {
                    let cells = if reverse && n == 0 { [1, 0] } else { [0, 1] };
                    let value = if n == 70 { literal } else { 1 };
                    programs::function(
                        &format!("step{n}"),
                        0,
                        false,
                        3,
                        vec![programs::block(
                            vec![
                                programs::scalar(0, value),
                                programs::scalar(1, 2),
                                programs::build(2, ObjectKind::Tuple, 0, &cells),
                            ],
                            programs::ret(2),
                        )],
                    )
                })
                .collect(),
        )
    };
    let versions = [
        make(131, false, 1),
        make(131, false, 2),
        make(131, true, 2),
        make(132, true, 2),
    ];
    vibra_codegen::with_function_cache(|| {
        for target in TARGETS {
            for i in [0, 0, 1, 2, 3, 0] {
                let program = &versions[i];
                let proof = verified(program).unwrap();
                let metadata = inputs(program);
                let (serial, _) =
                    vibra_codegen::emit_with_listing(proof, &target, &metadata)
                        .unwrap();
                let cached = emit(proof, &target, &metadata).unwrap();
                assert_eq!(cached, serial, "version {i} on {}", target.triple());
            }
        }
    });
}

#[test]
fn cached_functions_still_require_current_metadata_and_host_coverage() {
    let program = programs::host_transfers();
    let proof = verified(&program).unwrap();
    let base = inputs(&program);
    let mut changed = base.clone();
    changed.launch_record.push(b' ');
    let mut missing = base.clone();
    missing.symbols.clear();
    for target in TARGETS {
        let reference = emit(proof, &target, &base).unwrap();
        let updated = emit(proof, &target, &changed).unwrap();
        assert_ne!(reference, updated);
        let error = emit(proof, &target, &missing).unwrap_err();
        assert!(matches!(error, EmitError::UnlistedOperation(_)));
        vibra_codegen::with_function_cache(|| {
            assert_eq!(emit(proof, &target, &base).unwrap(), reference);
            assert_eq!(emit(proof, &target, &changed).unwrap(), updated);
            assert_eq!(emit(proof, &target, &missing), Err(error));
            assert_eq!(emit(proof, &target, &base).unwrap(), reference);
        });
    }
}

#[test]
fn replay_rebinds_a_routine_shifted_by_an_earlier_import() {
    let make = |extra: bool| {
        programs::program(
            (0..3)
                .map(|index| {
                    let mut steps = vec![programs::scalar(0, 7)];
                    if extra && index == 0 {
                        steps.insert(0, vibra_exec::Inst::Reduce);
                    }
                    programs::function(
                        &format!("f{index}"),
                        0,
                        false,
                        1,
                        vec![programs::block(steps, programs::ret(0))],
                    )
                })
                .collect(),
        )
    };
    for target in TARGETS {
        vibra_codegen::with_function_cache(|| {
            for extra in [false, false, true, true, false] {
                let p = make(extra);
                let proof = verified(&p).unwrap();
                let metadata = inputs(&p);
                let (serial, _) =
                    vibra_codegen::emit_with_listing(proof, &target, &metadata)
                        .unwrap();
                assert_eq!(emit(proof, &target, &metadata).unwrap(), serial);
            }
        });
    }
}
