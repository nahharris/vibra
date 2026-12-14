//! The exported surface: symbol hygiene, the descriptor's layout, the launcher
//! profiles, and what the sources of the native crates may not hold.

use std::mem::{offset_of, size_of};
use std::path::{Path, PathBuf};

use vibra_diagnostics::DiagnosticCode;
use vibra_ir::Trap;
use vibra_nexus::{Outcome, UNBOUNDED};
use vibra_nexus_bridge::{
    EXIT_TRAP, ROUTINES, SYSTEM_MEMORY_LIMIT, VibraConstant, VibraFunction, VibraParam,
    VibraProgram, VibraTable, launch,
};

use crate::fixture::{self, Fixture, LIMIT, Refusing, run_bridge};

fn sources() -> Vec<(PathBuf, String)> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            (path, text)
        })
        .collect()
}

/// Every Rust source below the `src` of the workspace crate `name`, with its
/// text.
fn crate_sources(name: &str) -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }
    let crates = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let mut found = Vec::new();
    walk(&crates.join(name).join("src"), &mut found);
    assert!(!found.is_empty(), "{name} has no sources");
    found.sort();
    found
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(&path).unwrap();
            (path, text)
        })
        .collect()
}

/// The lines of `source` that are not comments, each without its trailing
/// comment, with their numbers.
fn code_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim_start().starts_with("//"))
        .map(|(index, line)| (index + 1, line.split("//").next().unwrap_or(line)))
}

/// The names of the items the sources export with `no_mangle`.
fn exported(source: &str) -> Vec<String> {
    let lines = source.lines().collect::<Vec<_>>();
    let mut names = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if line.trim() != "#[unsafe(no_mangle)]" {
            continue;
        }
        let item = lines[index + 1..]
            .iter()
            .find(|line| line.contains("fn ") || line.contains("static "))
            .expect("an item after no_mangle");
        let name = item
            .split("fn ")
            .nth(1)
            .or_else(|| item.split("static ").nth(1))
            .unwrap()
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap();
        names.push(name.to_owned());
    }
    names
}

#[test]
fn the_routine_table_is_the_set_of_exported_symbols() {
    let mut in_sources = sources()
        .iter()
        .flat_map(|(_, source)| exported(source))
        .collect::<Vec<_>>();
    in_sources.sort();
    let mut table = ROUTINES
        .iter()
        .map(|routine| routine.name.to_owned())
        .collect::<Vec<_>>();
    table.sort();
    let launcher = in_sources.iter().position(|name| name == "main").unwrap();
    assert_eq!(
        in_sources.remove(launcher),
        "main",
        "the launcher is the one export that is not a routine"
    );
    assert_eq!(in_sources, table);
    for routine in ROUTINES {
        assert!(routine.name.starts_with("nexus_"), "{}", routine.name);
        assert!(
            routine.signature.contains(&format!(" {}(", routine.name)),
            "{}",
            routine.signature
        );
    }
    let mut unique = table.clone();
    unique.dedup();
    assert_eq!(unique, table, "no routine is listed twice");
}

/// The methods of the context each exported routine of `source` calls on its
/// session, in the order it first calls them, by routine.
fn routine_methods(source: &str) -> Vec<(String, Vec<String>)> {
    let code = code_lines(source)
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n");
    code.split("#[unsafe(no_mangle)]")
        .skip(1)
        .map(|item| {
            let name = item
                .split("fn ")
                .nth(1)
                .and_then(|rest| rest.split('(').next())
                .expect("a function after no_mangle");
            // The item ends at the first brace that closes at the margin.
            let body = item.split("\n}").next().unwrap_or(item);
            (name.trim().to_owned(), context_calls(body, "session.ctx."))
        })
        .collect()
}

/// The methods called on `receiver` in `code`, each once, in the order of
/// their first call. A call may be broken over lines.
fn context_calls(code: &str, receiver: &str) -> Vec<String> {
    let dense = code.split_whitespace().collect::<String>();
    let mut methods = Vec::<String>::new();
    for call in dense.split(receiver).skip(1) {
        let method = call
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .next()
            .unwrap_or_default()
            .to_owned();
        if !methods.contains(&method) {
            methods.push(method);
        }
    }
    methods
}

