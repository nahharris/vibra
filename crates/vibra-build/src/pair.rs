//! Production of a private system executable and its chapter 04 manifest.
//! Selection and retention belong to the publisher.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use vibra_codegen::{GENERATOR_VERSION, Inputs, RUNTIME_ABI};
use vibra_syntax::canonical_string as quote;
use vibra_workspace::SourceSnapshot;
use vibra_workspace::run::PreparedTarget;

use crate::link::MSVC_OPTIONS;
use crate::pipeline::{require_host, target_object};
use crate::system::{self, BuildFiles};
use crate::{
    ArchiveProfile, BuildError, BuildOptions, Driver, LinkSources, LinkTools, Object,
    Profile, SYSTEM_LIBRARIES, Target, Versions, contents, link_object, manifest,
};

/// A verified private pair. No path here is a published selection.
#[derive(Debug)]
pub struct StagedPair {
    /// Absolute path to the system executable.
    pub executable: PathBuf,
    /// Absolute path to its laid-out manifest.
    pub manifest: PathBuf,
    /// Canonical text for the result envelope.
    pub canonical: String,
    /// Hash of the portable record, independent of the linker.
    pub semantic_identity: String,
    /// Hash of the exact bytes the linker emitted.
    pub artifact_identity: String,
    /// Hash of the laid-out file, including its final LF.
    pub manifest_digest: String,
}

fn digest(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

fn mismatch(message: &str) -> BuildError {
    BuildError::Mismatch(message.to_owned())
}

/// Only the package assembler writes the pin. Match the entire canonical
/// document, including the triple and major, before copying bytes to link.
///
/// # Errors
///
/// Returns the first profile, format or digest mismatch.
pub fn checked_archive(
    profile: &Profile,
    pin: Option<&[u8]>,
    bytes: &[u8],
) -> Result<String, BuildError> {
    let found = contents::contents(&mut Cursor::new(bytes))
        .map_err(|error| mismatch(&error.to_string()))?
        .ok_or_else(|| mismatch("unrecognized system archive"))?;
    if let Some(reason) = found.mismatch(profile.target, ArchiveProfile::System) {
        return Err(BuildError::Mismatch(reason));
    }
    let hash = digest(bytes);
    let triple = profile.target.triple();
    let expected = format!(
        "{{\n  format = @archivePin.v1\n  triple = \"{triple}\"\n  \
         digest = \"{hash}\"\n}}\n"
    );
    if pin != Some(expected.as_bytes()) {
        return Err(mismatch("system archive disagrees with the installed pin"));
    }
    Ok(hash)
}

fn platform(
    profile: &Profile,
    versions: &Versions,
    object: &Object,
    inputs: &Inputs,
    archive: &str,
) -> String {
    let target = profile.target;
    let cpu = quote(target.baseline());
    let convention = quote(target.abi());
    let mut flags = target.flags().to_vec();
    flags.sort_unstable();
    let settings = flags
        .into_iter()
        .map(|(key, value)| format!("{} = {}", quote(key), quote(value)))
        .collect::<Vec<_>>()
        .join(" ");
    let (options, libraries) = match profile.driver {
        Driver::Msvc => (MSVC_OPTIONS, SYSTEM_LIBRARIES.as_slice()),
        Driver::Cc(cc) => (cc.options, cc.libraries),
    };
    let options = options
        .iter()
        .map(|option| quote(option))
        .collect::<Vec<_>>()
        .join(" ");
    let object = digest(object.as_bytes());
    let mut links = format!(
        "{{kind = @object digest = \"{object}\"}} \
         {{kind = @archive profile = @system digest = \"{archive}\"}}"
    );
    for library in libraries {
        let argument = quote(library);
        links.push_str(&format!(" {{kind = @library argument = {argument}}}"));
    }
    let sdk = quote(&versions.sdk);
    let compiler = quote(&versions.compiler);
    let linker = quote(&versions.linker);
    let launch = digest(&inputs.launch_record);
    let origins = &inputs.origins_digest;
    format!(
        "{{cpu = {cpu} callingConvention = {convention} \
         generator = {{name = \"cranelift\" version = \"{GENERATOR_VERSION}\" \
         settings = [{settings}]}} descriptor = {{runtimeAbi = {RUNTIME_ABI}u32 \
         launchRecord = \"{launch}\" origins = \"{origins}\"}} \
         sdk = {sdk} compiler = {compiler} linker = {linker} \
         options = [{options}] inputs = [{links}]}}"
    )
}

/// Check the emitted byte strings survived the link. Admission of the
/// relocated descriptor itself remains the system launcher's job.
fn embedded(bytes: &[u8], inputs: &Inputs) -> Result<(), BuildError> {
    for expected in [
        inputs.launch_record.as_slice(),
        inputs.origins.as_slice(),
        inputs.origins_digest.as_bytes(),
    ] {
        if expected.is_empty() || memchr::memmem::find(bytes, expected).is_none() {
            return Err(mismatch("linked output lost a descriptor input"));
        }
    }
    Ok(())
}

/// Produce an unpublished generation from the original checked snapshot.
/// The caller supplies an unused scratch name under a private directory.
/// The returned pair is in its own subdirectory, separate from link inputs.
///
/// # Errors
///
/// Refuses unsupported triples, absent or incompatible installed tools,
/// mismatched snapshots, link failures and unverifiable output. Never
/// adopts or overwrites an existing scratch directory.
pub fn produce_pair(
    snapshot: &SourceSnapshot,
    prepared: &PreparedTarget,
    triple: &str,
    scratch: &Path,
) -> Result<StagedPair, BuildError> {
    let plan = plan_link(prepared, triple)?;
    produce_with(snapshot, scratch, plan, None)
}

pub(crate) struct LinkPlan<'a> {
    prepared: &'a PreparedTarget,
    object: Object,
    inputs: Inputs,
    pub(crate) profile: &'static Profile,
    versions: Versions,
    toolchain: LinkTools,
}

