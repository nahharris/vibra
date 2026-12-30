//! `--write` through the command line (M3 step 19): the result matrix of a
//! write (`docs/spec/05-tooling.md`, "Versioned envelope and results";
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q28, Q47, Q50, Q58, Q63), and
//! `fmt --write` through the commit of a plan.
//!
//! Each line runs in this process through [`vibra_cli::run`], so a test hook
//! of the engine ([`hook::install`]) reaches the command's thread; every
//! envelope is validated against the command-result schema.

use std::path::{Path, PathBuf};

use serde_json::Value;
use vibra_workspace::edit::coordination::{
    self, COORDINATION, Mode, hook, hook::Point,
};

use vibra_workspace::edit::plan::digest;

use crate::support::{TempDir, codes};

/// The cases of the edit commands.
fn cases() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/TOOL")
}

fn copy_directory(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("directory");
    for entry in std::fs::read_dir(from).expect("listing") {
        let entry = entry.expect("entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("kind").is_dir() {
            copy_directory(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).expect("copy");
        }
    }
}

/// A temporary copy of the tree of `case`.
fn case_tree(case: &str) -> TempDir {
    let directory = TempDir::new(&format!("cli-apply-{case}"));
    copy_directory(&cases().join(case).join("tree"), directory.path());
    directory
}

/// The tree of `P`.
const P: &str = "V2-TOOL-edit-replace-body";

/// The gate tree with its approval of `@gate`.
const GATE: &str = "V2-TOOL-edit-replace-test-voids-approval";

/// The outcome of one line run in this process.
struct Line {
    code: i32,
    document: Value,
    stdout: String,
    stderr: String,
}

/// Runs `arguments` in `directory` in this process; a JSON envelope is
/// validated.
fn line(directory: &Path, arguments: &[&str]) -> Line {
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = vibra_cli::run(
        arguments.iter().map(std::ffi::OsString::from),
        directory,
        &mut stdout,
        &mut stderr,
    );
    let stdout = String::from_utf8(stdout).expect("UTF-8");
    let document = if arguments.first() == Some(&"--format") {
        let value: Value =
            serde_json::from_str(stdout.trim_end()).expect("one envelope");
        vibra_schema::validate_command_result(&value)
            .unwrap_or_else(|violation| panic!("{violation}: {value}"));
        value
    } else {
        Value::Null
    };
    Line {
        code,
        document,
        stdout,
        stderr: String::from_utf8(stderr).expect("UTF-8"),
    }
}

/// A JSON line in `directory`.
fn json(directory: &Path, arguments: &[&str]) -> Line {
    let mut all = vec!["--format", "json"];
    all.extend_from_slice(arguments);
    line(directory, &all)
}

const P_LINE: [&str; 5] = [
    "edit",
    "replace",
    "@app.math.double.do",
    "\"return I32.mul(n 2i32)\"",
    "--write",
];

/// The `edit plan` line of two documents in two directories.
const TWO: &str = "[{kind = @replace subject = @app.math.double.do text = \"return I32.mul(n 2i32)\"} {kind = @replace subject = @money.cents.cents.do text = \"return 200i32\"}]";

/// The revision a following `check` names.
fn checked_revision(directory: &Path) -> Value {
    json(directory, &["check"]).document["workspaceRevision"].clone()
}

fn failure() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::PermissionDenied, "injected by the test")
}

/// The documents' `[written, durable]` of an edit envelope.
fn bits(document: &Value) -> Vec<(bool, bool)> {
    document["payload"]["plan"]["documents"]
        .as_array()
        .expect("documents")
        .iter()
        .map(|entry| {
            (
                entry["written"].as_bool().expect("written"),
                entry["durable"].as_bool().expect("durable"),
            )
        })
        .collect()
}

/// Q50, written with a warning: `@command.ok`, exit 0, `applied: true`, the
/// resulting revision the one a following `check` names, and the warning in
/// `diagnostics`.
#[test]
fn a_written_plan_is_ok_with_its_revision() {
    let tree = case_tree(P);
    let written = json(tree.path(), &P_LINE);
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["result"], "@command.ok");
    assert_eq!(written.document["status"], "passed");
    assert_eq!(written.document["payload"]["applied"], true);
    assert_eq!(bits(&written.document), [(true, true)]);
    assert_eq!(
        written.document["payload"]["resultingRevision"],
        checked_revision(tree.path())
    );
    assert!(tree.read("src/app/math.vib").contains("I32.mul"));
    let human = line(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return n\"",
            "--write",
        ],
    );
    assert_eq!(human.code, 0, "{}", human.stderr);
    assert!(
        human.stdout.contains("written @changed src/app/math.vib"),
        "{}",
        human.stdout
    );
    assert!(human.stdout.contains("; written"), "{}", human.stdout);
}

/// `ATK-edit-apply-with-resulting-error` and `ATK-edit-apply-with-warning`:
/// a written plan with a resulting error is `@command.diagnostics`, exit 1,
/// `applied: true`, with the error in `diagnostics`; with a warning alone it
/// is `@command.ok`.
#[test]
fn atk_edit_apply_with_resulting_diagnostics() {
    let tree = case_tree("V2-TOOL-edit-replace-resulting-error");
    let written = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return true\"",
            "--write",
        ],
    );
    assert_eq!(written.code, 1, "{}", written.document);
    assert_eq!(written.document["result"], "@command.diagnostics");
    assert_eq!(written.document["status"], "refuted");
    assert_eq!(written.document["payload"]["applied"], true);
    assert!(written.document["payload"]["resultingRevision"].is_string());
    assert!(codes(&written.document).contains(&"@type.mismatch".to_owned()));
    let check = json(tree.path(), &["check"]);
    assert!(codes(&check.document).contains(&"@type.mismatch".to_owned()));

    let tree = case_tree("V2-TOOL-edit-replace-resulting-warning");
    let written = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.io.copy.do",
            "\"return 1i32\"",
            "--write",
        ],
    );
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["result"], "@command.ok");
    assert!(
        written.document["diagnostics"]
            .as_array()
            .expect("diagnostics")
            .iter()
            .any(|diagnostic| diagnostic["level"] == "@warning"),
        "{}",
        written.document
    );
}

/// `ATK-edit-apply-move-failed-after-another`: `@command.operationalFailure`,
/// exit 3, status `unknown`, `@module.ioError` at the second path, the first
/// document written and durable, `applied: false`, the revision a following
/// `check` names; the human format says the report describes the plan.
#[test]
fn atk_edit_apply_move_failed_after_another() {
    let tree = case_tree(P);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/math.vib") => Err(failure()),
        _ => Ok(()),
    });
    let written = json(tree.path(), &["edit", "plan", TWO, "--write"]);
    assert_eq!(written.code, 3, "{}", written.document);
    assert_eq!(written.document["result"], "@command.operationalFailure");
    assert_eq!(written.document["status"], "unknown");
    assert_eq!(codes(&written.document), ["@module.ioError"]);
    assert_eq!(
        written.document["diagnostics"][0]["primarySpan"]["sourceId"],
        "src/app/math.vib"
    );
    assert_eq!(bits(&written.document), [(true, true), (false, false)]);
    assert_eq!(written.document["payload"]["applied"], false);
    assert_eq!(
        written.document["payload"]["resultingRevision"],
        checked_revision(tree.path())
    );
    let tree = case_tree(P);
    let _second = hook::install(tree.path(), |point| match point {
        Point::Move("src/app/math.vib") => Err(failure()),
        _ => Ok(()),
    });
    let human = line(tree.path(), &["edit", "plan", TWO, "--write"]);
    assert_eq!(human.code, 3);
    assert!(
        human
            .stdout
            .contains("this report describes the plan, not the tree"),
        "{}",
        human.stdout
    );
}

/// `ATK-edit-apply-directory-flush-failed`: `P`, `fmt`, each with the flush
/// after its one move failing: exit 3, the document written and not
/// durable, `applied: true`, and the human format says the durability is
/// not established.
#[test]
fn atk_edit_apply_directory_flush_failed() {
    let tree = case_tree(P);
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Flush(_) => Err(failure()),
        _ => Ok(()),
    });
    let written = json(tree.path(), &P_LINE);
    assert_eq!(written.code, 3, "{}", written.document);
    assert_eq!(codes(&written.document), ["@module.ioError"]);
    assert_eq!(bits(&written.document), [(true, false)]);
    assert_eq!(written.document["payload"]["applied"], true);
    assert_eq!(
        written.document["payload"]["resultingRevision"],
        checked_revision(tree.path())
    );
    let human = line(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return n\"",
            "--write",
        ],
    );
    assert_eq!(human.code, 3);
    assert!(
        human
            .stdout
            .contains("durability of a written entry is not established"),
        "{}",
        human.stdout
    );

    let tree = case_tree(P);
    tree.write(
        "src/app/math.vib",
        "fn  one returns r:I32 do return 1i32 endfn",
    );
    let _hook = hook::install(tree.path(), |point| match point {
        Point::Flush(_) => Err(failure()),
        _ => Ok(()),
    });
    let written = json(tree.path(), &["fmt", "src/app/math.vib", "--write"]);
    assert_eq!(written.code, 3, "{}", written.document);
    assert_eq!(written.document["payload"]["written"], true);
    assert_eq!(written.document["payload"]["durable"], false);
}

/// Q50, refused before the first move: `--expect-revision` of another
/// revision is `@tool.stalePlan`, exit 1, nothing written.
#[test]
fn atk_edit_apply_expect_revision() {
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let mut arguments = P_LINE.to_vec();
    let other = format!("sha256:{}", "0".repeat(64));
    arguments.extend(["--expect-revision", other.as_str()]);
    let written = json(tree.path(), &arguments);
    assert_eq!(written.code, 1, "{}", written.document);
    assert_eq!(written.document["result"], "@command.diagnostics");
    assert_eq!(codes(&written.document), ["@tool.stalePlan"]);
    assert_eq!(written.document["payload"]["applied"], false);
    assert_eq!(tree.read("src/app/math.vib"), original);
}

/// `ATK-coordination-writer-blocked-by-reader` and
/// `ATK-coordination-reader-blocked-by-writer-busy` through the command line:
/// a writer and a reader each meet a held package, `@project.busy`,
/// `@command.operationalFailure`, exit 3, no revision.
#[test]
fn atk_coordination_busy_lines() {
    let tree = case_tree(P);
    tree.write(COORDINATION, "");
    let root = std::fs::canonicalize(tree.path()).expect("root");
    let held =
        coordination::acquire(&root, std::slice::from_ref(&root), Mode::Exclusive)
            .expect("held");
    for arguments in [
        P_LINE.to_vec(),
        vec!["check"],
        vec!["query", "@app.math.double"],
        vec!["fmt", "src/app/math.vib"],
    ] {
        let answer = json(tree.path(), &arguments);
        assert_eq!(
            answer.code, 3,
            "{arguments:?}: {} {}",
            answer.document, answer.stderr
        );
        assert_eq!(codes(&answer.document), ["@project.busy"], "{arguments:?}");
        assert_eq!(
            answer.document["workspaceRevision"],
            Value::Null,
            "{arguments:?}"
        );
    }
    held.release();
}

/// A digest no revision and no approval of the gate tree has.
const NO_DIGEST: &str =
    "sha256:0000000000000000000000000000000000000000000000000000000000000000";