/// Each routine performs its instruction or transfer through the methods of
/// the context its entry of `ROUTINES` names, and through no other: the list
/// the generator's routine table is compared with is the truth of the source.
#[test]
fn each_routine_calls_the_methods_its_entry_names() {
    let (_, source) = sources()
        .into_iter()
        .find(|(path, _)| path.file_name().is_some_and(|name| name == "routines.rs"))
        .expect("the routines' source");
    let listed = |routines: &[vibra_nexus_bridge::Routine]| {
        routines
            .iter()
            .map(|routine| {
                let methods = routine.methods.iter().map(|method| (*method).to_owned());
                (routine.name.to_owned(), methods.collect::<Vec<_>>())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(routine_methods(&source), listed(ROUTINES));
    for routine in ROUTINES {
        assert!(!routine.methods.is_empty(), "{}", routine.name);
    }

    // Outside the routines, the session reaches the context only to check an
    // argument: it reads the running function and a slot, and records the
    // defect.
    let helpers = code_lines(&source)
        .map(|(_, code)| code)
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        context_calls(&helpers, "self.ctx."),
        ["trap", "function", "slot"]
    );

    // The comparison sees a routine that calls another method than its entry
    // names, and an entry that names another method than its routine calls.
    let altered = source.replace(
        "session.ctx.copy(dst, src)?;",
        "session.ctx.move_slot(dst, src)?;",
    );
    assert_ne!(altered, source);
    assert_ne!(routine_methods(&altered), listed(ROUTINES));
    let mut renamed = ROUTINES.to_vec();
    let copy = renamed
        .iter_mut()
        .find(|routine| routine.name == "nexus_copy")
        .expect("the routine");
    copy.methods = &["move_slot"];
    assert_ne!(routine_methods(&source), listed(&renamed));
}

#[test]
fn nothing_but_the_routines_and_main_is_exported() {
    for (path, source) in sources() {
        assert!(
            !source.contains("export_name"),
            "{} exports by another name",
            path.display()
        );
        assert!(
            !source.contains("#[no_mangle]"),
            "{} uses the pre-2024 attribute",
            path.display()
        );
    }
}

#[test]
fn the_descriptor_has_the_documented_layout() {
    assert_eq!(size_of::<VibraTable<u8>>(), 16);
    assert_eq!(offset_of!(VibraTable<u8>, len), 8);

    assert_eq!(size_of::<VibraProgram>(), 192);
    assert_eq!(offset_of!(VibraProgram, abi), 0);
    assert_eq!(offset_of!(VibraProgram, registry_major), 4);
    assert_eq!(offset_of!(VibraProgram, registry_minor), 8);
    assert_eq!(offset_of!(VibraProgram, entry), 12);
    assert_eq!(offset_of!(VibraProgram, function_count), 16);
    assert_eq!(offset_of!(VibraProgram, block_count), 24);
    assert_eq!(offset_of!(VibraProgram, functions), 32);
    assert_eq!(offset_of!(VibraProgram, globals), 48);
    assert_eq!(offset_of!(VibraProgram, constants), 64);
    assert_eq!(offset_of!(VibraProgram, symbols), 80);
    assert_eq!(offset_of!(VibraProgram, triple), 96);
    assert_eq!(offset_of!(VibraProgram, baseline), 112);
    assert_eq!(offset_of!(VibraProgram, origins_digest), 128);
    assert_eq!(offset_of!(VibraProgram, origins), 144);
    assert_eq!(offset_of!(VibraProgram, launch_record), 160);
    assert_eq!(offset_of!(VibraProgram, params), 176);
    assert_eq!(size_of::<VibraFunction>(), 24);
    assert_eq!(offset_of!(VibraFunction, step), 0);
    assert_eq!(offset_of!(VibraFunction, slots), 8);
    assert_eq!(offset_of!(VibraFunction, params), 12);
    assert_eq!(offset_of!(VibraFunction, env), 16);
    assert_eq!(offset_of!(VibraFunction, blocks), 20);

    assert_eq!(size_of::<VibraConstant>(), 24);
    assert_eq!(offset_of!(VibraConstant, kind), 0);
    assert_eq!(offset_of!(VibraConstant, reserved), 4);
    assert_eq!(offset_of!(VibraConstant, data), 8);

    assert_eq!(size_of::<VibraParam>(), 32);
    assert_eq!(offset_of!(VibraParam, leaf), 0);
    assert_eq!(offset_of!(VibraParam, optional), 16);
    assert_eq!(offset_of!(VibraParam, some), 20);
    assert_eq!(offset_of!(VibraParam, none), 24);
    assert_eq!(offset_of!(VibraParam, reserved), 28);
}

/// Every Rust file below `dir`, with its text.
fn rust_files(dir: &Path, found: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            found.push((path, text));
        }
    }
}

