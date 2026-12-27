//! Unpack a verified Vibra bundle into a new, user-owned directory.
//! The installer and the CLI consult the same compiled platform profile.

mod system;

use vibra_build::{Driver, Profile, Target};

fn requirements(profile: &Profile) -> String {
    let tools = match profile.driver {
        Driver::Msvc => {
            "Visual Studio C++ tools for x64 (MSVC link.exe) and Windows SDK"
        }
        Driver::Cc(_) if profile.target == Target::MACOS_ARM64 => {
            "Apple developer tools (clang, ld, xcrun) and macOS SDK"
        }
        Driver::Cc(_) => "GNU C compiler, linker and glibc development files",
    };
    let versions = profile.pins();
    format!(
        "Vibra native build requirements for {}\n{}\nSDK: {}\nCompiler: {}\nLinker: {}",
        profile.target.triple(),
        tools,
        versions.sdk,
        versions.compiler,
        versions.linker
    )
}

fn main() -> system::Status {
    system::install()
}
