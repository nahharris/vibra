//! The link by a C compiler driver: its discovery and its command.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use vibra_codegen::Target;

use crate::error::BuildError;
use crate::link::LinkCommand;
use crate::profile::{CcProfile, LinkerVersion};
use crate::system;

/// The ambient facts the discovery of a C compiler driver starts from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CcSources {
    /// Where the driver is looked for, in order, as absolute paths.
    pub drivers: Vec<PathBuf>,
    /// The system root, when the profile gives the driver one.
    pub sysroot: Option<PathBuf>,
}

impl CcSources {
    /// The places `settings` names, and the system root its query prints on
    /// this machine.
    #[must_use]
    pub fn from_machine(settings: &CcProfile) -> Self {
        let sysroot = settings.sysroot.and_then(|sysroot| {
            let (program, arguments) = sysroot.query.split_first()?;
            let printed = ask(settings, Path::new(program), arguments).ok()?;
            Some(PathBuf::from(printed.lines().next()?.trim()))
        });
        Self {
            drivers: settings.drivers.iter().map(PathBuf::from).collect(),
            sysroot,
        }
    }
}

/// A C compiler driver, and the link environment it states, found by
/// [`CcToolchain::discover`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CcToolchain {
    /// The target it links for.
    pub target: Target,
    /// The settings of the target's profile.
    pub settings: &'static CcProfile,
    /// The driver, which exists.
    pub driver: PathBuf,
    /// The first line of its `--version`.
    pub version: String,
    /// The machine it states with `-dumpmachine`.
    pub machine: String,
    /// The first line its linker states as its version.
    pub linker: String,
    /// The system root it is given, when the profile gives it one.
    pub sysroot: Option<PathBuf>,
    /// The files it found for [`CcProfile::inputs`], in that order.
    pub inputs: Vec<PathBuf>,
}

impl CcToolchain {
    /// Finds the driver of `settings` under `sources`, for `target`.
    ///
    /// # The rule
    ///
    /// Nothing here consults the caller's `PATH`, `CC`, `LIBRARY_PATH`, or any
    /// other variable.
    ///
    /// 1. The driver is the first path of [`CcSources::drivers`] that is a
    ///    file.
    /// 2. The machine it states must be [`CcProfile::machine`]: a driver for
    ///    another architecture or C library is refused and no other is tried.
    /// 3. The driver and its linker must each state a version.
    /// 4. The system root, when the profile gives one, must be a directory that
    ///    holds [`crate::Sysroot::files`], and the driver must find every file of
    ///    [`CcProfile::inputs`]. A driver that fails with the answer
    ///    [`crate::Sysroot::absent`] fails this rule, and not rule 2.
    ///
    /// # Errors
    ///
    /// [`BuildError::MissingLinkTool`] when rule 1, 2, or 3 finds no usable
    /// driver, and [`BuildError::MissingLinkFiles`] when the driver is usable and
    /// rule 4 fails. Each lists everything that was looked for and where.
    pub fn discover(
        target: Target,
        settings: &'static CcProfile,
        sources: &CcSources,
    ) -> Result<Self, BuildError> {
        let missing = |searched| BuildError::MissingLinkTool {
            tool: "C compiler driver",
            searched,
        };
        let mut selected = None;
        for path in &sources.drivers {
            if system::file(path)? {
                selected = Some(path);
                break;
            }
        }
        let Some(driver) = selected else {
            let mut searched = sources
                .drivers
                .iter()
                .map(|path| format!("a C compiler driver: {}", path.display()))
                .collect::<Vec<_>>();
            if searched.is_empty() {
                searched.push("a C compiler driver: no place is known".to_owned());
            }
            return Err(missing(searched));
        };

        let machine = match first_line(settings, driver, "-dumpmachine") {
            Ok(machine) => machine,
            Err(line)
                if settings
                    .sysroot
                    .is_some_and(|sysroot| line.contains(sysroot.absent)) =>
            {
                let mut searched = missing_sysroot(settings, sources)?;
                if searched.is_empty() {
                    searched.push(line);
                }
                return Err(BuildError::MissingLinkFiles {
                    driver: driver.clone(),
                    searched,
                });
            }
            Err(line) => return Err(missing(vec![line])),
        };
        if !settings.machine.is(&machine) {
            return Err(missing(vec![format!(
                "a C compiler driver for {}: {} is one for {machine}",
                target.triple(),
                driver.display()
            )]));
        }
        let version = first_line(settings, driver, "--version")
            .map_err(|line| missing(vec![line]))?;
        let linker = linker_version(settings, driver)?;
        let mut searched = missing_sysroot(settings, sources)?;
        let mut inputs = Vec::new();
        for name in settings.inputs {
            let option = format!("-print-file-name={name}");
            // A driver prints the bare name of a file it does not find.
            match first_line(settings, driver, &option).map(PathBuf::from) {
                Ok(path) if path.is_absolute() && system::readable(&path)? => {
                    inputs.push(path);
                }
                Ok(_) => searched.push(format!(
                    "{name}: in the library directories of {}",
                    driver.display()
                )),
                Err(line) => searched.push(line),
            }
        }
        if !searched.is_empty() {
            return Err(BuildError::MissingLinkFiles {
                driver: driver.clone(),
                searched,
            });
        }
        Ok(Self {
            target,
            settings,
            driver: driver.clone(),
            version,
            machine,
            linker,
            sysroot: settings.sysroot.and(sources.sysroot.clone()),
            inputs,
        })
    }
}

