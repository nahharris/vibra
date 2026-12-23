//! The build pipeline: a prepared target in, an executable out.

use std::path::PathBuf;

use vibra_codegen::{EmitError, Inputs, Object, Target, emit};
use vibra_exec::{FuncId, verified};
use vibra_host::launch::LaunchInputs;
use vibra_host::launch_data::{
    LaunchRecord, MAX_ORIGINS, encode, encode_origins, origins_digest,
};
use vibra_host::root_data::{RootKind, RootRecord, decode_record, encode_record};
use vibra_ir::external::host::{HostOp, host_row};
use vibra_ir::{CheckedProgram, SourceOrigin};
use vibra_lower::{lower_root, lower_tests, lower_with_leaves};
use vibra_workspace::identity::build::{reachable_symbols, required_symbols};
use vibra_workspace::run::PreparedTarget;

use crate::contents::contents;
use crate::error::BuildError;
use crate::link::{ArchiveProfile, LinkCommand, run_link};
use crate::system;
use crate::toolchain::native_target;
use crate::tools::LinkTools;

/// The file name of the object inside the work directory.
pub const OBJECT_FILE: &str = "vibra-program.obj";

/// What a build needs besides the prepared target. Every path is the caller's.
#[derive(Clone, Debug)]
pub struct BuildOptions {
    /// The platform triple. Only the one [`native_target`] answers can be
    /// linked.
    pub triple: String,
    /// The linker and libraries, from [`LinkTools::from_machine`].
    pub toolchain: LinkTools,
    /// The runtime archive, such as the one [`crate::archive`] finds.
    pub archive: PathBuf,
    /// The profile the archive must be of.
    pub profile: ArchiveProfile,
    /// A directory the build may create and write into: the object file and the
    /// linker's temporary files go here and nowhere else.
    pub work_dir: PathBuf,
    /// The executable to write. Its parent directory is created.
    pub output: PathBuf,
}

/// The result of a build.
#[derive(Clone, Debug)]
pub struct Built {
    /// The executable, which exists.
    pub executable: PathBuf,
    /// The object file the generator wrote, in the work directory.
    pub object: PathBuf,
    /// The link command that produced the executable.
    pub command: LinkCommand,
    /// What the linker printed; empty when it printed nothing.
    pub link_output: String,
}

/// Builds the executable of `prepared`: [`build_object`], then [`link_object`].
/// Removes a stale output before lowering. Writes only a complete object
/// and the files needed to link it.
///
/// # Errors
///
/// [`BuildError`]: those of [`build_object`], a triple this host links nothing
/// for, and those of [`link_object`]. If an earlier output cannot be
/// removed, the build stops before writing anything.
pub fn build_target(
    prepared: &PreparedTarget,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    let target = &prepared.plan().target;
    system::BuildFiles {
        target,
        triple: &options.triple,
    }
    .remove_file(&options.output)?;
    let object = build_object(prepared, &options.triple)?;
    if native_target().map(|target| target.triple()) != Ok(options.triple.as_str()) {
        return Err(unsupported(&options.triple));
    }
    link_object(target, &object, options)
}

