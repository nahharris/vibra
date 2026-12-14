//! The build pipeline: a checked program in, an executable out.

use std::path::{Path, PathBuf};

use vibra_codegen::{Inputs, Target, emit};
use vibra_exec::{Program, verified};
use vibra_host::launch_data::{encode_origins, origins_digest};
use vibra_ir::CheckedProgram;

use crate::error::BuildError;
use crate::link::{LinkCommand, link_command, link_environment, run_link};
use crate::system;
use crate::toolchain::Toolchain;

/// The file name of the object inside the work directory.
pub const OBJECT_FILE: &str = "vibra-program.obj";

/// What a build needs besides the program. Every path is the caller's.
#[derive(Clone, Debug)]
pub struct BuildOptions {
    /// The target. Only [`Target::WINDOWS_X64`] can be linked, and only on a
    /// Windows host.
    pub target: Target,
    /// The linker and libraries, from [`Toolchain::discover`].
    pub toolchain: Toolchain,
    /// The runtime archive (`vibra_nexus_bridge.lib`). How a compiler finds it
    /// is not this crate's concern.
    pub archive: PathBuf,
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
    /// What the generator was given besides the program and the target.
    pub inputs: Inputs,
    /// What the linker printed; empty when it printed nothing.
    pub link_output: String,
}

/// Lowers, verifies, generates, and links `checked`. The generator's
/// `registry_minor` is the lowered program's own
/// ([`Program::registry_minor`]). The executable has no launch record, so the
/// runtime refuses it at admission.
///
/// # Errors
///
/// [`BuildError`]: the host or target is unsupported, the lowering, the
/// verifier, or the generator refused the program, a file could not be
/// written, or the linker failed. No executable remains at the output path
/// after an error.
pub fn build_executable(
    checked: &CheckedProgram,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    require_supported(options.target)?;
    let lowered = vibra_lower::lower(checked).map_err(BuildError::Lower)?;
    build_program(&lowered, inputs(&lowered), options)
}

/// What the generator is given besides `program`. A checked program names no
/// target, so there is no launch record to write: the record is zero bytes,
/// which is no record, and the runtime refuses the object at that fact of its
/// admission. The origin table is the empty one, with its digest.
fn inputs(program: &Program) -> Inputs {
    let origins = encode_origins(&[]).into_bytes();
    Inputs {
        registry_minor: program.registry_minor(),
        launch_record: Vec::new(),
        origins_digest: origins_digest(&origins),
        origins,
    }
}

/// As [`build_executable`], from lowered execution IR and the generator's
/// inputs. [`build_executable`] is the lowering before this.
///
/// # Errors
///
/// As [`build_executable`], except for the lowering.
pub fn build_program(
    program: &Program,
    inputs: Inputs,
    options: &BuildOptions,
) -> Result<Built, BuildError> {
    require_supported(options.target)?;
    // `link.exe` does not report a missing library given by a `\\?\` path: it
    // drops it, and the link fails later with unresolved symbols. The archive
    // is the driver's input, so it is checked here, where the cause is known.
    if !system::is_file(&options.archive) {
        return Err(BuildError::Io {
            action: "find the runtime archive",
            path: options.archive.clone(),
            message: "no such file".to_owned(),
        });
    }
    let proof = verified(program).map_err(BuildError::Verify)?;
    let object = emit(proof, &options.target, &inputs).map_err(BuildError::Emit)?;
    system::create_dir_all(&options.work_dir)?;
    if let Some(parent) = options
        .output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
    {
        system::create_dir_all(parent)?;
    }
    let object_path = options.work_dir.join(OBJECT_FILE);
    system::write_file(&object_path, object.as_bytes())?;
    let command = link_command(
        &options.toolchain,
        &object_path,
        &options.archive,
        &options.output,
    );
    let link_output = link_object(&command, &options.work_dir, &options.output)?;
    Ok(Built {
        executable: options.output.clone(),
        object: object_path,
        command,
        inputs,
        link_output,
    })
}

/// Runs `command` in the linker environment of `work_dir`, after removing any
/// file at `output`, and removes `output` again if the link fails: a failed
/// link leaves no executable, and a stale one is never mistaken for a new one.
///
/// # Errors
///
/// [`BuildError::LinkFailed`], or [`BuildError::Io`] when `output` cannot be
/// removed.
pub fn link_object(
    command: &LinkCommand,
    work_dir: &Path,
    output: &Path,
) -> Result<String, BuildError> {
    system::remove_file(output)?;
    let result = run_link(command, &link_environment(work_dir));
    if result.is_err() {
        system::remove_file(output)?;
    }
    result
}

fn require_supported(target: Target) -> Result<(), BuildError> {
    if target == Target::WINDOWS_X64 && system::host_is_windows() {
        Ok(())
    } else {
        Err(BuildError::Unsupported {
            host: system::host_os(),
            target: target.triple(),
        })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use vibra_exec::FuncId;
    use vibra_host::launch_data::{RecordError, decode, decode_origins};

    use super::*;

    /// The record of a build is no record the runtime decodes, and that is the
    /// envelope's fault and no recipe's. Its origin table is the empty one,
    /// under its own digest.
    #[test]
    fn a_build_gives_no_launch_record_and_the_empty_origin_table() {
        let given = inputs(&Program::new(Vec::new(), FuncId(0)));
        assert!(given.launch_record.is_empty());
        let error = decode(&given.launch_record).expect_err("no record");
        assert!(matches!(error, RecordError::Field(_)), "{error:?}");
        let origins = decode_origins(&given.origins).expect("an origin table");
        assert!(origins.is_empty());
        assert_eq!(given.origins_digest, origins_digest(&given.origins));
    }
}
