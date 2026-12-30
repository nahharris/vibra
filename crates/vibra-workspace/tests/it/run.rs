//! The run of a binary target under a world: selection, the check before
//! admission, startup, the entry's outcome, the streams, and the trace.
//! Expectations come from the runtime chapter, "Entry outcome", "Host world",
//! and "Audit trace", and the tooling chapter's result table. The trap row
//! and the release rows need a driver seam and are unit tests of `run`.

use vibra_workspace::run::{CommandResult, Launch, RunOutcome, run_target};
use vibra_workspace::{HostWorld, MemoryBudget};

use crate::dual_run::{STDOUT, world};
use crate::support::{TempDir, capture};

/// A project of one binary target `@app` rooted at `src/app`.
fn project(effects: &str, grants: &str) -> String {
    format!(
        "{{format = @project.v2 package = {{name = \"hello\" version = \"0.1.0\"}} \
         targets = [{{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
         effects = [{effects}] grants = [{grants}]}}] dependencies = [=]}}"
    )
}

/// An entry `main` with the given parameters, row, `use`s, and body.
fn entry(uses: &[&str], takes: &str, performs: &str, body: &str) -> String {
    let mut text = String::new();
    for path in uses.iter().chain(&["@std.process.ExitCode"]) {
        text.push_str(&format!("use {path} enduse\n\n"));
    }
    text.push_str(&format!(
        "proc main\n  takes {{{takes}}}\n  returns code: ExitCode\n  \
         performs {{{performs}}}\n  do\n{body}endproc\n"
    ));
    text
}

/// `H`: writes `hello\n` and returns `ExitCode(code)`.
fn hello(code: &str) -> String {
    entry(
        &["@std.io.StdoutText"],
        "out: StdoutText",
        "StdoutText",
        &format!(
            "    let _ be await StdoutText.write(out \"hello\\n\") endlet\n    \
             return ExitCode({code})\n"
        ),
    )
}

/// Runs the one binary target of a tree of `document` and `main` under
/// `world`.
fn run_in(
    document: &str,
    main: &str,
    world: &HostWorld,
    budget: MemoryBudget,
) -> RunOutcome {
    let tree = TempDir::project("run", document, &[("src/app/main.vib", main)]);
    let snapshot = capture(tree.path()).expect("the tree captures");
    run_target(
        &snapshot,
        None,
        Launch::World(world),
        budget,
        &vibra_workspace::Expectations::default(),
    )
}

#[test]
fn v2_runtime_run_fresh_world() {
    let rule = |leaf: &str, actions: &str| {
        format!(
            "{{provider = @host.fs.directory resource = {{kind = @fixedPath path = \"data\"}} \
             policy = {{format = @scopePolicy.v1 family = @filesystem expression = {{kind = \
             @fileRule root = {leaf} prefix = [] depth = @tree actions = [{actions}] names = \
             {{kind = @anyName}}}}}} after = []}}"
        )
    };
    let document = project(
        "@std.fs.DirReadText @std.fs.DirWriteText",
        &format!(
            "@reader: {} @writer: {}",
            rule("@reader", "@read"),
            rule("@writer", "@create @replace")
        ),
    );
    let main = entry(
        &[
            "@std.fs.DirReadText",
            "@std.fs.DirWriteText",
            "@std.fs.FsError",
            "@std.fs.RelativePath",
        ],
        "reader: DirReadText writer: DirWriteText",
        "DirReadText DirWriteText",
        "    let Result.ok(value: path) be RelativePath([\"f.txt\"]) endlet\n    \
         let before be await DirReadText.read(reader path) endlet\n    \
         let _ be await DirWriteText.write(writer path \"x\") endlet\n    \
         match before\n      case Result.err(error: FsError.notFound())\n        \
         return ExitCode(0u8)\n      case _\n        return ExitCode(1u8)\n    endmatch\n",
    );
    let shared = world("{format = @hostWorld.v2 directories = [\"/data\"]}");
    for _ in 0..2 {
        let outcome = run_in(&document, &main, &shared, MemoryBudget::DEFAULT);
        assert_eq!(
            outcome.application_code,
            Some(0),
            "the file is absent at start"
        );
    }
}