/// The forms of one command over the gate tree, each the arguments after
/// the command's words.
struct Forms {
    /// The command, as its row of the support inventory names it.
    command: &'static str,
    /// Well-formed lines whose answer is decided against the capture: over a
    /// held package each is `@project.busy`.
    captured: &'static [&'static [&'static str]],
    /// Lines with a fault decided from the arguments alone: each is invalid
    /// input whatever the package's state, decided before the hold.
    spelled: &'static [&'static [&'static str]],
    /// Lines that take no snapshot, so no hold: each answers as it does over
    /// a free package.
    free: &'static [&'static [&'static str]],
}

/// The lines of the edit command whose operands are `operands`: the
/// preview, the write, and each expectation.
macro_rules! edit_forms {
    ($($operand:expr),+) => {
        &[
            &[$($operand),+],
            &[$($operand),+, "--write"],
            &[$($operand),+, "--expect-revision", NO_DIGEST],
            &[$($operand),+, "--expect-approval", NO_DIGEST],
        ]
    };
}

/// The commands that take no hold: `help` reads nothing, and `reference`
/// answers from the toolchain's tables.
const HOLDLESS: [&str; 2] = ["help", "reference"];

/// Every command that takes the hold, with each form of its operands that
/// takes a path of its own before the hold: a target or a selector, a
/// subject, `--write`, `--expect-revision`, `--expect-approval`.
const BUSY_FORMS: &[Forms] = &[
    Forms {
        command: "fmt",
        captured: &[
            &["src/gate/main.vib"],
            &["project.vibon"],
            // A `..` on the path is `@module.pathEscape` of the walk from the
            // root, an answer that states the tree's revision: it is decided
            // on the capture, after the hold (Q68).
            &["../outside.vib"],
            &["src/gate/main.vib", "--write"],
            &["src/gate/main.vib", "--expect-revision", NO_DIGEST],
            &["src/gate/main.vib", "--expect-approval", NO_DIGEST],
            &[
                "src/gate/main.vib",
                "--write",
                "--expect-revision",
                NO_DIGEST,
                "--expect-approval",
                NO_DIGEST,
            ],
        ],
        spelled: &[
            &["notes.txt"],
            &["src/gate/main.vib", "--expect-revision", "sha256:0"],
        ],
        free: &[],
    },
    Forms {
        command: "check",
        captured: &[
            &[],
            &["@gate"],
            &["@nope"],
            &["--expect-approval", NO_DIGEST],
        ],
        spelled: &[&["gate"], &["@gate.main"]],
        free: &[],
    },
    Forms {
        command: "lint",
        captured: &[
            &[],
            &["@gate"],
            &["@nope"],
            &["--write"],
            &["--expect-revision", NO_DIGEST],
            &["--expect-approval", NO_DIGEST],
            &[
                "@gate",
                "--write",
                "--expect-revision",
                NO_DIGEST,
                "--expect-approval",
                NO_DIGEST,
            ],
        ],
        spelled: &[&["gate"], &["--expect-approval", "sha256:0"]],
        free: &[],
    },
    Forms {
        command: "test",
        captured: &[
            &[],
            &["@tests.main.\"more than one argument is a usage error\""],
            &["@tests.nope.\"no such test\""],
            &["--expect-approval", NO_DIGEST],
        ],
        spelled: &[&["@tests.main"], &["--expect-approval", "sha256:0"]],
        free: &[],
    },
    Forms {
        command: "build",
        captured: &[
            &[],
            &["@gate"],
            &["@nope"],
            &["--target", "unlisted-vibra-platform"],
        ],
        spelled: &[&["gate"], &["--target", ""]],
        free: &[],
    },
    Forms {
        command: "run",
        captured: &[
            &[],
            &["@gate"],
            &["@nope"],
            &["@gate", "--", "notes"],
            &["--expect-approval", NO_DIGEST],
        ],
        spelled: &[&["gate"], &["--expect-approval", "sha256:0"]],
        free: &[],
    },
    Forms {
        command: "approve",
        captured: &[
            &["@gate"],
            &["@nope"],
            &["@gate", "--write"],
            &["@gate", "--expect-revision", NO_DIGEST],
            &["@gate", "--expect-approval", NO_DIGEST],
            &[
                "@gate",
                "--write",
                "--expect-revision",
                NO_DIGEST,
                "--expect-approval",
                NO_DIGEST,
            ],
        ],
        spelled: &[&["gate"], &["@gate", "--expect-revision", "sha256:0"]],
        free: &[],
    },
    Forms {
        command: "eval",
        captured: &[
            &["@gate.main.meanText"],
            &["@gate.tally.title", "--arg", "1u64"],
            &["src/gate/main.vib:0"],
        ],
        spelled: &[&["no subject"]],
        free: &[],
    },
    Forms {
        command: "query",
        captured: &[
            &["@gate.main"],
            &["@workspace"],
            &["src/gate/main.vib:0"],
            &[
                "@gate.main.meanText",
                "--include",
                "syntax,type",
                "--expand",
                "references",
            ],
        ],
        spelled: &[&["no subject"], &["@gate.main", "--include", "nothing"]],
        free: &[&["@project.busy"]],
    },
    Forms {
        command: "edit replace",
        captured: edit_forms!("@gate.main.meanText.do", "\"return \\\"x\\\"\""),
        spelled: &[&["@gate.main.meanText.do", "return x"]],
        free: &[],
    },
    Forms {
        command: "edit insert",
        captured: edit_forms!(
            "@gate.main",
            "\"fn extra returns r: I32 do return 1i32 endfn\""
        ),
        spelled: &[&[
            "no subject",
            "\"fn extra returns r: I32 do return 1i32 endfn\"",
        ]],
        free: &[],
    },
    Forms {
        command: "edit remove",
        captured: edit_forms!("@gate.main.meanText"),
        spelled: &[&["no subject"]],
        free: &[],
    },
    Forms {
        command: "edit plan",
        captured: edit_forms!("[{kind = @remove subject = @gate.main.meanText}]"),
        spelled: &[&["[{kind = @remove"]],
        free: &[],
    },
    Forms {
        command: "edit rename",
        captured: edit_forms!("@gate.main.meanText", "meanLabel"),
        spelled: &[&["@gate.main.meanText", "not a name"]],
        free: &[],
    },
    Forms {
        command: "edit imports",
        captured: edit_forms!("src/gate/main.vib"),
        spelled: &[&["../outside.vib"]],
        free: &[],
    },
    Forms {
        command: "edit fix",
        captured: edit_forms!("@gate.main.meanText"),
        spelled: &[&["no subject"], &["@workspace"]],
        free: &[],
    },
];

/// Which package of the gate tree a row holds.
#[derive(Clone, Copy, Debug)]
enum Held {
    /// None: the answer of a free tree.
    Nothing,
    /// The root package.
    Root,
    /// The path dependency `gate-pure`, which the capture finds second.
    Dependency,
}

/// What one line printed and returned.
#[derive(Debug, PartialEq, Eq)]
struct Printed {
    code: i32,
    stdout: String,
    stderr: String,
}

/// Runs `arguments` over a fresh gate tree with `held` held exclusively,
/// and returns what it printed, or why the tree changed.
fn over_gate(held: Held, arguments: &[&str]) -> Result<Printed, String> {
    let tree = case_tree(GATE);
    tree.write(COORDINATION, "");
    tree.write(&format!("gate-pure/{COORDINATION}"), "");
    let root = std::fs::canonicalize(tree.path()).expect("root");
    let package = match held {
        Held::Nothing => None,
        Held::Root => Some(root.clone()),
        Held::Dependency => Some(root.join("gate-pure")),
    };
    // Every directory and file, the coordination files included, read
    // outside the hold: a held lock file cannot be read on Windows.
    let before = contents(tree.path(), false);
    let hold = package.map(|package| {
        coordination::acquire(&root, &[package], Mode::Exclusive).expect("held")
    });
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    // A package held for the whole command is busy after the same tries
    // whatever the time between them.
    let interval = if hold.is_some() {
        std::time::Duration::from_millis(1)
    } else {
        coordination::INTERVAL
    };
    let code = coordination::with_interval(interval, || {
        vibra_cli::run(
            arguments.iter().map(std::ffi::OsString::from),
            tree.path(),
            &mut stdout,
            &mut stderr,
        )
    });
    if let Some(hold) = hold {
        hold.release();
    }
    let after = contents(tree.path(), false);
    if before != after {
        return Err(format!(
            "the tree changed: {:?}",
            after
                .iter()
                .filter(|(path, bytes)| before.get(*path) != Some(*bytes))
                .map(|(path, _)| path)
                .chain(before.keys().filter(|path| !after.contains_key(*path)))
                .collect::<Vec<_>>()
        ));
    }
    Ok(Printed {
        code,
        stdout: String::from_utf8(stdout).expect("UTF-8"),
        stderr: String::from_utf8(stderr).expect("UTF-8"),
    })
}

/// The envelope `printed` holds, validated against the published schema.
fn validated(printed: &Printed) -> Result<Value, String> {
    let value: Value = serde_json::from_str(printed.stdout.trim_end())
        .map_err(|error| format!("{error}: {}", printed.stdout))?;
    vibra_schema::validate_command_result(&value)
        .map_err(|violation| format!("{violation}: {value}"))?;
    Ok(value)
}

/// The faults of a busy answer: `@command.operationalFailure`, exit 3,
/// status `unknown`, the one diagnostic `@project.busy`, no revision, no
/// approval, and the empty payload, whatever the command; in
/// the human format the one line of that diagnostic on standard error and
/// nothing on standard output, as every command prints it.
fn busy_faults(json: bool, printed: &Printed) -> Vec<String> {
    let mut faults = Vec::new();
    if printed.code != 3 {
        faults.push(format!("exit {}", printed.code));
    }
    if json {
        match validated(printed) {
            Ok(document) => {
                for (field, expected) in [
                    ("result", Value::from("@command.operationalFailure")),
                    ("status", Value::from("unknown")),
                    ("workspaceRevision", Value::Null),
                    ("approvals", serde_json::json!([])),
                    ("payload", serde_json::json!({})),
                ] {
                    if document[field] != expected {
                        faults.push(format!("{field} {}", document[field]));
                    }
                }
                if codes(&document) != ["@project.busy"] {
                    faults.push(format!("diagnostics {:?}", codes(&document)));
                }
            }
            Err(error) => faults.push(error),
        }
    } else {
        let lines = printed.stderr.lines().collect::<Vec<_>>();
        let busy = lines.len() == 1
            && lines.first().is_some_and(|line| {
                line.starts_with("@error @project.busy: another vibra command holds")
            });
        if !busy {
            faults.push(format!("standard error {:?}", printed.stderr));
        }
        if !printed.stdout.is_empty() {
            faults.push(format!("standard output {:?}", printed.stdout));
        }
    }
    faults
}

/// The faults of an answer decided from the arguments alone: invalid
/// input, exit 2, no diagnostic, no revision, and the same answer as over a
/// free tree.
fn spelled_faults(json: bool, printed: &Printed, free: &Printed) -> Vec<String> {
    let mut faults = Vec::new();
    if printed.code != 2 {
        faults.push(format!("exit {}", printed.code));
    }
    if printed != free {
        faults.push(format!("over a free tree {free:?}, held {printed:?}"));
    }
    if json {
        match validated(printed) {
            Ok(document) => {
                if document["result"] != "@command.invalidInput" {
                    faults.push(format!("result {}", document["result"]));
                }
                if !codes(&document).is_empty() {
                    faults.push(format!("diagnostics {:?}", codes(&document)));
                }
            }
            Err(error) => faults.push(error),
        }
    }
    faults
}

/// One line of the table: what it runs and how it is judged.
struct Row {
    arguments: Vec<&'static str>,
    held: Held,
    kind: RowKind,
}

#[derive(Clone, Copy)]
enum RowKind {
    Captured,
    Spelled,
    Free,
}

/// Every row of [`BUSY_FORMS`]: each form in both formats, a captured one
/// with the root held and with the dependency held, the others with the
/// root held.
fn busy_rows() -> Vec<Row> {
    let mut rows = Vec::new();
    for forms in BUSY_FORMS {
        let words = forms.command.split(' ').collect::<Vec<_>>();
        let lines = [
            (RowKind::Captured, forms.captured),
            (RowKind::Spelled, forms.spelled),
            (RowKind::Free, forms.free),
        ];
        for (kind, lines) in lines {
            for form in lines {
                for format in [&["--format", "json"][..], &[][..]] {
                    let mut arguments = format.to_vec();
                    arguments.extend(&words);
                    arguments.extend(form.iter().copied());
                    let held: &[Held] = match kind {
                        RowKind::Captured => &[Held::Root, Held::Dependency],
                        RowKind::Spelled | RowKind::Free => &[Held::Root],
                    };
                    for held in held {
                        rows.push(Row {
                            arguments: arguments.clone(),
                            held: *held,
                            kind,
                        });
                    }
                }
            }
        }
    }
    rows
}

/// The faults of `row`, run now.
fn row_faults(row: &Row) -> Vec<String> {
    let json = row.arguments.first() == Some(&"--format");
    let printed = match over_gate(row.held, &row.arguments) {
        Ok(printed) => printed,
        Err(changed) => return vec![changed],
    };
    match row.kind {
        RowKind::Captured => busy_faults(json, &printed),
        RowKind::Spelled => match over_gate(Held::Nothing, &row.arguments) {
            Ok(free) => spelled_faults(json, &printed, &free),
            Err(changed) => vec![changed],
        },
        RowKind::Free => match over_gate(Held::Nothing, &row.arguments) {
            Ok(free) if free == printed && printed.code == 0 => Vec::new(),
            Ok(free) => vec![format!("over a free tree {free:?}, held {printed:?}")],
            Err(changed) => vec![changed],
        },
    }
}

/// The table is the support inventory's: every supported command takes the
/// hold and has its forms, or is one of [`HOLDLESS`], and no form names a
/// command the inventory does not support. A command added later without
/// its forms fails here.
#[test]
fn every_command_that_takes_the_hold_has_its_busy_forms() {
    let supported = vibra_cli::inventory::LINES
        .iter()
        .filter(|line| line.supported)
        .map(vibra_cli::inventory::Line::name)
        .collect::<Vec<_>>();
    for name in &supported {
        let rows = BUSY_FORMS
            .iter()
            .filter(|forms| forms.command == name)
            .count();
        let holdless = HOLDLESS.contains(&name.as_str());
        assert!(
            rows == 1 && !holdless || rows == 0 && holdless,
            "`{name}`: {rows} rows of forms, holdless {holdless}"
        );
    }
    for forms in BUSY_FORMS {
        assert!(supported.iter().any(|name| name == forms.command));
        assert!(!forms.captured.is_empty(), "`{}`", forms.command);
        assert!(!forms.spelled.is_empty(), "`{}`", forms.command);
    }
    for name in HOLDLESS {
        assert!(
            supported.iter().any(|supported| supported == name),
            "{name}"
        );
    }
}

/// `@project.busy` for every command and every form of its operands
/// (`docs/spec/05-tooling.md`, "Coordination"): a line decided against the
/// capture is `@command.operationalFailure`, exit 3, status `unknown`, the
/// one diagnostic `@project.busy`, with a valid envelope and the tree
/// unchanged, the root or the dependency held; a line with a fault of its
/// arguments alone is the invalid input it is over a free tree; `help`,
/// `reference`, and a code subject read no package. The rows run in
/// parallel, each over its own tree, since each waits for its hold.
#[test]
fn every_line_over_a_held_package_is_busy() {
    let rows = busy_rows();
    let mut failed = Vec::new();
    for chunk in rows.chunks(24) {
        let faults = std::thread::scope(|scope| {
            let running = chunk
                .iter()
                .map(|row| scope.spawn(move || row_faults(row)))
                .collect::<Vec<_>>();
            running
                .into_iter()
                .map(|handle| {
                    handle
                        .join()
                        .unwrap_or_else(|_| vec!["panicked".to_owned()])
                })
                .collect::<Vec<_>>()
        });
        for (row, faults) in chunk.iter().zip(faults) {
            if !faults.is_empty() {
                failed.push(format!(
                    "{:?} held {:?}: {}",
                    row.arguments,
                    row.held,
                    faults.join("; ")
                ));
            }
        }
    }
    for holdless in [
        &["--format", "json", "help"][..],
        &["--format", "json", "reference", "card"][..],
    ] {
        let printed = over_gate(Held::Root, holdless).expect("unchanged");
        if printed.code != 0 {
            failed.push(format!("{holdless:?}: exit {}", printed.code));
        }
    }
    assert!(
        failed.is_empty(),
        "{} of {} rows:\n{}",
        failed.len(),
        rows.len(),
        failed.join("\n")
    );
}

/// `ATK-output-bound-applied-edit`: a result past the bound is the exhausted
/// envelope with `applied: false`, nothing written, and no reserved file.
/// The bound is lowered from the published 16 MiB to the 64 KiB the
/// replacement text is past.
#[test]
fn atk_output_bound_applied_edit() {
    const BOUND: usize = 64 * 1024;
    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    let large = format!("\"return \\\"{}\\\"\"", "a".repeat(BOUND + 1024));
    let written = vibra_cli::render::with_output_limit(BOUND as u64, || {
        json(
            tree.path(),
            &["edit", "replace", "@app.math.double.do", &large, "--write"],
        )
    });
    assert_eq!(written.code, 1);
    assert_eq!(written.document["status"], "unknown");
    assert_eq!(written.document["limits"]["reached"][0], "outputBytes");
    assert_eq!(written.document["payload"]["applied"], false);
    assert_eq!(tree.read("src/app/math.vib"), original);
    assert!(!tree.join("src/app/.math.vib.vibra-publish").exists());
}

/// The identity of the approval of the gate tree.
fn approval_of(tree: &Path) -> String {
    let check = json(tree, &["check"]);
    check.document["approvals"][0]["identity"]
        .as_str()
        .expect("an approval")
        .to_owned()
}

/// Replaces `from` with `to` in the pinned file `path` of the gate tree and
/// records its new digest in the approval, so the approval is current over
/// the unformatted file; the approval's identity.
fn unformat(tree: &TempDir, path: &str, from: &str, to: &str) -> String {
    let original = tree.read(path);
    assert!(original.contains(from), "{path} holds `{from}`");
    let changed = original.replacen(from, to, 1);
    tree.write(path, &changed);
    let approval = tree.read("approvals/gate.vibon");
    let old = digest(original.as_bytes());
    assert!(approval.contains(&old), "the approval pins {path}");
    tree.write(
        "approvals/gate.vibon",
        &approval.replace(&old, &digest(changed.as_bytes())),
    );
    let check = json(tree.path(), &["check"]);
    assert_eq!(
        check.document["approvals"][0]["state"], "@current",
        "{}",
        check.document
    );
    approval_of(tree.path())
}

/// The tree of `GATE` with its pinned module `tests/helpers.vib`
/// unformatted under a current approval, and that approval's identity.
fn pinned_module_unformatted() -> (TempDir, String) {
    let tree = case_tree(GATE);
    let identity = unformat(&tree, "tests/helpers.vib", "fn label", "fn  label");
    (tree, identity)
}

/// `ATK-fmt-write-pinned-denied`: the unformatted pinned module of
/// [`pinned_module_unformatted`] is refused under the pin, nothing written.
#[test]
fn atk_fmt_write_pinned_denied() {
    let (tree, identity) = pinned_module_unformatted();
    let unformatted = tree.read("tests/helpers.vib");
    let denied = json(
        tree.path(),
        &[
            "fmt",
            "tests/helpers.vib",
            "--write",
            "--expect-approval",
            &identity,
        ],
    );
    assert_eq!(denied.code, 1, "{} {}", denied.document, denied.stderr);
    assert_eq!(codes(&denied.document), ["@tool.actionDenied"]);
    assert_eq!(denied.document["payload"]["written"], false);
    assert_eq!(tree.read("tests/helpers.vib"), unformatted);
}

/// `ATK-fmt-write-unpinned-voids`: the unformatted pinned module of
/// [`pinned_module_unformatted`] is written without the pin, its `voids`
/// naming the approval with `@file`, and a check states it `@stale`.
#[test]
fn atk_fmt_write_unpinned_voids() {
    let (tree, _) = pinned_module_unformatted();
    let written = json(tree.path(), &["fmt", "tests/helpers.vib", "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["written"], true);
    assert_eq!(written.document["payload"]["durable"], true);
    let voids = written.document["payload"]["voids"]
        .as_array()
        .expect("voids");
    assert_eq!(voids.len(), 1, "{}", written.document);
    assert_eq!(voids[0]["causes"][0]["kind"], "@file");
    assert_eq!(voids[0]["causes"][0]["subject"], "tests/helpers.vib");
    let check = json(tree.path(), &["check"]);
    assert_eq!(check.document["approvals"][0]["state"], "@stale");
}

/// `ATK-fmt-write-project-file-voids`: `project.vibon` is pinned, so its
/// write is refused under the pin and voids the approval without it.
#[test]
fn atk_fmt_write_project_file_voids() {
    let tree = case_tree(GATE);
    let identity = unformat(
        &tree,
        "project.vibon",
        "  format = @project.v2",
        "  format =    @project.v2",
    );
    let unformatted = tree.read("project.vibon");
    let preview = json(tree.path(), &["fmt", "project.vibon"]);
    assert_eq!(
        preview.document["payload"]["changed"], true,
        "{}",
        preview.document
    );
    let denied = json(
        tree.path(),
        &[
            "fmt",
            "project.vibon",
            "--write",
            "--expect-approval",
            &identity,
        ],
    );
    assert_eq!(denied.code, 1, "{} {}", denied.document, denied.stderr);
    assert_eq!(codes(&denied.document), ["@tool.actionDenied"]);
    assert!(
        denied.document["diagnostics"][0]["related"]
            .as_array()
            .expect("related")
            .iter()
            .any(|related| related["span"]["sourceId"] == "project.vibon"),
        "{}",
        denied.document
    );
    assert_eq!(tree.read("project.vibon"), unformatted);
    let written = json(tree.path(), &["fmt", "project.vibon", "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
    let cause = &written.document["payload"]["voids"][0]["causes"][0];
    assert_eq!(cause["kind"], "@file", "{}", written.document);
    assert_eq!(cause["subject"], "project.vibon", "{}", written.document);
    let check = json(tree.path(), &["check"]);
    assert_eq!(check.document["approvals"][0]["state"], "@stale");
}

/// The tree of `GATE` with an unformatted syntax-only file `notes.vibon`,
/// and the identity of its current approval.
fn syntax_only_unformatted() -> (TempDir, String) {
    let tree = case_tree(GATE);
    let identity = approval_of(tree.path());
    tree.write("notes.vibon", "{a:   1}\n");
    (tree, identity)
}

/// `ATK-fmt-write-standalone-vibon`: a syntax-only file is written under the
/// pin with no void and no revision change, the approval current.
#[test]
fn atk_fmt_write_standalone_vibon() {
    let (tree, identity) = syntax_only_unformatted();
    let before = checked_revision(tree.path());
    let written = json(
        tree.path(),
        &[
            "fmt",
            "notes.vibon",
            "--write",
            "--expect-approval",
            &identity,
        ],
    );
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["written"], true);
    assert_eq!(
        written.document["payload"]["voids"],
        Value::Array(Vec::new())
    );
    assert_eq!(tree.read("notes.vibon"), "{a: 1}\n");
    assert_eq!(checked_revision(tree.path()), before);
    let check = json(tree.path(), &["check"]);
    assert_eq!(check.document["approvals"][0]["state"], "@current");
}

/// The third line of `ATK-coordination-fmt-syntax-only-holds`: a vendored
/// file, an approval, and a file of a package the command does not hold are
/// invalid input, nothing written.
#[test]
fn atk_coordination_fmt_syntax_only_holds_unheld_invalid() {
    let (tree, _) = syntax_only_unformatted();
    for path in [
        "dep/x/notes.vibon",
        "approvals/app.vibon",
        "nested/notes.vibon",
    ] {
        tree.write(path, "{a:   1}\n");
    }
    tree.write("nested/project.vibon", "{format =   @project.v2}\n");
    for path in [
        "dep/x/notes.vibon",
        "approvals/app.vibon",
        "nested/notes.vibon",
    ] {
        let refused = json(tree.path(), &["fmt", path, "--write"]);
        assert_eq!(refused.code, 2, "{path}: {}", refused.document);
        assert_eq!(
            refused.document["result"], "@command.invalidInput",
            "{path}"
        );
        assert_eq!(tree.read(path), "{a:   1}\n", "{path}");
    }
}

/// `ATK-fmt-write-standalone-stale-pin-refused`: under a stale pin the
/// syntax-only file is refused first, nothing written; without the pin it
/// is written.
#[test]
fn atk_fmt_write_standalone_stale_pin_refused() {
    let (tree, identity) = syntax_only_unformatted();
    tree.write("notes.vibon", "{a:   2}\n");
    let main = tree.read("tests/main.vib");
    tree.write("tests/main.vib", &format!("{main}// changed by hand\n"));
    let refused = json(
        tree.path(),
        &[
            "fmt",
            "notes.vibon",
            "--write",
            "--expect-approval",
            &identity,
        ],
    );
    assert_eq!(refused.code, 1, "{}", refused.document);
    assert_eq!(codes(&refused.document), ["@project.staleApproval"]);
    assert_eq!(tree.read("notes.vibon"), "{a:   2}\n");
    let written = json(tree.path(), &["fmt", "notes.vibon", "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
}

/// `ATK-fmt-write-through-apply`: `fmt --write` publishes through the commit
/// of a plan: the commit's one move is the file's, the file holds the
/// formatted text, and no reserved file remains; `format_plan` keeps no
/// writer of its own (`engine_writes.rs` finds no rename outside the write
/// path).
#[test]
fn atk_fmt_write_through_apply() {
    let tree = case_tree(P);
    let module = tree.read("src/app/math.vib");
    tree.write(
        "src/app/math.vib",
        &module.replace("fn double", "fn  double"),
    );
    let moves = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let recorded = std::sync::Arc::clone(&moves);
    let _hook = hook::install(tree.path(), move |point| {
        if let Point::Move(path) = point {
            recorded.lock().expect("moves").push((*path).to_owned());
        }
        Ok(())
    });
    let written = json(tree.path(), &["fmt", "src/app/math.vib", "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["written"], true);
    assert_eq!(*moves.lock().expect("moves"), ["src/app/math.vib"]);
    assert_eq!(tree.read("src/app/math.vib"), module);
    assert!(!tree.join("src/app/.math.vib.vibra-publish").exists());
    let source = include_str!("../../../vibra-workspace/src/format_plan.rs");
    assert!(!source.contains("fn write("), "format_plan writes nothing");
}

/// `ATK-coordination-fmt-syntax-only-holds`, its first two lines: `fmt` of a
/// syntax-only file of the root and of one of the dependency takes its
/// shared hold on the file's own package, the nearest `project.vibon` above
/// it, before it reads the file and releases it after. The hook is installed
/// on the file's own package alone, so it is reached only when that package
/// is held: the result holds the bytes the file had once the hold was taken,
/// not those it has once the hold is released. A writer of that package
/// alone starts while the hold is held: with the coordination files present
/// it is busy, so the result reads before the write, and applies after;
/// with none, the reader held nothing and begins again, so the result reads
/// after the write and names its revision (Q56).
#[test]
fn atk_coordination_fmt_syntax_only_holds() {
    for coordinated in [true, false] {
        fmt_syntax_only_holds(coordinated);
    }
}

fn fmt_syntax_only_holds(coordinated: bool) {
    let lines: [(&str, &str, [&str; 5]); 2] = [
        (
            "notes.vibon",
            ".",
            [
                "edit",
                "replace",
                "@tests.helpers.label.do",
                "\"return \\\"labels\\\"\"",
                "--write",
            ],
        ),
        (
            "gate-pure/notes.vibon",
            "gate-pure",
            [
                "edit",
                "replace",
                "@gatePure.paths.logName.do",
                "\"return Str.concat(name \\\".text\\\")\"",
                "--write",
            ],
        ),
    ];
    for (path, package, writer) in lines {
        // A tree of its own: a writer creates the coordination files.
        let tree = case_tree(GATE);
        if coordinated {
            tree.write(COORDINATION, "");
            tree.write(&format!("gate-pure/{COORDINATION}"), "");
        }
        tree.write(path, "{a:   1}\n");
        let own = std::fs::canonicalize(tree.join(package)).expect("canonical");
        let written = std::sync::Arc::new(std::sync::Mutex::new(None));
        let record = std::sync::Arc::clone(&written);
        let (file, writer_root) = (tree.join(path), own.clone());
        let rounds = std::sync::atomic::AtomicUsize::new(0);
        let hook = hook::install(&own, move |point| {
            let ordering = std::sync::atomic::Ordering::SeqCst;
            match point {
                // Each hold of the package gives the file new bytes; the
                // first starts the writer.
                Point::Acquired { mode: Mode::Shared } => {
                    let round = rounds.fetch_add(1, ordering) + 1;
                    std::fs::write(&file, format!("{{a:   {round}}}\n"))?;
                    if round > 1 {
                        return Ok(());
                    }
                    let (answer, answered) = std::sync::mpsc::channel();
                    let root = writer_root.clone();
                    std::thread::spawn(move || {
                        let _ = answer.send(json(&root, &writer).code);
                    });
                    let code = answered
                        .recv_timeout(std::time::Duration::from_secs(30))
                        .expect("the writer answers within 30 s");
                    *record.lock().expect("written") = Some(code);
                }
                // Each release does too, once the writer answered.
                Point::Released if record.lock().expect("written").is_some() => {
                    let round = rounds.load(ordering);
                    std::fs::write(&file, format!("{{b:   {round}}}\n"))?;
                }
                _ => {}
            }
            Ok(())
        });
        let previewed = json(tree.path(), &["fmt", path]);
        drop(hook);
        assert_eq!(previewed.code, 0, "{path}: {}", previewed.document);
        let after = tree.read(path);
        let round = after
            .strip_prefix("{b:   ")
            .and_then(|rest| rest.strip_suffix("}\n"))
            .unwrap_or_else(|| panic!("{path}: released after the read: {after}"));
        assert_eq!(
            previewed.document["payload"]["text"],
            format!("{{a = {round}}}\n"),
            "{path}: read under the last hold of its own package"
        );
        if coordinated {
            assert_eq!(*written.lock().expect("written"), Some(3), "{path}: busy");
            assert_eq!(json(&own, &writer).code, 0, "{path}: applies after");
        } else {
            assert_eq!(
                *written.lock().expect("written"),
                Some(0),
                "{path}: applied"
            );
            assert_eq!(
                previewed.document["workspaceRevision"],
                checked_revision(tree.path()),
                "{path}: read after the write"
            );
        }
    }
}

// Step 26 (a): the fixes of the review of the edit lane, RE-01, RE-03 to
// RE-06, RE-10, and RE-15 (`docs/roadmap/v0.0.2/m3/evidence/fix-edits.md`).

/// `sha256:` and 64 zeros: a digest no approval and no revision has.
fn zero() -> String {
    format!("sha256:{}", "0".repeat(64))
}

/// Every entry beneath `directory` by its `/` path, a directory as `None`
/// and a file as its bytes, the coordination files left out when
/// `without_locks`.
fn contents(
    directory: &Path,
    without_locks: bool,
) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    let mut found = std::collections::BTreeMap::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).expect("listing") {
            let path = entry.expect("entry").path();
            let relative = path
                .strip_prefix(directory)
                .expect("beneath")
                .to_string_lossy()
                .replace('\\', "/");
            if without_locks && relative.ends_with(COORDINATION) {
                continue;
            }
            if path.is_dir() {
                found.insert(relative, None);
                pending.push(path);
            } else {
                found.insert(relative, Some(std::fs::read(&path).expect("bytes")));
            }
        }
    }
    found
}

/// The gate tree with its approval made stale by an unpinned write, and the
/// identity of that approval: the stale pin of the review's probes.
fn stale_gate() -> (TempDir, String) {
    let tree = case_tree(GATE);
    let pin = approval_of(tree.path());
    let voided = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@tests.helpers.label.do",
            "\"return \\\"labels\\\"\"",
            "--write",
        ],
    );
    assert_eq!(voided.code, 0, "{}", voided.document);
    let check = json(tree.path(), &["check"]);
    assert_eq!(check.document["approvals"][0]["state"], "@stale");
    (tree, pin)
}

/// The members of an envelope a preview and its `--write` twin share when
/// both are refused before the first move.
fn answer(line: &Line) -> Value {
    serde_json::json!({
        "code": line.code,
        "workspaceRevision": line.document["workspaceRevision"],
        "status": line.document["status"],
        "result": line.document["result"],
        "diagnostics": line.document["diagnostics"],
        "approvals": line.document["approvals"],
        "payload": line.document["payload"],
    })
}

/// Runs `arguments` as a preview and then with `--write` in `tree`: the
/// preview leaves the tree equal with nothing left out, the write leaves it
/// equal but for the coordination files, and both answer the same; that
/// answer.
fn twins(tree: &Path, arguments: &[&str]) -> Value {
    let before = contents(tree, false);
    let preview = json(tree, arguments);
    assert_eq!(contents(tree, false), before, "{arguments:?}: the preview");
    let mut written = arguments.to_vec();
    written.push("--write");
    let write = json(tree, &written);
    let without = before
        .into_iter()
        .filter(|(path, _)| !path.ends_with(COORDINATION))
        .collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(contents(tree, true), without, "{arguments:?}: the write");
    assert_eq!(
        answer(&preview),
        answer(&write),
        "{arguments:?}: the preview and its write"
    );
    answer(&write)
}

/// `ATK-fix-edit-preview-decides-the-pin` (RE-06): under a stale pin and
/// under a pin no approval has, an edit preview answers
/// `@project.staleApproval` as its write does; on a fresh tree, the preview of
/// an edit that voids the pinned approval answers `@tool.actionDenied` as its
/// write does; each tree equal.
#[test]
fn atk_fix_edit_preview_decides_the_pin() {
    let (tree, pin) = stale_gate();
    for pinned in [pin.as_str(), zero().as_str()] {
        let answered = twins(
            tree.path(),
            &[
                "edit",
                "replace",
                "@gate.main.meanText.do",
                "\"return \\\"none\\n\\\"\"",
                "--expect-approval",
                pinned,
            ],
        );
        assert_eq!(answered["code"], 1, "{answered}");
        assert_eq!(answered["result"], "@command.diagnostics");
        assert_eq!(answered["diagnostics"][0]["code"], "@project.staleApproval");
        assert_eq!(answered["payload"]["applied"], false);
    }

    let tree = case_tree(GATE);
    let pin = approval_of(tree.path());
    let answered = twins(
        tree.path(),
        &[
            "edit",
            "replace",
            "@tests.helpers.label.do",
            "\"return \\\"labels\\\"\"",
            "--expect-approval",
            &pin,
        ],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@tool.actionDenied");
    assert_eq!(answered["payload"]["applied"], false);
}

/// `ATK-fix-edit-preview-decides-the-revision` (RE-06): under a wrong
/// expected revision an edit preview and a `fmt` preview answer
/// `@tool.stalePlan` as their writes do, each tree equal.
#[test]
fn atk_fix_edit_preview_decides_the_revision() {
    let tree = case_tree(P);
    let answered = twins(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return n\"",
            "--expect-revision",
            &zero(),
        ],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@tool.stalePlan");
    assert_eq!(answered["payload"]["applied"], false);
    assert_eq!(answered["payload"]["resultingRevision"], Value::Null);

    tree.write("loose.vibon", "{a:   1}\n");
    let answered = twins(
        tree.path(),
        &["fmt", "loose.vibon", "--expect-revision", &zero()],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@tool.stalePlan");
    assert_eq!(answered["payload"]["written"], false);
    assert_eq!(tree.read("loose.vibon"), "{a:   1}\n");
}

/// `ATK-fix-edit-approve-preview-decides` (RE-06): `approve` previews under
/// a wrong expected revision, a pin no approval has, a stale pin, and the
/// pin of the approval it would renew as its write answers, each tree equal.
#[test]
fn atk_fix_edit_approve_preview_decides() {
    let tree = case_tree(GATE);
    let pin = approval_of(tree.path());
    for (option, value, code) in [
        ("--expect-revision", zero(), "@tool.stalePlan"),
        ("--expect-approval", zero(), "@project.staleApproval"),
        ("--expect-approval", pin.clone(), "@tool.actionDenied"),
    ] {
        let answered = twins(tree.path(), &["approve", "@gate", option, &value]);
        assert_eq!(answered["code"], 1, "{option} {value}: {answered}");
        assert_eq!(answered["diagnostics"][0]["code"], code, "{answered}");
    }
    let (tree, pin) = stale_gate();
    let answered = twins(
        tree.path(),
        &["approve", "@gate", "--expect-approval", &pin],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@project.staleApproval");
}

/// `ATK-fix-edit-preview-creates-nothing` (RE-06, I6): a preview given
/// both expectations, on a tree with no coordination file, runs the whole
/// gate as a reader: the listing is unchanged and no coordination file
/// appears.
#[test]
fn atk_fix_edit_preview_creates_nothing() {
    let tree = case_tree(P);
    let revision = checked_revision(tree.path());
    let revision = revision.as_str().expect("a revision");
    let before = contents(tree.path(), false);
    let preview = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return n\"",
            "--expect-revision",
            revision,
        ],
    );
    assert_eq!(preview.code, 0, "{}", preview.document);
    let formatted = json(
        tree.path(),
        &["fmt", "src/app/math.vib", "--expect-revision", revision],
    );
    assert_eq!(formatted.code, 0, "{}", formatted.document);
    assert_eq!(contents(tree.path(), false), before);
    assert!(!tree.join(COORDINATION).exists());
}

/// `ATK-fix-edit-pin-before-the-plan` (RE-10): under a stale pin, a write
/// whose text is a syntax rejection and a plan whose slots nest each answer
/// `@project.staleApproval`, tree equal; and a write whose text is a syntax
/// rejection under a wrong expected revision answers `@tool.stalePlan`.
#[test]
fn atk_fix_edit_pin_before_the_plan() {
    let (tree, pin) = stale_gate();
    let nested = "[{kind: @replace subject: @tests.helpers.label text: \"fn label returns text: Str do return \\\"a\\\" endfn\"} {kind: @replace subject: @tests.helpers.label.do text: \"return \\\"b\\\"\"}]";
    for arguments in [
        vec![
            "edit",
            "replace",
            "@gate.main.meanText.do",
            "\"return (\"",
            "--write",
            "--expect-approval",
            &pin,
        ],
        vec!["edit", "plan", nested, "--write", "--expect-approval", &pin],
    ] {
        let before = contents(tree.path(), true);
        let refused = json(tree.path(), &arguments);
        assert_eq!(refused.code, 1, "{arguments:?}: {}", refused.document);
        assert_eq!(
            codes(&refused.document),
            ["@project.staleApproval"],
            "{arguments:?}"
        );
        assert_eq!(contents(tree.path(), true), before);
    }

    let tree = case_tree(P);
    let original = tree.read("src/app/math.vib");
    for write in [false, true] {
        let mut arguments = vec![
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return (\"",
            "--expect-revision",
        ];
        let zero = zero();
        arguments.push(&zero);
        if write {
            arguments.push("--write");
        }
        let refused = json(tree.path(), &arguments);
        assert_eq!(refused.code, 1, "{arguments:?}: {}", refused.document);
        assert_eq!(
            codes(&refused.document),
            ["@tool.stalePlan"],
            "{arguments:?}"
        );
    }
    assert_eq!(tree.read("src/app/math.vib"), original);
}

/// The `edit` payload of a refusal before the first move: no document
/// written, `applied: false`, and `resultingRevision: null`.
fn assert_refused(line: &Line, code: &str) {
    assert_eq!(line.code, 1, "{}", line.document);
    assert_eq!(line.document["result"], "@command.diagnostics");
    assert_eq!(codes(&line.document), [code], "{}", line.document);
    let payload = &line.document["payload"];
    assert_eq!(payload["applied"], false, "{}", line.document);
    assert_eq!(payload["resultingRevision"], Value::Null);
    for document in payload["plan"]["documents"]
        .as_array()
        .into_iter()
        .flatten()
    {
        assert_eq!(document["written"], false);
    }
}

/// `ATK-fix-edit-refused-with-no-document` (RE-04): a write whose plan has
/// no document, refused under a wrong expected revision or a pin no
/// approval has, answers its refusal, `applied: false`, tree equal; and so
/// does a write and a preview of such a plan refused at the replay.
#[test]
fn atk_fix_edit_refused_with_no_document() {
    let tree = case_tree(P);
    let before = contents(tree.path(), true);
    let same = "\"return I32.add(n n)\"";
    let unchanged = json(
        tree.path(),
        &["edit", "replace", "@app.math.double.do", same],
    );
    assert_eq!(unchanged.code, 0, "{}", unchanged.document);
    assert_eq!(
        unchanged.document["payload"]["plan"]["documents"],
        serde_json::json!([])
    );
    let refused = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            same,
            "--write",
            "--expect-revision",
            &zero(),
        ],
    );
    assert_refused(&refused, "@tool.stalePlan");
    assert_eq!(contents(tree.path(), true), before);

    let tree = case_tree(GATE);
    let before = contents(tree.path(), true);
    let refused = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@tests.helpers.label.do",
            "\"return \\\"notes\\\"\"",
            "--write",
            "--expect-approval",
            &zero(),
        ],
    );
    assert_refused(&refused, "@project.staleApproval");
    assert_eq!(contents(tree.path(), true), before);

    // Refused at the replay, after the plan: another program changes a
    // module the capture read once the result was rendered.
    let tree = case_tree(P);
    let model = tree.join("src/app/model.vib");
    let changed = model.clone();
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Rendered) {
            let mut bytes = std::fs::read(&changed)?;
            bytes.extend_from_slice(b"\n");
            std::fs::write(&changed, bytes)?;
        }
        Ok(())
    });
    let math = tree.read("src/app/math.vib");
    for write in [false, true] {
        let mut arguments = vec!["edit", "replace", "@app.math.double.do", same];
        if write {
            arguments.push("--write");
        }
        let refused = json(tree.path(), &arguments);
        assert_refused(&refused, "@tool.stalePlan");
    }
    assert_eq!(tree.read("src/app/math.vib"), math);
    assert!(model.is_file());
}