pub(crate) fn plan_link<'a>(
    prepared: &'a PreparedTarget,
    triple: &str,
) -> Result<LinkPlan<'a>, BuildError> {
    require_host(triple)?;
    // Check representation limits before probing the machine. Keep the
    // same object for linking, descriptor verification and provenance.
    let (object, inputs) = target_object(prepared, triple)?;
    let sources = LinkSources::from_machine()?;
    let profile = sources.profile;
    let versions = profile.pins();
    let toolchain = LinkTools::select(triple, &sources, Some(&versions))?;
    Ok(LinkPlan {
        prepared,
        object,
        inputs,
        profile,
        versions,
        toolchain,
    })
}

pub(crate) type Evidence =
    Result<(vibra_workspace::identity::build::BuildIdentity, String), &'static str>;

pub(crate) fn produce_with(
    snapshot: &SourceSnapshot,
    scratch: &Path,
    plan: LinkPlan<'_>,
    early: Option<Evidence>,
) -> Result<StagedPair, BuildError> {
    let (identity, evidence) = early
        .unwrap_or_else(|| plan.prepared.build_evidence(snapshot))
        .map_err(mismatch)?;
    link_checked(scratch, plan, |files, output, bytes, provenance| {
        let triple = files.triple;
        let manifest = output.with_file_name("program.build.vibon");
        let provenance = provenance();
        let file = manifest::assemble(
            &identity.record,
            &identity.semantic_identity,
            &evidence,
            &provenance,
            triple,
            bytes,
        )
        .map_err(mismatch)?;
        files.create_file(&manifest, file.as_bytes())?;
        let read_back = files.read(&manifest)?;
        if read_back != file.as_bytes() || files.read(output)? != bytes {
            return Err(mismatch("staged files changed on reopen"));
        }
        let canonical = manifest::verify(&read_back, bytes, files.target, triple)
            .map_err(mismatch)?;
        Ok(StagedPair {
            executable: output.to_owned(),
            manifest,
            canonical,
            semantic_identity: identity.semantic_identity,
            artifact_identity: digest(bytes),
            manifest_digest: digest(&read_back),
        })
    })
}

/// Only the publisher needs provenance, so leave its computation lazy.
pub(crate) fn development_image(
    scratch: &Path,
    plan: LinkPlan<'_>,
) -> Result<PathBuf, BuildError> {
    link_checked(scratch, plan, |files, output, bytes, _| {
        if files.read(output)? != bytes {
            return Err(mismatch("development image changed on reopen"));
        }
        Ok(output.to_owned())
    })
}

fn link_checked<T>(
    scratch: &Path,
    plan: LinkPlan<'_>,
    accept: impl FnOnce(
        &BuildFiles<'_>,
        &Path,
        &[u8],
        &dyn Fn() -> String,
    ) -> Result<T, BuildError>,
) -> Result<T, BuildError> {
    let LinkPlan {
        prepared,
        object,
        inputs,
        profile,
        versions,
        toolchain,
    } = plan;
    let triple = profile.target.triple();
    let files = BuildFiles {
        target: &prepared.plan().target,
        triple,
    };
    let installed = files.installation()?;
    let pin = system::archive_pin(&installed.join("archive.vibon"))?;
    let work_dir = files.fresh_dir(scratch)?;
    let archive = work_dir.join(profile.archive_file);
    let pair = files.fresh_dir(&work_dir.join("pair"))?;
    let output = pair.join(if profile.target == Target::WINDOWS_X64 {
        "program.exe"
    } else {
        "program"
    });
    let manifest = pair.join("program.build.vibon");
    let archive_hash = {
        let bytes = files.read(&installed.join(profile.archive_file))?;
        let hash = checked_archive(profile, pin.as_deref(), &bytes)?;
        files.create_file(&archive, &bytes)?;
        hash
    };
    let options = BuildOptions {
        triple: triple.to_owned(),
        toolchain,
        archive,
        profile: ArchiveProfile::System,
        work_dir,
        output: output.clone(),
    };
    let finish = || {
        let built = link_object(files.target, &object, &options)?;
        let bytes = files.read(&output)?;
        embedded(&bytes, &inputs)?;
        if files.read(&built.object)? != object.as_bytes()
            || digest(&files.read(&options.archive)?) != archive_hash
        {
            return Err(mismatch("link inputs changed in staging"));
        }
        accept(&files, &output, &bytes, &|| {
            platform(profile, &versions, &object, &inputs, &archive_hash)
        })
    };
    let result = finish();
    let cleanup = files.remove_file(&options.archive);
    result
        .and_then(|pair| cleanup.map(|()| pair))
        .map_err(|error| {
            system::without_output(&manifest, system::without_output(&output, error))
        })
}

