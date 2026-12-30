//! The subject grammar and the one resolver of slots (M3 step 09).
//!
//! `docs/spec/05-tooling.md`, "Workspace queries";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q36, Q42, Q44, Q46, Q48, Q52.
//! Every expected span is found in the fixture's own text, so each is the
//! node the table of Q48 names.

use vibra_diagnostics::ByteSpan;
use vibra_workspace::slot::{
    Slot, SlotKind, SlotRefusal, Subject, parse_subject, resolve,
};
use vibra_workspace::{Discovery, WorkspaceCapture};

use crate::support::TempDir;

/// The project of tree `T`: a binary with an effect and a grant, and a
/// `@path` dependency.
pub(crate) const PROJECT: &str = "{format = @project.v2 package = {name = \"t\" version = \"0.1.0\"} \
targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
effects = [@std.io.StdoutText] grants = [@notes.reader = {provider = @host.io.stdout \
resource = {kind = @processStream} after = []}]}] \
dependencies = [\"money\" = {kind = @path path = \"money\"}]}";

pub(crate) const MAIN: &str = "fn main returns r: I32 do\n  return 0i32\nendfn\n";

pub(crate) const MATH: &str = "use @money.cents as str enduse\n\n\
fn double takes {x: I32} returns r: I32 do\n  return (I32.add x x)\nendfn\n";

pub(crate) const MODEL: &str = "interface Printable\n  fn render takes {value: Self} returns text: Str endfn\n\
endinterface\n\ntype User of {name: Str}\n  impl Printable\n    \
fn render takes {value: Self} returns text: Str do\n      return value.name\n    \
endfn\n  endimpl\nendtype\n";

pub(crate) const TESTS: &str =
    "use @std.assert\n\ntest \"doubles\" do assert.true(true) endtest\n";

pub(crate) const MONEY: &str = "{format = @project.v2 package = {name = \"money\" version = \"0.1.0\"} \
targets = [{name = @money kind = @lib root = \"src/money\"}] dependencies = [=]}";

pub(crate) const CENTS: &str = "fn cents returns r: I32 do\n  return 100i32\nendfn\n";

/// Tree `T` of the step's matrix, with `extra` files beside it.
pub(crate) fn tree(label: &str, extra: &[(&str, &str)]) -> TempDir {
    let mut files = vec![
        ("src/app/main.vib", MAIN),
        ("src/app/math.vib", MATH),
        ("src/app/model.vib", MODEL),
        ("tests/math.vib", TESTS),
        ("money/project.vibon", MONEY),
        ("money/src/money/cents.vib", CENTS),
    ];
    files.extend_from_slice(extra);
    TempDir::project(label, PROJECT, &files)
}

pub(crate) fn captured(directory: &TempDir) -> WorkspaceCapture {
    let capture = WorkspaceCapture::capture(directory.path(), Discovery::Exact);
    assert!(capture.snapshot().is_some(), "{:?}", capture.diagnostics());
    capture
}

fn slot(capture: &WorkspaceCapture, subject: &str) -> Result<Slot, SlotRefusal> {
    let parsed = parse_subject(subject).expect("a well-formed subject");
    resolve(capture, &parsed)
}

/// The span of the first `needle` in `text`, or of the text from it
/// through the end of the first `through` after it.
fn span_of(text: &str, needle: &str, through: Option<&str>) -> ByteSpan {
    let start = text.find(needle).expect("the needle is in the fixture");
    let end = match through {
        Some(last) => {
            text[start..].find(last).expect("the end is in the fixture")
                + start
                + last.len()
        }
        None => start + needle.len(),
    };
    ByteSpan::new(start, end)
}

fn expect(
    capture: &WorkspaceCapture,
    subject: &str,
    path: &str,
    span: ByteSpan,
    kind: SlotKind,
) {
    assert_eq!(
        slot(capture, subject),
        Ok(Slot {
            path: path.to_owned(),
            span,
            kind,
            exists: true,
        }),
        "{subject}"
    );
}

fn invalid(capture: &WorkspaceCapture, subject: &str) {
    assert!(
        matches!(slot(capture, subject), Err(SlotRefusal::InvalidInput(_))),
        "{subject}: {:?}",
        slot(capture, subject)
    );
}

/// The subject grammar row: the four forms, and the text that is none of
/// them, which is invalid input before anything is read.
#[test]
fn the_subject_grammar_has_four_forms() {
    assert!(matches!(
        parse_subject("@workspace"),
        Ok(Subject::Workspace)
    ));
    assert!(matches!(
        parse_subject("@type.mismatch"),
        Ok(Subject::DiagnosticCode(_))
    ));
    assert!(matches!(
        parse_subject("src/app/math.vib:80"),
        Ok(Subject::Position {
            path: "src/app/math.vib",
            offset: 80
        })
    ));
    assert!(matches!(
        parse_subject("@app.math.double"),
        Ok(Subject::Atom(parts)) if parts.len() == 3
    ));
    // An unregistered code is an atom, which the resolver then refuses.
    assert!(matches!(
        parse_subject("@typo.mismatch"),
        Ok(Subject::Atom(_))
    ));
    for text in [
        "src/app/main.vib:x",
        "src/app/main.vib",
        "@",
        "type.mismatch",
        "@app.math.(other)",
        "@thing(0).foo",
        "../src/app/main.vib:0",
        "src\\app\\main.vib:0",
        "src/app/main.vib:-1",
    ] {
        assert!(parse_subject(text).is_err(), "{text}");
    }
}

/// Q36: a position names a captured module or a project file; any other
/// path, even one that parses, selects nothing. Q32: a module of a `@path`
/// dependency is captured, so a position in it is answered.
#[test]
fn a_position_is_the_smallest_node_of_a_captured_document() {
    let directory = tree("slot-position", &[("notes.txt", "x")]);
    let capture = captured(&directory);
    let offset = MATH.find("x x)").expect("the argument");
    expect(
        &capture,
        &format!("src/app/math.vib:{offset}"),
        "src/app/math.vib",
        ByteSpan::new(offset, offset + 1),
        SlotKind::Position,
    );
    let cents = CENTS.find("100i32").expect("the literal");
    expect(
        &capture,
        &format!("money/src/money/cents.vib:{cents}"),
        "money/src/money/cents.vib",
        ByteSpan::new(cents, cents + "100i32".len()),
        SlotKind::Position,
    );
    for subject in ["notes.txt:0", "main.vib:3", "src/app/math.vib:100000"] {
        invalid(&capture, subject);
    }
}

/// Every node kind of the table, positive.
#[test]
fn each_part_is_a_key_at_its_node() {
    let directory = tree("slot-kinds", &[]);
    let capture = captured(&directory);
    let math = "src/app/math.vib";
    let model = "src/app/model.vib";
    expect(
        &capture,
        "@app.math",
        math,
        ByteSpan::new(0, MATH.len()),
        SlotKind::Module,
    );
    expect(
        &capture,
        "@app.math.double",
        math,
        span_of(MATH, "fn double", Some("endfn")),
        SlotKind::Fn,
    );
    expect(
        &capture,
        "@app.math.str",
        math,
        span_of(MATH, "use @money", Some("enduse")),
        SlotKind::Use,
    );
    // A written section, a signature part, and the body.
    expect(
        &capture,
        "@app.math.double.takes",
        math,
        span_of(MATH, "takes {x: I32}", None),
        SlotKind::Section("takes"),
    );
    expect(
        &capture,
        "@app.math.double.returns",
        math,
        span_of(MATH, "returns r: I32", None),
        SlotKind::Section("returns"),
    );
    expect(
        &capture,
        "@app.math.double.do",
        math,
        span_of(MATH, "do\n  return (I32.add x x)", None),
        SlotKind::Section("do"),
    );
    // An absent section: the empty span after the last written section
    // that precedes it, `returns`.
    let after_returns = span_of(MATH, "returns r: I32", None).end();
    expect(
        &capture,
        "@app.math.double.requires",
        math,
        ByteSpan::empty_at(after_returns),
        SlotKind::Section("requires"),
    );
    expect(
        &capture,
        "@app.model.User",
        model,
        span_of(MODEL, "type User", Some("endtype")),
        SlotKind::Type,
    );
    expect(
        &capture,
        "@app.model.User.of",
        model,
        span_of(MODEL, "of {name: Str}", None),
        SlotKind::Section("of"),
    );
    expect(
        &capture,
        "@app.model.Printable.render",
        model,
        span_of(MODEL, "fn render", Some("endfn")),
        SlotKind::Fn,
    );
    let block = span_of(MODEL, "impl Printable", Some("endimpl"));
    expect(
        &capture,
        "@app.model.User.impl.\"Printable\"",
        model,
        block,
        SlotKind::Impl,
    );
    let member_start =
        MODEL[block.start()..].find("fn render").expect("member") + block.start();
    let member_end =
        MODEL[member_start..].find("endfn").expect("end") + member_start + 5;
    expect(
        &capture,
        "@app.model.User.impl.\"Printable\".render",
        model,
        ByteSpan::new(member_start, member_end),
        SlotKind::Fn,
    );
    expect(
        &capture,
        "@tests.math.\"doubles\"",
        "tests/math.vib",
        span_of(TESTS, "test \"doubles\"", Some("endtest")),
        SlotKind::Test,
    );
    expect(
        &capture,
        "@\"project.vibon\"",
        "project.vibon",
        ByteSpan::new(0, PROJECT.len()),
        SlotKind::DataDocument,
    );
    expect(
        &capture,
        "@\"project.vibon\".targets.(@app).effects",
        "project.vibon",
        span_of(PROJECT, "[@std.io.StdoutText]", None),
        SlotKind::DataValue,
    );
    expect(
        &capture,
        "@\"project.vibon\".targets.(@app).effects.(0)",
        "project.vibon",
        span_of(PROJECT, "@std.io.StdoutText", None),
        SlotKind::DataValue,
    );
    expect(
        &capture,
        "@\"project.vibon\".targets.(@app).grants.(@notes.reader)",
        "project.vibon",
        span_of(PROJECT, "{provider = @host", Some("after = []}")),
        SlotKind::DataValue,
    );
    expect(
        &capture,
        "@\"project.vibon\".dependencies.\"money\"",
        "project.vibon",
        span_of(PROJECT, "{kind = @path", Some("}")),
        SlotKind::DataValue,
    );
    expect(
        &capture,
        "@\"project.vibon\".package.name",
        "project.vibon",
        span_of(PROJECT, "\"t\"", None),
        SlotKind::DataValue,
    );
    expect(
        &capture,
        "@\"money/project.vibon\".targets",
        "money/project.vibon",
        span_of(MONEY, "[{name = @money", Some("}]")),
        SlotKind::DataValue,
    );
}

/// A part that selects nothing at each node kind, a section the
/// declaration does not admit, a word where the name is a string, and an
/// ordinal where nothing is ambiguous.
#[test]
fn a_part_that_selects_nothing_is_invalid_input() {
    let directory = tree("slot-nothing", &[]);
    let capture = captured(&directory);
    for subject in [
        "@nope.math",
        "@app.math.nope",
        "@app.math.double.performs",
        "@app.math.double.(0)",
        "@app.model.User.nope",
        "@app.model.User.impl",
        "@app.model.User.impl.\"Nope\"",
        "@app.model.User.impl.\"Printable\".nope",
        "@tests.math.\"nope\"",
        "@tests.math.doubles",
        "@app.main.\"main\"",
        "@\"nope.vibon\"",
        "@\"project.vibon\".nope",
        "@\"project.vibon\".targets.(@nope)",
        "@\"project.vibon\".targets.(7)",
        "@\"project.vibon\".dependencies.(0)",
        "@\"src/app/main.vib\"",
    ] {
        invalid(&capture, subject);
    }
}

/// Q48: the layout is read from the captured files. A directory of modules
/// is selected when a module lies beneath it; a module file is a file,
/// never a directory; the words after the last container are the module to
/// create. Q52: an empty directory beside a module file is no node.
#[test]
fn directories_and_modules_to_create_come_from_the_captured_layout() {
    let directory = tree("slot-layout", &[("src/app/text/child.vib", MAIN)]);
    let capture = captured(&directory);
    assert_eq!(
        slot(&capture, "@app.text"),
        Ok(Slot {
            path: "src/app/text".to_owned(),
            span: ByteSpan::empty_at(0),
            kind: SlotKind::ModuleDirectory,
            exists: true,
        })
    );
    expect(
        &capture,
        "@app.text.child",
        "src/app/text/child.vib",
        ByteSpan::new(0, MAIN.len()),
        SlotKind::Module,
    );
    assert_eq!(
        slot(&capture, "@app.deep.util"),
        Ok(Slot {
            path: "src/app/deep/util.vib".to_owned(),
            span: ByteSpan::empty_at(0),
            kind: SlotKind::Module,
            exists: false,
        })
    );
    assert_eq!(
        slot(&capture, "@app.fresh").map(|slot| (slot.path, slot.exists)),
        Ok(("src/app/fresh.vib".to_owned(), false))
    );
    let directory = tree("slot-module-file", &[("src/app/deep.vib", MAIN)]);
    let capture = captured(&directory);
    invalid(&capture, "@app.deep.util");
    let directory = tree(
        "slot-empty-directory",
        &[("src/app/text.vib", MAIN), ("src/app/text/", "")],
    );
    let capture = captured(&directory);
    expect(
        &capture,
        "@app.text",
        "src/app/text.vib",
        ByteSpan::new(0, MAIN.len()),
        SlotKind::Module,
    );
}

/// The module of a written plan that left two bindings `str`.
pub(crate) const TWO: &str = "use @money.cents as str enduse\n\n\
fn str returns r: I32 do\n  return 1i32\nendfn\n";

/// Q42, Q48: candidates are built from syntax in source order; an integer
/// below 2^64, whatever its suffix, after several candidates is the
/// ordinal; without one the subject is ambiguous with each candidate; a
/// negative or out-of-range ordinal selects nothing.
#[test]
fn the_ordinal_settles_a_candidate_set_from_syntax() {
    let directory = tree("slot-ordinal", &[("src/app/two.vib", TWO)]);
    let capture = captured(&directory);
    let import = span_of(TWO, "use @money", Some("enduse"));
    let declaration = span_of(TWO, "fn str", Some("endfn"));
    assert_eq!(
        slot(&capture, "@app.two.str"),
        Err(SlotRefusal::Ambiguous(vec![
            vibra_workspace::slot::Candidate {
                path: "src/app/two.vib".to_owned(),
                span: import,
            },
            vibra_workspace::slot::Candidate {
                path: "src/app/two.vib".to_owned(),
                span: declaration,
            },
        ]))
    );
    expect(
        &capture,
        "@app.two.str.(0)",
        "src/app/two.vib",
        import,
        SlotKind::Use,
    );
    for ordinal in ["(1)", "(1u64)", "(1u8)", "(1i32)"] {
        expect(
            &capture,
            &format!("@app.two.str.{ordinal}"),
            "src/app/two.vib",
            declaration,
            SlotKind::Fn,
        );
    }
    expect(
        &capture,
        "@app.two.str.(1).do",
        "src/app/two.vib",
        span_of(TWO, "do\n  return 1i32", None),
        SlotKind::Section("do"),
    );
    for subject in [
        "@app.two.str.(2)",
        "@app.two.str.(-1)",
        "@app.two.str.(18446744073709551616)",
        "@app.two.str.(@one)",
    ] {
        invalid(&capture, subject);
    }
}

/// The interface whose reader recovered an associated type named `doc`, a
/// section word of an interface.
const SHOW: &str = "interface Show\n  type doc endtype\nendinterface\n";

/// A module whose reader recovered a declaration named `do`.
const RECOVERED: &str = "fn do returns r: I32 do\n  return 2i32\nendfn\n";

/// Q48: at a module a reserved word is a word, so it selects the recovered
/// declaration; at a declaration a section and a recovered member of one
/// name are both candidates, so the part is ambiguous and an ordinal picks.
#[test]
fn a_reserved_word_is_a_section_and_a_recovered_name() {
    let directory = tree(
        "slot-reserved",
        &[
            ("src/app/show.vib", SHOW),
            ("src/app/recovered.vib", RECOVERED),
        ],
    );
    let capture = captured(&directory);
    expect(
        &capture,
        "@app.recovered.do",
        "src/app/recovered.vib",
        ByteSpan::new(0, RECOVERED.trim_end().len()),
        SlotKind::Fn,
    );
    let absent = ByteSpan::empty_at("interface Show".len());
    let member = span_of(SHOW, "type doc", Some("endtype"));
    assert_eq!(
        slot(&capture, "@app.show.Show.doc"),
        Err(SlotRefusal::Ambiguous(vec![
            vibra_workspace::slot::Candidate {
                path: "src/app/show.vib".to_owned(),
                span: absent,
            },
            vibra_workspace::slot::Candidate {
                path: "src/app/show.vib".to_owned(),
                span: member,
            },
        ]))
    );
    expect(
        &capture,
        "@app.show.Show.doc.(0)",
        "src/app/show.vib",
        absent,
        SlotKind::Section("doc"),
    );
    expect(
        &capture,
        "@app.show.Show.doc.(1)",
        "src/app/show.vib",
        member,
        SlotKind::AssociatedType,
    );
}

/// A block whose target holds a line comment, with a choice.
const LIST: &str = "type Once of (Option U8)\n  impl (Iter // c\n U8 )\n    \
type Item of U8 endtype\n  endimpl\nendtype\n";

/// A block whose target holds an atom written with an escape.
const FEED: &str =
    "type Feed of {x: I32}\n  impl (Feed @\"\\u{41}\")\n  endimpl\nendtype\n";

/// Q46: a block is selected by the canonical text of its target, comments
/// and spacing dropped and atoms canonicalized; any other spelling selects
/// nothing. The subject's string is decoded first, so an escape in it is
/// the character it denotes. A choice of a block is a part after it.
#[test]
fn a_block_is_selected_by_the_canonical_text_of_its_target() {
    let directory = tree(
        "slot-impl",
        &[("src/app/list.vib", LIST), ("src/app/feed.vib", FEED)],
    );
    let capture = captured(&directory);
    let block = span_of(LIST, "impl (Iter", Some("endimpl"));
    expect(
        &capture,
        "@app.list.Once.impl.\"(Iter U8)\"",
        "src/app/list.vib",
        block,
        SlotKind::Impl,
    );
    expect(
        &capture,
        "@app.list.Once.impl.\"(Iter U8)\".Item",
        "src/app/list.vib",
        span_of(LIST, "type Item", Some("endtype")),
        SlotKind::AssociatedChoice,
    );
    invalid(&capture, "@app.list.Once.impl.\"(Iter  U8 )\"");
    invalid(&capture, "@app.list.Once.impl.\"(Iter  // c\\n U8 )\"");
    let feed = span_of(FEED, "impl (Feed", Some("endimpl"));
    for subject in [
        "@app.feed.Feed.impl.\"(Feed @\\\"A\\\")\"",
        "@app.feed.Feed.impl.\"(Feed @\\\"\\u{41}\\\")\"",
    ] {
        assert_eq!(
            slot(&capture, subject).map(|slot| slot.span),
            Ok(feed),
            "{subject}"
        );
    }
}

/// The sources of `vibra-workspace/src`, by their paths below it with `/`,
/// each with its lines that are not comments.
fn engine_sources() -> Vec<(String, Vec<String>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut pending = vec![root.clone()];
    let mut sources = Vec::new();
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(&directory).expect("a readable directory") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let relative = path
                    .strip_prefix(&root)
                    .expect("below src")
                    .to_string_lossy()
                    .replace('\\', "/");
                let text = std::fs::read_to_string(&path).expect("a readable source");
                let lines = text
                    .lines()
                    .filter(|line| !line.trim_start().starts_with("//"))
                    .map(str::to_owned)
                    .collect();
                sources.push((relative, lines));
            }
        }
    }
    sources.sort();
    sources
}

