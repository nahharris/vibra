//! `vibra reference KIND` (`docs/spec/05-tooling.md`, "Command surface" and
//! "Command payloads"; Q38, Q55): the four data kinds read from the
//! toolchain's tables at the call, no snapshot, and the one committed README.
//! The card and the examples are tested in `reference_card.rs`.

use std::path::Path;

use serde_json::{Value, json};
use vibra_cli::reference::{Kind, data, examples};
use vibra_diagnostics::DiagnosticCode;
use vibra_schema::{
    COMMAND_RESULT_SCHEMA, COMMAND_RESULT_SCHEMA_ID, REFERENCED_SCHEMAS,
};
use vibra_workspace::{
    FieldSchema, RESERVED_WORDS, Schema, Slot, canonical_string, canonical_tokens,
    decode, format_document, keyword, parse_data,
};

use crate::support::{TempDir, envelope, envelope_in, run, run_in};

/// The directory of the committed reference README.
fn reference_directory() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/reference")
}

/// The envelope of `vibra --format json reference KIND` in the current
/// directory, checked to be an answer: exit 0, `@command.ok`, no snapshot,
/// no diagnostic, and the kind and format Q38 fixes.
fn answered(kind: &str, format: &str) -> Value {
    let (code, document) = envelope(&["--format", "json", "reference", kind]);
    assert_eq!(code, 0, "{kind}: {document}");
    assert_eq!(document["command"], "reference");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["workspaceRevision"], Value::Null, "{kind}");
    assert_eq!(document["diagnostics"], json!([]), "{kind}");
    assert_eq!(document["payload"]["kind"], kind);
    assert_eq!(document["payload"]["format"], format);
    vibra_schema::validate_against(
        "urn:vibra:schema:v2:reference",
        &document["payload"],
    )
    .unwrap_or_else(|violation| panic!("{kind}: {violation}"));
    document
}

/// The text of an answered VIBON document.
fn vibon(kind: &str) -> String {
    answered(kind, "@vibon")["payload"]["text"]
        .as_str()
        .expect("text")
        .to_owned()
}

/// The canonical bytes of the VIBON document `text`, after checking that the
/// reader accepts it, that it is the layout of those bytes, and that laying
/// out those bytes again gives `text` byte for byte.
fn canonical(text: &str) -> String {
    let document = parse_data(None, text.as_bytes());
    assert!(
        document.diagnostics().is_empty(),
        "{:?}",
        document.diagnostics()
    );
    let root = document.root().expect("a tree");
    let canonical = canonical_tokens(text, &[root]);
    assert!(
        !canonical.contains('\n'),
        "the canonical bytes are one line"
    );
    assert_eq!(
        format_document(&document).as_deref(),
        Some(text),
        "the text is laid out"
    );
    let again = parse_data(None, canonical.as_bytes());
    assert!(again.diagnostics().is_empty());
    assert_eq!(
        format_document(&again).as_deref(),
        Some(text),
        "the canonical bytes lay out to the same text"
    );
    assert!(
        text.ends_with("}\n") || text.ends_with("]\n"),
        "one final LF"
    );
    canonical
}