// Keep the installed bytes for the image writer and the final check.
struct Runtime {
    pair: PathBuf,
    dll: Vec<u8>,
    imports: Vec<u8>,
    entry: Vec<u8>,
}

fn stage_runtime(
    files: &BuildFiles<'_>,
    scratch: &Path,
    precheck: bool,
) -> Result<Runtime, BuildError> {
    let installed = files.installation()?;
    let source = installed.join("worker");
    let archive_pin = files.read(&installed.join("archive.vibon"))?;
    let dll = files.read(&source.join(WORKER_DLL))?;
    let imports = files.read(&source.join(WORKER_IMPORTS))?;
    let entry = files.read(&source.join(WORKER_ENTRY))?;
    let pin = format!(
        "{{\n  format = @developmentRuntime.v1\n  archivePin = \"{}\"\n  \
         runtime = \"{}\"\n  imports = \"{}\"\n  entry = \"{}\"\n}}\n",
        digest(&archive_pin),
        digest(&dll),
        digest(&imports),
        digest(&entry)
    );
    if files.read(&source.join("runtime.vibon"))? != pin.as_bytes() {
        return Err(mismatch("development runtime disagrees with installed pin"));
    }
    let work = files.fresh_dir(scratch)?;
    let pair = files.fresh_dir(&work.join("pair"))?;
    files.create_file(&pair.join(WORKER_DLL), &dll)?;
    files.create_file(&work.join(WORKER_IMPORTS), &imports)?;
    files.create_file(&work.join(WORKER_ENTRY), &entry)?;
    // The first open of a newly staged DLL is costly on Windows. Finish
    // that read while the calling thread lowers and emits the program.
    if precheck && files.read(&pair.join(WORKER_DLL))? != dll {
        return Err(mismatch("worker runtime changed in staging"));
    }
    Ok(Runtime {
        pair,
        dll,
        imports,
        entry,
    })
}

/// Stage the pinned development runtime concurrently with object generation.
/// Keep the generator on the session thread for function reuse.
pub(crate) fn worker_image(
    scratch: &Path,
    prepared: &PreparedTarget,
    triple: &str,
) -> Result<PathBuf, BuildError> {
    require_host(triple)?;
    let files = BuildFiles {
        target: &prepared.plan().target,
        triple,
    };
    // Small projects have too little emission work to hide the extra
    // thread and read. The count includes the embedded library.
    let compile = || target_object(prepared, triple);
    let (compiled, runtime) = if prepared.program.module_set().functions().len() >= 512
    {
        system::alongside(compile, || stage_runtime(&files, scratch, true))
    } else {
        (compile(), None)
    };
    let (object, inputs) = compiled?;
    if object.target() != Target::WINDOWS_X64 {
        return Err(mismatch("development worker requires Windows x64 MSVC"));
    }
    let Runtime {
        pair,
        dll,
        imports,
        entry,
    } = runtime.unwrap_or_else(|| stage_runtime(&files, scratch, false))?;
    let output = pair.join("program.exe");
    let generated = scratch.join(crate::OBJECT_FILE);
    files.create_file(&generated, object.as_bytes())?;
    let image = crate::worker_pe::emit(object.as_bytes(), &entry, &dll)
        .ok_or_else(|| mismatch("unsupported Windows worker image inputs"))?;
    files.create_file(&output, &image)?;
    embedded(&image, &inputs)?;
    for (path, bytes) in [
        (generated, object.as_bytes()),
        (scratch.join(WORKER_IMPORTS), imports.as_slice()),
        (scratch.join(WORKER_ENTRY), entry.as_slice()),
        (pair.join(WORKER_DLL), dll.as_slice()),
    ] {
        if files.read(&path)? != bytes {
            return Err(mismatch("worker inputs changed in staging"));
        }
    }
    if files.read(&output)? != image {
        return Err(mismatch("worker executable changed on reopen"));
    }
    Ok(output)
}

pub(crate) const WORKER_DLL: &str = "vibra_nexus_bridge.dll";
pub(crate) const WORKER_IMPORTS: &str = "vibra_nexus_bridge.dll.lib";
pub(crate) const WORKER_ENTRY: &str = "entry.obj";
