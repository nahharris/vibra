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
    /// Exact SDK, compiler and linker versions shipped with this driver.
    versions: [&'static str; 3],
}

/// What links the executables of a target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driver {
    /// The MSVC `link.exe` with the libraries of the toolset and of the
    /// Windows SDK: [`crate::Toolchain`] and [`crate::link_command`].
    Msvc,
    /// A C compiler driver: [`crate::CcToolchain`] and [`crate::cc_command`].
    Cc(&'static CcProfile),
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
    /// How the driver's linker is made to state its version.
    pub linker_version: LinkerVersion,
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

/// How the linker that a C compiler driver runs is made to state its version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkerVersion {
    /// By an option of the driver, which hands it to its linker.
    Option(&'static str),
    /// By running the linker itself. Apple's driver adds the inputs of a link to
    /// every call of its linker, which then links and fails for want of a
    /// program.
    Program {
        /// The name the driver states the path of (`-print-prog-name`).
        name: &'static str,
        /// The option of the linker.
        option: &'static str,
    },
}

/// How the system root is found and given to the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sysroot {
    /// The option the path follows, such as `-isysroot`.
    pub option: &'static str,
    /// The program, by absolute path, and the arguments that print the path.
    pub query: &'static [&'static str],
    /// The files it must hold, relative to it.
    pub files: &'static [&'static str],
    /// What the driver's answer holds when it fails because the machine has no
    /// system root, which is no absent driver.
    pub absent: &'static str,
}

/// The profile of each target an executable is linked for.
pub static PROFILES: &[Profile] = &[
    Profile {
        target: Target::WINDOWS_X64,
        archive_file: "vibra_nexus_bridge.lib",
        driver: Driver::Msvc,
        versions: ["10.0.26100.0", "14.52.37025", "14.52.37025"],
    },
    Profile {
        target: Target::LINUX_X64,
        archive_file: "libvibra_nexus_bridge.a",
        driver: Driver::Cc(&LINUX_X64),
        versions: [
            "glibc 2.43",
            "cc (Ubuntu 15.2.0-16ubuntu1) 15.2.0",
            "GNU ld (GNU Binutils for Ubuntu) 2.46",
        ],
    },
    Profile {
        target: Target::MACOS_ARM64,
        archive_file: "libvibra_nexus_bridge.a",
        driver: Driver::Cc(&MACOS_ARM64),
        versions: [
            "26.5",
            "Apple clang version 21.0.0 (clang-2100.1.1.101)",
            "@(#)PROGRAM:ld PROJECT:ld-1267",
        ],
    },
];

/// The link of `x86_64-unknown-linux-gnu`: a position-independent executable
/// against the GNU C library of the machine, by its own C compiler driver.
///
/// The libraries are those `rustc --print native-static-libs` prints for the
/// archive. The directories in `PATH` are where the driver looks for the
/// linker it runs; the `PATH` of the caller is never read.
static LINUX_X64: CcProfile = CcProfile {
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
    linker_version: LinkerVersion::Option("-Wl,--version"),
    temporary: "TMPDIR",
    environment: &[("PATH", "/usr/bin:/bin"), ("LC_ALL", "C")],
};

/// The link of `aarch64-apple-darwin`: by the compiler driver of the selected
/// Apple developer tools, against the macOS SDK that `xcrun` names.
///
/// `/usr/bin/clang` and `/usr/bin/xcrun` are on every Mac. Without developer
/// tools each fails and says so, which is an absent driver; with tools and no SDK
/// `/usr/bin/clang` fails too, and says that. The libraries are those `rustc
/// --print native-static-libs` prints for the archive without `-lSystem`, which
/// the driver itself adds to every link: named twice, the linker warns of it. The
/// oldest system an executable runs on is the one `rustc` builds the archive for,
/// stated so that the machine that links does not decide it.
static MACOS_ARM64: CcProfile = CcProfile {
    drivers: &["/usr/bin/clang"],
    machine: Machine {
        architectures: &["arm64"],
        system: "darwin",
        refused: &[],
    },
    sysroot: Some(Sysroot {
        option: "-isysroot",
        query: &["/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-path"],
        files: &["usr/lib/libSystem.tbd"],
        absent: "unable to locate a suitable SDK",
    }),
    // Omit the debug map at link time. Its archive member names embed
    // the private staging directory in the signed Mach-O string table.
    options: &["-arch", "arm64", "-mmacosx-version-min=11.0", "-Wl,-S"],
    inputs: &[],
    libraries: &["-liconv", "-lc", "-lm"],
    linker_version: LinkerVersion::Program {
        name: "ld",
        option: "-v",
    },
    temporary: "TMPDIR",
    environment: &[],
};

impl Profile {
    /// The package's expectations, independent of discovery on this machine.
    #[must_use]
    pub fn pins(&self) -> crate::Versions {
        let [sdk, compiler, linker] = self.versions.map(str::to_owned);
        crate::Versions {
            sdk,
            compiler,
            linker,
        }
    }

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