#[test]
fn v2_runtime_run_target_selection() {
    let target = |name: &str, kind: &str| {
        let entry = if kind == "@bin" {
            format!(
                " entry = {name}.main.main effects = [@std.io.StdoutText] grants = [@out = {STDOUT}]"
            )
        } else {
            String::new()
        };
        format!(
            "{{name = {name} kind = {kind} root = \"src/{}\"{entry}}}",
            name.trim_start_matches('@')
        )
    };
    let document = format!(
        "{{format = @project.v2 package = {{name = \"hello\" version = \"0.1.0\"}} targets = [{} {} {}] \
         dependencies = [=]}}",
        target("@a", "@bin"),
        target("@b", "@bin"),
        target("@c", "@lib")
    );
    let text = hello("0u8");
    let tree = TempDir::project(
        "run",
        &document,
        &[
            ("src/a/main.vib", text.as_str()),
            ("src/b/main.vib", text.as_str()),
            (
                "src/c/lib.vib",
                "fn one returns r: I32 do return 1i32 endfn\n",
            ),
        ],
    );
    let snapshot = capture(tree.path()).expect("the tree captures");
    let world = HostWorld::default();
    let select = |name: Option<&str>| {
        run_target(
            &snapshot,
            name,
            Launch::World(&world),
            MemoryBudget::DEFAULT,
            &vibra_workspace::Expectations::default(),
        )
    };
    for name in [None, Some("@c"), Some("@d")] {
        let outcome = select(name);
        assert_eq!(outcome.result, CommandResult::InvalidInput, "{name:?}");
        assert_eq!(outcome.target, None);
        assert!(outcome.diagnostics.is_empty());
        assert!(outcome.trace.events.is_empty());
    }
    let named = select(Some("@b"));
    assert_eq!(named.result, CommandResult::Ok);
    assert_eq!(named.trace.target.as_deref(), Some("@b"));
}

/// The format atom of the observation, without its version.
const OBSERVATION_ATOM: &str = "@targetRun";

/// The constant of `vibra_host::launch` that holds the atom.
const OBSERVATION_CONSTANT: &str = "TARGET_RUN_FORMAT";

/// The code of one source line: the line without its line comment. A `//`
/// inside a string literal starts no comment.
fn code(line: &str) -> &str {
    let mut in_string = false;
    let mut previous = '\0';
    for (index, character) in line.char_indices() {
        match character {
            '"' if previous != '\\' => in_string = !in_string,
            '/' if previous == '/' && !in_string => return &line[..index - 1],
            _ => {}
        }
        previous = character;
    }
    line
}

/// The code of `source`, one Rust source, outside its comments and its unit
/// tests, line by line. The unit tests are the module under `#[cfg(test)]`,
/// the last item of a source; its other attributes stand between the two.
pub(crate) fn shipped(source: &str) -> Vec<&str> {
    let lines = source.lines().collect::<Vec<_>>();
    let tests = lines.iter().enumerate().position(|(index, line)| {
        *line == "#[cfg(test)]"
            && lines[index + 1..]
                .iter()
                .find(|line| !line.starts_with(['#', ' ', ')']))
                .is_some_and(|line| line.starts_with("mod "))
    });
    lines[..tests.unwrap_or(lines.len())]
        .iter()
        .map(|line| code(line))
        .collect()
}

/// What `source`, one Rust source, says of the observation's format outside
/// its comments and its unit tests: each line of code that holds the atom,
/// and each that names the constant, once per occurrence.
fn format_uses(source: &str) -> (Vec<String>, Vec<String>) {
    let mut atoms = Vec::new();
    let mut names = Vec::new();
    for code in shipped(source) {
        for _ in code.match_indices(OBSERVATION_ATOM) {
            atoms.push(code.trim().to_owned());
        }
        for _ in code.match_indices(OBSERVATION_CONSTANT) {
            names.push(code.trim().to_owned());
        }
    }
    (atoms, names)
}