/// `ATK-fix-edit-fmt-refused-canonical` (RE-04): `fmt` of a file already in
/// canonical form, previewed and written under a wrong expected revision
/// and under a pin no approval has, answers the refusal with nothing
/// written, tree equal.
#[test]
fn atk_fix_edit_fmt_refused_canonical() {
    for (case, path) in [(P, "src/app/math.vib"), (GATE, "src/gate/main.vib")] {
        let tree = case_tree(case);
        let canonical = json(tree.path(), &["fmt", path]);
        assert_eq!(canonical.code, 0, "{}", canonical.document);
        assert_eq!(canonical.document["payload"]["changed"], false);
        let before = contents(tree.path(), true);
        for (option, code) in [
            ("--expect-revision", "@tool.stalePlan"),
            ("--expect-approval", "@project.staleApproval"),
        ] {
            for write in [false, true] {
                let zero = zero();
                let mut arguments = vec!["fmt", path, option, &zero];
                if write {
                    arguments.push("--write");
                }
                let refused = json(tree.path(), &arguments);
                assert_eq!(refused.code, 1, "{arguments:?}: {}", refused.document);
                assert_eq!(codes(&refused.document), [code], "{arguments:?}");
                assert_eq!(refused.document["payload"]["written"], false);
            }
        }
        assert_eq!(contents(tree.path(), true), before);
    }
}

