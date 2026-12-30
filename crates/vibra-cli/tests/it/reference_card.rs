//! `vibra reference card` and `vibra reference examples`
//! (`docs/spec/05-tooling.md`, "Command payloads"; Q38): the syntax card
//! rendered from the grammar data and its template, and the checked
//! examples, each run through the engine for its registered verdict.

use std::path::{Path, PathBuf};

use serde_json::Value;
use vibra_cli::reference::card::{self, Lists, TEMPLATE};
use vibra_cli::reference::examples::{self, Example, Verdict};
use vibra_cli::reference::{Kind, data};
use vibra_workspace::{
    PRELUDE, RESERVED_WORDS, TypedNode, decode, keyword, load_stdlib,
};

use crate::support::{LIBRARY, TempDir, envelope, envelope_in, run};

/// The directory of the embedded examples.
fn examples_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("reference/examples")
}

/// The answered envelope of `vibra --format json reference KIND`, validated
/// against the published schema and the `reference` payload schema.
fn answered(kind: &str, format: &str) -> Value {
    let (code, document) = envelope(&["--format", "json", "reference", kind]);
    assert_eq!(code, 0, "{kind}: {document}");
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["workspaceRevision"], Value::Null);
    assert_eq!(document["diagnostics"], serde_json::json!([]));
    assert_eq!(document["payload"]["kind"], kind);
    assert_eq!(document["payload"]["format"], format);
    vibra_schema::validate_against(
        "urn:vibra:schema:v2:reference",
        &document["payload"],
    )
    .unwrap_or_else(|violation| panic!("{kind}: {violation}"));
    document
}

/// The text of the answered `kind`.
fn text_of(kind: &str, format: &str) -> String {
    answered(kind, format)["payload"]["text"]
        .as_str()
        .expect("text")
        .to_owned()
}

/// The card the command prints.
fn printed_card() -> String {
    text_of("card", "@markdown")
}

// ---------------------------------------------------------------------------
// The examples and their verdicts.

/// The verdict of a check from its diagnostics
/// (`docs/spec/07-diagnostics-and-conformance.md`, "The observed verdict of a
/// check"): `accepted` with no error; `unsupported` when every error is
/// `@tool.unavailable`; `unknown` when an error is `@contract.unproved` or
/// `@tool.limitExceeded`; `refuted` otherwise.
fn observed_verdict(diagnostics: &[Value]) -> Verdict {
    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["level"] == "@error")
        .map(|diagnostic| diagnostic["code"].as_str().expect("a code"))
        .collect::<Vec<_>>();
    if errors.is_empty() {
        Verdict::Accepted
    } else if errors.iter().all(|code| *code == "@tool.unavailable") {
        Verdict::Unsupported
    } else if errors
        .iter()
        .any(|code| matches!(*code, "@contract.unproved" | "@tool.limitExceeded"))
    {
        Verdict::Unknown
    } else {
        Verdict::Refuted
    }
}

/// The diagnostics of `source` checked as the one module of a one-module
/// library workspace (05 "One source alone").
fn checked(label: &str, source: &str) -> Vec<Value> {
    let root = TempDir::project(
        &format!("reference-example-{label}"),
        LIBRARY,
        &[("src/app/main.vib", source)],
    );
    let (_, document) = envelope_in(root.path(), &["--format", "json", "check"]);
    document["diagnostics"]
        .as_array()
        .expect("diagnostics")
        .clone()
}