/// The name of the function `line` defines, when it defines one.
fn defined(line: &str) -> Option<&str> {
    let (_, rest) = line.split_once("fn ")?;
    let end = rest
        .find(|character: char| !(character.is_alphanumeric() || character == '_'))
        .unwrap_or(rest.len());
    let name = rest.get(..end)?;
    let head = line.trim_start();
    (head.starts_with("fn ") || head.starts_with("pub") || head.starts_with("const fn"))
        .then_some(name)
}

/// Every way `sources` resolves a subject other than through the one
/// resolver: a second `fn resolve`, a function of `query/` or `edit/` that
/// resolves by another name, `resolve_subject` not calling the resolver,
/// and a match of an `impl` target outside it.
fn second_resolvers(sources: &[(String, Vec<String>)]) -> Vec<String> {
    let mut found = Vec::new();
    let mut resolvers = Vec::new();
    let mut matches = Vec::new();
    for (path, lines) in sources {
        let commands = path.starts_with("query/") || path.starts_with("edit/");
        for (number, line) in lines.iter().enumerate() {
            let at = format!("src/{path}:{}", number + 1);
            match defined(line) {
                Some("resolve") => resolvers.push(at.clone()),
                Some(name)
                    if commands
                        && name.starts_with("resolve")
                        && !(path == "query/subject.rs"
                            && name == "resolve_subject") =>
                {
                    found.push(format!("{at} defines `{name}`, a second resolver"));
                }
                _ => {}
            }
            if line.contains("implementation_name(") {
                matches.push(at);
            }
        }
    }
    if resolvers.len() != 1
        || !resolvers.iter().all(|at| at.starts_with("src/slot.rs:"))
    {
        found.push(format!(
            "`fn resolve` is defined at {resolvers:?}, not once in src/slot.rs"
        ));
    }
    if matches.len() != 1 || !matches.iter().all(|at| at.starts_with("src/slot.rs:")) {
        found.push(format!(
            "`implementation_name` is called at {matches:?}, not once in src/slot.rs"
        ));
    }
    let calls = sources
        .iter()
        .find(|(path, _)| path == "query/subject.rs")
        .is_some_and(|(_, lines)| {
            lines.iter().any(|line| line.contains("use crate::slot::"))
                && lines
                    .iter()
                    .any(|line| line.contains("resolve(capture, &subject)"))
        });
    if !calls {
        found.push("`resolve_subject` does not call `slot::resolve`".to_owned());
    }
    found
}