/// `ATK-fix-edit-fmt-preview-stale-pin` (RE-05): on tree G with a stale
/// approval, `fmt loose.vibon --expect-approval PIN` answers
/// `@project.staleApproval` with its cause related to `tests/helpers.vib`,
/// as its `--write` twin does, tree equal.
#[test]
fn atk_fix_edit_fmt_preview_stale_pin() {
    let (tree, pin) = stale_gate();
    tree.write("loose.vibon", "{a:   1}\n");
    let answered = twins(
        tree.path(),
        &["fmt", "loose.vibon", "--expect-approval", &pin],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@project.staleApproval");
    assert_eq!(
        answered["diagnostics"][0]["related"][0]["span"]["sourceId"],
        "tests/helpers.vib",
        "{answered}"
    );
    assert_eq!(tree.read("loose.vibon"), "{a:   1}\n");
}

/// `ATK-fix-edit-stale-pin-renders-everywhere` (RE-05, the audit): every
/// command that takes `--expect-approval`, previewed and written where it
/// writes and is supported, answers the stale pin of tree G with `@project.staleApproval`
/// and its cause related to `tests/helpers.vib`: no answer traps for a line
/// index it did not gather. The tree is equal after each line.
#[test]
fn atk_fix_edit_stale_pin_renders_everywhere() {
    let (tree, pin) = stale_gate();
    tree.write("loose.vibon", "{a:   1}\n");
    let plan = "[{kind = @replace subject = @gate.main.meanText.do text = \"return \\\"none\\n\\\"\"}]";
    let lines: [(&[&str], bool); 11] = [
        (&["check"], false),
        (&["test"], false),
        (&["run"], false),
        (&["fmt", "loose.vibon"], true),
        (&["fmt", "src/gate/main.vib"], true),
        (
            &[
                "edit",
                "replace",
                "@gate.main.meanText.do",
                "\"return \\\"none\\n\\\"\"",
            ],
            true,
        ),
        (
            &[
                "edit",
                "insert",
                "@gate.tally",
                "\"fn extra returns r: I32 do return 1i32 endfn\"",
            ],
            true,
        ),
        (&["edit", "remove", "@gate.main.meanText"], true),
        (&["edit", "fix", "@gate.main.meanText"], true),
        (&["edit", "plan", plan], true),
        (&["approve", "@gate"], true),
    ];
    for (line, writes) in lines {
        for write in [false, true] {
            if write && !writes {
                continue;
            }
            let mut arguments = line.to_vec();
            if write {
                arguments.push("--write");
            }
            arguments.push("--expect-approval");
            arguments.push(&pin);
            let before = contents(tree.path(), true);
            let answered = json(tree.path(), &arguments);
            assert_eq!(answered.code, 1, "{arguments:?}: {}", answered.document);
            let stale = answered.document["diagnostics"]
                .as_array()
                .expect("diagnostics")
                .iter()
                .find(|diagnostic| diagnostic["code"] == "@project.staleApproval")
                .unwrap_or_else(|| panic!("{arguments:?}: {}", answered.document));
            assert_eq!(
                stale["related"][0]["span"]["sourceId"], "tests/helpers.vib",
                "{arguments:?}"
            );
            assert_eq!(contents(tree.path(), true), before, "{arguments:?}");
        }
    }
}

/// `ATK-fix-edit-written-without-snapshot` (RE-01): each of the review's
/// four writes of tree P's project file leaves a tree with no snapshot; it
/// is written and answered: exit 1, `@command.diagnostics`, `applied:
/// true`, the document `written: true`, the resulting diagnostics, and
/// `resultingRevision: null`; a `check` after it answers no revision and
/// the same diagnostics. The way back, the whole record written again,
/// applies with a revision, and `check` answers as on the first tree (P65).
#[test]
fn atk_fix_edit_written_without_snapshot() {
    let lines: [&[&str]; 4] = [
        &["edit", "remove", "@\"project.vibon\".package"],
        &["edit", "remove", "@\"project.vibon\".targets.(@app)"],
        &[
            "edit",
            "replace",
            "@\"project.vibon\".package.name",
            "\"1u8\"",
        ],
        &[
            "edit",
            "replace",
            "@\"project.vibon\"",
            "\"{format = @project.v2}\"",
        ],
    ];
    for line in lines {
        let tree = case_tree(P);
        let original = tree.read("project.vibon");
        let first = codes(&json(tree.path(), &["check"]).document);
        let mut arguments = line.to_vec();
        arguments.push("--write");
        let written = json(tree.path(), &arguments);
        let document = &written.document;
        assert_eq!(written.code, 1, "{arguments:?}: {document}");
        assert_eq!(document["result"], "@command.diagnostics");
        let payload = &document["payload"];
        assert_eq!(payload["applied"], true, "{arguments:?}: {document}");
        assert_eq!(payload["resultingRevision"], Value::Null);
        assert_eq!(payload["plan"]["documents"][0]["path"], "project.vibon");
        assert_eq!(payload["plan"]["documents"][0]["written"], true);
        assert_ne!(tree.read("project.vibon"), original, "{arguments:?}");
        let resulting = codes(&serde_json::json!({
            "diagnostics": payload["plan"]["resultingDiagnostics"]
        }));
        assert!(!resulting.is_empty(), "{arguments:?}");
        assert_eq!(codes(document), resulting, "{arguments:?}");
        let check = json(tree.path(), &["check"]);
        assert_eq!(check.document["workspaceRevision"], Value::Null);
        assert_eq!(codes(&check.document), resulting, "{arguments:?}");

        let operand = format!("{original:?}");
        let back = json(
            tree.path(),
            &["edit", "replace", "@\"project.vibon\"", &operand, "--write"],
        );
        assert_eq!(back.code, 0, "{arguments:?}: {}", back.document);
        assert_eq!(back.document["payload"]["applied"], true);
        let revision = &back.document["payload"]["resultingRevision"];
        assert!(revision.is_string(), "{}", back.document);
        let check = json(tree.path(), &["check"]);
        assert_eq!(&check.document["workspaceRevision"], revision);
        assert_eq!(codes(&check.document), first, "{arguments:?}");
    }
}

/// Every file of `directory` with its bytes, the coordination files a
/// writer creates left out: the tree comparison of the review of step 25.
fn state(directory: &Path) -> Vec<(String, Vec<u8>)> {
    crate::support::files(directory)
        .into_iter()
        .filter(|path| !path.ends_with(COORDINATION))
        .map(|path| {
            let bytes = std::fs::read(directory.join(&path)).expect("a readable file");
            (path, bytes)
        })
        .collect()
}

/// The line `arguments` run without and with `--write`: each answers
/// `code`, `result`, and the diagnostic code `diagnostic`, and the tree is
/// equal after both.
fn refused_both_ways(
    tree: &TempDir,
    arguments: &[&str],
    code: i32,
    result: &str,
    diagnostic: Option<&str>,
) {
    let before = state(tree.path());
    let mut written = arguments.to_vec();
    written.push("--write");
    for line in [arguments.to_vec(), written] {
        let answer = json(tree.path(), &line);
        assert_eq!(answer.code, code, "{line:?}: {}", answer.document);
        assert_eq!(answer.document["result"], result, "{line:?}");
        if let Some(diagnostic) = diagnostic {
            assert!(
                codes(&answer.document)
                    .iter()
                    .any(|found| found == diagnostic),
                "{line:?}: {}",
                answer.document
            );
        }
        assert!(
            state(tree.path()) == before,
            "{line:?}: the tree is equal after it"
        );
    }
}

/// `ATK-fix-edit-fmt-follows-no-link` (RE-02): the path of `fmt` is decided
/// as a destination of an edit is (Q17), reached from the root one real
/// name at a time: a file link (to a standalone file, to a module, to the
/// project file, to a test module), a directory link (a junction on
/// Windows), a component whose real name differs, and a `..` are refused
/// before anything is read through them, the preview as the write, with the
/// tree equal. An ordinary path is written and its payload names it.
#[test]
fn atk_fix_edit_fmt_follows_no_link() {
    let tree = case_tree(P);
    tree.write("notes/target.vibon", "{a =   1  b = [1   2]}\n");
    tree.write("notes/other.vibon", "{a:   1}\n");
    tree.write("real/j.vibon", "{a:   1}\n");
    let math = tree.read("src/app/math.vib");
    tree.write("src/app/math.vib", &math.replace("fn double", "fn  double"));
    let tests = tree.read("tests/math.vib");
    tree.write(
        "tests/math.vib",
        &tests.replace("test \"doubles\"", "test  \"doubles\""),
    );
    let links = [
        ("notes/link.vibon", "notes/target.vibon"),
        ("notes/m.vib", "src/app/math.vib"),
        ("notes/p.vibon", "project.vibon"),
        ("notes/h.vib", "tests/math.vib"),
    ];
    for (link, target) in links {
        crate::workspace_support::link_file(&tree.join(target), &tree.join(link));
    }
    crate::workspace_support::link_directory(&tree.join("real"), &tree.join("jreal"));
    for (path, _) in links {
        refused_both_ways(
            &tree,
            &["fmt", path],
            3,
            "@command.operationalFailure",
            Some("@module.ioError"),
        );
    }
    refused_both_ways(
        &tree,
        &["fmt", "jreal/j.vibon"],
        3,
        "@command.operationalFailure",
        Some("@module.ioError"),
    );
    refused_both_ways(
        &tree,
        &["fmt", "notes/../notes/other.vibon"],
        1,
        "@command.diagnostics",
        Some("@module.pathEscape"),
    );
    if tree.join("NOTES/other.vibon").is_file() {
        // A volume that folds case: the alias is no real name.
        refused_both_ways(
            &tree,
            &["fmt", "NOTES/other.vibon"],
            3,
            "@command.operationalFailure",
            Some("@module.ioError"),
        );
    }
    let written = json(tree.path(), &["fmt", "notes/other.vibon", "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["path"], "notes/other.vibon");
    assert_eq!(written.document["payload"]["written"], true);
    assert_eq!(tree.read("notes/other.vibon"), "{a: 1}\n");
}

/// `ATK-fix-edit-fmt-closed-directories` (RE-13): the directories closed to
/// a syntax-only `fmt` are the workspace's own `dep/` and `approvals/` (Q63);
/// a directory of either name anywhere else is an ordinary directory.
#[test]
fn atk_fix_edit_fmt_closed_directories_are_the_roots() {
    let tree = case_tree(P);
    for path in [
        "notes/dep/x.vibon",
        "notes/approvals/x.vibon",
        "notes/other/x.vibon",
    ] {
        tree.write(path, "{a:   1}\n");
        let written = json(tree.path(), &["fmt", path, "--write"]);
        assert_eq!(written.code, 0, "{path}: {}", written.document);
        assert_eq!(written.document["payload"]["written"], true, "{path}");
        assert_eq!(tree.read(path), "{a: 1}\n", "{path}");
    }
    let gate = case_tree(GATE);
    for path in ["dep/loose.vibon", "approvals/x.vibon"] {
        gate.write(path, "{a:   1}\n");
        let before = state(gate.path());
        let refused = json(gate.path(), &["fmt", path, "--write"]);
        assert_eq!(refused.code, 2, "{path}: {}", refused.document);
        assert_eq!(refused.document["result"], "@command.invalidInput");
        assert!(state(gate.path()) == before, "{path}: the tree is equal");
    }
}

/// `ATK-fix-edit-section-then-member-refused` (RE-07): the review's line, a
/// section of a `type` whose text carries a member after its operand, is a
/// syntax rejection with `plan: null`, the tree equal.
#[test]
fn atk_fix_edit_section_text_carries_no_member() {
    let tree = case_tree(P);
    tree.write(
        "src/app/all.vib",
        "type Box of {v: I32}\n  visibility @public\n  fn get takes {b: Self} returns r: I32 do\n    return 1i32\n  endfn\nendtype\n",
    );
    refused_both_ways(
        &tree,
        &[
            "edit",
            "replace",
            "@app.all.Box.visibility",
            "\"@public fn evil returns n: I32 do return 2i32 endfn\"",
        ],
        1,
        "@command.diagnostics",
        Some("@syntax.invalidForm"),
    );
    let answer = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.all.Box.visibility",
            "\"@public fn evil returns n: I32 do return 2i32 endfn\"",
        ],
    );
    assert_eq!(answer.document["payload"]["plan"], Value::Null);
}

/// The review's plan of RE-08: two absent sections of `half`.
const TWO_SECTIONS: [&str; 2] = [
    "{kind = @replace subject = @app.math.half.visibility text = \"@public\"}",
    "{kind = @replace subject = @app.math.half.ensures text = \"Ordered.greater(h 0i32)\"}",
];

/// `ATK-fix-edit-two-absent-sections` (RE-08): the review's plan is written
/// in both orders and gives the one result, its sections in canonical
/// order; the same section twice is `@tool.invalidPlan`, the tree equal.
#[test]
fn atk_fix_edit_two_absent_sections_one_plan() {
    let mut results = Vec::new();
    for [first, second] in [
        [TWO_SECTIONS[0], TWO_SECTIONS[1]],
        [TWO_SECTIONS[1], TWO_SECTIONS[0]],
    ] {
        let tree = case_tree(P);
        let operations = format!("[{first} {second}]");
        let written = json(tree.path(), &["edit", "plan", &operations, "--write"]);
        assert_eq!(written.code, 0, "{}", written.document);
        assert_eq!(written.document["payload"]["applied"], true);
        let math = tree.read("src/app/math.vib");
        let half = math.split("fn half").nth(1).expect("half");
        let at =
            |word: &str| half.find(word).unwrap_or_else(|| panic!("{word}: {half}"));
        assert!(at("requires") < at("ensures"), "{half}");
        assert!(at("ensures") < at("visibility"), "{half}");
        assert!(at("visibility") < at("\n  do"), "{half}");
        results.push(math);
    }
    assert_eq!(results[0], results[1], "one result in either order");
    let tree = case_tree(P);
    let twice = format!("[{} {}]", TWO_SECTIONS[0], TWO_SECTIONS[0]);
    refused_both_ways(
        &tree,
        &["edit", "plan", &twice],
        1,
        "@command.diagnostics",
        Some("@tool.invalidPlan"),
    );
}

/// `ATK-fix-edit-rejected-module-name` (RE-09): an insert whose module name
/// the layout rejects, a reserved word or a name that differs only by case
/// from a module of the unit (`@module.caseCollision` on every host), is
/// invalid input, exit 2, the tree equal, never an I/O failure.
#[test]
fn atk_fix_edit_rejected_module_name_is_invalid_input() {
    let tree = case_tree(P);
    for subject in ["@app.do", "@app.MATH"] {
        refused_both_ways(
            &tree,
            &[
                "edit",
                "insert",
                subject,
                "\"fn helper returns r: I32 do return 1i32 endfn\"",
            ],
            2,
            "@command.invalidInput",
            None,
        );
    }
}

/// `ATK-fix-edit-empty-dependency-unit` (RE-11): the review's line creates
/// the first module of a `@path` dependency's unit; an insert into `@std`
/// stays invalid input.
#[test]
fn atk_fix_edit_insert_into_an_empty_dependency_unit() {
    let tree = case_tree(P);
    std::fs::remove_file(tree.join("money/src/money/cents.vib")).expect("removed");
    let math = tree.read("src/app/math.vib");
    let kept = math
        .lines()
        .filter(|line| !line.contains("@money.cents"))
        .collect::<Vec<_>>()
        .join("\n");
    tree.write("src/app/math.vib", &format!("{kept}\n"));
    let check = json(tree.path(), &["check"]);
    assert_eq!(
        check.document["result"], "@command.ok",
        "{}",
        check.document
    );
    let written = json(
        tree.path(),
        &[
            "edit",
            "insert",
            "@money.cents",
            "\"fn cents returns r: I32 do return 100i32 endfn\"",
            "--write",
        ],
    );
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(
        written.document["payload"]["plan"]["documents"][0]["path"],
        "money/src/money/cents.vib"
    );
    assert!(tree.read("money/src/money/cents.vib").contains("fn cents"));
    refused_both_ways(
        &tree,
        &[
            "edit",
            "insert",
            "@std.fresh",
            "\"fn f returns r: I32 do return 1i32 endfn\"",
        ],
        2,
        "@command.invalidInput",
        None,
    );
}

/// `ATK-fix-edit-replace-absent-module` (RE-12): `replace` at a module that
/// does not exist is invalid input, as `remove` of one is, the tree equal.
#[test]
fn atk_fix_edit_replace_creates_nothing() {
    let tree = case_tree(P);
    refused_both_ways(
        &tree,
        &[
            "edit",
            "replace",
            "@app.newmod",
            "\"fn helper returns r: I32 do return 1i32 endfn\"",
        ],
        2,
        "@command.invalidInput",
        None,
    );
    refused_both_ways(
        &tree,
        &["edit", "remove", "@app.other"],
        2,
        "@command.invalidInput",
        None,
    );
}

/// `ATK-fix-edit-fmt-link-refused-as-an-edit` (RE-02): on one tree whose
/// module `src/app/math.vib` is a link to `src/app/mathReal.vib`, inside
/// the source root so the capture admits it, `edit replace … --write` at
/// that module (`ATK-edit-apply-symlink-refused`) and `fmt` of its path,
/// without and with `--write`, are one refusal: exit 3,
/// `@command.operationalFailure`, `@module.ioError`, the tree equal.
#[test]
fn atk_fix_edit_fmt_link_refused_as_an_edit_is() {
    let tree = case_tree(P);
    let math = tree.read("src/app/math.vib");
    std::fs::remove_file(tree.join("src/app/math.vib")).expect("removed");
    tree.write(
        "src/app/mathReal.vib",
        &math.replace("fn double", "fn  double"),
    );
    crate::workspace_support::link_file(
        &tree.join("src/app/mathReal.vib"),
        &tree.join("src/app/math.vib"),
    );
    let before = state(tree.path());
    let lines: [&[&str]; 3] = [
        &[
            "edit",
            "replace",
            "@app.math.quad.do",
            "\"return n\"",
            "--write",
        ],
        &["fmt", "src/app/math.vib"],
        &["fmt", "src/app/math.vib", "--write"],
    ];
    for line in lines {
        let answer = json(tree.path(), line);
        assert_eq!(answer.code, 3, "{line:?}: {}", answer.document);
        assert_eq!(
            answer.document["result"], "@command.operationalFailure",
            "{line:?}"
        );
        assert_eq!(codes(&answer.document), ["@module.ioError"], "{line:?}");
        assert!(state(tree.path()) == before, "{line:?}: the tree is equal");
    }
}

/// `ATK-fix-edit-cross-fmt-link-stale-pin` (cross row of 26a and 26b): on
/// tree G with a stale approval, `fmt` of a file link under the stale pin
/// answers `@project.staleApproval`, the pin first, previewed as written,
/// tree equal; without the pin the link is refused as an edit's
/// destination is.
#[test]
fn atk_fix_edit_cross_fmt_link_stale_pin() {
    let (tree, pin) = stale_gate();
    tree.write("notes/target.vibon", "{a:   1}\n");
    crate::workspace_support::link_file(
        &tree.join("notes/target.vibon"),
        &tree.join("notes/link.vibon"),
    );
    let answered = twins(
        tree.path(),
        &["fmt", "notes/link.vibon", "--expect-approval", &pin],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@project.staleApproval");
    let unpinned = twins(tree.path(), &["fmt", "notes/link.vibon"]);
    assert_eq!(unpinned["code"], 3, "{unpinned}");
    assert_eq!(unpinned["diagnostics"][0]["code"], "@module.ioError");
    assert_eq!(tree.read("notes/target.vibon"), "{a:   1}\n");
}

/// `ATK-fix-edit-cross-two-sections-stale-revision` (cross row): the plan of
/// two absent sections of RE-08 under a wrong expected revision answers
/// `@tool.stalePlan`, previewed as written, tree equal.
#[test]
fn atk_fix_edit_cross_two_sections_stale_revision() {
    let tree = case_tree(P);
    let operations = format!("[{} {}]", TWO_SECTIONS[0], TWO_SECTIONS[1]);
    let answered = twins(
        tree.path(),
        &["edit", "plan", &operations, "--expect-revision", &zero()],
    );
    assert_eq!(answered["code"], 1, "{answered}");
    assert_eq!(answered["diagnostics"][0]["code"], "@tool.stalePlan");
    assert_eq!(answered["payload"]["plan"], Value::Null);
}

/// `ATK-fix-edit-cross-absent-module-stale-pin` (cross row): `replace` at a
/// module that does not exist, with `--write`, under a stale pin answers
/// `@project.staleApproval`, the pin first, where without the pin it is
/// invalid input; tree equal.
#[test]
fn atk_fix_edit_cross_absent_module_stale_pin() {
    let (tree, pin) = stale_gate();
    let text = "\"fn helper returns r: I32 do return 1i32 endfn\"";
    let before = contents(tree.path(), true);
    let pinned = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@gate.newmod",
            text,
            "--write",
            "--expect-approval",
            &pin,
        ],
    );
    assert_eq!(pinned.code, 1, "{}", pinned.document);
    assert_eq!(codes(&pinned.document), ["@project.staleApproval"]);
    let unpinned = json(
        tree.path(),
        &["edit", "replace", "@gate.newmod", text, "--write"],
    );
    assert_eq!(unpinned.code, 2, "{}", unpinned.document);
    assert_eq!(contents(tree.path(), true), before);
    assert!(!tree.join("src/gate/newmod.vib").exists());
}

