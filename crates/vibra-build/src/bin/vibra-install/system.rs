//! Installation uses only the extracted package, the host's link tools
//! and one new directory. It never updates an existing installation.

use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use vibra_build::{LinkSources, LinkTools, Profile, checked_archive};

pub(super) use std::process::ExitCode as Status;

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    if fs::read(path)? != bytes {
        return Err(io::Error::other("installed bytes differ from the bundle"));
    }
    Ok(())
}

fn copy_bundle(
    profile: &Profile,
    root: &Path,
    destination: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let platform = Path::new("vibra-toolchain").join(profile.target.triple());
    let package = root.join(&platform);
    let pin = fs::read(package.join("archive.vibon"))?;
    let archive = fs::read(package.join(profile.archive_file))?;
    let digest = checked_archive(profile, Some(&pin), &archive)?;
    let name = format!("vibra{}", env::consts::EXE_SUFFIX);
    let cli = fs::read(root.join(&name))?;
    let license = fs::read(root.join("LICENSE"))?;
    if cli.is_empty() || license.is_empty() {
        return Err("empty CLI or license in package".into());
    }
    fs::create_dir(destination)?;
    let installed = destination.join(platform);
    fs::create_dir(destination.join("vibra-toolchain"))?;
    fs::create_dir(&installed)?;
    write_new(&installed.join(profile.archive_file), &archive)?;
    write_new(&installed.join("archive.vibon"), &pin)?;
    write_new(&destination.join("LICENSE"), &license)?;
    let command = destination.join(name);
    write_new(&command, &cli)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&command, fs::Permissions::from_mode(0o755))?;
    }
    println!("Installed {}\nSystem archive {digest}", command.display());
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let profile = Profile::host().ok_or("unsupported host")?;
    println!("{}", super::requirements(profile));
    let mut operands = env::args_os().skip(1);
    let (Some(arg), None) = (operands.next(), operands.next()) else {
        return Err("usage: vibra-install --requirements | DESTINATION".into());
    };
    if arg == "--requirements" {
        return Ok(());
    }
    if arg.is_empty() || arg.as_encoded_bytes().starts_with(b"-") {
        return Err("expected a new destination directory".into());
    }
    let sources = LinkSources::from_machine()?;
    LinkTools::select(profile.target.triple(), &sources, Some(&profile.pins()))?;
    let installer = env::current_exe()?;
    let root = installer.parent().ok_or("missing package directory")?;
    let destination = std::path::absolute(arg)?;
    copy_bundle(profile, root, &destination)
        .map_err(|e| format!("cannot install to {}: {e}", destination.display()).into())
}

pub(super) fn install() -> Status {
    match run() {
        Ok(()) => Status::SUCCESS,
        Err(error) => {
            eprintln!("Installation failed: {error}");
            Status::FAILURE
        }
    }
}