/// `ATK-slot-one-resolver` (Q46, Q48): one grammar, one resolver. The
/// crate defines `resolve` once, in `slot.rs`; `query/` and `edit/` define
/// no other resolver, and `resolve_subject` calls it; the `impl."…"` match
/// is the one call of `implementation_name`.
#[test]
fn every_subject_goes_through_the_one_resolver() {
    let sources = engine_sources();
    assert!(sources.iter().any(|(path, _)| path == "query/subject.rs"));
    assert!(sources.iter().any(|(path, _)| path.starts_with("edit/")));
    let found = second_resolvers(&sources);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The scan reports a hook that makes `edit` resolve a subject its own way:
/// a function of its own, a second `fn resolve`, and its own match of an
/// `impl` target.
#[test]
fn a_second_resolver_is_reported() {
    let mut sources = engine_sources();
    sources.push((
        "edit/target.rs".to_owned(),
        vec![
            "pub(crate) fn resolve_target(text: &str) -> bool {".to_owned(),
            "    implementation_name(text, &nodes) == \"Iter\"".to_owned(),
            "}".to_owned(),
            "fn resolve(capture: &WorkspaceCapture) {}".to_owned(),
        ],
    ));
    let found = second_resolvers(&sources);
    assert_eq!(found.len(), 3, "{found:#?}");
    assert!(found[0].contains("src/edit/target.rs:1 defines `resolve_target`"));
    assert!(found[1].contains("`fn resolve` is defined at"));
    assert!(found[2].contains("`implementation_name` is called at"));
}