/// The object of `prepared` for `triple`: the checked program lowered with the
/// names of the entry's leaves, verified, and emitted with the target's launch
/// record and the lowered program's origin table. It is a function of the two
/// arguments, and writes nothing.
///
/// # Errors
///
/// [`BuildError::Unsupported`] for a triple the generator does not emit for;
/// the refusal of the lowering, the verifier, or the generator; and
/// [`BuildError::LaunchRecord`] or [`BuildError::Symbols`] when the parts of the
/// prepared target disagree with each other or with the lowered program.
pub fn build_object(
    prepared: &PreparedTarget,
    triple: &str,
) -> Result<Object, BuildError> {
    let target = Target::new(triple).map_err(|_| unsupported(triple))?;
    let leaves = prepared
        .shape
        .leaves
        .iter()
        .map(|leaf| leaf.name.as_str())
        .collect::<Vec<_>>();
    let program =
        lower_with_leaves(&prepared.program, &leaves).map_err(BuildError::Lower)?;
    let proof = verified(&program).map_err(BuildError::Verify)?;

    let lowered = program.host_symbols();
    let startup = prepared.plan().startup_operations();
    let mut descriptor = lowered.clone();
    descriptor.extend(startup.into_iter().map(HostOp::symbol));
    let lowered = lowered.into_iter().collect::<Vec<_>>();
    let descriptor = descriptor.into_iter().collect::<Vec<_>>();
    #[cfg(test)]
    let (lowered, descriptor) =
        tests::CANDIDATES.take().unwrap_or((lowered, descriptor));
    check_symbols(prepared, &lowered, &descriptor)?;

    let record = LaunchRecord::from_inputs(
        &LaunchInputs {
            plan: prepared.plan(),
            shape: &prepared.shape,
            ceiling: &prepared.ceiling(),
            header: prepared.header.clone(),
        },
        prepared.target_origin.clone(),
    )
    .map_err(BuildError::LaunchRecord)?;
    let origins = origin_table(&program.origins)?;
    let inputs = Inputs {
        registry_minor: registry_minor(&descriptor),
        symbols: descriptor,
        launch_record: encode(&record).into_bytes(),
        origins_digest: origins_digest(&origins),
        origins,
    };
    emit(proof, &target, &inputs).map_err(BuildError::Emit)
}

/// The object of a harness root for `triple`: `program`, the checked program
/// whose entry is the root, or whose roots are the tests of a test table,
/// lowered without a leaf ([`lower_root`] for an expression, whose type table
/// holds its checked result type), verified, and emitted with the record of `root`
/// where the object of a target holds its launch record, and with the lowered
/// program's origin table. The record of a test table names the function of
/// each test, in the order of the roots. No target is prepared, since a root
/// has no bindings and no startup. It is a function of the three arguments,
/// and writes nothing.
///
/// The record is private to the toolchain's own tests
/// ([`vibra_host::root_data`]): the `system` archive refuses such an object at
/// its launch record, and only the `harness` archive runs it.
///
/// # Errors
///
/// [`BuildError::Unsupported`] for a triple the generator does not emit for;
/// the refusal of the lowering, the verifier, or the generator;
/// [`BuildError::Root`] for a root that takes an operand; and
/// [`BuildError::Symbols`] for a program that reaches a host operation, since a
/// root has no host.
pub fn build_root_object(
    program: &CheckedProgram,
    root: RootKind,
    triple: &str,
) -> Result<Object, BuildError> {
    Target::new(triple).map_err(|_| unsupported(triple))?;
    let (lowered, tests) = match root {
        RootKind::Expression => {
            (lower_root(program).map(|(lowered, _)| lowered), Vec::new())
        }
        RootKind::Test => {
            let tests = (0..program.roots().len())
                .map(u32::try_from)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| BuildError::Root("its table has too many tests"))?;
            (lower_tests(program), tests)
        }
    };
    let lowered = lowered.map_err(BuildError::Lower)?;
    root_program_object(&lowered, &RootRecord { root, tests }, triple)
}

