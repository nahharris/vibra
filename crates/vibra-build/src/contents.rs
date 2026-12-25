//! What a static archive holds: the object format and the architecture of its
//! first object, and the runtime profile its symbol table names.
//!
//! A linker given the archive of another platform does not say so: it skips
//! the members it cannot read and fails later with undefined symbols, or warns.
//! One given the archive of another profile links it, and the executable runs
//! under another launcher. So the archive is identified before the link.

use std::fmt;
use std::io::{Read, Seek, SeekFrom};

use vibra_codegen::{Architecture, ObjectFormat, Target};

use crate::link::ArchiveProfile;

/// What an archive holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Contents {
    kind: Kind,
    /// The profile whose symbol it exports, or nothing for an archive that is
    /// no runtime archive.
    profile: Option<ArchiveProfile>,
}

impl Contents {
    /// Why this is not the runtime archive of `profile` for `target`, as the
    /// rest of a sentence about the archive, or nothing when it is.
    pub(crate) fn mismatch(
        self,
        target: Target,
        profile: ArchiveProfile,
    ) -> Option<String> {
        let kind = self.kind;
        if kind.format != target.format()
            || kind.architecture != Some(target.architecture())
        {
            let triple = target.triple();
            return Some(format!("is not one for `{triple}`: it holds {kind}"));
        }
        match self.profile {
            Some(found) if found == profile => None,
            Some(found) => Some(format!(
                "is that of the profile {found:?}, and the build is of {profile:?}"
            )),
            None => Some("is no runtime archive: it exports no profile".to_owned()),
        }
    }
}

/// The format of an object, and its architecture when it is one of
/// [`Architecture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kind {
    format: ObjectFormat,
    architecture: Option<Architecture>,
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let format = match self.format {
            ObjectFormat::Coff => "COFF",
            ObjectFormat::Elf => "ELF",
            ObjectFormat::MachO => "Mach-O",
        };
        let architecture = self
            .architecture
            .map_or("another architecture", Architecture::baseline);
        write!(formatter, "{format} objects for {architecture}")
    }
}

const MAGIC: &[u8; 8] = b"!<arch>\n";
/// The bytes of a member's header.
const HEADER: u64 = 60;
/// The bytes of an object that identify it.
const START: usize = 20;

/// The kind of the first object of `archive`, or nothing when it is no archive
/// or holds no object that is known: what it is then is for the linker to say.
pub(crate) fn contents(
    archive: &mut (impl Read + Seek),
) -> std::io::Result<Option<Contents>> {
    match inspect(archive) {
        // A short or unrecognized input is for the linker to diagnose.
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => Ok(None),
        result => result,
    }
}

fn member(header: &[u8; 60]) -> Option<(&str, u64, u64)> {
    let header = std::str::from_utf8(header).ok()?;
    let name = header.get(..16)?.trim_end();
    let size = header.get(48..58)?.trim_end().parse().ok()?;
    if header.get(58..)? != "`\n" {
        return None;
    }
    let named = match name.strip_prefix("#1/") {
        Some(length) => length.parse().ok()?,
        None => 0,
    };
    Some((name, size, named))
}

fn inspect(archive: &mut (impl Read + Seek)) -> std::io::Result<Option<Contents>> {
    let mut magic = [0; MAGIC.len()];
    archive.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Ok(None);
    }
    let mut at = 8_u64;
    let mut profile = None;
    loop {
        archive.seek(SeekFrom::Start(at))?;
        let mut header = [0; 60];
        archive.read_exact(&mut header)?;
        let Some((name, size, named)) = member(&header) else {
            return Ok(None);
        };
        let mut long = Vec::new();
        archive.take(named).read_to_end(&mut long)?;
        let Some(rest) = size.checked_sub(named) else {
            return Ok(None);
        };
        let symbols = matches!(name, "/" | "/SYM64/")
            || name.starts_with("__.SYMDEF")
            || long.starts_with(b"__.SYMDEF");
        if symbols {
            let mut table = Vec::new();
            archive.take(rest).read_to_end(&mut table)?;
            profile = profile.or_else(|| exported(&table));
        } else if name != "//" && rest >= START as u64 {
            // Not the table of the long names, so an object or another file.
            let mut start = [0; START];
            archive.read_exact(&mut start)?;
            if let Some(kind) = identify(&start) {
                return Ok(Some(Contents { kind, profile }));
            }
        }
        let Some(next) = at
            .checked_add(HEADER)
            .and_then(|n| n.checked_add(size))
            .and_then(|n| n.checked_add(n % 2))
        else {
            return Ok(None);
        };
        at = next;
    }
}

