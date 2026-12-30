//! Step 18: the presentation of a target's authority and the candidate
//! approval document. The program is `examples/gate`, copied so that a row
//! can change it; every expectation is written from
//! `docs/spec/03-effects.md`, "Target admission" and "Filesystem policies",
//! `docs/spec/04-programs-and-packages.md`, "Startup order", and
//! `docs/spec/05-tooling.md`, "Snapshot, claim and witness identity".

use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use vibra_workspace::approval::{ApprovalStatus, CauseKind};
use vibra_workspace::present::{
    DESIGN_LIMITS, Presentation, Refusal, approval_document, present,
};
use vibra_workspace::{Expectations, SourceSnapshot, check_snapshot};

use crate::support::{TempDir, capture};

/// The gate program.
fn gate() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gate")
}

/// Copies every file under `from` to `to`.
fn copy_tree(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).expect("a readable tree") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            fs::create_dir_all(&target).expect("a directory");
            copy_tree(&path, &target);
        } else {
            fs::copy(&path, &target).expect("a copy");
        }
    }
}

/// A fresh copy of the gate program without its approval: each row starts
/// from a target nobody approved.
fn gate_copy(label: &str) -> TempDir {
    let directory = TempDir::new(label);
    copy_tree(&gate(), directory.path());
    fs::remove_dir_all(directory.join("approvals")).expect("the approval");
    directory
}

/// `sha256:` and the SHA-256 of `bytes`.
fn sha(bytes: &[u8]) -> String {
    let mut text = String::from("sha256:");
    for byte in Sha256::digest(bytes) {
        text.push_str(&format!("{byte:02x}"));
    }
    text
}

/// The snapshot of `tree`, which must capture.
fn snapshot(tree: &Path) -> SourceSnapshot {
    capture(tree).unwrap_or_else(|faults| panic!("{tree:?} captures: {faults:?}"))
}

/// The presentation of `@gate` in `tree`, after the check `approve` runs:
/// the target alone.
fn presented(tree: &Path) -> Result<Presentation, Refusal> {
    let snapshot = snapshot(tree);
    let check = check_snapshot(&snapshot, Some("@gate"), &Expectations::default());
    present(&snapshot, &check, "@gate")
}

/// The presentation of `@gate` in `tree`, which must present.
fn presentation(tree: &Path) -> Presentation {
    presented(tree).unwrap_or_else(|refusal| panic!("{tree:?} presents: {refusal}"))
}

/// 03 "Target admission": for each grant, the resource, the operation, the
/// policy, and the limits; 04 "Startup order": the leaves in the order
/// startup takes them. With no `limits` written every bound is unset.
#[test]
fn atk_approve_presents_every_rule() {
    let presentation = presentation(&gate());
    assert_eq!(presentation.target, "@gate");
    // Ready first: `@args`, `@logs`, `@out`, `@vars`; the smallest atom is
    // taken, and readiness is recomputed after each.
    let order = presentation
        .bindings
        .iter()
        .map(|binding| binding.leaf.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        order,
        [
            "@args",
            "@logs",
            "@notes.list",
            "@notes.reader",
            "@out",
            "@vars",
            "@metrics"
        ]
    );
    let reader = &presentation.bindings[3];
    assert_eq!(reader.operation_interface.path(), "std.fs.DirReadText");
    assert_eq!(reader.provider, "@host.fs.directory");
    assert_eq!(
        reader.resource,
        "{kind = @argumentPath index = 0u64 source = @args}"
    );
    let document = "{format = @scopePolicy.v1 family = @filesystem expression = \
                    {kind = @fileRule root = @notes.reader prefix = [] depth = @children \
                    actions = [@read] names = {kind = @suffix value = \".txt\"}}}";
    assert_eq!(reader.terms.as_deref(), Some(document));
    assert_eq!(reader.policy, sha(document.as_bytes()));
    assert_eq!(reader.rules.len(), 1, "one rule: {:?}", reader.rules);
    assert!(reader.rules[0].contains("read"), "{:?}", reader.rules);
    assert!(reader.rules[0].contains("\".txt\""), "{:?}", reader.rules);
    assert_eq!(reader.after, ["@args"]);
    for binding in &presentation.bindings {
        assert!(binding.limits.is_unbounded(), "{}", binding.leaf);
    }
    let logs = &presentation.bindings[1];
    assert_eq!(logs.resource, "{kind = @fixedPath path = \"logs\"}");
    assert_eq!(logs.source, None);
    assert!(logs.after.is_empty());
    let out = &presentation.bindings[4];
    assert_eq!(out.provider, "@host.io.stdout");
    assert_eq!(out.policy, "", "no policy is the empty hash");
    assert_eq!(out.terms, None);
    assert!(out.rules.is_empty());
    assert_eq!(presentation.bindings[6].after, ["@vars"]);
    assert_eq!(presentation.entry.kind, "@proc");
    assert!(presentation.entry.canonical.starts_with("sha256:"));
    assert!(presentation.claim.starts_with("sha256:"));
}