/// One line per example of `examples` whose check does not give its
/// registered verdict and codes, naming the example.
fn verdict_faults(examples: &[Example<'_>]) -> Vec<String> {
    let mut faults = Vec::new();
    for example in examples {
        let diagnostics = checked(&example.path.replace('.', "-"), example.source);
        let verdict = observed_verdict(&diagnostics);
        let codes = diagnostics
            .iter()
            .map(|diagnostic| diagnostic["code"].as_str().expect("a code"))
            .collect::<Vec<_>>();
        if verdict != example.verdict || codes != example.codes {
            faults.push(format!(
                "`{}` registers {} {:?}, the engine gives {verdict} {codes:?}",
                example.path, example.verdict, example.codes
            ));
        }
    }
    faults
}

/// Q38: every example gives the verdict and the codes the table registers;
/// every accepted example checks (07: "Every accepted source example ... is
/// a corpus case").
#[test]
fn examples_give_registered_verdicts() {
    let examples = examples::registered().expect("the examples table reads");
    assert!(
        examples
            .iter()
            .any(|example| example.verdict == Verdict::Accepted),
        "an accepted example"
    );
    let faults = verdict_faults(&examples);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// `ATK-reference-example-verdicts`: one example's registered verdict, or
/// one of its codes, changed in the table fails the comparison, naming that
/// example.
#[test]
fn atk_reference_example_verdicts() {
    let changes = [
        (
            "importMissing.vib\trefuted\t@name.unknownSymbol",
            "importMissing.vib\taccepted",
            "importMissing.vib",
        ),
        (
            "bindings.vib\taccepted",
            "bindings.vib\trefuted\t@type.mismatch",
            "bindings.vib",
        ),
        (
            "recordAsTuple.vib\trefuted\t@type.mismatch",
            "recordAsTuple.vib\trefuted\t@type.argumentMismatch",
            "recordAsTuple.vib",
        ),
    ];
    for (row, changed, path) in changes {
        assert!(examples::TABLE.contains(row), "{row}");
        let table = examples::TABLE.replacen(row, changed, 1);
        let examples = examples::read(&table, examples::SOURCES).expect("a table");
        let altered = examples
            .into_iter()
            .filter(|example| example.path == path)
            .collect::<Vec<_>>();
        let faults = verdict_faults(&altered);
        assert_eq!(faults.len(), 1, "{path}: {faults:?}");
        assert!(faults[0].contains(&format!("`{path}`")), "{faults:?}");
    }
}

/// The three shapes the pilot's models got wrong are among the negative
/// examples, each reported where it is written; and the card shows the form
/// that is right for each.
#[test]
fn the_pilot_shapes_are_negative_examples() {
    let examples = examples::registered().expect("the examples table reads");
    let shapes = [
        (
            "recordAsTuple.vib",
            "@type.mismatch",
            "{first second} =",
            "{first second}",
        ),
        (
            "importMissing.vib",
            "@name.unknownSymbol",
            "RelativePath [])",
            "RelativePath",
        ),
        (
            "moduleLine.vib",
            "@syntax.invalidForm",
            "module @pilot.gate",
            "module",
        ),
    ];
    for (path, code, written, at) in shapes {
        let example = examples
            .iter()
            .find(|example| example.path == path)
            .unwrap_or_else(|| panic!("`{path}` is registered"));
        assert_eq!(example.verdict, Verdict::Refuted, "{path}");
        assert_eq!(example.codes, [code], "{path}");
        let diagnostics =
            checked(&format!("shape-{}", path.replace('.', "-")), example.source);
        let span = &diagnostics[0]["primarySpan"];
        let start = usize::try_from(span["start"].as_u64().expect("a start"))
            .expect("an offset");
        let end =
            usize::try_from(span["end"].as_u64().expect("an end")).expect("an offset");
        let token = example.source.find(written).expect("the shape is written");
        assert_eq!(start, token, "{path}: the span starts at `{at}`");
        let line_end = example.source[start..]
            .find('\n')
            .map_or(example.source.len(), |offset| start + offset);
        assert!(end <= line_end, "{path}: the span stays on its line");
        if code != "@syntax.invalidForm" {
            assert_eq!(&example.source[start..end], at, "{path}");
        }
    }
    let card = printed_card();
    assert!(
        section(&card, "## Shape").contains("A file declares no module"),
        "the shape section says a file declares no module"
    );
    assert!(
        section(&card, "## Declarations").contains("use @std.fs.RelativePath"),
        "the declarations section shows the import"
    );
    assert!(
        section(&card, "### Patterns").contains("{first = f second = s}"),
        "the patterns section shows the record form"
    );
}

/// The text of `card` from the heading line `heading` to the next heading of
/// the same level or higher.
fn section<'c>(card: &'c str, heading: &str) -> &'c str {
    let start = card
        .find(&format!("\n{heading}\n"))
        .unwrap_or_else(|| panic!("the card has `{heading}`"));
    let level = heading.split(' ').next().unwrap_or_default();
    let body = &card[start + heading.len() + 2..];
    let end = body
        .match_indices("\n#")
        .find(|(offset, _)| {
            let marks = body[offset + 1..]
                .chars()
                .take_while(|character| *character == '#')
                .count();
            marks <= level.len()
        })
        .map_or(body.len(), |(offset, _)| offset);
    &body[..end]
}