/// The profile whose symbol `table`, a symbol table of an archive, names. In
/// every layout the names end in a zero byte. The first follows numbers, and
/// those of Mach-O begin with `_`, so a name is known by how it ends.
fn exported(table: &[u8]) -> Option<ArchiveProfile> {
    [ArchiveProfile::System, ArchiveProfile::Harness]
        .into_iter()
        .find(|profile| {
            table
                .split(|byte| *byte == 0)
                .any(|name| name.ends_with(profile.symbol().as_bytes()))
        })
}

/// The kind of the object that starts with `start`.
fn identify(start: &[u8; START]) -> Option<Kind> {
    use Architecture::{Aarch64, X86_64};
    let coff = |machine: [u8; 2]| match machine {
        [0x64, 0x86] => Some(Some(X86_64)),
        [0x64, 0xaa] => Some(Some(Aarch64)),
        [0x4c, 0x01] => Some(None),
        _ => None,
    };
    let (format, architecture) = match *start {
        [0x7f, b'E', b'L', b'F', .., low, high] => {
            let architecture = match u16::from_le_bytes([low, high]) {
                62 => Some(X86_64),
                183 => Some(Aarch64),
                _ => None,
            };
            (ObjectFormat::Elf, architecture)
        }
        [0xcf, 0xfa, 0xed, 0xfe, cpu, 0, 0, 1, ..] => {
            let architecture = match cpu {
                7 => Some(X86_64),
                12 => Some(Aarch64),
                _ => None,
            };
            (ObjectFormat::MachO, architecture)
        }
        // A short import, or an object with many sections.
        [0, 0, 0xff, 0xff, _, _, low, high, ..] => {
            (ObjectFormat::Coff, coff([low, high])?)
        }
        [low, high, ..] => (ObjectFormat::Coff, coff([low, high])?),
    };
    Some(Kind {
        format,
        architecture,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::io::Cursor;

    use super::*;

    const ELF: [u8; 20] = [
        0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 62, 0,
    ];
    const MACHO: [u8; 20] = [
        0xcf, 0xfa, 0xed, 0xfe, 12, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0,
    ];

    fn coff(start: &[u8]) -> Vec<u8> {
        [start, &[0; 20]].concat()
    }

    /// An archive of `members`, each a name and its bytes.
    fn archive(members: &[(&str, &[u8])]) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        for (name, data) in members {
            let size = data.len();
            bytes.extend(
                format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{size:<10}`\n", 0, 0, 0, 644)
                    .bytes(),
            );
            bytes.extend_from_slice(data);
            bytes.resize(bytes.len().next_multiple_of(2), b'\n');
        }
        bytes
    }

    #[test]
    fn a_failed_read_is_not_an_unknown_format() {
        let mut input = std::io::Cursor::new(Vec::<u8>::new());
        // A short input is for the linker, an OS failure is for the driver.
        assert_eq!(contents(&mut input).unwrap(), None);
        struct Failed;
        impl Read for Failed {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::PermissionDenied.into())
            }
        }
        impl Seek for Failed {
            fn seek(&mut self, _: SeekFrom) -> std::io::Result<u64> {
                unreachable!()
            }
        }
        assert_eq!(
            contents(&mut Failed).unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }

    fn found(bytes: &[u8]) -> Option<Contents> {
        contents(&mut Cursor::new(bytes)).unwrap()
    }

    const PROFILES: [ArchiveProfile; 2] =
        [ArchiveProfile::System, ArchiveProfile::Harness];

    /// The targets and profiles `contents` is the archive of.
    fn fits(contents: Contents) -> Vec<(Target, ArchiveProfile)> {
        [Target::WINDOWS_X64, Target::LINUX_X64, Target::MACOS_ARM64]
            .into_iter()
            .flat_map(|target| PROFILES.map(|profile| (target, profile)))
            .filter(|(target, profile)| contents.mismatch(*target, *profile).is_none())
            .collect()
    }

    #[test]
    fn an_archive_is_known_by_its_first_object_and_its_symbols() {
        // Tables whose bytes look like an object, and a member of odd size.
        let table = |symbol: &str| {
            [
                &coff(&[0x64, 0x86]),
                &b"main\0\x07"[..],
                symbol.as_bytes(),
                b"\0",
            ]
            .concat()
        };
        let system = table("vibra_archive_system");
        let harness = table("vibra_archive_harness");
        let elf = archive(&[
            ("/", &system),
            ("//", &harness),
            ("odd/", b"x"),
            ("/0", &ELF),
        ]);
        let elf = found(&elf).unwrap();
        assert_eq!(fits(elf), [(Target::LINUX_X64, ArchiveProfile::System)]);
        assert_eq!(elf.kind.to_string(), "ELF objects for x86-64");

        for start in [
            &[0x64, 0x86][..],
            &[0, 0, 0xff, 0xff, 0, 0, 0x64, 0x86],
            &[0, 0, 0xff, 0xff, 2, 0, 0x64, 0x86],
        ] {
            // The archives of Windows have two symbol tables.
            let coff =
                archive(&[("/", &harness), ("/", &harness), ("a.obj/", &coff(start))]);
            let coff = found(&coff).unwrap();
            assert_eq!(fits(coff), [(Target::WINDOWS_X64, ArchiveProfile::Harness)]);
        }

        let symbols = [&b"__.SYMDEF\0\0\0"[..], &table("_vibra_archive_harness")];
        let member = [&b"a.o\0"[..], &MACHO].concat();
        let macho = archive(&[("#1/12", &symbols.concat()), ("#1/4", &member)]);
        let macho = found(&macho).unwrap();
        assert_eq!(macho.kind.to_string(), "Mach-O objects for aarch64");
        assert_eq!(
            fits(macho),
            [(Target::MACOS_ARM64, ArchiveProfile::Harness)]
        );
    }

    /// The right format for another architecture is another platform, and an
    /// archive without the symbol of a profile is no runtime archive.
    #[test]
    fn what_an_archive_lacks_is_named() {
        let system = b"\0vibra_archive_system\0";
        let mismatch = |table: &[u8], object: &[u8], profile| {
            let archive = archive(&[("/", table), ("a.o/", object)]);
            found(&archive)
                .unwrap()
                .mismatch(Target::LINUX_X64, profile)
        };
        let mut other = ELF;
        other[18] = 3;
        let [is_system, is_harness] = PROFILES;
        assert_eq!(mismatch(system, &ELF, is_system), None);
        for (table, object, profile, expected) in [
            (
                &system[..],
                &other[..],
                is_system,
                "is not one for `x86_64-unknown-linux-gnu`: it holds ELF objects for \
                 another architecture",
            ),
            (
                system,
                &ELF,
                is_harness,
                "is that of the profile System, and the build is of Harness",
            ),
            (
                b"\0vibra_archive_other\0",
                &ELF,
                is_system,
                "is no runtime archive: it exports no profile",
            ),
        ] {
            assert_eq!(mismatch(table, object, profile).as_deref(), Some(expected));
        }
    }

    #[test]
    fn what_is_no_archive_or_holds_no_object_is_not_known() {
        let whole = archive(&[("a.o/", &ELF)]);
        for bytes in [
            &b"no archive"[..],
            b"",
            MAGIC,
            whole.get(..40).unwrap(),
            whole.get(..75).unwrap(),
            &archive(&[("a.txt/", b"twenty bytes of text and more")]),
            &archive(&[("#1/99", &ELF)]),
        ] {
            assert_eq!(found(bytes), None, "{bytes:?}");
        }
    }
}