/// 06: "An old descriptor's guessed error-variant flag MUST NOT decide how
/// `ExitCode` behaves." The generator and the bridge hold no such flag, in
/// their sources or in their tests.
#[test]
fn no_error_variant_flag_is_left() {
    // Assembled here, so that this file holds none of them.
    let names = [
        ["entry", "outcome"],
        ["entry_err", "variant"],
        ["result_is", "variant"],
    ]
    .map(|parts| parts.join("_"));
    let flagged = |text: &str| names.iter().any(|name| text.contains(name));
    for name in &names {
        assert!(flagged(&format!("    pub {name}: u32,")), "{name}");
    }
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for name in ["vibra-codegen", "vibra-nexus-bridge"] {
        for part in ["src", "tests"] {
            let mut files = Vec::new();
            rust_files(&crates.join(name).join(part), &mut files);
            assert!(files.len() > 5, "{name}/{part} is not scanned");
            for (path, text) in files {
                assert!(!flagged(&text), "{} names the flag", path.display());
            }
        }
    }
}

#[test]
fn the_launcher_symbol_and_the_wait_status_are_what_the_generator_expects() {
    assert_eq!(vibra_nexus_bridge::PROGRAM_SYMBOL, "vibra_program");
    assert_eq!(vibra_nexus_bridge::STATUS_WAIT, 4);
}

#[cfg(not(feature = "harness"))]
#[test]
fn the_default_launcher_has_no_way_to_select_a_host_world() {
    assert_eq!(vibra_nexus_bridge::entry::PROFILE, "system");
    // The harness module is not compiled, and no source outside it names a
    // host world.
    for (path, source) in sources() {
        let is_harness = path.file_name().is_some_and(|name| name == "harness.rs");
        let code = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>()
            .join("\n");
        if !is_harness {
            assert!(
                !code.contains("HostWorld") && !code.contains("WorldProvider"),
                "{} can select a host world",
                path.display()
            );
        }
    }
}

#[cfg(feature = "harness")]
#[test]
fn the_harness_profile_is_compiled_only_with_its_feature() {
    assert_eq!(vibra_nexus_bridge::entry::PROFILE, "harness");
}

#[cfg(feature = "harness")]
#[test]
fn the_harness_writes_one_observation_document() {
    use vibra_nexus_bridge::harness::launch_harness;

    let fixture = crate::fixture::demo(5, true);
    let descriptor = fixture.descriptor();
    for quota in [u64::MAX, 1] {
        let mut out = Vec::new();
        let mut host = Refusing::default();
        // SAFETY: the fixture owns every table the descriptor addresses.
        let code = unsafe { launch_harness(&descriptor, &mut host, quota, &mut out) };
        assert_eq!(code, 0);
        assert_eq!(host.requests, 0);
        let text = String::from_utf8(out).unwrap();
        assert!(
            text.starts_with(
                "(record outcome: @trapped result: @none trap: @runtime.invalidHostValue origin: 2 counters: (record yields: "
            ),
            "{text}"
        );
        assert_eq!(text.lines().count(), 1);
    }
}