/// The bullets of chapter 03 under "Two limits of this design", each its
/// text without emphasis on one line.
fn chapter_limits() -> Vec<String> {
    let chapter = include_str!("../../../../docs/spec/03-effects.md");
    let section = chapter
        .split("Two limits of this design")
        .nth(1)
        .expect("the chapter states the two limits");
    let mut bullets: Vec<String> = Vec::new();
    for line in section.lines().skip_while(|line| !line.starts_with("- ")) {
        if let Some(first) = line.strip_prefix("- ") {
            bullets.push(first.to_owned());
        } else if let Some(more) = line.strip_prefix("  ") {
            let last = bullets.last_mut().expect("a bullet before");
            last.push(' ');
            last.push_str(more);
        } else {
            break;
        }
    }
    bullets
        .into_iter()
        .map(|bullet| bullet.replace("**", ""))
        .collect()
}

/// 03: "Two limits of this design are part of the contract and MUST appear
/// in what a user is shown when approving a target."
#[test]
fn atk_approve_design_limits_shown() {
    let presentation = presentation(&gate());
    let atoms = presentation
        .design_limits
        .iter()
        .map(|limit| limit.atom)
        .collect::<Vec<_>>();
    assert_eq!(
        atoms,
        ["@authorityFollowsOpenedDirectory", "@hardLinkReplaceDenied"]
    );
    let sentences = presentation
        .design_limits
        .iter()
        .map(|limit| limit.sentence.to_owned())
        .collect::<Vec<_>>();
    assert_eq!(sentences, chapter_limits());
    assert_eq!(presentation.design_limits, DESIGN_LIMITS);
}

/// 03: "A recipe that reads configuration to choose a resource shows that
/// read": the `@notes.reader` directory is read from an argument through
/// `@args`, and the `@metrics` one from a variable through `@vars`.
#[test]
fn atk_approve_startup_read_shown() {
    let presentation = presentation(&gate());
    let source = |leaf: &str| {
        presentation
            .bindings
            .iter()
            .find(|binding| binding.leaf == leaf)
            .and_then(|binding| binding.source.clone())
    };
    assert_eq!(source("@notes.reader").as_deref(), Some("@args"));
    assert_eq!(source("@notes.list").as_deref(), Some("@args"));
    assert_eq!(source("@metrics").as_deref(), Some("@vars"));
    assert_eq!(source("@args"), None);
    assert_eq!(source("@out"), None);
}

/// What reaches a host: a context, a driver, startup, or a world.
pub(crate) const HOST_REACH: [&str; 7] = [
    "vibra_host::broker",
    "vibra_host::driver",
    "vibra_host::startup",
    "vibra_host::world",
    "vibra_host::system",
    "Context::new",
    "Context::for_world",
];