/// `ATK-fix-edit-fmt-closed-directories-preview` (RE-06 over RE-13): a
/// `fmt` preview of a file under the workspace's `dep/` or `approvals/`
/// answers what its write answers, invalid input, tree equal.
#[test]
fn atk_fix_edit_fmt_closed_directories_preview() {
    let tree = case_tree(GATE);
    for path in ["dep/loose.vibon", "approvals/x.vibon"] {
        tree.write(path, "{a:   1}\n");
        let answered = twins(tree.path(), &["fmt", path]);
        assert_eq!(answered["code"], 2, "{path}: {answered}");
        assert_eq!(answered["result"], "@command.invalidInput");
        assert_eq!(tree.read(path), "{a:   1}\n");
    }
}

// Q64: what is local under the workspace's `dep/` is decided by what the
// project files declare.

/// The tree whose project declares the `@path` dependency `money` at
/// `dep/money`.
const UNDER_DEP: &str = "V2-TOOL-edit-path-dependency-under-dep";

/// The module of that dependency.
const DEP_MODULE: &str = "dep/money/src/money/cents.vib";

/// `state` of `tree` with the file `path` holding `text`.
fn state_with(tree: &TempDir, path: &str, text: &str) -> Vec<(String, Vec<u8>)> {
    let mut expected = state(tree.path());
    let entry = expected
        .iter_mut()
        .find(|(found, _)| found == path)
        .expect("the file is in the tree");
    entry.1 = text.as_bytes().to_vec();
    expected
}

