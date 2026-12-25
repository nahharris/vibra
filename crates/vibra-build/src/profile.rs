//! The target profiles: for each target, everything that decides what is
//! linked and with what, stated once as data.
//!
//! A [`Profile`] binds the [`Target`] (triple, object format, architecture,
//! CPU baseline, ABI) to the file of the runtime archive, the driver that
//! links, and, for a C compiler driver, its places, its system root, and its
//! ordered link inputs. Code generation, discovery, the link command, and the
//! check before the link read the same profile, so none of them can choose
//! another host than the others. A new platform is a new row of [`PROFILES`].

use vibra_codegen::Target;

/// Everything the build of one target depends on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    /// The triple, the object format, the architecture, the CPU baseline, and
    /// the ABI.
    pub target: Target,
    /// The file name of the runtime archive.
    pub archive_file: &'static str,
    /// What links.
    pub driver: Driver,
}

/// What links the executables of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    /// The MSVC `link.exe` with the libraries of the toolset and of the
    /// Windows SDK: [`crate::Toolchain`] and [`crate::link_command`].
    Msvc,
    /// A C compiler driver: [`crate::CcToolchain`] and [`crate::cc_command`].
    Cc(CcProfile),
}

/// The settings of a link by a C compiler driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CcProfile {
    /// The absolute paths the driver is looked for at. The first that is a
    /// file is used, and no other place is.
    pub drivers: &'static [&'static str],
    /// The machine the driver must compile for.
    pub machine: Machine,
    /// The system root given to the driver, or nothing when the driver's own
    /// is used.
    pub sysroot: Option<Sysroot>,
    /// The options before the inputs.
    pub options: &'static [&'static str],
    /// The files of the link environment the driver must find, by the name it
    /// is asked for them.
    pub inputs: &'static [&'static str],
    /// The libraries after the object and the archive, in order.
    pub libraries: &'static [&'static str],
    /// The option that makes the driver's linker state its version.
    pub linker_version: &'static str,
    /// The variable that names the directory of temporary files.
    pub temporary: &'static str,
    /// The rest of the environment of the driver.
    pub environment: &'static [(&'static str, &'static str)],
}

/// What the machine a C compiler driver states (`-dumpmachine`) must be.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Machine {
    /// The spellings of the architecture, the first part of the name.
    pub architectures: &'static [&'static str],
    /// The system, which another part starts with.
    pub system: &'static str,
    /// What no part may start with: the systems' other C libraries and ABIs.
    pub refused: &'static [&'static str],
}

impl Machine {
    /// Whether `name`, such as `x86_64-linux-gnu`, is this machine.
    #[must_use]
    pub fn is(&self, name: &str) -> bool {
        let mut parts = name.trim().split('-');
        let architecture = parts.next().unwrap_or_default();
        let rest = parts.collect::<Vec<_>>();
        self.architectures.contains(&architecture)
            && rest.iter().any(|part| part.starts_with(self.system))
            && !rest
                .iter()
                .any(|part| self.refused.iter().any(|other| part.starts_with(other)))
    }
}

/// How the system root is found and given to the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sysroot {
    /// The option the path follows, such as `-isysroot`.
    pub option: &'static str,
    /// The program, by absolute path, and the arguments that print the path.
    pub query: &'static [&'static str],
}

/// The profile of each target an executable is linked for.
pub static PROFILES: &[Profile] = &[
    Profile {
        target: Target::WINDOWS_X64,
        archive_file: "vibra_nexus_bridge.lib",
        driver: Driver::Msvc,
    },
    Profile {
        target: Target::LINUX_X64,
        archive_file: "libvibra_nexus_bridge.a",
        driver: Driver::Cc(LINUX_X64),
    },
];

/// The link of `x86_64-unknown-linux-gnu`: a position-independent executable
/// against the GNU C library of the machine, by its own C compiler driver.
///
/// The libraries are those `rustc --print native-static-libs` prints for the
/// archive. The directories in `PATH` are where the driver looks for the
/// linker it runs; the `PATH` of the caller is never read.
const LINUX_X64: CcProfile = CcProfile {
    drivers: &["/usr/bin/cc", "/usr/bin/gcc", "/usr/bin/clang"],
    machine: Machine {
        architectures: &["x86_64"],
        system: "linux",
        refused: &["musl", "gnux32", "android", "uclibc"],
    },
    sysroot: None,
    options: &["-m64", "-pie"],
    inputs: &["Scrt1.o", "crti.o", "crtn.o", "libc.so", "libgcc_s.so"],
    libraries: &[
        "-lgcc_s",
        "-lutil",
        "-lrt",
        "-lpthread",
        "-lm",
        "-ldl",
        "-lc",
    ],
    linker_version: "-Wl,--version",
    temporary: "TMPDIR",
    environment: &[("PATH", "/usr/bin:/bin"), ("LC_ALL", "C")],
};

impl Profile {
    /// The profile of `triple`, or nothing for a triple with none.
    #[must_use]
    pub fn of(triple: &str) -> Option<&'static Self> {
        PROFILES
            .iter()
            .find(|profile| profile.target.triple() == triple)
    }

    /// The profile of this host, or nothing on a host that links for no
    /// target.
    #[must_use]
    pub fn host() -> Option<&'static Self> {
        Self::of(Target::host()?.triple())
    }
}