/// [`build_root_object`] of a program that is lowered already, or written in
/// the execution IR by hand: verified, held to the shape of a root, and
/// emitted with `record` and its own origin table. The root of an expression
/// is the entry of `program`, and the roots of a test table the functions its
/// record names.
///
/// # Errors
///
/// As [`build_root_object`], without the refusal of the lowering.
pub fn root_program_object(
    program: &vibra_exec::Program,
    record: &RootRecord,
    triple: &str,
) -> Result<Object, BuildError> {
    let target = Target::new(triple).map_err(|_| unsupported(triple))?;
    let proof = verified(program).map_err(BuildError::Verify)?;
    let launch_record = encode_record(record);
    if decode_record(launch_record.as_bytes()).as_ref() != Ok(record) {
        return Err(BuildError::Root("the record names no table of tests"));
    }
    let roots = match record.root {
        RootKind::Expression => vec![program.entry],
        RootKind::Test => record.tests.iter().map(|test| FuncId(*test)).collect(),
    };
    if roots.iter().any(|root| program.function(*root).is_none()) {
        return Err(BuildError::Root("a root is no function of the program"));
    }
    let takes_nothing = roots.iter().all(|root| {
        program
            .function(*root)
            .is_some_and(|root| root.params == 0 && !root.env)
    }) && program.entry_params.is_empty();
    if !takes_nothing {
        return Err(BuildError::Root("a root takes an operand"));
    }
    let symbols = program.host_symbols().into_iter().collect::<Vec<_>>();
    if record.root == RootKind::Expression && !symbols.is_empty() {
        return Err(BuildError::Symbols {
            list: "the root",
            found: symbols,
            expected: Vec::new(),
        });
    }
    let origins = origin_table(&program.origins)?;
    let inputs = Inputs {
        registry_minor: registry_minor(&symbols),
        symbols,
        launch_record: launch_record.into_bytes(),
        origins_digest: origins_digest(&origins),
        origins,
    };
    emit(proof, &target, &inputs).map_err(BuildError::Emit)
}

/// Builds the executable of a harness root: [`build_root_object`], then
/// [`link_object`] under the name `name`, which the diagnostics of the build
/// carry where those of a target carry its name. Removes a stale output before
/// lowering.
///
/// # Errors
///
/// As [`build_target`], with the errors of [`build_root_object`] for those of
/// [`build_object`].
pub fn build_root(
    program: &CheckedProgram,
    root: RootKind,
    name: &str,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    system::BuildFiles {
        target: name,
        triple: &options.triple,
    }
    .remove_file(&options.output)?;
    let object = build_root_object(program, root, &options.triple)?;
    if native_target().map(|target| target.triple()) != Ok(options.triple.as_str()) {
        return Err(unsupported(&options.triple));
    }
    link_object(name, &object, options)
}

/// [`build_root`] of a program of the execution IR: [`root_program_object`],
/// then [`link_object`].
///
/// # Errors
///
/// As [`build_root`], without the refusal of the lowering.
pub fn build_root_program(
    program: &vibra_exec::Program,
    record: &RootRecord,
    name: &str,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    system::BuildFiles {
        target: name,
        triple: &options.triple,
    }
    .remove_file(&options.output)?;
    let object = root_program_object(program, record, &options.triple)?;
    if native_target().map(|target| target.triple()) != Ok(options.triple.as_str()) {
        return Err(unsupported(&options.triple));
    }
    link_object(name, &object, options)
}