/// `ATK-edit-apply-path-dependency-under-dep`: the replace of a body of the
/// `@path` dependency under the workspace's `dep/` is written, its one
/// document that module; the tree after it is the tree before with that
/// body replaced, byte for byte, and a file under `dep/` that no package
/// holds is unchanged.
#[test]
fn atk_edit_apply_path_dependency_under_dep() {
    let tree = case_tree(UNDER_DEP);
    tree.write("dep/loose.vibon", "{a:   1}\n");
    let module = tree.read(DEP_MODULE);
    let replaced = module.replacen("return 100i32", "return 200i32", 1);
    assert_ne!(replaced, module);
    let expected = state_with(&tree, DEP_MODULE, &replaced);
    let written = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@money.cents.cents.do",
            "\"return 200i32\"",
            "--write",
        ],
    );
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["applied"], true);
    let documents = &written.document["payload"]["plan"]["documents"];
    assert_eq!(documents.as_array().map(Vec::len), Some(1), "{documents}");
    assert_eq!(documents[0]["path"], DEP_MODULE);
    assert_eq!(documents[0]["written"], true);
    assert!(
        state(tree.path()) == expected,
        "the tree is the plan's result"
    );
}

/// `ATK-fmt-write-path-dependency-under-dep`: `fmt --write` of the module
/// of the `@path` dependency under the workspace's `dep/` writes it in its
/// canonical form, as a local module's; the tree after it is the tree
/// before with that module canonical, byte for byte, and a file under
/// `dep/` that no package holds is unchanged. It is a captured module, so
/// its candidate text is checked: an unknown name prevents the write.
#[test]
fn atk_fmt_write_path_dependency_under_dep() {
    let tree = case_tree(UNDER_DEP);
    let canonical = tree.read(DEP_MODULE);
    let loosen = |text: &str| {
        text.replacen(
            "fn cents\n  returns r: I32\n",
            "fn cents returns r: I32\n",
            1,
        )
    };
    let loose = loosen(&canonical);
    assert_ne!(loose, canonical);
    tree.write(DEP_MODULE, &loose);
    tree.write("dep/loose.vibon", "{a:   1}\n");
    let expected = state_with(&tree, DEP_MODULE, &canonical);
    let written = json(tree.path(), &["fmt", DEP_MODULE, "--write"]);
    assert_eq!(written.code, 0, "{}", written.document);
    assert_eq!(written.document["payload"]["written"], true);
    assert!(
        state(tree.path()) == expected,
        "the tree is the formatted one"
    );
    tree.write(
        DEP_MODULE,
        &loosen(&canonical.replacen("return 100i32", "return nowhere", 1)),
    );
    let before = state(tree.path());
    let refused = json(tree.path(), &["fmt", DEP_MODULE, "--write"]);
    assert_eq!(refused.code, 1, "{}", refused.document);
    assert_eq!(refused.document["payload"]["written"], false);
    assert!(
        codes(&refused.document)
            .iter()
            .any(|code| code == "@name.unknownSymbol"),
        "{}",
        refused.document
    );
    assert!(state(tree.path()) == before, "nothing is written");
}