/// The scan sees the atom and the constant under any spelling of a writer,
/// and not in a comment or a unit test.
#[test]
fn the_writer_scan_reads_code_outside_comments_and_unit_tests() {
    let atom = |line: &str| (vec![line.to_owned()], Vec::new());
    let name = |line: &str| (Vec::new(), vec![line.to_owned()]);
    let neither = || (Vec::new(), Vec::new());
    for (source, uses) in [
        (
            "fields.push(format!(\"format: {}\", TARGET_RUN_FORMAT));\n",
            name("fields.push(format!(\"format: {}\", TARGET_RUN_FORMAT));"),
        ),
        (
            "text.push_str(\"@targetRun.v2\");\n",
            atom("text.push_str(\"@targetRun.v2\");"),
        ),
        (
            "let text = \"{format = @targetRun.v2 result = @command.ok}\";\n",
            atom("let text = \"{format = @targetRun.v2 result = @command.ok}\";"),
        ),
        (
            "let site = \"https://example.test\"; write(\"@targetRun.v2\"); // twice\n",
            atom("let site = \"https://example.test\"; write(\"@targetRun.v2\");"),
        ),
        (
            "pub use vibra_host::launch::{CommandResult, TARGET_RUN_FORMAT};\n",
            name("pub use vibra_host::launch::{CommandResult, TARGET_RUN_FORMAT};"),
        ),
        (
            "/// The canonical text of the `@targetRun.v2` observation.\n\
             //! [`TARGET_RUN_FORMAT`] is the atom.\n\
             let result = 1; // not @targetRun.v2\n",
            neither(),
        ),
        (
            "fn shipped() {}\n\n#[cfg(test)]\nmod tests {\n    \
             const EXPECTED: &str = \"{format = @targetRun.v2}\";\n}\n",
            neither(),
        ),
        (
            "fn shipped() {}\n\n#[cfg(test)]\n#[expect(\n    clippy::panic,\n    \
             reason = \"tests panic\"\n)]\nmod tests {\n    \
             const EXPECTED: &str = \"{format = @targetRun.v2}\";\n}\n",
            neither(),
        ),
        (
            "#[cfg(test)]\nfn only_for_tests() {}\n\n\
             fn shipped() -> &'static str {\n    \"@targetRun.v2\"\n}\n",
            atom("\"@targetRun.v2\""),
        ),
    ] {
        assert_eq!(format_uses(source), uses, "{source}");
    }
}

/// Every Rust source of every crate's `src`, each with its path below the
/// directory of the crates, in the order of the paths.
fn crate_sources() -> Vec<(String, String)> {
    use std::fs;
    use std::path::Path;

    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates");
    let mut pending = fs::read_dir(crates)
        .expect("workspace crates")
        .map(|entry| entry.expect("crate").path().join("src"))
        .filter(|dir| dir.is_dir())
        .collect::<Vec<_>>();
    let mut sources = Vec::new();
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(dir).expect("source directory") {
            let path = entry.expect("source file").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let file = path
                    .strip_prefix(crates)
                    .expect("beneath the crates")
                    .to_string_lossy()
                    .replace('\\', "/");
                sources.push((file, fs::read_to_string(&path).expect("Rust source")));
            }
        }
    }
    sources.sort();
    sources
}

/// I19: one writer of the observation, and one reader beside it. Outside
/// comments and unit tests, the source of every crate holds the format atom
/// once, as a constant private to `vibra_host::launch`, and names that
/// constant on three lines of that module: where it is defined, where the
/// one writer puts it in a document, and where the one reader's schema asks
/// for it.
#[test]
fn atk_observation_single_writer() {
    let mut atoms = Vec::new();
    let mut names = Vec::new();
    for (file, source) in crate_sources() {
        let (holding, naming) = format_uses(&source);
        atoms.extend(holding.into_iter().map(|line| (file.clone(), line)));
        names.extend(naming.into_iter().map(|line| (file.clone(), line)));
    }
    let launch = |line: &str| ("vibra-host/src/launch.rs".to_owned(), line.to_owned());
    let defined = launch("const TARGET_RUN_FORMAT: &str = \"@targetRun.v2\";");
    assert_eq!(
        atoms,
        std::slice::from_ref(&defined),
        "the atom is written once, in a constant private to the writer's module"
    );
    assert_eq!(
        names,
        [
            defined,
            launch("format!(\"format: {TARGET_RUN_FORMAT}\"),"),
            launch("TARGET_RUN_FORMAT,"),
        ],
        "the constant is named where it is defined, by the one writer, and by \
         the schema of the one reader"
    );
}

