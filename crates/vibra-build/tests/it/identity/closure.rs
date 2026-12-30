//! Verify the declaration list in the file, including dependencies the
//! program selects without naming the implementation block.

use std::fs;
use std::path::Path;

use vibra_build::{Profile, manifest};
use vibra_host::launch_data;
use vibra_syntax::{FieldSchema, RecordSchema, Schema, Slot, TypedNode, decode};
use vibra_workspace::present::{approval_document, present};
use vibra_workspace::{Discovery, Expectations, WorkspaceCapture, check_snapshot};

use super::{MAIN, PROJECT, Sample, build};
use crate::executable::ends;
use crate::image::descriptor;
use crate::linked::run;

const APPROVAL: &str = "approvals/app.vibon";

// Enumerate the fixtures' files independently of workspace capture. The
// revision includes the unimported module, the contributing sources do not.
pub(super) fn inputs(tree: &Path, record: &manifest::Manifest) {
    let mut files = vec![("project", "project.vibon"), ("source", "src/app/main.vib")];
    if tree.join(APPROVAL).exists() {
        files.push(("approval", APPROVAL));
    }
    if tree.join("deps/pair").exists() {
        files.extend([
            ("dependency", "deps/pair/project.vibon"),
            ("source", "deps/pair/src/imported.vib"),
            ("source", "deps/pair/src/reached.vib"),
            ("source", "deps/pair/src/unimported.vib"),
        ]);
    }
    files.sort_unstable();
    let mut revision = b"vibraWorkspaceRevisionV2\0".to_vec();
    revision.extend_from_slice(&((files.len() + 1) as u64).to_be_bytes());
    let mut append = |kind: &str, path: &str, bytes: &[u8]| {
        for field in [kind.as_bytes(), path.as_bytes(), bytes] {
            revision.extend_from_slice(&(field.len() as u64).to_be_bytes());
            revision.extend_from_slice(field);
        }
    };
    let mut sources = Vec::new();
    for (kind, path) in files {
        let bytes = fs::read(tree.join(path)).unwrap();
        append(kind, path, &bytes);
        if kind == "source" && path != "deps/pair/src/unimported.vib" {
            let digest = super::digest(&bytes);
            sources.push(format!(r#"{{sourceId = "{path}" digest = "{digest}"}}"#));
        }
    }
    append(
        "toolchain",
        "@toolchain",
        record.slice("toolchain").unwrap().as_bytes(),
    );
    let expected = super::digest(&revision);
    assert_eq!(record.text("revision"), Some(expected.as_str()));
    let list = format!("[{}]", sources.join(" "));
    assert_eq!(record.slice("sources"), Some(list.as_str()));
    println!("revision {expected} sources {list}");
}

pub(super) fn approval(profile: &Profile, root: &Path) {
    let bare = build(profile, root, "bare", PROJECT, MAIN);
    let capture = WorkspaceCapture::capture(&root.join("bare"), Discovery::Exact);
    let snapshot = capture.snapshot().unwrap();
    let checked = check_snapshot(snapshot, None, &Expectations::default());
    let shown = present(snapshot, &checked, "@app").unwrap();
    let document = approval_document(&shown, snapshot).unwrap();
    let tree = root.join("approved");
    fs::create_dir_all(tree.join("approvals")).unwrap();
    let path = tree.join(APPROVAL);
    fs::write(&path, document.canonical_bytes()).unwrap();
    let identity = super::digest(&fs::read(&path).unwrap());
    let approved = build(profile, root, "approved", PROJECT, MAIN);
    let before = manifest::read(&bare.file).unwrap();
    let after = manifest::read(&approved.file).unwrap();
    assert_eq!(before.slice("evidence.approval"), None);
    assert_eq!(
        after.text("evidence.approval.identity"),
        Some(identity.as_str())
    );
    assert_eq!(after.text("evidence.approval.state"), Some("@current"));
    for field in [
        "revision",
        "semanticIdentity",
        "platform.descriptor.launchRecord",
    ] {
        assert_ne!(before.slice(field), after.slice(field), "{field}");
    }
    for field in [
        "toolchain",
        "target",
        "sources",
        "dependencies",
        "effects",
        "grants",
        "registry",
        "evidence.declarations",
        "evidence.bindings",
    ] {
        assert!(before.slice(field).is_some(), "{field}");
        assert_eq!(before.slice(field), after.slice(field), "{field}");
    }
    // The launch record embeds the revision. No other admission input changes.
    let launch = |sample: &Sample| {
        launch_data::decode(&descriptor(&sample.object).launch_record)
            .unwrap()
            .0
    };
    let mut expected = launch(&bare);
    expected.revision = after.text("revision").unwrap().to_owned();
    assert_eq!(launch(&approved), expected);
    for pair in [&bare.pair, &approved.pair] {
        let observed = run(&pair.executable, &[] as &[&str], &[]);
        ends(&observed, 0, None);
        assert!(observed.stdout.is_empty());
    }
    println!("approval {identity} added alone, both exits 0");
}

#[derive(Debug, PartialEq)]
struct Row {
    path: String,
    seed: String,
    claim: Option<String>,
    witness: Option<String>,
}

fn declarations(sample: &Sample) -> Vec<Row> {
    let file = manifest::read(&sample.file).unwrap();
    let list = file.slice("evidence.declarations").unwrap();
    let row = Slot::Record(RecordSchema::new(vec![
        FieldSchema::required("path", Slot::Atom(None)),
        FieldSchema::required("seed", Slot::Str(None)),
        FieldSchema::optional("claim", Slot::Str(None)),
        FieldSchema::optional("witness", Slot::Str(None)),
    ]));
    let schema = Schema::new(
        "@audit.v1",
        vec![FieldSchema::required("rows", Slot::list(row))],
    );
    let text = format!("{{format = @audit.v1 rows = {list}}}");
    let (read, faults) = decode(&schema, None, text.as_bytes()).into_parts();
    let read = read.unwrap_or_else(|| panic!("{faults:?}"));
    read.root()
        .get("rows")
        .unwrap()
        .as_list()
        .unwrap()
        .iter()
        .map(|item| {
            let value = |name| {
                item.get(name)
                    .and_then(TypedNode::as_str)
                    .map(str::to_owned)
            };
            Row {
                path: item.get("path").unwrap().as_atom().unwrap().to_owned(),
                seed: value("seed").unwrap(),
                claim: value("claim"),
                witness: value("witness"),
            }
        })
        .collect()
}

fn one<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    let mut matches = rows.iter().filter(|row| row.path == name);
    let found = matches
        .next()
        .unwrap_or_else(|| panic!("no evidence for {name}"));
    assert!(matches.next().is_none(), "duplicate evidence for {name}");
    found
}

pub(super) fn policy(before: &Sample, after: &Sample) {
    let left = declarations(before);
    let right = declarations(after);
    let entry = "@app.main.main";
    let original = one(&left, entry);
    let edited = one(&right, entry);
    assert!(original.claim.is_some() && edited.claim.is_some());
    assert!(original.witness.is_some());
    assert_eq!(left.len(), right.len());
    for (old, new) in left.iter().zip(&right) {
        assert_eq!(old.path, new.path);
        assert_eq!(old.seed, new.seed, "{}", old.path);
        assert_eq!(old.witness, new.witness, "{}", old.path);
        assert_eq!(old.claim != new.claim, old.path == entry, "{}", old.path);
    }
}

fn changed(left: &Sample, right: &Sample) {
    let base = manifest::read(&left.file).unwrap();
    let next = manifest::read(&right.file).unwrap();
    for field in ["revision", "sources", "semanticIdentity"] {
        assert_ne!(base.slice(field), next.slice(field), "{field}");
    }
}

// The recursive group is built and inspected only. Nothing executes it.
const GROUP: &str = r#"
interface Display
  fn render takes {value: Self} returns text: Str endfn
  impl I32
    fn render takes {value: Self} returns text: Str do return "i32" endfn
  endimpl
endinterface

fn show(T) takes {x: T} given {T: Display} returns text: Str
  do return Display.render(x)
endfn

fn caller returns text: Str do return show(1i32) endfn
fn ping takes {n: I32} returns r: I32 do return pong(n) endfn
fn pong takes {n: I32} returns r: I32 do return ping(n) endfn
fn unused returns value: U8 do return 1u8 endfn
"#;

pub(super) fn group(profile: &Profile, root: &Path) {
    let call = MAIN.replace(
        "return ExitCode",
        "let _ be caller() endlet let _ be ping(0i32) endlet return ExitCode",
    );
    let source = format!("{call}{GROUP}");
    let fixture = |label: &str, text: &str| build(profile, root, label, PROJECT, text);
    let base = fixture("group", &source);
    let rows = declarations(&base);
    let ping = one(&rows, "@app.main.ping");
    let pong = one(&rows, "@app.main.pong");
    assert!(ping.witness.is_some() && ping.claim.is_some() && pong.claim.is_some());
    assert_ne!(ping.claim, pong.claim);
    assert_eq!(ping.witness, pong.witness);
    assert_eq!(
        rows.iter()
            .filter(|row| row.witness == ping.witness)
            .count(),
        2
    );
    assert!(rows.iter().all(|row| row.path != "@app.main.unused"));
    let block = r#"@app.main.Display.impl."I32""#;
    let implementation = one(&rows, block);
    assert!(implementation.witness.is_some() && implementation.claim.is_none());
    for (label, edit) in [
        ("unused", source.replace("return 1u8", "return 2u8")),
        ("comment", format!("{source}// trailing comment\n")),
    ] {
        let next = fixture(label, &edit);
        changed(&base, &next);
        assert_eq!(rows, declarations(&next));
    }
    let edit = fixture("choice", &source.replace("\"i32\"", "\"int\""));
    changed(&base, &edit);
    let next = declarations(&edit);
    assert_eq!(rows.len(), next.len());
    for (left, right) in rows.iter().zip(&next) {
        assert_eq!(left.path, right.path);
        assert_eq!(left.seed, right.seed, "{}", left.path);
        assert_eq!(left.claim, right.claim, "{}", left.path);
    }
    // The concrete choice is made by caller at show(1i32). It must
    // propagate to the entry even though main names neither the block
    // nor the bound. The recursive group is a separate dependency.
    assert!(one(&rows, "@app.main.show").witness.is_some());
    for name in [block, "@app.main.caller", "@app.main.main"] {
        let left = one(&rows, name);
        let right = one(&next, name);
        assert!(left.witness.is_some() && right.witness.is_some(), "{name}");
        assert_ne!(left.witness, right.witness, "{name}");
    }
    assert_eq!(one(&next, "@app.main.ping"), ping);
    assert_eq!(one(&next, "@app.main.pong"), pong);
    println!(
        "choice changed block, caller and entry witnesses, ping and pong unchanged"
    );
}

// Fixed, byte-sorted fixture paths, independent of the workspace's
// module walk and the subset of files named as contributing sources.
fn dependency_row(path: &Path) -> String {
    let paths = [
        "project.vibon",
        "src/imported.vib",
        "src/reached.vib",
        "src/unimported.vib",
    ];
    let mut data = b"vibraContentHashV2\0".to_vec();
    data.extend_from_slice(&(paths.len() as u64).to_be_bytes());
    for name in paths {
        let content = fs::read(path.join(name)).unwrap();
        for field in [name.as_bytes(), content.as_slice()] {
            data.extend_from_slice(&(field.len() as u64).to_be_bytes());
            data.extend_from_slice(field);
        }
    }
    format!(
        r#"[{{name = "pair" contentHash = "{}"}}]"#,
        super::digest(&data)
    )
}

pub(super) fn dependency(profile: &Profile, root: &Path) {
    const LIB: &str = r#"{format = @project.v2 package = {name = "pair" version = "0.1.0"} targets = [{name = @pair kind = @lib root = "src"}] dependencies = [=]}"#;
    const VALUE: &str =
        "fn value returns n: U8 visibility @public do return 0u8 endfn\n";
    let project = PROJECT.replace(
        "dependencies = [=]",
        r#"dependencies = ["pair" = {kind = @path path = "deps/pair"}]"#,
    );
    let source = format!(
        "use @pair.imported enduse\n{}",
        MAIN.replace("ExitCode(0u8)", "ExitCode(imported.value())")
    );
    let sample = |name: &str, value: &str, unused: &str| {
        let lib = root.join(name).join("deps/pair");
        fs::create_dir_all(lib.join("src")).unwrap();
        fs::write(lib.join("project.vibon"), LIB).unwrap();
        fs::write(lib.join("src/unimported.vib"), unused).unwrap();
        fs::write(lib.join("src/imported.vib"),
            "use @pair.reached enduse\nfn value returns n: U8 visibility @public do return reached.value() endfn\n").unwrap();
        fs::write(lib.join("src/reached.vib"), value).unwrap();
        let built = build(profile, root, name, &project, &source);
        let record = manifest::read(&built.file).unwrap();
        assert_eq!(
            record.slice("dependencies"),
            Some(dependency_row(&lib).as_str())
        );
        built
    };
    let edit = VALUE.replace("0u8", "7u8");
    let first = sample("first", VALUE, VALUE);
    let second = sample("second", &edit, VALUE);
    let unused = sample("unused-dependency", VALUE, &edit);
    for (label, built, exit) in [
        ("baseline", &first, 0),
        ("reached", &second, 7),
        ("unimported", &unused, 0),
    ] {
        let observed = run(&built.pair.executable, &[] as &[&str], &[]);
        ends(&observed, exit, None);
        assert!(observed.stdout.is_empty());
        println!("dependency {label} exit {exit}, empty streams");
    }
    let base = manifest::read(&first.file).unwrap();
    let unrelated = manifest::read(&unused.file).unwrap();
    for field in ["revision", "dependencies", "semanticIdentity"] {
        assert_ne!(base.slice(field), unrelated.slice(field), "{field}");
    }
    for field in ["sources", "evidence"] {
        assert_eq!(base.slice(field), unrelated.slice(field), "{field}");
    }
    changed(&first, &second);
    let before = declarations(&first);
    let after = declarations(&second);
    for rows in [&before, &after] {
        assert!(rows.iter().all(|row| row.path != "@pair.unimported.value"));
    }
    for path in [
        "@pair.reached.value",
        "@pair.imported.value",
        "@app.main.main",
    ] {
        let left = one(&before, path);
        let right = one(&after, path);
        assert!(
            left.claim.is_some() && left.witness.is_some() && right.witness.is_some()
        );
        assert_eq!(left.claim, right.claim, "{path}");
        assert_ne!(left.witness, right.witness, "{path}");
    }
}