/// Holds the host symbols of the lowered program to the operations the checked
/// program reaches, and those the descriptor requires to the ones the build
/// identity records, which adds what startup performs.
fn check_symbols(
    prepared: &PreparedTarget,
    lowered: &[&'static str],
    descriptor: &[&'static str],
) -> Result<(), BuildError> {
    let program = &prepared.program;
    for (list, found, expected) in [
        ("the lowered program", lowered, reachable_symbols(program)),
        (
            "the descriptor",
            descriptor,
            required_symbols(program, prepared.plan()),
        ),
    ] {
        if found != expected {
            return Err(BuildError::Symbols {
                list,
                found: found.to_vec(),
                expected,
            });
        }
    }
    Ok(())
}

/// The derived registry minor: the greatest `since` among `symbols`, or zero
/// for none (`docs/spec/06-runtime.md`, "Registry versioning").
fn registry_minor(symbols: &[&str]) -> u32 {
    symbols
        .iter()
        .filter_map(|symbol| host_row(symbol))
        .map(|row| row.since)
        .max()
        .unwrap_or(0)
}

/// The bytes of the origin table, or the refusal of one with more rows than the
/// runtime reads. The generator bounds its bytes.
fn origin_table(origins: &[SourceOrigin]) -> Result<Vec<u8>, BuildError> {
    if origins.len() > MAX_ORIGINS {
        return Err(BuildError::Emit(EmitError::TooLarge("the origin table")));
    }
    Ok(encode_origins(origins).into_bytes())
}

/// Writes `object` for `target` to the work directory and links it into the
/// output. A file at the output path is removed first, so that a stale one is
/// never mistaken for a new one.
///
/// # Errors
///
/// [`BuildError::Mismatch`] when the object, the archive, or the tools are of
/// another target than `options` names, or the archive is of another profile,
/// which is found before the linker starts; [`BuildError::LinkFailed`] when
/// there is no archive or the linker fails; and
/// [`BuildError::Io`] when a file cannot be written or removed. An output
/// can remain if removal itself fails, before linking or during cleanup.
pub fn link_object(
    target: &str,
    object: &Object,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    let files = system::BuildFiles {
        target,
        triple: &options.triple,
    };
    files.remove_file(&options.output)?;
    let result = write_and_link(&files, object, options);
    if result.is_err() {
        files.remove_file(&options.output)?;
    }
    result
}

fn write_and_link(
    files: &system::BuildFiles<'_>,
    object: &Object,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    let BuildOptions {
        toolchain,
        archive,
        profile,
        work_dir,
        output,
        ..
    } = options;

    for (what, target) in [
        ("object", object.target()),
        ("link tools", toolchain.target()),
    ] {
        if target.triple() != files.triple {
            return Err(BuildError::Mismatch(format!(
                "the {what} of a build for `{}` must be for it, and is for `{}`",
                files.triple,
                target.triple()
            )));
        }
    }
    files.create_dir_all(work_dir)?;
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) {
        files.create_dir_all(parent)?;
    }
    let object_path = work_dir.join(OBJECT_FILE);
    files.write_file(&object_path, object.as_bytes())?;
    let command = toolchain.command(&object_path, archive, output);
    // `link.exe` does not report a missing library given by a `\\?\` path: it
    // drops it and fails later with unresolved symbols. So the archive is
    // looked for here, where the cause is known.
    if !system::is_file(archive) {
        return Err(BuildError::LinkFailed {
            command,
            status: None,
            output: format!("there is no runtime archive at `{}`", archive.display()),
        });
    }
    // Nor does a linker name an archive of another platform, and it links that
    // of another profile in silence.
    let found = system::open(archive).and_then(|mut file| contents(&mut file));
    if let Some(what) =
        found.and_then(|found| found.mismatch(object.target(), *profile))
    {
        return Err(BuildError::Mismatch(format!(
            "the runtime archive at `{}` {what}",
            archive.display()
        )));
    }
    let link_output = run_link(&command, &toolchain.environment(work_dir))?;
    Ok(Built {
        executable: output.clone(),
        object: object_path,
        command,
        link_output,
    })
}

fn unsupported(triple: &str) -> BuildError {
    BuildError::Unsupported {
        host: system::host_os(),
        target: triple.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use vibra_diagnostics::ByteSpan;
    use vibra_ir::external::host::HostInterface;

    use super::*;
    use crate::targets::{directories, project, slice_case, target};

    type Candidates = (Vec<&'static str>, Vec<&'static str>);
    thread_local! {
        pub(super) static CANDIDATES: std::cell::Cell<Option<Candidates>> = const { std::cell::Cell::new(None) };
    }

    #[track_caller]
    fn rejected_by_build(
        prepared: &PreparedTarget,
        lowered: &[&'static str],
        descriptor: &[&'static str],
        at_fault: &str,
    ) {
        CANDIDATES.set(Some((lowered.to_vec(), descriptor.to_vec())));
        let result = build_object(prepared, Target::WINDOWS_X64.triple());
        assert!(
            matches!(result, Err(BuildError::Symbols { list, .. }) if list == at_fault),
            "build did not reject {at_fault} at the symbol comparison"
        );
        assert!(CANDIDATES.take().is_none());
    }

    /// The symbols of the operations on every root the target's ceiling names,
    /// in byte order.
    fn ceiling_symbols(prepared: &PreparedTarget) -> Vec<&'static str> {
        let ceiling = prepared.ceiling();
        let mut symbols = ceiling
            .roots()
            .iter()
            .filter_map(|root| {
                HostInterface::by_owner_path(&format!("@{}", root.path()))
            })
            .map(|interface| interface.operation().symbol())
            .collect::<Vec<_>>();
        symbols.sort_unstable();
        symbols
    }

    /// `ATK-native-symbols-equal`: the ceiling names the read of the directory,
    /// and no path performs it. Startup reads the arguments. Either list
    /// replaced by the ceiling's fails the build.
    #[test]
    fn a_list_of_the_ceilings_symbols_fails_the_build() {
        let unread = target(
            &project(
                "@std.env.EnvReadArgs @std.fs.DirReadText",
                &directories(&["notes"], ""),
            ),
            "use @std.env.EnvReadArgs enduse
            use @std.fs.DirReadText enduse
            use @std.process.ExitCode enduse
            proc main takes {args: EnvReadArgs notes: DirReadText}
              returns code: ExitCode do return ExitCode(0u8) endproc",
        );
        let ceiling = ceiling_symbols(&unread);
        assert_eq!(ceiling, ["env.readArgs", "fs.readText"]);
        let startup = ["env.readArgs"];
        check_symbols(&unread, &[], &startup).expect("the lists of the program");
        for (lowered, descriptor, at_fault) in [
            (&ceiling[..], &startup[..], "the lowered program"),
            (&[], &ceiling, "the descriptor"),
            (&[], &[], "the descriptor"),
        ] {
            rejected_by_build(&unread, lowered, descriptor, at_fault);
            let error =
                check_symbols(&unread, lowered, descriptor).expect_err(at_fault);
            assert!(
                matches!(error, BuildError::Symbols { list, .. } if list == at_fault),
                "{error}"
            );
        }
    }

    /// Neither selector has an entry call site. Both still belong to
    /// the descriptor, even when the entry ignores every grant.
    #[test]
    fn both_path_reads_are_startup_only_symbols() {
        let prepared = target(
            include_str!(
                "../../../conformance/cases/GRANT/V2-GRANT-binding-each-provider/tree/project.vibon"
            ),
            include_str!(
                "../../../conformance/cases/GRANT/V2-GRANT-binding-each-provider/tree/src/app/main.vib"
            ),
        );
        let symbols = ["env.readArgs", "env.readVar"];
        check_symbols(&prepared, &[], &symbols).expect("only startup reads");
        for symbol in symbols {
            rejected_by_build(&prepared, &[], &[symbol], "the descriptor");
            rejected_by_build(&prepared, &[symbol], &symbols, "the lowered program");
        }
    }

    /// The fixture reads a file, and its startup the arguments.
    #[test]
    fn the_descriptors_list_adds_what_startup_performs() {
        let fixture = slice_case("V2-RUNTIME-slice-reads-twice");
        let (reached, both) = (["fs.readText"], ["env.readArgs", "fs.readText"]);
        check_symbols(&fixture, &reached, &both).expect("the two lists");
        rejected_by_build(&fixture, &reached, &reached, "the descriptor");
        rejected_by_build(&fixture, &both, &both, "the lowered program");
        assert!(check_symbols(&fixture, &both, &both).is_err());
        assert!(check_symbols(&fixture, &reached, &reached).is_err());
    }

    /// The runtime reads at most `MAX_ORIGINS` rows.
    #[test]
    fn an_origin_table_the_runtime_does_not_read_is_refused() {
        let origins = |rows| vec![SourceOrigin::new("a", ByteSpan::new(0, 1)); rows];
        assert!(origin_table(&origins(MAX_ORIGINS)).is_ok());
        assert!(matches!(
            origin_table(&origins(MAX_ORIGINS + 1)),
            Err(BuildError::Emit(EmitError::TooLarge("the origin table")))
        ));
    }
}