/// What the system root of `settings` lacks under `sources`: nothing when the
/// profile gives none.
fn missing_sysroot(
    settings: &CcProfile,
    sources: &CcSources,
) -> Result<Vec<String>, BuildError> {
    let Some(sysroot) = settings.sysroot else {
        return Ok(Vec::new());
    };
    let Some(path) = &sources.sysroot else {
        return Ok(vec![format!(
            "the system root: `{}` named none",
            sysroot.query.join(" ")
        )]);
    };
    if !system::directory(path)? {
        return Ok(vec![format!("the system root: {}", path.display())]);
    }
    let mut missing = Vec::new();
    for name in sysroot.files {
        let file = path.join(name);
        if !system::readable(&file)? {
            missing.push(format!("a file of the system root: {}", file.display()));
        }
    }
    Ok(missing)
}

impl CcToolchain {
    pub(crate) fn sdk_version(&self) -> Result<String, BuildError> {
        let result = if let Some(root) = &self.sysroot {
            // xcrun locates the default SDK, but querying a root under
            // another Xcode can fail even when its SDK is installed.
            // Inspect the same directory we pass to -isysroot.
            let settings = root.join("SDKSettings.plist");
            ask(
                self.settings,
                Path::new("/usr/bin/plutil"),
                &["-extract", "Version", "raw", &settings.to_string_lossy()],
            )
        } else {
            ask(
                self.settings,
                Path::new("/usr/bin/getconf"),
                &["GNU_LIBC_VERSION"],
            )
        };
        result.map(|v| v.trim().to_owned()).map_err(|line| {
            BuildError::MissingLinkTool {
                tool: "SDK version query",
                searched: vec![line],
            }
        })
    }
}

/// What `program` prints for `arguments` in the environment of the driver, or
/// a line that says how it failed.
fn ask(
    settings: &CcProfile,
    program: &Path,
    arguments: &[&str],
) -> Result<String, String> {
    let environment = fixed_environment(settings);
    let arguments = arguments.iter().map(OsString::from).collect::<Vec<_>>();
    let ran = system::run(program, &arguments, &environment);
    if ran.success {
        return Ok(ran.output);
    }
    let command = LinkCommand {
        program: program.to_owned(),
        args: arguments,
    };
    Err(format!("the answer of {command}: {}", ran.output.trim()))
}

/// The first line `driver` prints for `option`.
fn first_line(
    settings: &CcProfile,
    driver: &Path,
    option: &str,
) -> Result<String, String> {
    let printed = ask(settings, driver, &[option])?;
    match printed.lines().next().map(str::trim) {
        Some(line) if !line.is_empty() => Ok(line.to_owned()),
        _ => Err(format!(
            "the answer of {} {option}: nothing",
            driver.display()
        )),
    }
}

/// The first line the linker of `driver` states as its version.
fn linker_version(settings: &CcProfile, driver: &Path) -> Result<String, BuildError> {
    let missing = |line| BuildError::MissingLinkTool {
        tool: "C compiler driver",
        searched: vec![line],
    };
    match settings.linker_version {
        LinkerVersion::Option(option) => {
            first_line(settings, driver, option).map_err(missing)
        }
        LinkerVersion::Program { name, option } => {
            let query = format!("-print-prog-name={name}");
            // A driver prints the bare name of a program it does not find.
            let linker =
                PathBuf::from(first_line(settings, driver, &query).map_err(missing)?);
            if !(linker.is_absolute() && system::file(&linker)?) {
                return Err(missing(format!(
                    "the linker {name}: in the program directories of {}",
                    driver.display()
                )));
            }
            first_line(settings, &linker, option).map_err(missing)
        }
    }
}

fn fixed_environment(settings: &CcProfile) -> Vec<(OsString, OsString)> {
    settings
        .environment
        .iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect()
}

/// The link command for `object` and `archive` into `output`:
///
/// ```text
/// <driver> <options> [<sysroot option> <sysroot>] -o <output> <object> <archive> <libraries>
/// ```
///
/// A pure function of its arguments. A relative path is given from `./`, so
/// that the driver reads none as an option or as a file of options.
#[must_use]
pub fn cc_command(
    toolchain: &CcToolchain,
    object: &Path,
    archive: &Path,
    output: &Path,
) -> LinkCommand {
    let settings = toolchain.settings;
    let mut args = settings
        .options
        .iter()
        .map(OsString::from)
        .collect::<Vec<_>>();
    if let (Some(sysroot), Some(path)) = (settings.sysroot, &toolchain.sysroot) {
        args.extend([sysroot.option.into(), path.into()]);
    }
    args.push("-o".into());
    args.extend([output, object, archive].map(|path| Path::new(".").join(path).into()));
    args.extend(settings.libraries.iter().map(OsString::from));
    LinkCommand {
        program: toolchain.driver.clone(),
        args,
    }
}

/// The environment the driver links in: the fixed variables of its profile,
/// and the directory of its temporary files, set to the work directory. No
/// variable of the caller is passed on.
#[must_use]
pub fn cc_environment(
    settings: &CcProfile,
    work_dir: &Path,
) -> Vec<(OsString, OsString)> {
    let mut environment = fixed_environment(settings);
    environment.push((settings.temporary.into(), work_dir.into()));
    environment
}
