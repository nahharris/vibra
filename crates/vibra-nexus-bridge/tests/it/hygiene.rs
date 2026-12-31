//! The exported surface: symbol hygiene, the descriptor's layout, the launcher
//! profiles, and what the sources of the native crates may not hold.

use std::mem::{align_of, offset_of, size_of};
use std::path::{Path, PathBuf};

use vibra_diagnostics::DiagnosticCode;
use vibra_host::exit::RuntimeEnding;
use vibra_ir::Trap;
use vibra_nexus::{Outcome, UNBOUNDED};
use vibra_nexus_bridge::{
    ROUTINES, VibraConstant, VibraFunction, VibraImplementation, VibraParam,
    VibraProgram, VibraTable, VibraType, exit_status,
};

use crate::fixture::{self, Fixture, LIMIT, run_bridge};
use crate::launch::{Profile, Script, launched, profiles};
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
    // The exports that are no routine: the launcher, and the mark of the
    // archive of each profile.
    for name in [
        "main",
        "vibra_archive_system",
        "vibra_archive_harness",
        "vibra_dev_launch",
    ] {
        let found = in_sources.iter().position(|export| export == name);
        in_sources.remove(found.unwrap_or_else(|| panic!("no export `{name}`")));
    }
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

/// The name each exported routine of `source` gives for its place in the
/// table, by routine.
fn counted_as(source: &str) -> Vec<(String, Vec<String>)> {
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
            let body = item.split("\n}").next().unwrap_or(item);
            let given = body
                .split("position(\"")
                .skip(1)
                .filter_map(|rest| rest.split('"').next())
                .map(str::to_owned)
                .collect();
            (name.trim().to_owned(), given)
        })
        .collect()
}

