//! The link tools of a host, whichever driver its profile names.

use std::ffi::OsString;
use std::path::Path;

use vibra_codegen::{HOST_TRIPLE, Target};

use crate::cc::{CcSources, CcToolchain, cc_command, cc_environment};
use crate::error::BuildError;
use crate::link::{LinkCommand, link_command, link_environment};
use crate::profile::{Driver, Profile};
use crate::sources::Sources;
use crate::system;
use crate::toolchain::Toolchain;

/// The ambient facts the discovery of a profile's link tools starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkSources {
    /// The profile whose tools are looked for.
    pub profile: &'static Profile,
    /// The facts for [`Driver::Msvc`].
    pub msvc: Sources,
    /// The facts for [`Driver::Cc`].
    pub cc: CcSources,
}

impl LinkSources {
    /// The profile of this host with no fact known: discovery from it finds
    /// nothing, and says what it looks for.
    ///
    /// # Errors
    ///
    /// [`BuildError::Unsupported`] on a host with no profile.
    pub fn none() -> Result<Self, BuildError> {
        let profile = Profile::host().ok_or_else(|| BuildError::Unsupported {
            host: system::host_os(),
            target: HOST_TRIPLE.to_owned(),
        })?;
        Ok(Self {
            profile,
            msvc: Sources::default(),
            cc: CcSources::default(),
        })
    }

    /// The facts of this machine for the profile of this host.
    ///
    /// # Errors
    ///
    /// As [`LinkSources::none`].
    pub fn from_machine() -> Result<Self, BuildError> {
        let mut sources = Self::none()?;
        match &sources.profile.driver {
            Driver::Msvc => sources.msvc = Sources::from_machine()?,
            Driver::Cc(settings) => sources.cc = CcSources::from_machine(settings),
        }
        Ok(sources)
    }
}

/// The tools that link the executables of one target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkTools {
    /// The MSVC linker and its libraries.
    Msvc(Toolchain),
    /// A C compiler driver.
    Cc(CcToolchain),
}

/// The versions expected by a caller. MSVC supplies both compiler and linker
/// in the selected toolset. Linux identifies its SDK by the host GNU libc.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versions {
    /// SDK or C library version.
    pub sdk: String,
    /// Compiler or MSVC toolset version.
    pub compiler: String,
    /// Linker or MSVC toolset version.
    pub linker: String,
}

impl LinkTools {
    /// Selects tools for a native build and checks any caller-supplied pins.
    ///
    /// # Errors
    ///
    /// Unsupported target, discovery failure or the first version mismatch.
    pub fn select(
        triple: &str,
        sources: &LinkSources,
        pins: Option<&Versions>,
    ) -> Result<Self, BuildError> {
        crate::pipeline::require_host(triple)?;
        let tools = Self::discover(sources)?;
        if let Some(expected) = pins {
            let actual = tools.versions()?;
            for (component, expected, found) in [
                ("SDK", &expected.sdk, actual.sdk),
                ("compiler", &expected.compiler, actual.compiler),
                ("linker", &expected.linker, actual.linker),
            ] {
                if *expected != found {
                    return Err(BuildError::Version {
                        component,
                        expected: expected.clone(),
                        found,
                    });
                }
            }
        }
        Ok(tools)
    }

    /// Versions of the selected tools.
    ///
    /// # Errors
    ///
    /// When the host cannot report the SDK version.
    pub fn versions(&self) -> Result<Versions, BuildError> {
        Ok(match self {
            Self::Msvc(t) => Versions {
                sdk: t.sdk_version.clone(),
                compiler: t.msvc_version.clone(),
                linker: t.msvc_version.clone(),
            },
            Self::Cc(t) => Versions {
                sdk: t.sdk_version()?,
                compiler: t.version.clone(),
                linker: t.linker.clone(),
            },
        })
    }

    /// Finds the tools of the profile of `sources`.
    ///
    /// # Errors
    ///
    /// Those of [`Toolchain::discover`] and [`CcToolchain::discover`].
    pub fn discover(sources: &LinkSources) -> Result<Self, BuildError> {
        match &sources.profile.driver {
            Driver::Msvc => Toolchain::discover(&sources.msvc).map(Self::Msvc),
            Driver::Cc(settings) => {
                CcToolchain::discover(sources.profile.target, settings, &sources.cc)
                    .map(Self::Cc)
            }
        }
    }

    /// The tools of this machine: [`LinkSources::from_machine`] and then
    /// [`LinkTools::discover`].
    ///
    /// # Errors
    ///
    /// Those of the two.
    pub fn from_machine() -> Result<Self, BuildError> {
        Self::select(HOST_TRIPLE, &LinkSources::from_machine()?, None)
    }

    /// The target the tools link for.
    #[must_use]
    pub const fn target(&self) -> Target {
        match self {
            Self::Msvc(_) => Target::WINDOWS_X64,
            Self::Cc(toolchain) => toolchain.target,
        }
    }

    /// The link command for `object` and `archive` into `output`:
    /// [`link_command`] or [`cc_command`].
    #[must_use]
    pub fn command(&self, object: &Path, archive: &Path, output: &Path) -> LinkCommand {
        match self {
            Self::Msvc(toolchain) => link_command(toolchain, object, archive, output),
            Self::Cc(toolchain) => cc_command(toolchain, object, archive, output),
        }
    }

    /// The whole environment the command runs in: [`link_environment`] or
    /// [`cc_environment`].
    #[must_use]
    pub fn environment(&self, work_dir: &Path) -> Vec<(OsString, OsString)> {
        match self {
            Self::Msvc(_) => link_environment(work_dir),
            Self::Cc(toolchain) => cc_environment(toolchain.settings, work_dir),
        }
    }
}
