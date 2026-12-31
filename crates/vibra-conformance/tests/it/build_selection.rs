//! Independent selection vectors for 05 "Build publication". The two
//! directories are byte fixtures. No linker or publication code runs here.

use sha2::{Digest, Sha256};
use vibra_fmt::format_document;
use vibra_syntax::{FieldSchema, Schema, Slot, decode, parse_data};

use crate::build_manifest::{FIRST, SECOND, digest, text};

const SLOT: &str = "53fc6656ece69166bb6204439cc6590ea8548d3c65b499de02d1b2d95a8d67ce";

fn generation_name(name: &str) -> Option<&'static str> {
    let valid = name.strip_prefix('g').is_some_and(|digits| {
        digits.len() == 32
            && digits
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    (!valid).then_some("expected g followed by 32 lower-case hex digits")
}

fn selection() -> Schema {
    let generation = Slot::Str(Some(generation_name));
    Schema::new(
        "@buildSelection.v1",
        vec![
            FieldSchema::required("target", Slot::Atom(None)),
            FieldSchema::required("triple", Slot::Str(None)),
            FieldSchema::required("generation", generation),
            FieldSchema::required("executableDigest", digest()),
            FieldSchema::required("manifestDigest", digest()),
        ],
    )
}

const A: &str = include_str!("../fixtures/build/first.vibon");
const B: &str = include_str!("../fixtures/build/second.vibon");
const C: &str = include_str!("../fixtures/build/third.vibon");

#[test]
fn the_same_slot_selects_two_distinct_pairs() {
    let key = b"vibraBuildSlotV1\0@hello\0x86_64-pc-windows-msvc";
    assert_eq!(format!("{:x}", Sha256::digest(key)), SLOT);
    let pairs = [(1, A, &FIRST), (2, B, &SECOND), (3, C, &FIRST)];
    for (generation, record, pair) in pairs {
        let decoded = decode(&selection(), None, record.as_bytes());
        let document = decoded.into_parts().0.expect("typed selection");
        let canonical = document.canonical_bytes();
        let parsed = parse_data(None, canonical.as_bytes());
        assert_eq!(format_document(&parsed).as_deref(), Some(record));
        let executable_digest = Sha256::digest(pair.executable);
        let manifest_digest = Sha256::digest(pair.manifest);
        let expected = format!(
            r#"{{
  format = @buildSelection.v1
  target = @hello
  triple = "x86_64-pc-windows-msvc"
  generation = "g{generation:032x}"
  executableDigest = "sha256:{executable_digest:x}"
  manifestDigest = "sha256:{manifest_digest:x}"
}}
"#
        );
        assert_eq!(record, expected);
    }
    assert_ne!(FIRST.executable, SECOND.executable);
    assert_ne!(FIRST.manifest, SECOND.manifest);
}

#[test]
fn retirement_tracks_names_even_when_the_pair_bytes_repeat() {
    let [first, second, third] = [A, B, C].map(|record| {
        let decoded = decode(&selection(), None, record.as_bytes());
        decoded.into_parts().0.expect("typed selection")
    });
    for field in ["executableDigest", "manifestDigest"] {
        assert_eq!(text(first.root(), field), text(third.root(), field));
    }
    let a = text(first.root(), "generation");
    let b = text(second.root(), "generation");
    let c = text(third.root(), "generation");
    assert_ne!(a, c);
    let retired = format!("retired-{a}.vibon");
    assert_eq!(retired, "retired-g00000000000000000000000000000001.vibon");

    // A's record was saved before the previous selection moved. Two
    // readers outlive that move. A complete abandoned stage has no record.
    let stage = "g00000000000000000000000000000004";
    for (current, previous, readers, remove_a) in [
        (b, a, 0, false),
        (b, b, 2, false),
        (c, b, 2, false),
        (c, b, 1, false),
        (c, b, 0, true),
    ] {
        let selected = [current, previous];
        for name in [a, b, c, stage] {
            let recorded = format!("retired-{name}.vibon") == retired;
            let remove = recorded && !selected.contains(&name) && readers == 0;
            assert_eq!(remove, name == a && remove_a, "{name}");
        }
    }
}

#[test]
fn malformed_selections_are_refused_before_opening_a_generation() {
    let good = A;
    let name = "g00000000000000000000000000000001";
    let schema = selection();
    for (from, to) in [
        ("@buildSelection.v1", "@buildSelection.v2"),
        ("target = @hello", "target = @hello target = @hello"),
        ("target = @hello", "extra = @hello target = @hello"),
        ("manifestDigest =", "unknown ="),
        ("sha256:", "sha512:"),
        (name, "../g00000000000000000000000000000001"),
        (name, "g0000000000000000000000000000000A"),
        (name, "g0000000000000000000000000000001"),
        (name, "g000000000000000000000000000000001"),
    ] {
        let bad = good.replacen(from, to, 1);
        let rejected = decode(&schema, None, bad.as_bytes());
        assert!(rejected.into_parts().0.is_none(), "{to}");
        let restored = decode(&schema, None, good.as_bytes());
        assert!(restored.into_parts().0.is_some());
    }
}