/// 06 Traps: "The observation holds the exact trap code and the source origin
/// record, or no origin when none is known, and every executor MUST agree on
/// them." Native code has the two defect traps and no other: what the
/// runtime records and what the launcher and the harness write for a trap is
/// one of the two codes of the registry, and no source of the native crates
/// spells a runtime atom of its own.
#[test]
fn atk_native_trap_codes_closed() {
    // The two codes of the registry, as the runtime chapter spells them.
    let registry = [
        (
            Trap::InvalidCheckedProgram,
            DiagnosticCode::RuntimeInvalidCheckedProgram,
            "@runtime.invalidCheckedProgram",
        ),
        (
            Trap::InvalidHostValue,
            DiagnosticCode::RuntimeInvalidHostValue,
            "@runtime.invalidHostValue",
        ),
    ];
    assert_eq!(Trap::ALL, registry.map(|(trap, _, _)| trap));
    for (trap, code, atom) in registry {
        assert_eq!(code.as_atom(), atom);

        // The runtime records the trap the program named, whose atom is the
        // registry's.
        let ran = run_bridge(&fixture::entry_trap(trap), LIMIT, UNBOUNDED);
        let Outcome::Trapped(recorded) = ran.outcome else {
            panic!("expected a trap, got {:?}", ran.outcome);
        };
        assert_eq!((recorded.trap, recorded.origin), (trap, 1));
        assert_eq!(recorded.trap.atom(), atom);

        // The launcher writes that atom, with the origin when there is one.
        // A fixture sets the thread's inputs of its step functions, so each
        // is built just before its launch.
        type Build = fn(Trap) -> Fixture;
        let launches: [(Build, String); 2] = [
            (
                fixture::entry_trap,
                format!("{atom} at app/main.vib:3..9\n"),
            ),
            (fixture::entry_trap_without_origin, format!("{atom}\n")),
        ];
        for (build, line) in launches {
            let fixture = build(trap);
            let descriptor = fixture.descriptor();
            let mut stderr = Vec::new();
            // SAFETY: the fixture owns every table the descriptor addresses.
            let status = unsafe {
                launch(
                    &descriptor,
                    &mut Refusing::default(),
                    SYSTEM_MEMORY_LIMIT,
                    &mut stderr,
                )
            };
            assert_eq!(status, EXIT_TRAP);
            assert_eq!(String::from_utf8(stderr).unwrap(), line);
        }

        // The harness writes it in its observation.
        #[cfg(feature = "harness")]
        {
            let fixture = fixture::entry_trap(trap);
            let descriptor = fixture.descriptor();
            let mut out = Vec::new();
            // SAFETY: as above.
            unsafe {
                vibra_nexus_bridge::harness::launch_harness(
                    &descriptor,
                    &mut Refusing::default(),
                    UNBOUNDED,
                    &mut out,
                )
            };
            let text = String::from_utf8(out).unwrap();
            assert!(
                text.starts_with(&format!(
                    "(record outcome: @trapped result: @none trap: {atom} origin: 1 "
                )),
                "{text}"
            );
        }
    }

    // The trap type of `vibra-ir` is the one place a runtime atom is written:
    // no source of the runtime, the stepper, the bridge and its launcher, the
    // generator, or the build driver spells one.
    for name in [
        "vibra-nexus",
        "vibra-nexus-eval",
        "vibra-nexus-bridge",
        "vibra-codegen",
        "vibra-build",
    ] {
        for (path, source) in crate_sources(name) {
            for (index, line) in source.lines().enumerate() {
                assert!(
                    !line.contains("@runtime."),
                    "{}:{} spells a runtime atom; a trap's atom is `vibra_ir::Trap::atom`",
                    path.display(),
                    index + 1
                );
            }
        }
    }
}