/// One public type of the crates is named `Launch`, where the grants of a
/// run come from.
#[test]
fn one_public_type_is_named_launch() {
    let mut declared = Vec::new();
    for (file, source) in crate_sources() {
        for line in source.lines() {
            let Some(item) = code(line).trim().strip_prefix("pub ") else {
                continue;
            };
            let named = ["struct ", "enum ", "type ", "trait ", "union "]
                .iter()
                .find_map(|kind| item.strip_prefix(kind))
                .and_then(|rest| rest.strip_prefix("Launch"))
                .is_some_and(|rest| {
                    !rest
                        .starts_with(|next: char| next.is_alphanumeric() || next == '_')
                });
            if named {
                declared.push((file.clone(), item.to_owned()));
            }
        }
    }
    assert_eq!(
        declared,
        [(
            "vibra-workspace/src/run.rs".to_owned(),
            "enum Launch<'a> {".to_owned()
        )]
    );
}

/// An executor other than the interpreter states an ending of its own as
/// one of the two endings of a tool, and the run reports it: the result,
/// the executor's diagnostic after the check's, and no code, result, or
/// trap. Startup ran before the entry, so its one leaf is released.
#[test]
fn an_executor_states_its_own_ending_as_a_tool_ending() {
    use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
    use vibra_host::startup::BindingStatus;
    use vibra_host::world::WorldDriver;
    use vibra_ir::authority::{Entered, Entry, GrantToken, HostContext};
    use vibra_workspace::run::{ToolEnding, prepare_target};

    struct Stops(Option<ToolEnding>);

    impl Entry for Stops {
        type Other = ToolEnding;

        fn enter(
            &mut self,
            _: &[(String, Option<GrantToken>)],
            _: u64,
            _: &mut dyn HostContext,
        ) -> Result<Entered, Self::Other> {
            Err(self.0.take().expect("entered once"))
        }
    }

    let document = project("@std.io.StdoutText", &format!("@out = {STDOUT}"));
    let main = hello("0u8");
    let tree = TempDir::project("run", &document, &[("src/app/main.vib", &main)]);
    let snapshot = capture(tree.path()).expect("snapshot");
    let expected = vibra_workspace::Expectations::default();
    let prepared = prepare_target(&snapshot, None, &expected).expect("checked target");
    let stopped =
        |code| Diagnostic::new(code, ByteSpan::empty_at(0), "the executor stopped");
    for (ending, result, code) in [
        (
            ToolEnding::Unavailable(Box::new(stopped(DiagnosticCode::ToolUnavailable))),
            CommandResult::Unavailable,
            DiagnosticCode::ToolUnavailable,
        ),
        (
            ToolEnding::Operational(Box::new(stopped(
                DiagnosticCode::ToolLimitExceeded,
            ))),
            CommandResult::OperationalFailure,
            DiagnosticCode::ToolLimitExceeded,
        ),
    ] {
        let world = HostWorld::default();
        let outcome = prepared.run_with(
            &mut WorldDriver::new(&world),
            &mut Stops(Some(ending)),
            |driver| {
                let output = driver.output();
                (output.stdout.to_vec(), output.stderr.to_vec())
            },
        );
        assert_eq!(outcome.result, result);
        assert_eq!(outcome.diagnostics, [stopped(code)]);
        assert_eq!(
            (
                outcome.application_code,
                &outcome.program_result,
                &outcome.trap
            ),
            (None, &None, &None)
        );
        assert!(outcome.limits_reached.is_empty());
        assert_eq!(outcome.stdout, b"");
        assert_eq!(
            outcome
                .startup
                .bindings
                .iter()
                .map(|binding| (binding.name.as_str(), binding.status))
                .collect::<Vec<_>>(),
            [("@out", BindingStatus::Released)]
        );
    }
}