/// `ATK-fmt-write-path-dependency-under-dep-syntax-only`: a file of the
/// package declared by `@path` under the workspace's `dep/` that is no
/// module is a syntax-only destination, as it is in a package anywhere
/// else, the package's own `approvals/` an ordinary directory: the preview
/// plans it and the write writes it, the tree otherwise equal byte for
/// byte.
#[test]
fn atk_fmt_write_path_dependency_under_dep_syntax_only() {
    let tree = case_tree(UNDER_DEP);
    for path in ["dep/money/notes.vibon", "dep/money/approvals/x.vibon"] {
        tree.write(path, "{a:   1}\n");
        let preview = json(tree.path(), &["fmt", path]);
        assert_eq!(preview.code, 0, "{path}: {}", preview.document);
        assert_eq!(preview.document["payload"]["changed"], true, "{path}");
        assert_eq!(tree.read(path), "{a:   1}\n", "{path}");
        let expected = state_with(&tree, path, "{a: 1}\n");
        let written = json(tree.path(), &["fmt", path, "--write"]);
        assert_eq!(written.code, 0, "{path}: {}", written.document);
        assert_eq!(written.document["payload"]["written"], true, "{path}");
        assert!(state(tree.path()) == expected, "{path}: the tree");
    }
}

/// `ATK-fmt-write-under-dep-closed`: under the workspace's `dep/`, a file no
/// package declared by `@path` holds is closed: one directly under `dep/`,
/// one under a directory no project file marks, and one of a package no
/// project declares; `fmt` of each, preview and write, is invalid input, and
/// so is an edit's subject in that package's project file, the tree equal.
#[test]
fn atk_fmt_write_under_dep_closed() {
    let tree = case_tree(UNDER_DEP);
    tree.write(
        "dep/loose/project.vibon",
        "{format = @project.v2 package = {name = \"loose\" version = \"0.1.0\"} targets = [{name = @loose kind = @lib root = \"src/loose\"}] dependencies = [=]}\n",
    );
    let closed = [
        "dep/notes.vibon",
        "dep/y/notes.vibon",
        "dep/loose/notes.vibon",
    ];
    for path in closed {
        tree.write(path, "{a:   1}\n");
    }
    for path in closed {
        let answered = twins(tree.path(), &["fmt", path]);
        assert_eq!(answered["code"], 2, "{path}: {answered}");
        assert_eq!(answered["result"], "@command.invalidInput", "{path}");
        assert_eq!(tree.read(path), "{a:   1}\n", "{path}");
    }
    refused_both_ways(
        &tree,
        &[
            "edit",
            "replace",
            "@\"dep/loose/project.vibon\".package",
            "{name = \"x\" version = \"0.1.0\"}",
        ],
        2,
        "@command.invalidInput",
        None,
    );
}