/// Only `Context::host` dispatches and commits. The bridge has no host routine.
#[test]
fn a_host_request_is_made_in_one_place() {
    let names = ROUTINES
        .iter()
        .map(|routine| routine.name)
        .collect::<Vec<_>>();
    assert_eq!(
        names,
        [
            "nexus_call",
            "nexus_call_value",
            "nexus_tail_call",
            "nexus_tail_call_value",
            "nexus_await",
            "nexus_tail_await",
            "nexus_ret",
            "nexus_global",
            "nexus_trap",
            "nexus_scalar",
            "nexus_constant",
            "nexus_copy",
            "nexus_move",
            "nexus_drop",
            "nexus_op",
            "nexus_intrinsic",
            "nexus_build",
            "nexus_cell",
            "nexus_variant",
            "nexus_function",
            "nexus_plan",
            "nexus_branch",
            "nexus_switch",
        ]
    );
    for routine in ROUTINES {
        assert!(
            !routine.name.contains("host") && !routine.signature.contains("symbol"),
            "{} is a host routine",
            routine.name
        );
    }

    const METHODS: [&str; 4] = [".host(", ".commit(", ".narrow(", ".test_world("];
    let mut calls = Vec::new();
    let mut held = Vec::new();
    let mut definitions = 0;
    for name in ["vibra-nexus", "vibra-nexus-bridge"] {
        for (path, source) in crate_sources(name) {
            let context = name == "vibra-nexus" && path.ends_with("context.rs");
            let mut inside = false;
            for (number, code) in code_lines(&source) {
                if context && code.contains("fn host(") {
                    assert!(code.starts_with("    pub fn host("));
                    definitions += 1;
                    inside = true;
                }
                // The closing brace of the method is at the same indentation
                // as its signature. Nested blocks close farther in.
                if inside && code.trim_end() == "    }" {
                    inside = false;
                }
                if name == "vibra-nexus" && !inside && code.contains("broker") {
                    assert!(context, "{}:{number} accesses the host", path.display());
                    held.push(code.trim().to_owned());
                }
                for method in METHODS {
                    for _ in code.match_indices(method) {
                        assert!(inside, "{}:{number} calls `{method}`", path.display());
                        calls.push(method);
                    }
                }
            }
            assert!(!inside, "no end of Context::host");
        }
    }
    assert_eq!(definitions, 1);
    assert_eq!(calls, [".host(", ".commit("]);
    assert_eq!(
        held,
        ["broker: &'h mut dyn HostContext,", "broker: host,"],
        "the context accesses its host outside the transfer"
    );
}

/// Row I11: the bridge passes the `HostContext` of its caller and is no
/// authority of its own. Its source, tests aside, holds no implementation of
/// the trait.
#[test]
fn the_bridge_holds_no_authority() {
    for (path, source) in crate_sources("vibra-nexus-bridge") {
        let mentions = code_lines(&source)
            .filter(|(_, code)| code.contains("HostContext"))
            .collect::<Vec<_>>();
        for (number, code) in mentions {
            // The trait is named to be imported and to type the context a
            // caller gives, never to be implemented.
            let code = code.trim();
            assert!(
                code == "use vibra_ir::authority::HostContext;"
                    || code == "host: &mut dyn HostContext,",
                "{}:{number} names `HostContext` otherwise: `{code}`",
                path.display()
            );
        }
        assert!(
            code_lines(&source).all(|(_, code)| !code.contains("HostContext for")),
            "{} implements `HostContext`",
            path.display()
        );
    }
}

/// The code lines of `source` that call what pushes the frame of an entry,
/// with their numbers: `enter`, the one transfer of the context that does, by
/// method or by path, and `start`, the name a code gives a method that calls
/// it.
fn entry_pushes(source: &str) -> Vec<(usize, String)> {
    let calls = ["enter", "start"]
        .iter()
        .flat_map(|name| [format!(".{name}("), format!("::{name}(")])
        .collect::<Vec<_>>();
    code_lines(source)
        .filter(|(_, code)| calls.iter().any(|call| code.contains(call.as_str())))
        .map(|(number, code)| (number, code.trim().to_owned()))
        .collect()
}