#[test]
fn prepared_target_names_the_project_span_and_runs_the_same_entry() {
    use vibra_host::world::WorldDriver;
    use vibra_workspace::run::prepare_target;
    let document = project("@std.io.StdoutText", &format!("@out = {STDOUT}"));
    let main = hello("7u8");
    let tree = TempDir::project("run", &document, &[("src/app/main.vib", &main)]);
    let snapshot = capture(tree.path()).expect("snapshot");
    let expected = vibra_workspace::Expectations::default();
    let prepared = prepare_target(&snapshot, None, &expected).expect("checked target");
    let start = document.find("@app").expect("target name");
    assert_eq!(prepared.target_origin.source_id(), "project.vibon");
    assert_eq!(
        prepared.target_origin.span(),
        vibra_diagnostics::ByteSpan::new(start, start + 4)
    );
    let world = HostWorld::default();
    let outcome = prepared.run_with(
        &mut WorldDriver::new(&world),
        &mut prepared.interpreter(MemoryBudget::DEFAULT),
        |driver| {
            let output = driver.output();
            (output.stdout.to_vec(), output.stderr.to_vec())
        },
    );
    assert_eq!(outcome.result, CommandResult::ProgramFailed);
    assert_eq!(outcome.application_code, Some(7));
    assert_eq!(outcome.stdout, b"hello\n");
    // The result, by hand from 06 "Canonical value encoding": the complete
    // observation of the wrapper `ExitCode(7u8)`, whose declared type has the
    // identity of the checked program.
    let set = prepared.program.module_set();
    let function = set
        .functions()
        .get(prepared.program.entry())
        .expect("the entry");
    let vibra_ir::Type::Proc(signature) = function.signature.type_info() else {
        panic!("the entry is a procedure");
    };
    let vibra_ir::Type::Declared(exit_code, _) = &signature.result else {
        panic!("the entry returns a declared type");
    };
    assert_eq!(exit_code.path(), "std.process.ExitCode");
    let exit_type = format!(
        "{{kind = @declared path = @std.process.ExitCode seed = \"{}\" arguments = []}}",
        exit_code.seed()
    );
    assert_eq!(
        outcome.program_result.as_deref(),
        Some(
            format!(
                "{{format = @value.v2 typeInfo = {exit_type} value = {{kind = @wrapper \
                 typeInfo = {exit_type} value = 7u8}}}}"
            )
            .as_str()
        )
    );
    let command = run_target(
        &snapshot,
        None,
        Launch::World(&world),
        MemoryBudget::DEFAULT,
        &expected,
    );
    assert_eq!(outcome, command);
    assert_eq!(outcome.document(), command.document());

    // An exhausted run: the interpreter's exact diagnostic, which names its
    // budget, is the same through `run_with`, plain or watched, as through
    // the command.
    let recursive = entry(
        &["@std.io.StdoutText"],
        "out: StdoutText",
        "StdoutText",
        "    let _ be await StdoutText.write(out \"hello\\n\") endlet\n    \
         let _ be loop(0i32) endlet\n    return ExitCode(0u8)\n",
    )
    .replace(
        "proc main",
        "fn loop\n  takes {n: I32}\n  returns r: I32\n  do\n    \
         return (I32.add 1i32 (loop n))\nendfn\n\nproc main",
    );
    let tree = TempDir::project("run", &document, &[("src/app/main.vib", &recursive)]);
    let snapshot = capture(tree.path()).expect("snapshot");
    let prepared = prepare_target(&snapshot, None, &expected).expect("checked target");
    let budget = MemoryBudget::new(1 << 20);
    let command = run_target(&snapshot, None, Launch::World(&world), budget, &expected);
    assert_eq!(command.result, CommandResult::OperationalFailure);
    assert_eq!(command.limits_reached, ["memory"]);
    assert_eq!(
        command
            .diagnostics
            .iter()
            .map(|diagnostic| (diagnostic.code().as_atom(), diagnostic.message()))
            .collect::<Vec<_>>(),
        [(
            "@runtime.memoryExhausted",
            "the memory budget of 1048576 bytes is exhausted"
        )]
    );
    let streams = |driver: &WorldDriver| {
        let output = driver.output();
        (output.stdout.to_vec(), output.stderr.to_vec())
    };
    let plain = prepared.run_with(
        &mut WorldDriver::new(&world),
        &mut prepared.interpreter(budget),
        streams,
    );
    assert_eq!(plain, command);
    let mut watched = vibra_host::launch::Watched {
        entry: &mut prepared.interpreter(budget),
        dispatches: Vec::new(),
    };
    let seen = prepared.run_with(&mut WorldDriver::new(&world), &mut watched, streams);
    assert_eq!(seen, command);
    // A run that returns after an exhausted one keeps nothing of it.
    let returned = prepared.run_with(
        &mut WorldDriver::new(&world),
        &mut prepared.interpreter(MemoryBudget::DEFAULT),
        streams,
    );
    assert_eq!(
        returned,
        run_target(
            &snapshot,
            None,
            Launch::World(&world),
            MemoryBudget::DEFAULT,
            &expected
        )
    );
}