/// Each routine counts its calls under its own name.
#[test]
fn each_routine_is_counted_as_itself() {
    let (_, source) = sources()
        .into_iter()
        .find(|(path, _)| path.file_name().is_some_and(|name| name == "routines.rs"))
        .expect("the routines' source");
    let itself = ROUTINES
        .iter()
        .map(|routine| (routine.name.to_owned(), vec![routine.name.to_owned()]))
        .collect::<Vec<_>>();
    assert_eq!(counted_as(&source), itself);

    let altered =
        source.replace("position(\"nexus_copy\")", "position(\"nexus_call\")");
    assert_ne!(altered, source);
    assert_ne!(counted_as(&altered), itself);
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

    assert_eq!(size_of::<VibraProgram>(), 256);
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
    assert_eq!(offset_of!(VibraProgram, types), 192);
    assert_eq!(offset_of!(VibraProgram, type_components), 208);
    assert_eq!(offset_of!(VibraProgram, implementations), 224);
    assert_eq!(offset_of!(VibraProgram, implementation_words), 240);

    assert_eq!(size_of::<VibraImplementation>(), 32);
    assert_eq!(align_of::<VibraImplementation>(), 4);
    assert_eq!(offset_of!(VibraImplementation, interface), 0);
    assert_eq!(offset_of!(VibraImplementation, binders), 4);
    assert_eq!(offset_of!(VibraImplementation, receiver), 8);
    assert_eq!(offset_of!(VibraImplementation, first), 12);
    assert_eq!(offset_of!(VibraImplementation, arguments), 16);
    assert_eq!(offset_of!(VibraImplementation, choices), 20);
    assert_eq!(offset_of!(VibraImplementation, members), 24);
    assert_eq!(offset_of!(VibraImplementation, reserved), 28);

    assert_eq!(size_of::<VibraType>(), 16);
    assert_eq!(align_of::<VibraType>(), 4);
    assert_eq!(offset_of!(VibraType, form), 0);
    assert_eq!(offset_of!(VibraType, head), 4);
    assert_eq!(offset_of!(VibraType, first), 8);
    assert_eq!(offset_of!(VibraType, count), 12);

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

/// The code lines of `source` that name the harness and are compiled without
/// its feature. A `#[cfg(feature = "harness")]` covers the item or the
/// statement after it, up to the line that ends it at the same indentation.
fn ungated(source: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut gate = None;
    for (_, code) in code_lines(source) {
        let indent = code.len() - code.trim_start().len();
        if code.trim() == "#[cfg(feature = \"harness\")]" {
            gate = Some(indent);
            continue;
        }
        if let Some(gated) = gate {
            if indent <= gated && code.trim_end().ends_with([';', '}']) {
                gate = None;
            }
            continue;
        }
        // The name of the profile in `entry::PROFILE` is a text.
        let names = code.replace("\"harness\"", "").to_lowercase();
        if names.contains("harness") && !code.contains("#[cfg(not(") {
            found.push(code.trim().to_owned());
        }
    }
    found
}

/// The parameters of the function `name` of `source`, as written.
fn parameters(source: &str, name: &str) -> Vec<String> {
    let start = source.find(&format!("fn {name}(")).expect("the function");
    let list = source[start..].split_once('(').unwrap().1;
    let list = list.split_once("\n)").expect("a list over lines").0;
    list.lines()
        .map(|line| line.trim().trim_end_matches(',').to_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

/// 06 Native execution: "A separate test archive may provide a harness
/// profile, with deterministic worlds and a versioned observation document."
/// The `system` profile has no item of it and no way to take a world, a quota,
/// or a limit.
#[test]
fn atk_native_profile_separate() {
    let profile = if cfg!(feature = "harness") {
        "harness"
    } else {
        "system"
    };
    assert_eq!(vibra_nexus_bridge::entry::PROFILE, profile);
    for (path, source) in sources() {
        if path.ends_with("harness.rs") {
            continue;
        }
        let file = path.display();
        assert_eq!(ungated(&source), Vec::<String>::new(), "{file}");
        for (number, code) in code_lines(&source) {
            for name in ["HostWorld", "WorldDriver", "decode_world", "Watched"] {
                assert!(!code.contains(name), "{file}:{number} names `{name}`");
            }
        }
    }
    let launcher = include_str!("../../src/launcher.rs");
    assert_eq!(
        parameters(launcher, "launch_system"),
        [
            "program: *const VibraProgram",
            "arguments: impl FnOnce() -> Vec<OsString>",
            "stderr: &mut dyn Write",
        ]
    );
    // The scan sees an item that lost its gate, and one after a gated item.
    assert_eq!(ungated("pub mod harness;"), ["pub mod harness;"]);
    let gated = "#[cfg(feature = \"harness\")]\npub mod harness;\n";
    assert!(ungated(gated).is_empty());
    assert_eq!(
        ungated(&format!("{gated}use harness::x;")),
        ["use harness::x;"]
    );
}

/// 06: "Nothing numbers origins." Neither the harness nor this file holds the
/// unversioned record the harness once wrote, or an origin as a bare number.
#[test]
fn no_unversioned_record_or_numbered_origin_is_left() {
    // Assembled here, so that this file holds none of them.
    let record = ["(", "record "].concat();
    let label = ["ori", "gin:"].concat();
    let numbered = |text: &str| {
        text.split(&label).skip(1).any(|rest| {
            rest.trim_start()
                .starts_with(|first: char| first.is_ascii_digit() || first == '{')
        })
    };
    let flagged = |text: &str| text.contains(&record) || numbered(text);
    assert!(flagged(&format!("{record}outcome: @trapped")));
    assert!(flagged(&format!("trap = @code {label} 2 live")));
    assert!(flagged(&format!("{label} {{origin}}")));
    assert!(!flagged("the origin is app/main.vib:3..9"));
    for (name, source) in [
        ("harness.rs", include_str!("../../src/harness.rs")),
        ("hygiene.rs", include_str!("hygiene.rs")),
    ] {
        for (index, line) in source.lines().enumerate() {
            assert!(!flagged(line), "{name}:{} has one: {line}", index + 1);
        }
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

        // Each profile writes that atom, with the origin when there is one.
        // A fixture sets the thread's inputs of its step functions, so each
        // is built just before its launch.
        type Build = fn(Trap) -> Fixture;
        let launches: [(Build, Option<&str>); 2] = [
            (fixture::entry_trap, Some("app/main.vib:3..9")),
            (fixture::entry_trap_without_origin, None),
        ];
        for profile in profiles() {
            for (build, location) in launches {
                let seen = launched(profile, &build(trap), Script::Faithful);
                assert_eq!(exit_status(&seen.exit), RuntimeEnding::DefectTrap.status());
                let [line] = seen.lines.as_slice() else {
                    panic!("{:?}", seen.lines);
                };
                assert!(line.starts_with(&format!("{atom} ")), "{line}");
                // Whatever the message repeats, it names no other code.
                let named = line.matches("@runtime").count();
                assert_eq!(named, line.matches(atom).count(), "{line}");
                match location {
                    Some(location) => {
                        assert!(line.ends_with(&format!(" {location}")), "{line}");
                    }
                    None => assert!(!line.contains(".."), "{line}"),
                }
                // The harness's document has the atom as its trap's code.
                let code = format!("trap = {{trapCode = {atom}");
                let documents = usize::from(profile != Profile::System);
                assert_eq!(seen.stdout.matches(&code).count(), documents);
            }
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

/// Only `Context::host` dispatches and commits. The bridge has one host routine,
/// `nexus_host`, which calls that method of the context and no method of a
/// `HostContext`.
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
            "nexus_host",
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
            "nexus_type",
            "nexus_instantiate",
            "nexus_branch",
            "nexus_switch",
            "nexus_select",
            "nexus_sealed",
            "nexus_world",
            "nexus_reduce",
        ]
    );
    let hosts = ROUTINES
        .iter()
        .filter(|routine| {
            routine.name.contains("host") || routine.methods.contains(&"host")
        })
        .map(|routine| (routine.name, routine.methods))
        .collect::<Vec<_>>();
    assert_eq!(hosts, [("nexus_host", &["host"][..])]);
    for routine in ROUTINES {
        assert!(
            !routine.signature.contains("symbol"),
            "{} names an operation by its symbol",
            routine.name
        );
    }

    // In the bridge `session.ctx` is the context, and its `host` the transfer.
    // The same method on anything else is a request of a `HostContext`.
    let transfer = |crate_name: &str, before: &str, method: &str| {
        crate_name == "vibra-nexus-bridge"
            && method == ".host("
            && before.trim() == "session.ctx"
    };
    assert!(transfer(
        "vibra-nexus-bridge",
        "        session.ctx",
        ".host("
    ));
    for (crate_name, before, method) in [
        ("vibra-nexus-bridge", "        host", ".host("),
        ("vibra-nexus-bridge", "        self.host", ".host("),
        ("vibra-nexus-bridge", "        session.host", ".host("),
        ("vibra-nexus-bridge", "        session.ctx", ".commit("),
        ("vibra-nexus-bridge", "", ".host("),
        ("vibra-nexus", "        session.ctx", ".host("),
    ] {
        assert!(!transfer(crate_name, before, method), "{before}{method}");
    }
    let mut transfers = Vec::new();
    let mut sessions = Vec::new();

    const METHODS: [&str; 5] = [
        ".host(",
        ".host_with_budget(",
        ".commit(",
        ".narrow(",
        ".test_world(",
    ];
    let mut calls = Vec::new();
    let mut held = Vec::new();
    let mut definitions = 0;
    for name in ["vibra-nexus", "vibra-nexus-bridge"] {
        for (path, source) in crate_sources(name) {
            let context = name == "vibra-nexus" && path.ends_with("context.rs");
            let mut inside = false;
            for (number, code) in code_lines(&source) {
                if context
                    && (code.contains("fn host(")
                        || code.contains("fn world_member(")
                        || code.contains("fn narrow_grant("))
                {
                    assert!(
                        code.starts_with("    pub fn ")
                            || code.starts_with("    pub(crate) fn narrow_grant(")
                    );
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
                if name == "vibra-nexus-bridge" && code.contains(" ctx: &") {
                    sessions.push(code.trim().to_owned());
                }
                for method in METHODS {
                    for (at, _) in code.match_indices(method) {
                        if transfer(name, &code[..at], method) {
                            assert!(
                                path.ends_with("routines.rs"),
                                "{}",
                                path.display()
                            );
                            transfers.push(code.trim().to_owned());
                            continue;
                        }
                        assert!(inside, "{}:{number} calls `{method}`", path.display());
                        calls.push(method);
                    }
                }
            }
            assert!(!inside, "no end of Context::host");
        }
    }
    assert_eq!(definitions, 3);
    assert_eq!(
        calls,
        [".narrow(", ".test_world(", ".host_with_budget(", ".commit("]
    );
    assert_eq!(
        transfers,
        ["session.ctx.host(op, grant, args, shape, dst, resume)?;"]
    );
    assert!(
        sessions.contains(&"pub(crate) ctx: &'a mut Context<'h>,".to_owned()),
        "the session's `ctx` is the context: {sessions:?}"
    );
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

/// The places of `source` that name the process, the clock, or the
/// filesystem, as their line and the pattern.
fn ambient(source: &str) -> Vec<(usize, &'static str)> {
    code_lines(source)
        .flat_map(|(number, code)| {
            AMBIENT_PATTERNS
                .iter()
                .filter(move |pattern| code.contains(**pattern))
                .map(move |pattern| (number, *pattern))
        })
        .collect()
}

/// 06 Native execution: "The shipped launcher uses the system profile and the
/// approved binding recipes." Only `entry.rs` names the process, and it gives
/// what it reads to the profile: its own parameters are not read, and the
/// arguments and the streams are arguments of the one call it makes. The
/// harness takes its streams from its caller, so the scan holds of it too.
#[test]
fn atk_native_bridge_no_ambient() {
    let mut scanned = 0;
    for (path, source) in sources() {
        if path.ends_with("entry.rs") {
            continue;
        }
        scanned += 1;
        assert_eq!(ambient(&source), [], "{}", path.display());
    }
    assert!(scanned >= 8, "{scanned} files are scanned");
    // The scan sees a read added to the launcher.
    let launcher = include_str!("../../src/launcher.rs");
    let altered = format!("{launcher}\nfn home() {{ std::env::var(\"HOME\"); }}\n");
    assert!(!ambient(&altered).is_empty());

    let entry = include_str!("../../src/entry.rs");
    let code = code_lines(entry)
        .map(|(_, code)| code.trim())
        .collect::<String>();
    let (_, body) = code.split_once("-> c_int {").expect("the entry");
    // The whole body: the disposition of a broken pipe before anything else, the
    // address of the descriptor, the arguments, and one call in each profile,
    // whose status is the answer.
    let dense = body.split_whitespace().collect::<String>();
    assert_eq!(
        dense,
        concat!(
            "#[cfg(any(target_os=\"linux\",target_os=\"macos\"))]",
            "ignore_broken_pipes();",
            "letprogram=||&rawconstvibra_program;",
            "letarguments=||std::env::args_os().skip(1).collect::<Vec<_>>();",
            "#[cfg(not(feature=\"harness\"))]",
            "letstatus=unsafe{crate::launcher::launch_system(",
            "program(),arguments,&mutstd::io::stderr())};",
            "#[cfg(feature=\"harness\")]",
            "letstatus=crate::harness::on_stack(",
            "&arguments(),&mutstd::io::stderr(),||unsafe{",
            "crate::harness::launch_harness(",
            "program(),&arguments(),&mutstd::io::stdin(),",
            "&mutstd::io::stdout(),&mutstd::io::stderr(),)});",
            "status}",
            "#[cfg(all(feature=\"dev-runtime\",target_os=\"windows\",not(feature=\"harness\")))]",
            "#[unsafe(no_mangle)]",
            "pubunsafeextern\"C\"fnvibra_dev_launch(program:*constcrate::abi::VibraProgram,)->i32{",
            "letstatus=unsafe{crate::launcher::launch_system(",
            "program,||std::env::args_os().skip(1).collect::<Vec<_>>(),",
            "&mutstd::io::stderr(),)};std::process::exit(status)}",
        )
    );
}

/// Count source sites in both profiles, including declarations and attributes.
/// Use file-local ordinals so unrelated line edits do not invalidate the audit.
fn unsafe_sites(file: &str, source: &str) -> Vec<String> {
    code_lines(source)
        .flat_map(|(_, line)| line.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|word| *word == "unsafe")
        .enumerate()
        .map(|(index, _)| format!("{file}#{}", index + 1))
        .collect()
}

#[test]
fn every_bridge_unsafe_site_has_an_audit_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut sites = Vec::new();
    for (path, source) in crate_sources("vibra-nexus-bridge") {
        let file = path
            .strip_prefix(&root)
            .unwrap()
            .to_str()
            .unwrap()
            .replace('\\', "/");
        sites.extend(unsafe_sites(&file, &source));
    }
    let worker = include_str!("../../worker_main.rs");
    assert_eq!(exported(worker), ["main"]);
    assert!(ambient(worker).is_empty());
    sites.extend(unsafe_sites("worker_main.rs", worker));
    let audit = include_str!("../../../../docs/roadmap/v0.0.3/m1/bridge-audit.md");
    let rows: Vec<_> = audit
        .lines()
        .filter_map(|line| {
            let row = line.strip_prefix("| `")?;
            let (site, fields) = row.split_once("` | ")?;
            // The other tables of the audit name no site.
            if !site.contains(".rs#") {
                return None;
            }
            let columns: Vec<_> = fields.trim_end_matches('|').split('|').collect();
            assert_eq!(columns.len(), 4, "{site}");
            assert!(
                columns.iter().all(|field| !field.trim().is_empty()),
                "{site}"
            );
            Some(site)
        })
        .collect();
    assert!(!sites.is_empty());
    assert_eq!(sites, rows);
    sites.extend(unsafe_sites("added.rs", "// unsafe\nunsafe {} unsafe {}"));
    assert_eq!(sites.len(), rows.len() + 2);
    assert_ne!(sites, rows);
}
