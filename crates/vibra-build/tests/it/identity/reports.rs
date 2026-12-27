//! Host reports independent of the driver's profile table and discovery.
//! These commands belong to tests only. They never select tools for Vibra.

use std::path::Path;
use std::process::Command;

use vibra_build::{BuildError, LinkSources, LinkTools};

use crate::linked::ended;

fn report(program: &str, args: &[&str]) -> String {
    let mut command = Command::new(program);
    command.args(args).env("LC_ALL", "C");
    let ran = ended(&mut command, &[]);
    assert_eq!(ran.status, Some(0), "{command:?}: {ran:?}");
    // Apple ld writes its version on stderr.
    if ran.stdout.trim().is_empty() {
        ran.stderr.join("\n")
    } else {
        ran.stdout
    }
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn first(program: &str, args: &[&str]) -> String {
    report(program, args)
        .lines()
        .next()
        .expect("a version")
        .trim()
        .to_owned()
}

#[cfg(target_os = "linux")]
fn installed() -> [String; 3] {
    let libc = first("/usr/bin/ldd", &["--version"]);
    assert!(libc.contains("GLIBC"), "{libc}");
    let version = libc.split_whitespace().next_back().unwrap();
    [
        format!("glibc {version}"),
        first("/usr/bin/cc", &["--version"]),
        first("/usr/bin/ld", &["--version"]),
    ]
}

#[cfg(target_os = "macos")]
fn installed() -> [String; 3] {
    let sdk = first("/usr/bin/xcrun", &["--sdk", "macosx", "--show-sdk-path"]);
    let plist = Path::new(&sdk).join("SDKSettings.plist");
    let version = first("/usr/bin/xcrun", &["--sdk", "macosx", "--show-sdk-version"]);
    assert_eq!(
        version,
        first(
            "/usr/bin/plutil",
            &["-extract", "Version", "raw", plist.to_str().unwrap()],
        )
    );
    [
        version,
        first("/usr/bin/xcrun", &["clang", "--version"]),
        first("/usr/bin/xcrun", &["ld", "-v"]),
    ]
}

#[cfg(windows)]
fn installed() -> [String; 3] {
    // Ask the developer shell for the active x64 installation instead
    // of walking the driver's toolset directories or Windows Kits registry.
    // Both Windows pins are MSVC toolset versions, not file versions.
    let lines = report(
        "pwsh",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            r#"
        $ErrorActionPreference = 'Stop'
        $query = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
        $vs = & $query -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if (!$vs) { throw 'Visual Studio C++ tools are missing' }
        $shell = Join-Path $vs 'Common7\Tools\Launch-VsDevShell.ps1'
        & $shell -Arch amd64 -HostArch amd64 -SkipAutomaticLocation | Out-Null
        $sdk = $env:WindowsSDKVersion.TrimEnd('\')
        $lib = Join-Path $env:WindowsSdkDir "Lib\$sdk"
        foreach ($file in 'um\x64\kernel32.lib', 'ucrt\x64\ucrt.lib') {
            Get-Item -LiteralPath (Join-Path $lib $file) | Out-Null
        }
        Write-Output "observed=$sdk"
        foreach ($exe in 'cl.exe', 'link.exe') {
            $tool = (Get-Command $exe -CommandType Application -All | Select-Object -First 1).Source
            $expected = Join-Path $env:VCToolsInstallDir "bin\Hostx64\x64\$exe"
            if ($tool -ne $expected) { throw "unexpected $exe at $tool" }
            $version = (Get-Item -LiteralPath $tool).Directory.Parent.Parent.Parent.Name
            if ($version -ne $env:VCToolsVersion) { throw "wrong toolset for $exe" }
            Write-Output "observed=$version"
        }
    "#,
        ],
    );
    let values = lines
        .lines()
        .filter_map(|line| line.trim().strip_prefix("observed="))
        .map(str::to_owned)
        .collect::<Vec<_>>();
    values
        .try_into()
        .expect("SDK, cl.exe and link.exe versions")
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn installed() -> [String; 3] {
    unreachable!("no native profile")
}

/// Compare the installed tools and producer's manifest with the package
/// expectations. The project has no means of changing those expectations.
pub(super) fn check(profile: &vibra_build::Profile, root: &Path) {
    let host = installed();
    let pins = profile.pins();
    let sample = super::build(profile, root, "pins", super::PROJECT, super::MAIN);
    let record = vibra_build::manifest::read(&sample.file).unwrap();
    for ((name, expected), actual) in [
        ("sdk", pins.sdk),
        ("compiler", pins.compiler),
        ("linker", pins.linker),
    ]
    .into_iter()
    .zip(host)
    {
        println!("independent {name} {actual}");
        assert_eq!(expected, actual);
        let key = format!("platform.{name}");
        assert_eq!(record.text(&key), Some(actual.as_str()));
    }

    // Keep the host, program and installation fixed. A changed requirement
    // makes these tools ineligible even when the pair still verifies.
    let triple = profile.target.triple();
    let sources = LinkSources::from_machine().unwrap();
    let mut changed = profile.pins();
    let original = changed.linker.clone();
    changed.linker.push_str("-other");
    let Err(BuildError::Version {
        component: "linker",
        expected,
        found,
    }) = LinkTools::select(triple, &sources, Some(&changed))
    else {
        panic!("stale linker pin must refuse the installed tool");
    };
    assert_eq!(expected, changed.linker);
    assert_eq!(found, original);
    LinkTools::select(triple, &sources, Some(&profile.pins())).unwrap();
    let kept = std::fs::read(&sample.pair.manifest).unwrap();
    let bytes = std::fs::read(&sample.pair.executable).unwrap();
    assert!(kept == sample.file && bytes == sample.exe);
    super::observe(&kept, &bytes, triple, &sample.portable, &sample.evidence);
    println!("rejected and restored linker pin on {triple}");
}
