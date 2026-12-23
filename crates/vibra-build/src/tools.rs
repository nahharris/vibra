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

impl LinkTools {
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
        Self::discover(&LinkSources::from_machine()?)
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
