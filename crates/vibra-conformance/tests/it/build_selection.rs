//! Independent selection vectors for 05 "Build publication". The two
//! directories are byte fixtures. No linker or publication code runs here.

use sha2::{Digest, Sha256};
use vibra_fmt::format_document;
use vibra_syntax::parse_data;

use crate::build_manifest::{FIRST, SECOND};

const SLOT: &str = "53fc6656ece69166bb6204439cc6590ea8548d3c65b499de02d1b2d95a8d67ce";

#[test]
fn the_same_slot_selects_two_distinct_pairs() {
    let key = b"vibraBuildSlotV1\0@hello\0x86_64-pc-windows-msvc";
    assert_eq!(format!("{:x}", Sha256::digest(key)), SLOT);
    let pairs = [
        (1, include_str!("../fixtures/build/first.vibon"), &FIRST),
        (2, include_str!("../fixtures/build/second.vibon"), &SECOND),
    ];
    for (generation, record, pair) in pairs {
        let parsed = parse_data(None, record.as_bytes());
        assert_eq!(format_document(&parsed).as_deref(), Some(record));
        let executable_digest = Sha256::digest(pair.executable);
        let manifest_digest = Sha256::digest(pair.manifest);
        let expected = format!(
            r#"{{
  format: @buildSelection.v1
  target: @hello
  triple: "x86_64-pc-windows-msvc"
  generation: "g{generation:032x}"
  executableDigest: "sha256:{executable_digest:x}"
  manifestDigest: "sha256:{manifest_digest:x}"
}}
"#
        );
        assert_eq!(record, expected);
    }
    assert_ne!(FIRST.executable, SECOND.executable);
    assert_ne!(FIRST.manifest, SECOND.manifest);
}