/// The rows of `examples.tsv` as written on disk: path, verdict, codes.
fn table_rows() -> Vec<(String, String, Vec<String>)> {
    let table = std::fs::read_to_string(examples_directory().join("examples.tsv"))
        .expect("examples.tsv");
    let mut lines = table.lines();
    assert_eq!(lines.next(), Some("path\tverdict\tcodes"));
    lines
        .map(|line| {
            let mut fields = line.split('\t');
            let path = fields.next().expect("a path").to_owned();
            let verdict = fields.next().expect("a verdict").to_owned();
            let codes = fields
                .next()
                .map(|codes| codes.split(' ').map(str::to_owned).collect())
                .unwrap_or_default();
            assert!(fields.next().is_none(), "{line}");
            (path, verdict, codes)
        })
        .collect()
}

/// The examples directory holds `examples.tsv` and the example of each of
/// its rows, and nothing else; the toolchain embeds each of them.
#[test]
fn every_example_file_is_registered_and_embedded() {
    let rows = table_rows();
    let mut expected = rows
        .iter()
        .map(|(path, _, _)| path.clone())
        .chain(std::iter::once("examples.tsv".to_owned()))
        .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(crate::support::files(&examples_directory()), expected);
    assert_eq!(
        examples::SOURCES
            .iter()
            .map(|(path, _)| (*path).to_owned())
            .collect::<Vec<_>>(),
        rows.iter()
            .map(|(path, _, _)| path.clone())
            .collect::<Vec<_>>()
    );
    for (path, source) in examples::SOURCES {
        let on_disk = std::fs::read_to_string(examples_directory().join(path))
            .expect("an example");
        assert_eq!(*source, on_disk, "{path}");
    }
}

/// A table the toolchain does not accept is a defect, never a partial list.
#[test]
fn a_defective_table_is_refused() {
    let sources = examples::SOURCES;
    for table in [
        "path\tverdict\n",
        "path\tverdict\tcodes\nbindings.vib\tpassed\n",
        "path\tverdict\tcodes\nbindings.vib\taccepted\t@type.mismatch\n",
        "path\tverdict\tcodes\nmoduleLine.vib\trefuted\n",
        "path\tverdict\tcodes\nbindings.vib\taccepted\t\n",
        "path\tverdict\tcodes\nabsent.vib\taccepted\n",
        "path\tverdict\tcodes\nbindings.vib\taccepted\n",
    ] {
        assert!(examples::read(table, sources).is_err(), "{table:?}");
    }
}