/// The canonical text of the list `name: [...]` inside `canonical`.
fn field_list<'t>(canonical: &'t str, name: &str) -> &'t str {
    let start = canonical
        .find(&format!(" {name} = ["))
        .or_else(|| canonical.find(&format!("{{{name} = [")))
        .unwrap_or_else(|| panic!("the field `{name}`"));
    let rest = &canonical[start..];
    let open = rest.find('[').expect("a list");
    let mut depth = 0usize;
    for (offset, character) in rest[open..].char_indices() {
        match character {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return &rest[open..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("the list `{name}` is closed")
}

/// The strings of the JSON list `value`.
fn names(value: &Value) -> Vec<&str> {
    value
        .as_array()
        .expect("a list")
        .iter()
        .map(|name| name.as_str().expect("a string"))
        .collect()
}

/// A VIBON list of strings, as canonical text.
fn strings(items: &[&str]) -> String {
    let items = items
        .iter()
        .map(|item| canonical_string(item))
        .collect::<Vec<_>>();
    format!("[{}]", items.join(" "))
}

/// Grammar complete (07 "Required coverage" 2; 04 "Decoded values and
/// canonical bytes"): every construct of the reader's table and every
/// section keyword appear once, each list is the table it is read from, and
/// the text decodes and re-serializes to the same bytes.
#[test]
fn the_grammar_is_the_tables_of_the_reader() {
    let text = vibon("grammar");
    let canonical = canonical(&text);
    for (opener, closer) in keyword::CONSTRUCTS {
        let record = format!(
            "{{opener = {} closer = {}}}",
            canonical_string(opener),
            canonical_string(closer)
        );
        assert_eq!(canonical.matches(&record).count(), 1, "{opener}");
    }
    assert_eq!(
        canonical.matches("{opener = ").count(),
        keyword::CONSTRUCTS.len()
    );
    let sections = field_list(&canonical, "sections");
    assert_eq!(sections, strings(keyword::SECTIONS));
    for section in keyword::SECTIONS {
        let quoted = canonical_string(section);
        assert_eq!(sections.matches(&quoted).count(), 1, "{section}");
    }
    assert_eq!(
        field_list(&canonical, "reservedWords"),
        strings(RESERVED_WORDS)
    );
    assert_eq!(
        field_list(&canonical, "typeHeads"),
        strings(keyword::TYPE_HEADS)
    );
    assert_eq!(
        field_list(&canonical, "expressionWords"),
        strings(keyword::EXPRESSION_WORDS)
    );
    let admissible = field_list(&canonical, "admissibleSections");
    for (kind, sections) in keyword::ADMISSIBLE_SECTIONS {
        let ranks = sections
            .iter()
            .map(|section| keyword::section_rank(section).expect("a section"))
            .collect::<Vec<_>>();
        assert!(ranks.is_sorted(), "{kind}: canonical order");
        let record = format!(
            "{{kind = {} sections = {}}}",
            canonical_string(kind),
            strings(sections)
        );
        assert_eq!(admissible.matches(&record).count(), 1, "{kind}");
    }
    let tag_sets = field_list(&canonical, "tagSets");
    for (section, tags) in keyword::TAG_SETS {
        let record = format!(
            "{{section = {} tags = [{}]}}",
            canonical_string(section),
            tags.join(" ")
        );
        assert_eq!(tag_sets.matches(&record).count(), 1, "{section}");
    }
    assert!(!text.contains('-'), "no kebab-case name enters the grammar");
    assert!(canonical.starts_with("{format = @referenceGrammar.v2 reservedWords = ["));
}

/// The field names of the record a list `slot` holds, in order, or `None`
/// for a slot that is not a list of records.
fn nested_fields(slot: &Slot) -> Option<Vec<&'static str>> {
    let Slot::List { element, .. } = slot else {
        return None;
    };
    let Slot::Record(record) = element.as_ref() else {
        return None;
    };
    Some(record.fields().iter().map(FieldSchema::name).collect())
}

/// 05 "Command payloads", "Reference documents": the chapter's table of each
/// VIBON reference document names the fields of its schema, in order, and
/// each nested record its fields, in order.
#[test]
fn the_chapter_states_each_document() {
    let tooling = include_str!("../../../../docs/spec/05-tooling.md");
    let schemas: [(&str, Schema); 4] = [
        ("grammar", data::grammar_schema()),
        ("diagnostics", data::diagnostics_schema()),
        ("commands", data::commands_schema()),
        ("examples", examples::examples_schema()),
    ];
    for (kind, schema) in schemas {
        let heading = format!("`{}`, the `{kind}` document:", schema.format());
        let table = tooling
            .split(&heading)
            .nth(1)
            .unwrap_or_else(|| panic!("the chapter has no table for `{kind}`"));
        let rows = table
            .lines()
            .skip_while(|line| !line.starts_with("| `"))
            .take_while(|line| line.starts_with('|'))
            .map(|line| {
                let cells = line.split(" | ").collect::<Vec<_>>();
                let name = cells[0].trim_start_matches("| ").trim_matches('`');
                (name, cells[1])
            })
            .collect::<Vec<_>>();
        let fields = schema.root().fields();
        assert_eq!(
            rows.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            fields.iter().map(FieldSchema::name).collect::<Vec<_>>(),
            "{kind}"
        );
        for ((name, kind_cell), field) in rows.iter().zip(fields) {
            let written = kind_cell.split_once('{').map(|(_, rest)| {
                rest.split('}')
                    .next()
                    .unwrap_or_default()
                    .split(' ')
                    .filter_map(|word| word.strip_suffix(':'))
                    .collect::<Vec<_>>()
            });
            assert_eq!(written, nested_fields(field.slot()), "{kind}: `{name}`");
        }
    }
}

/// R1 of the step 35 follow-up (04 "Schemas"): each VIBON reference document
/// decodes under its closed schema, its first field `format`, and its text is
/// the layout of the canonical bytes the one VIBON writer gives; a document
/// with an extra field, or without `format`, is refused.
#[test]
fn each_vibon_document_decodes_under_its_schema() {
    let schemas: [(&str, Schema, &str); 4] = [
        ("grammar", data::grammar_schema(), data::GRAMMAR_FORMAT),
        (
            "diagnostics",
            data::diagnostics_schema(),
            data::DIAGNOSTICS_FORMAT,
        ),
        ("commands", data::commands_schema(), data::COMMANDS_FORMAT),
        (
            "examples",
            examples::examples_schema(),
            examples::EXAMPLES_FORMAT,
        ),
    ];
    for (kind, schema, format) in schemas {
        assert_eq!(schema.format(), format);
        assert_eq!(
            schema.root().fields().first().map(|field| field.name()),
            Some("format"),
            "{kind}"
        );
        let text = vibon(kind);
        let canonical = canonical(&text);
        let (document, faults) = decode(&schema, None, text.as_bytes()).into_parts();
        let document = document.unwrap_or_else(|| panic!("{kind}: {faults:?}"));
        assert_eq!(document.format(), format);
        assert_eq!(document.canonical_bytes(), canonical, "{kind}");
        let extra = canonical.replacen(
            &format!("{{format = {format} "),
            &format!("{{format = {format} extra = 1i32 "),
            1,
        );
        assert_ne!(extra, canonical);
        assert!(
            decode(&schema, None, extra.as_bytes()).document().is_none(),
            "{kind}: an extra field"
        );
        let unformatted = canonical.replacen(&format!("format = {format} "), "", 1);
        assert_ne!(unformatted, canonical);
        assert!(
            decode(&schema, None, unformatted.as_bytes())
                .document()
                .is_none(),
            "{kind}: no format"
        );
    }
}

/// Registry complete (07: "Every code ... has exactly one entry"): one record
/// per code of the registry, in registry order, each with the level, domain,
/// and summary the registry holds, and the fix capability Q21 rules.
#[test]
fn the_diagnostics_are_the_registry_in_order() {
    let canonical = canonical(&vibon("diagnostics"));
    let records = DiagnosticCode::ALL
        .iter()
        .map(|code| {
            format!(
                "{{code = {} level = {} domain = {} summary = {} fixCapability = {}}}",
                code.as_atom(),
                code.level().as_atom(),
                canonical_string(code.domain().as_str()),
                canonical_string(code.summary()),
                // Q21: two codes have a safe fix, every other none.
                match code {
                    DiagnosticCode::EffectDuplicateRoot
                    | DiagnosticCode::ModuleMissingRequiredImport => "@safe",
                    _ => "@none",
                }
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        canonical,
        format!(
            "{{format = @referenceDiagnostics.v2 diagnostics = [{}]}}",
            records.join(" ")
        )
    );
    assert_eq!(
        canonical.matches("{code = ").count(),
        DiagnosticCode::ALL.len()
    );
}

/// Commands complete (05 `CommandCapability`: "one per line of the command
/// surface, in its order"): the list is the capabilities `help` answers.
#[test]
fn the_commands_are_the_capabilities_of_help() {
    let canonical = canonical(&vibon("commands"));
    let (code, help) = envelope(&["--format", "json", "help"]);
    assert_eq!(code, 0);
    let records = help["payload"]["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .map(|capability| {
            format!(
                "{{command = {} operations = {} profiles = {} supported = {} schemaIds = {}}}",
                canonical_string(capability["command"].as_str().expect("a name")),
                strings(&names(&capability["operations"])),
                strings(&names(&capability["profiles"])),
                capability["supported"].as_bool().expect("a flag"),
                strings(&names(&capability["schemaIds"]))
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(records.len(), 24);
    assert_eq!(
        canonical,
        format!(
            "{{format = @referenceCommands.v2 commands = [{}]}}",
            records.join(" ")
        )
    );
}

/// Schemas complete (05: "The toolchain MUST publish ... JSON Schemas"):
/// one member per schema identifier of every supported command, and per
/// schema the toolchain embeds, each equal to the embedded schema.
#[test]
fn the_schemas_are_the_embedded_schemas() {
    let document = answered("schemas", "@json");
    let text = document["payload"]["text"].as_str().expect("text");
    assert!(text.ends_with("}\n"), "one final LF");
    let published: Value = serde_json::from_str(text).expect("one JSON object");
    let members = published.as_object().expect("an object");
    let embedded = std::iter::once((COMMAND_RESULT_SCHEMA_ID, COMMAND_RESULT_SCHEMA))
        .chain(REFERENCED_SCHEMAS.iter().copied())
        .map(|(id, text)| {
            (
                id.to_owned(),
                serde_json::from_str::<Value>(text).expect("an embedded schema"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(members.len(), embedded.len());
    for (id, schema) in &embedded {
        assert_eq!(members.get(id), Some(schema), "{id}");
    }
    let (_, help) = envelope(&["--format", "json", "help"]);
    for capability in help["payload"]["capabilities"].as_array().expect("a list") {
        for id in capability["schemaIds"].as_array().expect("a list") {
            let id = id.as_str().expect("an identifier");
            assert!(members.contains_key(id), "{id}");
        }
    }
}

/// No snapshot (05: `reference` takes no snapshot and reads no file of the
/// workspace): the same text in a directory with no project and under a
/// malformed `project.vibon`, with `workspaceRevision: null`.
#[test]
fn the_reference_reads_no_workspace() {
    let here = vibon("grammar");
    let empty = TempDir::new("reference-no-project");
    let malformed =
        TempDir::project("reference-malformed", "{format = @project.v2", &[]);
    for directory in [empty.path(), malformed.path()] {
        let (code, document) =
            envelope_in(directory, &["--format", "json", "reference", "grammar"]);
        assert_eq!(code, 0, "{document}");
        assert_eq!(document["workspaceRevision"], Value::Null);
        assert_eq!(document["payload"]["text"], here.as_str());
        let outcome = run_in(directory, &["reference", "grammar"]);
        assert_eq!(outcome.stdout, here);
    }
    let elsewhere = malformed.join("absent");
    let pointed = elsewhere.to_string_lossy().into_owned();
    let (code, document) = envelope(&[
        "--format",
        "json",
        "--workspace",
        &pointed,
        "reference",
        "commands",
    ]);
    assert_eq!(code, 0, "{document}");
    assert_eq!(document["workspaceRevision"], Value::Null);
}

/// The human format prints the document alone, so redirecting it writes the
/// file (Q38); every answered kind's text is printed as is.
#[test]
fn the_human_format_prints_the_text_alone() {
    for kind in Kind::ALL.map(Kind::as_str) {
        let (_, document) = envelope(&["--format", "json", "reference", kind]);
        let outcome = run(&["reference", kind]);
        assert_eq!(outcome.code, 0, "{kind}");
        assert_eq!(
            outcome.stdout,
            document["payload"]["text"].as_str().expect("text")
        );
        assert!(outcome.stderr.is_empty(), "{kind}: {}", outcome.stderr);
    }
}

/// Unknown kind (05 "Command surface"): any other operand is invalid input,
/// in either format, with no diagnostic and the empty payload.
#[test]
fn an_unknown_kind_is_invalid_input() {
    for operand in ["tables", "Grammar", "", "grammar "] {
        let (code, document) = envelope(&["--format", "json", "reference", operand]);
        assert_eq!(code, 2, "{operand:?}: {document}");
        assert_eq!(document["result"], "@command.invalidInput");
        assert_eq!(document["command"], "reference");
        assert_eq!(document["diagnostics"], json!([]));
        assert_eq!(document["payload"], json!({}));
        assert_eq!(document["workspaceRevision"], Value::Null);
    }
    let outcome = run(&["reference", "tables"]);
    assert_eq!(outcome.code, 2);
    assert!(outcome.stdout.is_empty());
    assert_eq!(outcome.stderr.lines().count(), 1, "{}", outcome.stderr);
    for line in [
        &["--format", "json", "reference"][..],
        &["--format", "json", "reference", "grammar", "schemas"][..],
    ] {
        let (code, document) = envelope(line);
        assert_eq!(code, 2, "{line:?}");
        assert_eq!(document["result"], "@command.invalidInput");
    }
}

/// The kinds of the command are the `KIND` operands of the command surface,
/// in order.
#[test]
fn the_kinds_are_the_operands_of_the_surface() {
    let tooling = include_str!("../../../../docs/spec/05-tooling.md");
    let row = tooling
        .lines()
        .find(|line| line.starts_with("| `KIND` |"))
        .expect("the KIND row");
    let named = row.split('`').skip(3).step_by(2).collect::<Vec<_>>();
    let kinds = Kind::ALL.map(Kind::as_str);
    assert_eq!(named, kinds);
    for kind in Kind::ALL {
        assert_eq!(Kind::parse(kind.as_str()), Some(kind));
    }
}

/// Whether `readme` gives every kind its paragraph, under the heading of the
/// kind, naming the command line that prints it, and names no other kind; the
/// error names the first kind that is not documented, or the line that
/// names an unknown one.
fn readme_kinds(readme: &str) -> Result<(), String> {
    for kind in Kind::ALL {
        let heading = format!("### `{kind}`");
        let Some(section) = readme.split(&heading).nth(1) else {
            return Err(format!("the README has no paragraph for `{kind}`"));
        };
        let paragraph = section.split("\n#").next().unwrap_or_default();
        let command = format!("`vibra reference {kind}`");
        if !paragraph.contains(&command) {
            return Err(format!("the paragraph of `{kind}` does not name {command}"));
        }
    }
    for heading in readme.lines().filter_map(|line| line.strip_prefix("### ")) {
        let named = heading.trim_matches('`');
        if Kind::parse(named).is_none() {
            return Err(format!("the README documents `{named}`, which is no kind"));
        }
    }
    for (index, _) in readme.match_indices("vibra reference ") {
        let word = readme[index + "vibra reference ".len()..]
            .split(|character: char| !character.is_ascii_alphanumeric())
            .next()
            .unwrap_or_default();
        if word != "KIND" && Kind::parse(word).is_none() {
            return Err(format!("the README names `vibra reference {word}`"));
        }
    }
    Ok(())
}

/// Q55: the one committed README names every kind the command accepts, each
/// with its command line, and no other.
#[test]
fn readme_names_every_kind() {
    let readme = std::fs::read_to_string(reference_directory().join("README.md"))
        .expect("docs/reference/README.md");
    if let Err(missing) = readme_kinds(&readme) {
        panic!("{missing}");
    }
}

/// `ATK-reference-readme-kinds`: the README with one kind's paragraph
/// removed fails, naming the kind; so does a heading of a kind that does not
/// exist.
#[test]
fn atk_reference_readme_kinds() {
    let readme = std::fs::read_to_string(reference_directory().join("README.md"))
        .expect("docs/reference/README.md");
    for kind in Kind::ALL {
        let heading = format!("### `{kind}`");
        let start = readme.find(&heading).expect("a heading");
        let end = readme[start + heading.len()..]
            .find("\n#")
            .map_or(readme.len(), |offset| start + heading.len() + offset + 1);
        let removed = format!("{}{}", &readme[..start], &readme[end..]);
        let error = readme_kinds(&removed).expect_err("a kind is missing");
        assert!(error.contains(&format!("`{kind}`")), "{kind}: {error}");
    }
    let invented = format!("{readme}\n### `tables`\n\n`vibra reference tables`\n");
    assert!(readme_kinds(&invented).is_err());
}

/// Q55: nothing generated is committed; `docs/reference/` holds the README
/// and nothing else, before and after every kind is printed.
#[test]
fn docs_reference_holds_the_readme_alone() {
    let listing = || {
        let mut names = std::fs::read_dir(reference_directory())
            .expect("docs/reference")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>();
        names.sort();
        names
    };
    assert_eq!(listing(), ["README.md"]);
    for kind in Kind::ALL {
        let _ = run_in(&reference_directory(), &["reference", kind.as_str()]);
    }
    assert_eq!(listing(), ["README.md"]);
}

/// The step 38 guide's row "reference and registry parity" (07 Required
/// coverage 2; Q38): `reference diagnostics` states the fix capability of
/// every code as the registry holds it, so the two codes the registry gives
/// `@safe` are the two the document gives `@safe`, read from the registry
/// and not written here; and `reference commands` lists `edit fix` as
/// supported.
#[test]
fn the_safe_capabilities_and_edit_fix_are_the_registry_s() {
    let canonical = canonical(&vibon("diagnostics"));
    let safe = DiagnosticCode::ALL
        .iter()
        .filter(|code| code.fix_capability().as_atom() == "@safe")
        .map(|code| code.as_atom())
        .collect::<Vec<_>>();
    assert_eq!(safe.len(), 2, "{safe:?}");
    for code in &safe {
        let record = canonical
            .split("{code = ")
            .find(|record| record.starts_with(&format!("{code} ")))
            .unwrap_or_else(|| panic!("{code} has its record"));
        assert!(
            record.contains("fixCapability = @safe}"),
            "{code}: {record}"
        );
    }
    assert_eq!(
        canonical.matches("fixCapability = @safe}").count(),
        safe.len()
    );
    let commands = canonical_of_commands();
    assert!(
        commands.contains("{command = \"edit fix\" ") && {
            let record = commands
                .split("{command = ")
                .find(|record| record.starts_with("\"edit fix\" "))
                .expect("the record of `edit fix`");
            record.contains("supported = true")
        },
        "{commands}"
    );
}

/// The canonical `reference commands` document.
fn canonical_of_commands() -> String {
    canonical(&vibon("commands"))
}
