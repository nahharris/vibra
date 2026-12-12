//! `vibra query --include syntax` (M3 step 10): the structural record of a
//! position validates against the command-result schema with its
//! `sourcePositionQuery` member, and an offset outside the source or inside
//! a character is invalid input (`docs/spec/05-tooling.md`, "Structural
//! position and semantic envelope"; Q32, Q33).

use serde_json::{Value, json};

use crate::support::{LIBRARY, TempDir, codes, envelope_in};

const DRAFT: &str = "fn draft takes {n: I32} endfn\n";

const BROKEN: &str = "fn f returns r: I32 do\n  return 1i32\n";

const ACCENT: &str = "let greeting: Str be \"é\" endlet\n";

fn library(label: &str) -> TempDir {
    TempDir::project(
        label,
        LIBRARY,
        &[
            ("src/app/draft.vib", DRAFT),
            ("src/app/broken.vib", BROKEN),
            ("src/app/accent.vib", ACCENT),
        ],
    )
}

fn syntax(directory: &TempDir, subject: &str) -> (i32, Value) {
    envelope_in(
        directory.path(),
        &["--format", "json", "query", subject, "--include", "syntax"],
    )
}

/// Every record validates: an exact one, a recovered zero-width one, one in
/// data mode, and the unavailable member of a subject that is no position.
#[test]
fn every_record_validates() {
    let directory = library("cli-structural");
    let closer = DRAFT.find("endfn").expect("the closer");
    let (code, document) = syntax(&directory, &format!("src/app/draft.vib:{closer}"));
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        document["payload"]["metadata"]["syntax"],
        json!({
            "schemaVersion": 2,
            "offset": closer,
            "sourceId": "src/app/draft.vib",
            "span": {
                "sourceId": "src/app/draft.vib",
                "start": closer,
                "end": closer + 5,
                "startPosition": {"line": 1, "column": closer + 1},
                "endPosition": {"line": 1, "column": closer + 6}
            },
            "mode": "source",
            "syntaxKind": "@reservedWord",
            "category": "declaration",
            "status": "exact",
            "permittedForms": [
                "labelled", "returns", "given", "requires", "ensures", "visibility",
                "doc", "do"
            ],
            "permittedLabels": null
        })
    );
    let missing = BROKEN.len() - 1;
    let (code, document) = syntax(&directory, &format!("src/app/broken.vib:{missing}"));
    assert_eq!(code, 0, "{document}");
    let record = &document["payload"]["metadata"]["syntax"];
    assert_eq!(record["syntaxKind"], "@missing");
    assert_eq!(record["status"], "recovered");
    assert_eq!(record["span"]["start"], record["span"]["end"]);
    let (code, document) = syntax(&directory, "project.vibon:1");
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["payload"]["metadata"]["syntax"]["mode"], "data");
    let (code, document) = syntax(&directory, "@app.draft.draft");
    assert_eq!(code, 0, "{document}");
    assert_eq!(
        document["payload"]["metadata"]["syntax"],
        json!({
            "schemaVersion": 2, "offset": null, "sourceId": null, "span": null,
            "mode": null, "syntaxKind": null, "category": null,
            "status": "unavailable", "permittedForms": null, "permittedLabels": null
        })
    );
}

/// An offset inside a character or past the end is invalid input: exit 2,
/// no diagnostic, no revision, and the empty payload.
#[test]
fn an_offset_outside_the_source_or_inside_a_character_is_invalid_input() {
    let directory = library("cli-structural-refused");
    let inside = ACCENT.find('é').expect("the scalar") + 1;
    for offset in [inside, ACCENT.len() + 1] {
        let subject = format!("src/app/accent.vib:{offset}");
        let (code, document) = syntax(&directory, &subject);
        assert_eq!(code, 2, "{subject}: {document}");
        assert_eq!(document["result"], "@command.invalidInput", "{subject}");
        assert!(codes(&document).is_empty(), "{subject}");
        assert_eq!(document["workspaceRevision"], Value::Null, "{subject}");
        assert_eq!(document["payload"], json!({}), "{subject}");
    }
}