/// Examples answered (05 "Command payloads": `reference`): one entry per row
/// of `examples.tsv`, each its path, verdict, codes, and source, in a
/// `@referenceExamples.v2` document decoded under its closed schema.
#[test]
fn the_examples_are_answered() {
    let text = text_of("examples", "@vibon");
    let (document, faults) =
        decode(&examples::examples_schema(), None, text.as_bytes()).into_parts();
    let document = document.unwrap_or_else(|| panic!("{faults:?}"));
    assert_eq!(document.format(), "@referenceExamples.v2");
    assert!(
        document
            .canonical_bytes()
            .starts_with("{format = @referenceExamples.v2 examples = [{path = "),
        "{text}"
    );
    assert!(text.ends_with("}\n"), "one final LF");
    let entries = document
        .root()
        .get("examples")
        .and_then(TypedNode::as_list)
        .expect("the examples list");
    let rows = table_rows();
    assert_eq!(entries.len(), rows.len());
    for (entry, (path, verdict, codes)) in entries.iter().zip(&rows) {
        let field = |name: &str| entry.get(name).expect("a field");
        assert_eq!(field("path").as_str(), Some(path.as_str()));
        assert_eq!(
            field("verdict").as_atom(),
            Some(format!("@{verdict}").as_str()),
            "{path}"
        );
        let written = field("codes")
            .as_list()
            .expect("codes")
            .iter()
            .map(|code| code.as_atom().expect("an atom"))
            .collect::<Vec<_>>();
        assert_eq!(written, *codes, "{path}");
        let source = std::fs::read_to_string(examples_directory().join(path))
            .expect("an example");
        assert_eq!(field("source").as_str(), Some(source.as_str()), "{path}");
    }
    let canonical = document.canonical_bytes();
    let extra = canonical.replacen(
        "{format = @referenceExamples.v2",
        "{format = @referenceExamples.v2 extra = 1i32",
        1,
    );
    assert_ne!(extra, canonical);
    assert!(
        decode(&examples::examples_schema(), None, extra.as_bytes())
            .document()
            .is_none(),
        "the schema is closed"
    );
    assert_eq!(
        Kind::Examples.format(),
        vibra_schema::ReferenceFormat::Vibon
    );
}

// ---------------------------------------------------------------------------
// The card and its lists.

/// The lists of the reader's tables and of the standard library, each read
/// here from its own table: the name the card's line gives it, its label,
/// and its items.
fn expected_lists() -> Vec<(&'static str, &'static str, Vec<String>)> {
    let owned = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();
    let modules = load_stdlib()
        .expect("the standard library")
        .modules()
        .iter()
        .map(|module| module.path().to_owned())
        .collect();
    vec![
        (
            "constructs",
            "Constructs: ",
            keyword::CONSTRUCTS
                .iter()
                .map(|(opener, closer)| format!("{opener} ... {closer}"))
                .collect(),
        ),
        ("sections", "Sections: ", owned(keyword::SECTIONS)),
        ("reservedWords", "Reserved words: ", owned(RESERVED_WORDS)),
        ("typeHeads", "Type heads: ", owned(keyword::TYPE_HEADS)),
        ("prelude", "Prelude: ", owned(&PRELUDE)),
        ("modules", "Modules: ", modules),
        (
            "expressionWords",
            "Expression words: ",
            owned(keyword::EXPRESSION_WORDS),
        ),
    ]
}

/// The rows of a two-column table: each row's key and its items.
type Rows = Vec<(String, Vec<String>)>;

/// The two tables of the card: their name, their header, and each row's key
/// and items, read here from the reader's tables.
fn expected_tables() -> Vec<(&'static str, &'static str, Rows)> {
    let rows = |table: &[(&str, &[&str])]| {
        table
            .iter()
            .map(|(key, items)| {
                (
                    (*key).to_owned(),
                    items.iter().map(|item| (*item).to_owned()).collect(),
                )
            })
            .collect()
    };
    vec![
        (
            "admissibleSections",
            "| Declaration | Sections |",
            rows(keyword::ADMISSIBLE_SECTIONS),
        ),
        ("tagSets", "| Section | Tags |", rows(keyword::TAG_SETS)),
    ]
}

