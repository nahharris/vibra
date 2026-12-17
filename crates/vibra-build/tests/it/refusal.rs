//! Each failure of a build has its code, names the target and the toolchain,
//! and identifies the source form when the lowering refuses it.

use vibra_build::{
    BuildError, BuildOptions, Sources, Target, Toolchain, build_object, build_target,
    link_object, native_target,
};
use vibra_codegen::EmitError;
use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_exec::{FuncId, Program, VerifyError, VerifyErrorKind, verified};
use vibra_lower::{LowerError, form};
use vibra_workspace::run::PreparedTarget;

use crate::discovery::Tree;
use crate::linked::not_run;
use crate::targets::{UNCOVERED, directories, project, slice_case, target};
use crate::unsupported::options;

const WINDOWS: &str = Target::WINDOWS_X64.triple();

/// Options in `tree`, whose output path holds the file of an earlier build.
fn over_a_stale_output(tree: &Tree, triple: &str) -> BuildOptions {
    let options = BuildOptions {
        archive: tree.path("no-such.lib"),
        work_dir: tree.path("work"),
        output: tree.path("app.exe"),
        ..options(triple)
    };
    std::fs::write(&options.output, "an earlier build").unwrap();
    options
}

/// The names of the files and directories of `tree`.
fn entries(tree: &Tree) -> Vec<String> {
    let mut names = std::fs::read_dir(tree.path(""))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// Holds the diagnostic of `error`, for `@app` built for `triple`, to `code`
/// and to the exact target and toolchain, and answers its message.
#[track_caller]
fn diagnosed(error: &BuildError, triple: &str, code: DiagnosticCode) -> String {
    let diagnostic = error.diagnostic("@app", triple);
    assert_eq!(diagnostic.code(), code, "{error}");
    if code == DiagnosticCode::ToolUnavailable {
        assert_eq!(diagnostic.source_id(), Some("src/app/main.vib"));
        assert_ne!(diagnostic.primary_span(), ByteSpan::new(0, 0));
    } else {
        assert_eq!(diagnostic.source_id(), None);
        assert_eq!(diagnostic.primary_span(), ByteSpan::new(0, 0));
    }
    let message = diagnostic.message();
    for named in ["`@app`", &format!("`{triple}`"), "@toolchain.v2", "0.0.2"] {
        assert!(message.contains(named), "{named}: {message}");
    }
    message.to_owned()
}

/// A program for each way the lowering names what it refuses: an operation, a
/// narrowing, and a form.
fn refused() -> Vec<(PreparedTarget, &'static str)> {
    let uses = "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.fs.RelativePath enduse
        use @std.process.ExitCode enduse";
    let effects = "@std.env.EnvReadArgs @std.fs.DirReadText";
    let grants = directories(&["notes"], "");
    let narrowing = target(
        &project(effects, &grants),
        &format!(
            "{uses}
            proc main takes {{args: EnvReadArgs notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value: at) be RelativePath([\"a.txt\"]) endlet
                let _ be DirReadText.sub(notes at) endlet
                return ExitCode(0u8)
              endproc"
        ),
    );
    let record = target(
        &project(effects, &grants.replace("@notes", "@held.notes")),
        &format!(
            "{uses}
            proc main takes {{args: EnvReadArgs held: {{notes: DirReadText}}}}
              returns code: ExitCode do return ExitCode(0u8) endproc"
        ),
    );
    let mut refused = vec![(narrowing, "grant.sub"), (record, form::ENTRY_RECORD)];
    refused.extend(UNCOVERED.iter().map(|case| (case.target(), case.symbol)));
    refused
}

/// 06 Native execution: "It MUST reject an unsupported instruction and MUST NOT
/// emit partial code." Nothing is written, and the earlier build is gone.
#[test]
fn a_refused_form_is_unavailable_and_emits_nothing() {
    for (prepared, name) in refused() {
        let tree = Tree::new("refused");
        let options = over_a_stale_output(&tree, WINDOWS);
        let error = build_target(&prepared, &options).expect_err(name);
        let message = diagnosed(&error, WINDOWS, DiagnosticCode::ToolUnavailable);
        for named in [name, "`nativeV1`"] {
            assert!(message.contains(named), "{named}: {message}");
        }
        assert_eq!(entries(&tree), [""; 0], "{name}");
    }
}

#[test]
fn unavailable_points_to_the_literal_or_call_in_the_source() {
    for (statement, form, name) in [
        ("let _ be 1i32 endlet", "1i32", form::OTHER_LITERAL),
        (
            "let _ be MonotonicClock.read(clock) endlet",
            "MonotonicClock.read(clock)",
            "time.nowMonotonic",
        ),
        (
            "let _ be DirReadText.sub(notes at) endlet",
            "DirReadText.sub(notes at)",
            "grant.sub",
        ),
    ] {
        let grants = directories(&["notes"], "").replace("after: []}", "after: []} @clock: {provider: @host.time.monotonic resource: {kind: @systemClock} after: []}");
        let source = format!(
            r#"use @std.env.EnvReadArgs enduse
            use @std.fs.DirReadText enduse
            use @std.fs.RelativePath enduse
            use @std.process.ExitCode enduse
            use @std.time.MonotonicClock enduse
            proc main takes {{args: EnvReadArgs notes: DirReadText clock: MonotonicClock}}
              returns code: ExitCode performs {{DirReadText MonotonicClock}}
              do
                let Result.ok(value: at) be RelativePath(["é.txt"]) endlet
                {statement}
                return ExitCode(0u8)
              endproc"#
        );
        let prepared = target(
            &project(
                "@std.env.EnvReadArgs @std.fs.DirReadText @std.time.MonotonicClock",
                &grants,
            ),
            &source,
        );
        let error = build_object(&prepared, WINDOWS).expect_err(form);
        let diagnostic = error.diagnostic("@app", WINDOWS);
        assert_eq!(diagnostic.code(), DiagnosticCode::ToolUnavailable);
        assert!(diagnostic.message().contains(name), "{diagnostic:?}");
        let start = source.find(form).unwrap();
        assert_eq!(diagnostic.source_id(), Some("src/app/main.vib"), "{form}");
        assert_eq!(
            diagnostic.primary_span(),
            ByteSpan::new(start, start + form.len()),
            "{form}"
        );
    }
}

fn file_failure(error: &BuildError, action: &str) {
    assert!(matches!(error, BuildError::Io { action: found, .. } if *found == action));
    let diagnostic = error.diagnostic("@app", WINDOWS);
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolBuildFileFailed);
    assert_eq!(diagnostic.source_id(), None);
    let message = error.to_string();
    for part in ["`@app`", WINDOWS, "@toolchain.v2", "0.0.2", action] {
        assert!(message.contains(part), "missing {part} in {message}");
    }
}

#[test]
fn file_failure_creating_the_work_directory() {
    if let Err(reason) = native_target() {
        not_run(reason);
        return;
    }
    let tree = Tree::new("blocked-work");
    let options = over_a_stale_output(&tree, WINDOWS);
    std::fs::write(&options.work_dir, "occupied").unwrap();
    let prepared = target(
        &project(
            "@std.io.StdoutText",
            "[@out: {provider: @host.io.stdout resource: {kind: @processStream} after: []}]",
        ),
        r#"use @std.process.ExitCode enduse
           use @std.io.StdoutText enduse
           proc main takes {out: StdoutText} returns code: ExitCode performs {StdoutText}
             do let _ be await StdoutText.write(out "é") endlet return ExitCode(0u8) endproc"#,
    );
    let error = build_target(&prepared, &options).unwrap_err();
    assert_eq!(entries(&tree), ["work"]);
    assert_eq!(std::fs::read(&options.work_dir).unwrap(), b"occupied");
    file_failure(&error, "create the directory");
}

/// An open file can be removed on this platform, so a test of it needs another
/// way to refuse the removal, and fails until it has one if there is a target.
#[cfg(not(windows))]
#[test]
fn file_failure_removing_the_previous_executable() {
    match native_target() {
        Err(reason) => not_run(reason),
        Ok(target) => panic!(
            "`{}` is linked for, and no test refuses to remove an executable here",
            target.triple()
        ),
    }
}

#[cfg(windows)]
#[test]
fn file_failure_removing_the_previous_executable() {
    use std::os::windows::fs::OpenOptionsExt;

    let tree = Tree::new("blocked-output");
    let options = over_a_stale_output(&tree, WINDOWS);
    let _held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&options.output)
        .unwrap();
    let error = build_target(&slice_case("V2-RUNTIME-slice-reads-twice"), &options)
        .unwrap_err();
    assert_eq!(entries(&tree), ["app.exe"]);
    assert_eq!(std::fs::read(&options.output).unwrap(), b"an earlier build");
    file_failure(&error, "remove the file");
}
#[test]
fn a_triple_that_is_not_built_is_an_unsupported_target() {
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    for triple in ["riscv64-unknown-none", "", Target::LINUX_X64.triple()] {
        let tree = Tree::new("triple");
        let options = over_a_stale_output(&tree, triple);
        let error = build_target(&prepared, &options).expect_err("unsupported");
        diagnosed(&error, triple, DiagnosticCode::ToolUnsupportedTarget);
        assert_eq!(entries(&tree), [""; 0], "{triple}");
    }
}

#[test]
fn a_linker_that_is_not_found_is_named_with_the_places_searched() {
    let error = Toolchain::discover(&Sources::default()).expect_err("no linker");
    let message = diagnosed(&error, WINDOWS, DiagnosticCode::ToolMissingLinkTool);
    let BuildError::MissingLinkTool { searched } = &error else {
        panic!("{error}")
    };
    assert_eq!(searched.len(), 2);
    for place in searched {
        assert!(message.contains(place), "{place}: {message}");
    }
}

/// No archive, then a linker that does not start, then, where there is a linker,
/// one that runs and fails. The object is of the work directory and stays.
#[test]
fn a_link_that_fails_has_its_status_and_output_and_leaves_no_executable() {
    let prepared = slice_case("V2-RUNTIME-slice-reads-twice");
    let object = build_object(&prepared, WINDOWS).unwrap();
    let tree = Tree::new("link");
    let code = DiagnosticCode::ToolLinkFailed;

    let mut options = over_a_stale_output(&tree, WINDOWS);
    let error = link_object("@app", &object, &options).expect_err("no archive");
    let message = diagnosed(&error, WINDOWS, code);
    let absent = format!("no runtime archive at `{}`", options.archive.display());
    assert!(message.contains(&absent), "{message}");
    assert_eq!(entries(&tree), ["work"]);

    options.archive = tree.path("broken.lib");
    std::fs::write(&options.archive, "no archive").unwrap();
    std::fs::write(&options.output, "an earlier build").unwrap();
    options.toolchain.link = tree.path("no-such-linker.exe");
    let error = link_object("@app", &object, &options).expect_err("no linker");
    assert!(
        matches!(error, BuildError::LinkFailed { status: None, .. }),
        "{error}"
    );
    diagnosed(&error, WINDOWS, code);
    assert_eq!(entries(&tree), ["broken.lib", "work"]);

    if let Err(reason) = native_target() {
        not_run(reason);
        return;
    }
    options.toolchain = Toolchain::from_machine().unwrap();
    std::fs::write(&options.output, "an earlier build").unwrap();
    let error = build_target(&prepared, &options).expect_err("a broken archive");
    let BuildError::LinkFailed {
        status: Some(status),
        output,
        ..
    } = &error
    else {
        panic!("{error}")
    };
    assert!(*status != 0 && output.contains("LNK"), "{status}: {output}");
    let message = diagnosed(&error, WINDOWS, code);
    assert!(message.contains(&status.to_string()), "{message}");
    assert!(message.contains(output.trim_end()), "{message}");
    assert_eq!(entries(&tree), ["broken.lib", "work"]);
}

/// 06 Traps: "impossible typed IR, descriptor, or continuation, or another
/// toolchain failure". None of these is a refusal of the program. A size over a
/// bound is 07's "a tool limit reached".
#[test]
fn a_defect_of_the_toolchain_is_no_refusal() {
    let unverified = verified(&Program::new(Vec::new(), FuncId(0)))
        .expect_err("a program of no function");
    for defect in [
        BuildError::Lower(LowerError::LeafCount {
            parameters: 1,
            leaves: 2,
        }),
        BuildError::Lower(LowerError::Malformed("x")),
        BuildError::Verify(unverified),
        BuildError::LaunchRecord("leaves"),
        BuildError::Symbols {
            list: "x",
            found: Vec::new(),
            expected: vec!["fs.readText"],
        },
        BuildError::Emit(EmitError::Contract("x".to_owned())),
        BuildError::Emit(EmitError::Backend("x".to_owned())),
    ] {
        let code = DiagnosticCode::RuntimeInvalidCheckedProgram;
        diagnosed(&defect, WINDOWS, code);
    }
    for bound in [
        BuildError::Emit(EmitError::TooLarge("x")),
        BuildError::Verify(VerifyError {
            function: None,
            block: None,
            kind: VerifyErrorKind::FrameTooLarge,
        }),
    ] {
        diagnosed(&bound, WINDOWS, DiagnosticCode::ToolLimitExceeded);
    }
    let unwritten = BuildError::Io {
        target: "@app".into(),
        triple: WINDOWS.into(),
        action: "write the file",
        path: "x".into(),
        message: "denied".to_owned(),
    };
    diagnosed(&unwritten, WINDOWS, DiagnosticCode::ToolBuildFileFailed);
}
