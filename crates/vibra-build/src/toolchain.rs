//! Toolchain discovery: a pure function of [`Sources`] and the filesystem. The
//! rule is documented on [`Toolchain::discover`].

use std::path::{Path, PathBuf};

use vibra_codegen::Target;

use crate::error::BuildError;
use crate::profile::Profile;
use crate::sources::Sources;
use crate::system;

/// The target this host links executables for, whose triple is
/// [`Target::triple`], or the reason it has none.
///
/// It is the target of [`Profile::host`]. The answer says nothing of the tools
/// of the machine: a host without them has a target, and
/// [`crate::LinkTools::from_machine`] names what is missing.
///
/// # Errors
///
/// The reason, on a host with no profile.
pub fn native_target() -> Result<Target, &'static str> {
    Profile::host()
        .map(|profile| profile.target)
        .ok_or("no native target on this platform")
}

/// The MSVC linker and the directories of the libraries it links against, as
/// absolute paths found by [`Toolchain::discover`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toolchain {
    /// `link.exe`, which exists.
    pub link: PathBuf,
    /// The library directories, in the order they are passed to the linker: the
    /// MSVC `lib\x64`, the SDK's `ucrt\x64`, and the SDK's `um\x64`.
    pub library_dirs: Vec<PathBuf>,
    /// The MSVC toolset version that was chosen, such as `14.43.34808`.
    pub msvc_version: String,
    /// The Windows SDK version that was chosen, such as `10.0.22621.0`.
    pub sdk_version: String,
}

impl Toolchain {
    /// Finds the linker and the library directories under `sources`.
    ///
    /// # The rule
    ///
    /// Nothing here consults `PATH`, and nothing relies on a developer command
    /// prompt: `VCINSTALLDIR`, `LIB`, and `INCLUDE` are never read. Every path
    /// is built from a source and checked on disk.
    ///
    /// 1. The Visual Studio installation is `Sources::visual_studio` (what
    ///    `vswhere.exe -latest -products * -requires
    ///    Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property
    ///    installationPath` reported). The MSVC toolset is the single line of
    ///    `<install>\VC\Auxiliary\Build\Microsoft.VCToolsVersion.default.txt`,
    ///    trimmed, the toolset the installation marks as default; if that file
    ///    is missing or names no directory, the highest directory name under
    ///    `<install>\VC\Tools\MSVC`, compared as dot-separated integers.
    /// 2. The linker is
    ///    `<install>\VC\Tools\MSVC\<toolset>\bin\Hostx64\x64\link.exe` and the
    ///    MSVC library directory is `<install>\VC\Tools\MSVC\<toolset>\lib\x64`,
    ///    which must hold `msvcrt.lib`.
    /// 3. The Windows SDK root is `Sources::kits_root`, or
    ///    `<program_files_x86>\Windows Kits\10` when the registry named none.
    ///    Its version is the highest directory name of `<root>\Lib`, compared
    ///    as dot-separated integers, that holds both `um\x64\kernel32.lib` and
    ///    `ucrt\x64\ucrt.lib`; a name that is not dot-separated integers is
    ///    never chosen.
    /// 4. The library directories, in order, are the MSVC `lib\x64`, then the
    ///    SDK's `ucrt\x64`, then its `um\x64`.
    ///
    /// # Errors
    ///
    /// Missing linker, missing link files, or a failed filesystem operation.
    pub fn discover(sources: &Sources) -> Result<Self, BuildError> {
        let mut searched = Vec::new();
        let Some(msvc) = find_msvc(sources, &mut searched)? else {
            return Err(BuildError::MissingLinkTool {
                tool: "MSVC linker",
                searched,
            });
        };
        let runtime = msvc.library_dir.join("msvcrt.lib");
        let sdk = if system::readable(&runtime)? {
            find_sdk(sources, &mut searched)?
        } else {
            searched.push(format!("msvcrt.lib: {}", runtime.display()));
            None
        };
        let Some(sdk) = sdk else {
            return Err(BuildError::MissingLinkFiles {
                driver: msvc.link,
                searched,
            });
        };
        Ok(Self {
            link: msvc.link,
            library_dirs: vec![msvc.library_dir, sdk.ucrt, sdk.um],
            msvc_version: msvc.version,
            sdk_version: sdk.version,
        })
    }