/// Architecture, row I1: "The stepper and generated code perform each
/// instruction through one context method". The entry is entered through one
/// too: nothing of the bridge, its launcher, its harness, or its tests pushes
/// the frame of an entry. `vibra_nexus::entry::Run` does, in one line, for
/// generated code and for the stepper alike.
#[test]
fn one_entry_path() {
    // The scan sees a push, by method, by path, and through a `start`. The
    // lines are assembled here so that this file holds none.
    let push = |receiver: &str, name: &str, rest: &str| {
        format!("    {receiver}{name}{rest}\n")
    };
    let pushing = [
        push("ctx.", "enter", "(self.entry, self.slots)?;"),
        push("Context::", "enter", "(&mut ctx, 0, 4)?;"),
        push("code.", "start", "(&mut ctx).expect(\"room\");"),
        push("Evaluator::", "start", "(&code, &mut ctx)?;"),
    ];
    for line in &pushing {
        assert_eq!(entry_pushes(line).len(), 1, "the scan misses `{line}`");
    }
    // It does not take the run of an entry, or a comment, for a push.
    let quiet = [
        push("run.", "enter_in", "(&mut ctx, bindings)"),
        push("code.", "entry", "(quota, limit)"),
        push("// ctx.", "enter", "(0, 4)"),
    ];
    for line in &quiet {
        assert!(entry_pushes(line).is_empty(), "the scan flags `{line}`");
    }

    // The bridge: its source, and the tests that stand in for its callers.
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("it");
    let mut scanned = crate_sources("vibra-nexus-bridge");
    for entry in std::fs::read_dir(tests).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        scanned.push((path, text));
    }
    let names = scanned
        .iter()
        .map(|(path, _)| path.file_name().unwrap().to_str().unwrap().to_owned())
        .collect::<Vec<_>>();
    for file in [
        "generated.rs",
        "launcher.rs",
        "harness.rs",
        "fixture.rs",
        "stepper.rs",
        "misuse.rs",
    ] {
        assert!(
            names.iter().any(|name| name == file),
            "{file} is not scanned"
        );
    }
    for (path, source) in &scanned {
        let found = entry_pushes(source);
        assert!(
            found.is_empty(),
            "{} pushes the frame of an entry, which only `vibra_nexus::entry::Run` does: {found:?}",
            path.display()
        );
    }

    // The one push is `Run`'s: the scan finds it there, once, outside the
    // tests of that module.
    let (_, run) = crate_sources("vibra-nexus")
        .into_iter()
        .find(|(path, _)| path.file_name().is_some_and(|name| name == "entry.rs"))
        .expect("the source of `Run`");
    let code = run.split("#[cfg(test)]").next().unwrap();
    let pushes = entry_pushes(code);
    assert_eq!(pushes.len(), 1, "{pushes:?}");
    assert!(
        pushes[0].1.starts_with(push("ctx.", "enter", "(").trim()),
        "{pushes:?}"
    );
}

/// The patterns of the workspace's ambient-read scan
/// (`crates/vibra-conformance/tests/it/ambient_reads.rs`), restated.
const AMBIENT_PATTERNS: &[&str] = &[
    "std::fs",
    "fs::",
    "File::open",
    "File::create",
    "read_dir(",
    "std::env",
    "env::var",
    "env::args",
    "env::current_dir",
    "SystemTime",
    "Instant::now",
    "std::time::Instant",
    "UNIX_EPOCH",
    "getrandom",
    "RandomState",
    "std::io::stdin",
    "io::stdin(",
    "io::stdout(",
    "io::stderr(",
    "std::process",
    "println!",
    "eprintln!",
    "print!(",
    "eprint!(",
];

/// The crate is exempt from the workspace scan as a whole, because its
/// launcher entry writes to the standard error of the process. These files
/// must stay clean of it.
#[test]
fn only_the_launcher_entry_reads_the_process() {
    for file in [
        "routines.rs",
        "admission.rs",
        "generated.rs",
        "abi.rs",
        "launcher.rs",
        "harness.rs",
        "lib.rs",
    ] {
        let (_, source) = sources()
            .into_iter()
            .find(|(path, _)| path.file_name().is_some_and(|name| name == file))
            .unwrap();
        for (index, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            let code = line.split("//").next().unwrap_or(line);
            for pattern in AMBIENT_PATTERNS {
                assert!(
                    !code.contains(pattern),
                    "{file}:{} names `{pattern}`; only entry.rs may read the process",
                    index + 1
                );
            }
        }
    }
}
