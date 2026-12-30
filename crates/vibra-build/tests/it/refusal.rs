//! Each failure of a build has its code, names the target and the toolchain,
//! and identifies the source form when the lowering refuses it.

use vibra_build::{
    BuildError, BuildOptions, LinkTools, Sources, Target, Toolchain, build_object,
    build_target, link_object, native_target,
};
use vibra_codegen::{EmitError, ObjectFormat};
use vibra_diagnostics::{ByteSpan, DiagnosticCode};
use vibra_exec::{FuncId, Program, VerifyError, VerifyErrorKind, verified};
use vibra_lower::{LowerError, form};
use vibra_workspace::run::PreparedTarget;

use crate::discovery::Tree;
use crate::linked::not_run;
use crate::targets::{
    REFUSED, REFUSED_TYPE, directories, project, refusing, slice_case, target,
};
use crate::unsupported::{host_triple, options, tools};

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
    for named in ["`@app`", &format!("`{triple}`"), "@toolchain.v2", "0.0.3"] {
        assert!(message.contains(named), "{named}: {message}");
    }
    message.to_owned()
}

/// A closure whose default is a constant only constructed IR has.
fn refused() -> Vec<(PreparedTarget, &'static str)> {
    let uses = "use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.fs.RelativePath enduse
        use @std.process.ExitCode enduse";
    let effects = "@std.env.EnvReadArgs @std.fs.DirReadText";
    let grants = directories(&["notes"], "");
    let mut refused = target(
        &project(effects, &grants),
        &format!(
            "{uses}
            proc main takes {{args: EnvReadArgs notes: DirReadText}}
              returns code: ExitCode performs {{DirReadText}}
              do
                let Result.ok(value = at) be RelativePath([\"a.txt\"]) endlet
                {REFUSED}
                return ExitCode(0u8)
              endproc{REFUSED_TYPE}"
        ),
    );
    refused.program = refusing(&refused.program);
    vec![(refused, form::OTHER_LITERAL)]
}

/// 06 Native execution: "It MUST reject an unsupported instruction and MUST NOT
/// emit partial code." Nothing is written, and the earlier build is gone.
#[test]
fn a_refused_form_is_unavailable_and_emits_nothing() {
    for (prepared, name) in refused() {
        let tree = Tree::new("refused");
        let options = over_a_stale_output(&tree, host_triple());
        let error = build_target(&prepared, &options).expect_err(name);
        let message = diagnosed(&error, host_triple(), DiagnosticCode::ToolUnavailable);
        for named in [name, "`nativeV1`"] {
            assert!(message.contains(named), "{named}: {message}");
        }
        assert_eq!(entries(&tree), [""; 0], "{name}");
    }
}

#[test]
fn unavailable_points_to_the_literal_or_call_in_the_source() {
    // The diagnostic points to the default literal inside the closure.
    let (form, name) = ("Refused(1u8 2u8)", form::OTHER_LITERAL);
    let grants = directories(&["notes"], "").replace("after: []}", "after = []} @clock = {provider = @host.time.monotonic resource = {kind = @systemClock} after = []}");
    let source = format!(
        r#"use @std.env.EnvReadArgs enduse
        use @std.fs.DirReadText enduse
        use @std.fs.RelativePath enduse
        use @std.process.ExitCode enduse
        use @std.time.MonotonicClock enduse
        proc main takes {{args: EnvReadArgs notes: DirReadText clock: MonotonicClock}}
          returns code: ExitCode performs {{DirReadText MonotonicClock}}
          do
            let Result.ok(value = at) be RelativePath(["é.txt"]) endlet
            {REFUSED}
            return ExitCode(0u8)
          endproc{REFUSED_TYPE}"#
    );
    let mut prepared = target(
        &project(
            "@std.env.EnvReadArgs @std.fs.DirReadText @std.time.MonotonicClock",
            &grants,
        ),
        &source,
    );
    prepared.program = refusing(&prepared.program);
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

fn file_failure(error: &BuildError, action: &str) {
    assert!(matches!(error, BuildError::Io { action: found, .. } if *found == action));
    let triple = host_triple();
    let diagnostic = error.diagnostic("@app", triple);
    assert_eq!(diagnostic.code(), DiagnosticCode::ToolBuildFileFailed);
    assert_eq!(diagnostic.source_id(), None);
    let message = error.to_string();
    for part in ["`@app`", triple, "@toolchain.v2", "0.0.3", action] {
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
    let options = over_a_stale_output(&tree, host_triple());
    std::fs::write(&options.work_dir, "occupied").unwrap();
    let prepared = target(
        &project(
            "@std.io.StdoutText",
            "[@out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}]",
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

/// An open file can be removed on this platform. A directory cannot be removed
/// as a file, so one stands in the place of the executable.
#[cfg(not(windows))]
#[test]
fn file_failure_removing_the_previous_executable() {
    if let Err(reason) = native_target() {
        not_run(reason);
        return;
    }
    let tree = Tree::new("blocked-output");
    let options = over_a_stale_output(&tree, host_triple());
    std::fs::remove_file(&options.output).unwrap();
    std::fs::create_dir(&options.output).unwrap();
    let error = build_target(&slice_case("V2-RUNTIME-slice-reads-twice"), &options)
        .unwrap_err();
    assert_eq!(entries(&tree), ["app.exe"]);
    assert!(options.output.is_dir());
    file_failure(&error, "remove the file");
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
    let emitted = crate::unsupported::unlinked().map(|target| target.triple());
    for triple in ["riscv64-unknown-none", ""].into_iter().chain(emitted) {
        let tree = Tree::new("triple");
        let options = over_a_stale_output(&tree, triple);
        let error = build_target(&prepared, &options).expect_err("unsupported");
        diagnosed(&error, triple, DiagnosticCode::ToolUnsupportedTarget);
        assert_eq!(entries(&tree), ["app.exe"], "{triple}");
    }
}

#[test]
fn a_linker_that_is_not_found_is_named_with_the_places_searched() {
    let error = Toolchain::discover(&Sources::default()).expect_err("no linker");
    let message = diagnosed(&error, WINDOWS, DiagnosticCode::ToolMissingLinkTool);
    let BuildError::MissingLinkTool { searched, .. } = &error else {
        panic!("{error}")
    };
    assert_eq!(searched.len(), 1);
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
    let message = diagnosed(&error, WINDOWS, DiagnosticCode::ToolBuildFileFailed);
    let absent = options.archive.display().to_string();
    assert!(message.contains(&absent), "{message}");
    assert_eq!(entries(&tree), ["work"]);

    options.archive = tree.path("broken.lib");
    std::fs::write(&options.archive, "no archive").unwrap();
    std::fs::write(&options.output, "an earlier build").unwrap();
    options.toolchain = tools(WINDOWS, tree.path("no-such-linker.exe"));
    let error = link_object("@app", &object, &options).expect_err("no linker");
    assert!(
        matches!(error, BuildError::LinkFailed { status: None, .. }),
        "{error}"
    );
    diagnosed(&error, WINDOWS, code);
    assert_eq!(entries(&tree), ["broken.lib", "work"]);

    let target = match native_target() {
        Ok(target) => target,
        Err(reason) => return not_run(reason),
    };
    options.triple = target.triple().to_owned();
    options.toolchain = LinkTools::from_machine().unwrap();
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
    let named = match target.format() {
        ObjectFormat::Coff => "LNK",
        ObjectFormat::Elf | ObjectFormat::MachO => "broken.lib",
    };
    assert!(*status != 0 && output.contains(named), "{status}: {output}");
    let message = diagnosed(&error, target.triple(), code);
    assert!(message.contains(&status.to_string()), "{message}");
    assert!(message.contains(output.trim_end()), "{message}");
    assert_eq!(entries(&tree), ["broken.lib", "work"]);
}

/// 05 Native driver refusals: "Report one chapter 07 error". A cleanup that
/// fails after a failed link keeps the code of the failure and adds the output
/// that remains to its message. The work directory stands at the output path
/// here, and no platform removes a directory as a file.
#[test]
fn an_output_that_cannot_be_removed_is_named_in_the_one_error() {
    let object =
        build_object(&slice_case("V2-RUNTIME-slice-reads-twice"), WINDOWS).unwrap();
    let tree = Tree::new("remains");
    let options = BuildOptions {
        archive: tree.path("broken.lib"),
        work_dir: tree.path("app.exe"),
        output: tree.path("app.exe"),
        toolchain: tools(WINDOWS, tree.path("no-such-linker.exe")),
        ..options(WINDOWS)
    };
    for (archive, code, reason) in [
        (
            None,
            DiagnosticCode::ToolBuildFileFailed,
            "read the runtime archive",
        ),
        (
            Some("no archive"),
            DiagnosticCode::ToolLinkFailed,
            "the process did not start",
        ),
    ] {
        if let Some(text) = archive {
            std::fs::write(&options.archive, text).unwrap();
        }
        let error = link_object("@app", &object, &options).expect_err(reason);
        assert!(options.output.is_dir(), "{reason}");
        let remains = format!("\nthe output `{}` remains: ", options.output.display());
        let message = diagnosed(&error, WINDOWS, code);
        for text in [message, error.to_string()] {
            assert!(text.contains(reason), "{reason}: {text}");
            assert_eq!(text.matches(&remains).count(), 1, "{reason}: {text}");
        }
        std::fs::remove_dir_all(&options.output).unwrap();
    }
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
        BuildError::Lower(LowerError::FrameTooLarge),
        BuildError::Lower(LowerError::IndexTooLarge),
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