    /// Discovers the toolchain of this machine: [`Sources::from_machine`] and
    /// then [`Toolchain::discover`].
    ///
    /// # Errors
    ///
    /// [`BuildError::Unsupported`] off Windows, otherwise as
    /// [`Toolchain::discover`].
    pub fn from_machine() -> Result<Self, BuildError> {
        Self::discover(&Sources::from_machine()?)
    }
}

struct Msvc {
    link: PathBuf,
    library_dir: PathBuf,
    version: String,
}

struct Sdk {
    ucrt: PathBuf,
    um: PathBuf,
    version: String,
}

/// `name` as dot-separated integers; `None` when it is anything else.
fn version_key(name: &str) -> Option<Vec<u64>> {
    name.split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect()
}

/// Numeric version directories, newest first.
fn versions(root: &Path) -> Result<Vec<String>, BuildError> {
    let mut versions = system::entry_names(root)?
        .into_iter()
        .filter_map(|name| version_key(&name).map(|key| (key, name)))
        .collect::<Vec<_>>();
    versions.sort_unstable();
    Ok(versions.into_iter().rev().map(|(_, name)| name).collect())
}

fn find_msvc(
    sources: &Sources,
    searched: &mut Vec<String>,
) -> Result<Option<Msvc>, BuildError> {
    let Some(install) = &sources.visual_studio else {
        searched.push(
            "a Visual Studio installation with the component \
             Microsoft.VisualStudio.Component.VC.Tools.x86.x64: vswhere.exe reported none"
                .to_owned(),
        );
        return Ok(None);
    };
    let tools = install.join("VC").join("Tools").join("MSVC");
    let default_file = install
        .join("VC")
        .join("Auxiliary")
        .join("Build")
        .join("Microsoft.VCToolsVersion.default.txt");
    let mut version = None;
    if let Some(text) = system::read_text(&default_file)? {
        let name = text.trim();
        if !name.is_empty() && system::directory(&tools.join(name))? {
            version = Some(name.to_owned());
        }
    }
    if version.is_none() {
        for name in versions(&tools)? {
            if system::directory(&tools.join(&name))? {
                version = Some(name);
                break;
            }
        }
    }
    let Some(version) = version else {
        searched.push(format!(
            "the default MSVC toolset: {} (absent or naming no directory), then the highest \
             version directory under {}",
            default_file.display(),
            tools.display()
        ));
        return Ok(None);
    };
    let toolset = tools.join(&version);
    let link = toolset
        .join("bin")
        .join("Hostx64")
        .join("x64")
        .join("link.exe");
    let library_dir = toolset.join("lib").join("x64");
    if !system::file(&link)? {
        searched.push(format!("link.exe: {}", link.display()));
        return Ok(None);
    }
    Ok(Some(Msvc {
        link,
        library_dir,
        version,
    }))
}

fn find_sdk(
    sources: &Sources,
    searched: &mut Vec<String>,
) -> Result<Option<Sdk>, BuildError> {
    let root = sources.kits_root.clone().or_else(|| {
        sources
            .program_files_x86
            .as_ref()
            .map(|files| files.join("Windows Kits").join("10"))
    });
    let Some(root) = root else {
        searched.push(
            "the Windows SDK root: the registry value KitsRoot10 is absent and no \
             ProgramFiles(x86) directory is known"
                .to_owned(),
        );
        return Ok(None);
    };
    let lib = root.join("Lib");
    for version in versions(&lib)? {
        let base = lib.join(&version);
        if !system::directory(&base)? {
            continue;
        }
        let ucrt = base.join("ucrt").join("x64");
        let um = base.join("um").join("x64");
        if system::readable(&ucrt.join("ucrt.lib"))?
            && system::readable(&um.join("kernel32.lib"))?
        {
            return Ok(Some(Sdk { ucrt, um, version }));
        }
    }
    searched.push(format!("a Windows SDK version under {} holding um/x64/kernel32.lib and ucrt/x64/ucrt.lib",lib.display()));
    Ok(None)
}