/// The code of the engine module `name`: `src/<name>.rs` and every file
/// below `src/<name>/`, with comment lines left out.
pub(crate) fn module_code(name: &str) -> String {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    let file = source.join(format!("{name}.rs"));
    if file.is_file() {
        files.push(file);
    }
    let mut directories = vec![source.join(name)];
    while let Some(directory) = directories.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                directories.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    assert!(!files.is_empty(), "the module {name} has code");
    files
        .iter()
        .flat_map(|path| {
            fs::read_to_string(path)
                .expect("readable source")
                .lines()
                .filter(|line| !line.trim_start().starts_with("//"))
                .map(|line| format!("{line}\n"))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The engine modules `code` names, as `crate::<name>`.
pub(crate) fn named_modules(code: &str) -> Vec<String> {
    code.match_indices("crate::")
        .filter_map(|(at, prefix)| {
            let rest = code.get(at + prefix.len()..)?;
            let end = rest
                .find(|character: char| {
                    !(character.is_alphanumeric() || character == '_')
                })
                .unwrap_or(rest.len());
            let name = rest.get(..end)?;
            (!name.is_empty()).then(|| name.to_owned())
        })
        .collect()
}

/// Architecture I14: presenting a target and building its candidate make
/// no context and ask no driver for anything. `present` and every engine
/// module it reaches, through `crate::` paths followed to their end, name
/// no context, driver, startup, or world of the host: `run` and the test
/// runner, which do, are out of its reach.
#[test]
fn atk_approve_no_acquisition() {
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = vec!["present".to_owned()];
    let mut found = Vec::new();
    while let Some(name) = pending.pop() {
        if !seen.insert(name.clone()) {
            continue;
        }
        let code = module_code(&name);
        for reach in HOST_REACH {
            if code.contains(reach) {
                found.push(format!("{name} names {reach}"));
            }
        }
        pending.extend(named_modules(&code));
    }
    assert!(
        seen.contains("approval") && seen.contains("semantic"),
        "{seen:?}"
    );
    assert!(
        !seen.contains("run") && !seen.contains("test_runner"),
        "{seen:?}"
    );
    assert!(found.is_empty(), "{found:?}");
}

/// Q7: the candidate's identity is the SHA-256 of its canonical bytes, one
/// line with its fields in schema order.
#[test]
fn atk_approve_candidate_identity() {
    let snapshot = snapshot(&gate());
    let check = check_snapshot(&snapshot, Some("@gate"), &Expectations::default());
    let presentation = present(&snapshot, &check, "@gate").expect("a presentation");
    let candidate = approval_document(&presentation, &snapshot).expect("a candidate");
    let bytes = candidate.canonical_bytes();
    assert!(!bytes.contains('\n'), "one line: {bytes}");
    assert!(bytes.starts_with("{format = @approval.v2 target = @gate entry = "));
    assert_eq!(candidate.identity(), sha(bytes.as_bytes()));
    assert_eq!(candidate.source_id(), "approvals/gate.vibon");
    assert_eq!(candidate.entry(), presentation.entry.canonical);
    assert_eq!(candidate.claim(), presentation.claim);
    let leaves = candidate
        .bindings()
        .map(|binding| binding.leaf.as_str())
        .collect::<Vec<_>>();
    assert_eq!(
        leaves,
        [
            "@args",
            "@logs",
            "@metrics",
            "@notes.list",
            "@notes.reader",
            "@out",
            "@vars"
        ],
        "sorted by leaf"
    );
    let selection = candidate.selection().collect::<Vec<_>>();
    assert!(!selection.is_empty());
    assert!(selection.is_sorted(), "{selection:?}");
    assert!(
        selection
            .iter()
            .all(|selector| selector.starts_with("@tests.main.\""))
    );
}

/// 05 "Snapshot, claim and witness identity": the pinned set is every
/// `project`, `dependency`, and `lock` record the snapshot read and every
/// `source` record of `@tests` and of a dependency unit; never a module of
/// the project's own targets, an approval, or the toolchain; the lock only
/// when read, which a project of `@path` dependencies does not.
#[test]
fn atk_approve_candidate_pins_every_file() {
    let tree = gate_copy("present-pins");
    let snapshot = snapshot(tree.path());
    let check = check_snapshot(&snapshot, Some("@gate"), &Expectations::default());
    let presentation = present(&snapshot, &check, "@gate").expect("a presentation");
    let candidate = approval_document(&presentation, &snapshot).expect("a candidate");
    let expected = [
        "gate-pure/project.vibon",
        "gate-pure/src/gatePure/errors.vib",
        "gate-pure/src/gatePure/lines.vib",
        "gate-pure/src/gatePure/metric.vib",
        "gate-pure/src/gatePure/paths.vib",
        "project.vibon",
        "tests/main.vib",
    ]
    .map(|source| {
        let bytes = fs::read(tree.join(source)).expect("a pinned file");
        (source.to_owned(), sha(&bytes))
    });
    let files = candidate
        .files()
        .iter()
        .map(|file| (file.source_id.clone(), file.digest.clone()))
        .collect::<Vec<_>>();
    assert_eq!(files, expected);
}

/// Q7, Q8: the units whose modules no approval pins are listed, so the one
/// limit is in every presentation: the project's own targets, a library of
/// its own package included.
#[test]
fn atk_approve_code_under_repair_shown() {
    assert_eq!(presentation(&gate()).code_under_repair, ["@gate"]);
    let tree = gate_copy("present-repair");
    let project = tree.read("project.vibon").replacen(
        "  ]\n  dependencies:",
        "    {name = @gateLib kind = @lib root = \"src/gateLib\"}\n  ]\n  dependencies =",
        1,
    );
    tree.write("project.vibon", &project);
    tree.write(
        "src/gateLib/count.vib",
        "fn one returns r: I32 do return 1i32 endfn\n",
    );
    assert_eq!(
        presentation(tree.path()).code_under_repair,
        ["@gate", "@gateLib"]
    );
}

/// Q8: the state of the existing approval, `@none`, `@current`, or
/// `@stale` with what changed, with its identity; the candidate of a
/// current approval is that approval, byte for byte.
#[test]
fn atk_approve_state_and_identity() {
    let tree = gate_copy("present-state");
    let none = presentation(tree.path());
    assert_eq!(none.approval, None);
    let candidate =
        approval_document(&none, &snapshot(tree.path())).expect("a candidate");
    tree.write("approvals/gate.vibon", &candidate.canonical_bytes());
    let current = presentation(tree.path());
    let state = current.approval.clone().expect("an approval");
    assert_eq!(state.state, ApprovalStatus::Current);
    assert_eq!(state.identity, candidate.identity());
    assert!(state.causes.is_empty());
    let again =
        approval_document(&current, &snapshot(tree.path())).expect("a candidate");
    assert_eq!(again.identity(), candidate.identity());
    let tests = tree.read("tests/main.vib");
    tree.write("tests/main.vib", &format!("{tests}\n"));
    let stale = presentation(tree.path());
    let state = stale.approval.expect("an approval");
    assert_eq!(state.state, ApprovalStatus::Stale);
    assert_eq!(state.identity, candidate.identity());
    let causes = state
        .causes
        .iter()
        .map(|cause| (cause.kind, cause.subject.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(causes, [(CauseKind::File, "tests/main.vib")]);
}

/// 05 "Claim and witness": an error in another declaration of the entry's
/// module removes no field of the entry's claim, so the target presents as
/// it does without the error; an error in the entry's own signature leaves
/// no claim and no presentation. A library has none either.
#[test]
fn atk_approve_refused_on_error() {
    let clean = gate_copy("present-error-clean");
    let tree = gate_copy("present-error");
    let main = tree.read("src/gate/main.vib");
    let beside = format!("{main}\nfn wrong returns r: I32 do return \"text\" endfn\n");
    tree.write("src/gate/main.vib", &beside);
    assert_eq!(presented(tree.path()), presented(clean.path()));
    assert!(presented(tree.path()).is_ok());
    let broken = main.replacen("    out: StdoutText\n", "    out: Missing\n", 1);
    assert_ne!(broken, main);
    tree.write("src/gate/main.vib", &broken);
    assert_eq!(presented(tree.path()), Err(Refusal::NotChecked));
    let snapshot = snapshot(&gate());
    let check = check_snapshot(&snapshot, Some("@gate"), &Expectations::default());
    assert_eq!(
        present(&snapshot, &check, "@gatePure"),
        Err(Refusal::NotABinaryTarget)
    );
}