/// The backticked items of `text`; `none` is no item.
fn backticked(text: &str) -> Vec<String> {
    text.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Whether every list and table of `card` is the one its table holds; the
/// error names the first list that is missing, repeated, or different.
fn card_list_faults(card: &str) -> Result<(), String> {
    for (name, label, items) in expected_lists() {
        let lines = card
            .lines()
            .filter(|line| line.starts_with(label))
            .collect::<Vec<_>>();
        let [line] = lines.as_slice() else {
            return Err(format!(
                "the card has {} lines for the list `{name}`",
                lines.len()
            ));
        };
        let written = backticked(&line[label.len()..]);
        if written != items {
            return Err(format!(
                "the card's list `{name}` is {written:?}, its table holds {items:?}"
            ));
        }
    }
    for (name, header, rows) in expected_tables() {
        let mut lines = card.lines().skip_while(|line| *line != header);
        if lines.next().is_none() {
            return Err(format!("the card has no table `{name}`"));
        }
        let written = lines
            .skip(1)
            .take_while(|line| line.starts_with('|'))
            .map(|line| {
                let cells = line.split(" | ").collect::<Vec<_>>();
                let key = backticked(cells.first().copied().unwrap_or_default());
                let items = backticked(cells.get(1).copied().unwrap_or_default());
                (key.concat(), items)
            })
            .collect::<Vec<_>>();
        if written != rows {
            return Err(format!(
                "the card's table `{name}` is {written:?}, its table holds {rows:?}"
            ));
        }
    }
    Ok(())
}

/// Q38: each list of the card is the table it is rendered from, item for
/// item, in order; so is each row of its two tables.
#[test]
fn card_lists_from_data() {
    let card = printed_card();
    if let Err(fault) = card_list_faults(&card) {
        panic!("{fault}");
    }
    assert_eq!(card, card::card().expect("the card renders"));
}

/// `ATK-reference-card-lists-from-data`: a reserved word added to the
/// template by hand, beside the rendered list, fails the comparison, naming
/// the list; so does one added to a table row.
#[test]
fn atk_reference_card_lists_from_data() {
    let lists = Lists::current().expect("the lists");
    let registered = examples::registered().expect("the examples");
    let attacks = [
        (
            "Reserved words: {{list:reservedWords}}",
            "Reserved words: {{list:reservedWords}}, `while`",
            "`reservedWords`",
        ),
        (
            "Sections: {{list:sections}}",
            "Sections: `do`, {{list:sections}}",
            "`sections`",
        ),
        (
            "{{tagSets}}",
            "{{tagSets}}\n| `use` | `@public` |",
            "`tagSets`",
        ),
    ];
    for (line, attacked, name) in attacks {
        assert!(TEMPLATE.contains(line), "{line}");
        let template = TEMPLATE.replacen(line, attacked, 1);
        let card = card::render(&template, &lists, &registered).expect("it renders");
        let fault = card_list_faults(&card).expect_err("a word written by hand");
        assert!(fault.contains(name), "{name}: {fault}");
    }
}

/// The card renders from the `grammar` document, never from a copy: a table
/// entry changed in memory changes the card, and the card then differs from
/// the reader's tables.
#[test]
fn the_card_follows_the_grammar_data() {
    let grammar = data::grammar().expect("the grammar document");
    let current = Lists::current().expect("the lists");
    let changed = grammar
        .replacen("reservedWords = [", "reservedWords = [\"zzz\" ", 1)
        .replacen("closer = \"endlet\"", "closer = \"endbind\"", 1);
    assert_ne!(changed, grammar);
    let lists = Lists::read(&changed, current.prelude.clone(), current.modules.clone())
        .expect("a grammar document");
    assert_eq!(
        lists.reserved_words.first().map(String::as_str),
        Some("zzz")
    );
    let registered = examples::registered().expect("the examples");
    let card = card::render(TEMPLATE, &lists, &registered).expect("it renders");
    assert!(
        card.contains("Reserved words: `zzz`, `await`"),
        "the new word"
    );
    assert!(card.contains("`let ... endbind`"), "the changed closer");
    let fault = card_list_faults(&card).expect_err("the card left its tables");
    assert!(fault.contains("`constructs`"), "{fault}");
    assert!(
        Lists::read("{format = @referenceGrammar.v2}", Vec::new(), Vec::new()).is_err()
    );
}

/// The template spells no list: each list line is its label and its
/// placeholder alone, each table is its placeholder alone, every code block
/// comes from a checked example, and every closer its prose names is a closer
/// of the reader's table.
#[test]
fn the_template_spells_no_list() {
    let placeholders = [
        "Constructs: {{constructs}}",
        "Sections: {{list:sections}}",
        "Reserved words: {{list:reservedWords}}",
        "Type heads: {{list:typeHeads}}",
        "Prelude: {{list:prelude}}",
        "Modules: {{list:modules}}",
        "Expression words: {{list:expressionWords}}",
        "{{admissibleSections}}",
        "{{tagSets}}",
    ];
    for (_, label, _) in expected_lists() {
        let lines = TEMPLATE
            .lines()
            .filter(|line| line.starts_with(label))
            .collect::<Vec<_>>();
        assert_eq!(lines.len(), 1, "{label}");
        assert!(placeholders.contains(&lines[0]), "{}", lines[0]);
    }
    for placeholder in placeholders {
        assert_eq!(
            TEMPLATE.lines().filter(|line| *line == placeholder).count(),
            1,
            "{placeholder}"
        );
    }
    assert!(!TEMPLATE.contains("```"), "every code block is an example");
    let closers = keyword::CONSTRUCTS
        .iter()
        .map(|(_, closer)| *closer)
        .collect::<Vec<_>>();
    for span in backticked(TEMPLATE) {
        for word in span.split(|character: char| !character.is_ascii_alphanumeric()) {
            if word.starts_with("end") && word.len() > 3 {
                assert!(
                    closers.contains(&word) || keyword::SEPARATORS.contains(&word),
                    "`{word}` is no closer of the reader"
                );
            }
        }
    }
}

/// Every code block of the card is the source of an accepted example, and
/// every placeholder of the template is known.
#[test]
fn every_code_block_is_an_accepted_example() {
    let card = printed_card();
    let accepted = examples::registered()
        .expect("the examples")
        .into_iter()
        .filter(|example| example.verdict == Verdict::Accepted)
        .map(|example| example.source)
        .collect::<Vec<_>>();
    let blocks = card.split("```vibra\n").skip(1).collect::<Vec<_>>();
    assert!(!blocks.is_empty());
    for block in blocks {
        let source = block.split("```").next().expect("a block");
        assert!(accepted.contains(&source), "{source}");
    }
    for placeholder in [
        "{{list:",
        "{{example:",
        "{{constructs}}",
        "{{admissibleSections}}",
        "{{tagSets}}",
    ] {
        assert!(!card.contains(placeholder), "{placeholder} is replaced");
    }
    let lists = Lists::current().expect("the lists");
    let registered = examples::registered().expect("the examples");
    for template in [
        "{{list:closers}}",
        "{{example:moduleLine.vib}}",
        "{{example:absent.vib}}",
        "{{unknown}}",
        "{{constructs",
    ] {
        assert!(
            card::render(template, &lists, &registered).is_err(),
            "{template}"
        );
    }
}

/// The card is answered as Markdown (Q38) and the human format prints it
/// alone, as it prints the examples document alone.
#[test]
fn the_card_is_answered_as_markdown() {
    let card = printed_card();
    assert!(card.starts_with("# Vibra language card\n"));
    assert!(card.ends_with("```\n"), "one final LF");
    for kind in ["card", "examples"] {
        let (_, document) = envelope(&["--format", "json", "reference", kind]);
        let outcome = run(&["reference", kind]);
        assert_eq!(outcome.code, 0, "{kind}");
        assert_eq!(
            outcome.stdout,
            document["payload"]["text"].as_str().expect("text"),
            "{kind}"
        );
        assert!(outcome.stderr.is_empty(), "{kind}: {}", outcome.stderr);
    }
    assert!(!card.contains("anon-"), "the anonymous kinds are camelCase");
}

/// One line per line of `card` that holds a fence and is not the fence its
/// place asks for: a code block opens with the line "```vibra" and closes
/// with the line "```", each alone at column 0, alternately; and one more
/// line when the last block is not closed.
fn fence_faults(card: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut open = false;
    for (index, line) in card.lines().enumerate() {
        if !line.contains("```") {
            continue;
        }
        let expected = if open { "```" } else { "```vibra" };
        if line == expected {
            open = !open;
        } else {
            faults.push(format!(
                "line {}: `{line}` is not the fence `{expected}`",
                index + 1
            ));
        }
    }
    if open {
        faults.push("the last code block is not closed".to_owned());
    }
    faults
}

/// Every fence of the card stands alone on its line at column 0, and the
/// fences pair: one block for each example the template shows.
#[test]
fn every_fence_of_the_card_stands_alone() {
    let card = printed_card();
    let faults = fence_faults(&card);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
    assert_eq!(
        card.lines().filter(|line| *line == "```vibra").count(),
        TEMPLATE.matches("{{example:").count()
    );
}

/// The closing fence stands alone whatever the example's source ends with:
/// a source with no final line break is shown with one before the fence,
/// and a source that ends with one is shown as it is.
#[test]
fn a_source_without_a_final_line_break_keeps_its_fence_alone() {
    let lists = Lists::current().expect("the lists");
    let body = "fn one {} n: I32\n  do\n    return 1i32\nendfn";
    for source in [body.to_owned(), format!("{body}\n")] {
        let shown = [Example {
            path: "one.vib",
            verdict: Verdict::Accepted,
            codes: Vec::new(),
            source: &source,
        }];
        let card =
            card::render("{{example:one.vib}}\n", &lists, &shown).expect("it renders");
        assert_eq!(fence_faults(&card), Vec::<String>::new(), "{card}");
        assert_eq!(card, format!("```vibra\n{body}\n```\n"));
    }
}

/// Every example's source ends with one line break, so the card and the
/// examples document show each as a whole file.
#[test]
fn every_example_ends_with_one_line_break() {
    for (path, source) in examples::SOURCES {
        assert!(
            source.ends_with('\n') && !source.ends_with("\n\n"),
            "{path}"
        );
    }
}

/// RB-17, `ATK-fix-breadth-card-await`: the card says what chapter 01 says
/// of `await` ("valid only inside a `proc`, named or anonymous, or a
/// `test`"). The checked example `awaits.vib` awaits a plan in a named and
/// an anonymous `proc`; a test module, which no example can be, awaits one
/// in a `test`, and `check` and `test` accept it.
#[test]
fn the_card_says_where_await_is_valid() {
    let card = TEMPLATE.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        card.contains(
            "`await plan` runs it and is valid only inside a `proc`, named or \
             anonymous, or a `test`; elsewhere it is `@effect.invalidAwait`."
        ),
        "the card's sentence on `await`"
    );
    assert!(
        card.contains("{{example:awaits.vib}}"),
        "the example is shown"
    );
    let tree = TempDir::project(
        "card-await",
        LIBRARY,
        &[
            (
                "src/app/m.vib",
                "proc work {} n: I32\n  visibility @public\n  do\n    return 1i32\nendproc\n",
            ),
            (
                "tests/t.vib",
                "use @std.assert\n\nuse @app.m\n\ntest \"t\" {}\n  do\n    let k = await (m.work)\n    (assert.equal k 1i32)\nendtest\n",
            ),
        ],
    );
    let (code, checked) = envelope_in(tree.path(), &["--format", "json", "check"]);
    assert_eq!(code, 0, "{checked}");
    assert_eq!(checked["diagnostics"], serde_json::json!([]));
    let (code, tested) = envelope_in(tree.path(), &["--format", "json", "test"]);
    assert_eq!(code, 0, "{tested}");
    assert_eq!(tested["payload"]["passed"], 1, "{tested}");
    assert_eq!(tested["payload"]["failed"], 0, "{tested}");
}