/// `ATK-fix-edit-not-the-result` (RE-03): another program rewrites the
/// unedited module `src/app/model.vib` after the replay of tree P's write;
/// the tree read again is not the plan's result, and the envelope says so:
/// exit 3, `@command.operationalFailure`, status `unknown`,
/// `@tool.stalePlan`, the document `written: true`, `applied: true`,
/// `complete: false`, and `resultingRevision` the revision `check` then
/// names.
#[test]
fn atk_fix_edit_not_the_result() {
    let tree = case_tree(P);
    let model = tree.join("src/app/model.vib");
    let once = std::sync::atomic::AtomicBool::new(false);
    let _hook = hook::install(tree.path(), move |point| {
        if matches!(point, Point::Stage(_))
            && !once.swap(true, std::sync::atomic::Ordering::SeqCst)
        {
            let mut bytes = std::fs::read(&model)?;
            bytes.extend_from_slice(b"// changed by another program\n");
            std::fs::write(&model, bytes)?;
        }
        Ok(())
    });
    let written = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@app.math.double.do",
            "\"return n\"",
            "--write",
        ],
    );
    let document = &written.document;
    assert_eq!(written.code, 3, "{document}");
    assert_eq!(document["result"], "@command.operationalFailure");
    assert_eq!(document["status"], "unknown");
    assert_eq!(codes(document), ["@tool.stalePlan"]);
    let payload = &document["payload"];
    assert_eq!(payload["applied"], true);
    assert_eq!(payload["plan"]["complete"], false);
    assert_eq!(payload["plan"]["documents"][0]["written"], true);
    let check = json(tree.path(), &["check"]);
    assert_eq!(
        payload["resultingRevision"],
        check.document["workspaceRevision"]
    );
    assert!(payload["resultingRevision"].is_string());
}

// Step 26 (a), RE-15: an envelope describes one snapshot
// (`docs/roadmap/v0.0.2/m3/evidence/fix-edits.md`).

/// The body of `@gate.main.meanText` an edit of the review's table writes:
/// it voids nothing.
const MEAN_TEXT: &str = "\"return \\\"none\\n\\\"\"";

/// `ATK-fix-edit-envelope-one-snapshot` (RE-15): the review's table on tree
/// G. Each line's envelope names the revision `check` names just before it.
/// A line that ran the check states the approvals `check` states on that
/// revision, `@current`: a `query` with a member that reads the check
/// (`--include signature`), an edit preview, and an edit write. A line that
/// ran none states them from the bytes, `@unchecked`: a structural `query`
/// and a syntax-only `fmt`. A write that voids states the approval of the
/// tree it read, `@current`, beside the void its plan lists, and `check` on
/// its result states it `@stale` with the same cause.
#[test]
fn atk_fix_edit_envelope_one_snapshot() {
    let tree = case_tree(GATE);
    let lines: [(&[&str], bool); 5] = [
        (&["query", "@gate.main.meanText"], false),
        (
            &["query", "@gate.main.meanText", "--include", "signature"],
            true,
        ),
        (
            &["edit", "replace", "@gate.main.meanText.do", MEAN_TEXT],
            true,
        ),
        (&["fmt", "src/gate/main.vib"], false),
        (
            &[
                "edit",
                "replace",
                "@gate.main.meanText.do",
                MEAN_TEXT,
                "--write",
            ],
            true,
        ),
    ];
    for (arguments, checks) in lines {
        let check = json(tree.path(), &["check"]);
        assert_eq!(check.document["approvals"][0]["state"], "@current");
        let answered = json(tree.path(), arguments);
        let document = &answered.document;
        assert_eq!(
            document["workspaceRevision"], check.document["workspaceRevision"],
            "{arguments:?}"
        );
        if checks {
            assert_eq!(
                document["approvals"], check.document["approvals"],
                "{arguments:?}: {document}"
            );
        } else {
            assert_eq!(document["approvals"][0]["state"], "@unchecked");
            assert_eq!(document["approvals"][0]["causes"], serde_json::json!([]));
        }
        if arguments[0] == "edit" {
            assert_eq!(document["payload"]["plan"]["voids"], serde_json::json!([]));
        }
    }
    let after = json(tree.path(), &["check"]);
    assert_eq!(after.document["approvals"][0]["state"], "@current");

    let tree = case_tree(GATE);
    let check = json(tree.path(), &["check"]);
    let voiding = json(
        tree.path(),
        &[
            "edit",
            "replace",
            "@tests.helpers.label.do",
            "\"return \\\"labels\\\"\"",
            "--write",
        ],
    );
    let document = &voiding.document;
    assert_eq!(voiding.code, 0, "{document}");
    assert_eq!(
        document["workspaceRevision"],
        check.document["workspaceRevision"]
    );
    assert_eq!(
        document["approvals"], check.document["approvals"],
        "{document}"
    );
    assert_eq!(document["approvals"][0]["state"], "@current");
    let cause = serde_json::json!([{"kind": "@file", "subject": "tests/helpers.vib"}]);
    assert_eq!(document["payload"]["plan"]["voids"][0]["causes"], cause);
    let after = json(tree.path(), &["check"]);
    assert_eq!(
        document["payload"]["resultingRevision"],
        after.document["workspaceRevision"]
    );
    assert_eq!(after.document["approvals"][0]["state"], "@stale");
    assert_eq!(after.document["approvals"][0]["causes"], cause);
}

/// `ATK-fix-edit-approve-envelope-one-snapshot` (RE-15): `approve @gate
/// --write` on tree G whose approval an unpinned write made stale: the
/// envelope names the revision it read and states the approval as `check`
/// states it there, `@stale` with its `@file` cause; the payload's
/// `previous` is the approval found, `@stale`, and its `approval` the one
/// written, `@current`, as `check` then states it.
#[test]
fn atk_fix_edit_approve_envelope_one_snapshot() {
    let (tree, found) = stale_gate();
    let check = json(tree.path(), &["check"]);
    let approved = json(tree.path(), &["approve", "@gate", "--write"]);
    let document = &approved.document;
    assert_eq!(approved.code, 0, "{document}");
    assert_eq!(
        document["workspaceRevision"],
        check.document["workspaceRevision"]
    );
    assert_eq!(
        document["approvals"], check.document["approvals"],
        "{document}"
    );
    assert_eq!(document["approvals"][0]["state"], "@stale");
    assert_eq!(
        document["payload"]["previous"],
        serde_json::json!({"state": "@stale", "identity": found})
    );
    assert_eq!(document["payload"]["approval"]["state"], "@current");
    let after = json(tree.path(), &["check"]);
    assert_eq!(after.document["approvals"][0]["state"], "@current");
    assert_eq!(
        after.document["approvals"][0]["identity"],
        document["payload"]["approval"]["identity"]
    );
}

/// `ATK-fix-edit-envelope-unchecked-before-the-check` (RE-15): an edit
/// refused before any check runs states the approvals from the bytes,
/// `@unchecked`: a syntax rejection of its text, which the planner refuses
/// before it stages and checks, and a wrong expected revision, refused
/// before the plan; each previewed and written, the tree equal.
#[test]
fn atk_fix_edit_envelope_unchecked_before_the_check() {
    let tree = case_tree(GATE);
    let zero = zero();
    let lines: [Vec<&str>; 2] = [
        vec!["edit", "replace", "@gate.main.meanText.do", "\"return (\""],
        vec![
            "edit",
            "replace",
            "@gate.main.meanText.do",
            MEAN_TEXT,
            "--expect-revision",
            &zero,
        ],
    ];
    for line in lines {
        for write in [false, true] {
            let mut arguments = line.clone();
            if write {
                arguments.push("--write");
            }
            let before = contents(tree.path(), true);
            let answered = json(tree.path(), &arguments);
            let document = &answered.document;
            assert_eq!(answered.code, 1, "{arguments:?}: {document}");
            assert_eq!(
                document["approvals"][0]["state"], "@unchecked",
                "{arguments:?}"
            );
            assert_eq!(document["approvals"][0]["causes"], serde_json::json!([]));
            assert_eq!(contents(tree.path(), true), before, "{arguments:?}");
        }
    }
    let check = json(tree.path(), &["check"]);
    assert_eq!(check.document["approvals"][0]["state"], "@current");
}
