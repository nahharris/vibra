//! `vibra query --include effects --expand effectWitnesses` (M3 step 21):
//! every envelope validates against the command-result schema with the
//! `effects` and `effectWitnesses` `$defs`, whatever status each field has
//! (`docs/spec/05-tooling.md`, "Effect and authority projections"; Q35).

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::support::{LIBRARY, TempDir, VIBRA, envelope_in, single_document};

const CHAIN: &str = "use @std.fs.DirWriteText enduse\n\nuse @std.fs.FsError enduse\n\n\
proc emit\n  takes {line: Str sink: Proc({Str} Result(Void FsError) {DirWriteText})}\n  \
returns outcome: Result(Void FsError)\n  performs {DirWriteText}\n  do\n    \
return await sink(line)\nendproc\n\n\
proc save\n  takes {sink: Proc({Str} Result(Void FsError) {DirWriteText})}\n  \
returns outcome: Result(Void FsError)\n  performs {DirWriteText}\n  do\n    \
return await emit(\"note\" sink)\nendproc\n\n\
fn prepareWrite\n  takes {writer: DirWriteText at: RelativePath contents: Str}\n  \
returns plan: Intent(Result(Void FsError) {DirWriteText})\n  do\n    \
return DirWriteText.write(writer at contents)\nendfn\n";

const BROKEN: &str = "proc broken returns r: I32 do\n  return await log(\"x\")\nendproc\n\n\
proc log takes {n: I32} returns r: I32 do return n endproc\n";

const ENTRY: &str = "use @std.env.EnvReadArgs enduse\n\nuse @std.fs.DirReadText enduse\n\n\
use @std.fs.RelativePath enduse\n\nuse @std.io.StdoutText enduse\n\n\
use @std.process.ExitCode enduse\n\n\
proc main\n  takes {args: EnvReadArgs notes: {reader: DirReadText} out: StdoutText}\n  \
returns code: ExitCode\n  performs {EnvReadArgs DirReadText StdoutText}\n  do\n    \
let Result.ok(value = path) be RelativePath([\"a.txt\"]) endlet\n    \
let Result.ok(value = text) be await DirReadText.read(notes.reader path) else\n      \
return ExitCode(1u8)\n    endlet\n    \
let _ be await StdoutText.write(out text) endlet\n    return ExitCode(0u8)\nendproc\n";

const BIN: &str = "{format = @project.v2 package = {name = \"hello\" version = \"0.1.0\"} \
targets = [{name = @app kind = @bin root = \"src/app\" entry = @app.main.main \
effects = [@std.env.EnvReadArgs @std.fs.DirReadText @std.io.StdoutText] \
grants = [@args = {provider = @host.env.args resource = {kind = @processArguments} after = []} \
@notes.reader: {provider = @host.fs.directory resource = {kind = @argumentPath index = 0u64 \
source = @args} policy = {format = @scopePolicy.v1 family = @filesystem expression = \
{kind = @fileRule root = @notes.reader prefix = [] depth = @tree actions = [@read] \
names = {kind = @suffix value = \".txt\"}}} after = [@args]} \
@out = {provider = @host.io.stdout resource = {kind = @processStream} after = []}]}] \
dependencies = [=]}";

fn position(file: &str, text: &str, needle: &str, delta: usize) -> String {
    let offset = text.find(needle).expect("the needle") + delta;
    format!("src/app/{file}:{offset}")
}

/// The envelope of `subject` in `directory`: exit 0, and an `effects`
/// member and an `effectWitnesses` expansion present.
fn effects(directory: &TempDir, subject: &str) -> Value {
    let (code, document) = envelope_in(
        directory.path(),
        &[
            "--format",
            "json",
            "query",
            subject,
            "--include",
            "effects",
            "--expand",
            "effectWitnesses",
        ],
    );
    assert_eq!(code, 0, "{subject}: {document}");
    let payload = &document["payload"];
    assert_ne!(payload["metadata"]["effects"], Value::Null, "{subject}");
    assert_ne!(
        payload["expansions"]["effectWitnesses"],
        Value::Null,
        "{subject}"
    );
    document
}

/// Every subject answers exit 0 and its envelope validates
/// ([`envelope_in`] checks it against the schema): positions with exact,
/// `null`, and unavailable fields, at an application, a plan, an `await`,
/// a callback, a grant, outside every body, in a rejected body and in an
/// entry; entities; and slots.
#[test]
fn every_envelope_validates() {
    let library = TempDir::project(
        "cli-effects-library",
        LIBRARY,
        &[("src/app/chain.vib", CHAIN), ("src/app/broken.vib", BROKEN)],
    );
    for subject in [
        position("chain.vib", CHAIN, "emit(\"note\"", 4),
        position("chain.vib", CHAIN, "sink(line)", 4),
        position("chain.vib", CHAIN, "sink(line)", 0),
        position("chain.vib", CHAIN, "write(writer", 5),
        position("chain.vib", CHAIN, "writer at contents", 0),
        position("chain.vib", CHAIN, "use @std", 0),
        position("broken.vib", BROKEN, "log(\"x\")", 3),
        "@app.chain.save".to_owned(),
        "@app.chain.prepareWrite".to_owned(),
        "@app.broken.broken".to_owned(),
        "@app.chain".to_owned(),
        "@\"project.vibon\".targets".to_owned(),
    ] {
        effects(&library, &subject);
    }
    let entry =
        TempDir::project("cli-effects-entry", BIN, &[("src/app/main.vib", ENTRY)]);
    for subject in [
        position("main.vib", ENTRY, "DirReadText.read(", 16),
        position("main.vib", ENTRY, "out text)", 0),
        "@app.main.main".to_owned(),
    ] {
        let document = effects(&entry, &subject);
        let target = &document["payload"]["metadata"]["effects"]["target"];
        assert_eq!(target["status"], "exact", "{subject}");
        assert_eq!(
            target["value"]["entry"]["kind"], "@proc",
            "{subject}: {target}"
        );
    }
}

/// In a rejected body the performed row and the witnesses are unavailable,
/// while the body's identity, kind, and ceiling stay exact.
#[test]
fn a_rejected_body_shows_no_rows() {
    let library = TempDir::project(
        "cli-effects-rejected",
        LIBRARY,
        &[("src/app/broken.vib", BROKEN)],
    );
    let document = effects(&library, &position("broken.vib", BROKEN, "log(\"x\")", 3));
    let payload = &document["payload"];
    let enclosing = &payload["metadata"]["effects"]["enclosing"]["value"];
    assert_eq!(enclosing["kind"]["status"], "exact");
    assert_eq!(enclosing["identity"]["status"], "exact");
    assert_eq!(enclosing["ceiling"]["status"], "exact");
    assert_eq!(enclosing["performed"]["status"], "unavailable");
    assert_eq!(
        payload["expansions"]["effectWitnesses"]["status"],
        "unavailable"
    );
}

/// The one envelope of `vibra --workspace W --format json COMMAND...` run
/// in `directory` with `GATE_METRICS` set to `metrics` or absent, checked
/// against the published schema.
fn gate_envelope(
    directory: &Path,
    workspace: &Path,
    command: &[&str],
    metrics: Option<&Path>,
) -> (i32, Value) {
    let mut line = Command::new(VIBRA);
    line.arg("--workspace")
        .arg(workspace)
        .args(["--format", "json"])
        .args(command)
        .current_dir(directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match metrics {
        Some(path) => line.env("GATE_METRICS", path),
        None => line.env_remove("GATE_METRICS"),
    };
    let output = line.output().expect("the binary runs");
    let document = single_document(
        &String::from_utf8(output.stdout).expect("the envelope is UTF-8"),
    );
    vibra_schema::validate_command_result(&document)
        .unwrap_or_else(|violation| panic!("{command:?}: {violation}"));
    (output.status.code().expect("an exit status"), document)
}

/// One policy hash, one computation: the release program run under its
/// grant bindings records each policy a grant projection refers to under
/// its hash (06, the trace's `policies`), and the query's `target` of its
/// entry names the same policies, key by key and text by text, and every
/// binding's hash is one of them. Every leaf of the program is released,
/// so every recipe policy is in the run. Needs the directory driver.
#[test]
fn the_target_names_the_policies_a_run_records() {
    if !vibra_fs_scope::supported() {
        eprintln!("NOT RUN: the target's policies: no directory driver");
        return;
    }
    let gate = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/gate");
    let scene = TempDir::new("cli-effects-gate-policies");
    for directory in ["logs", "metrics", "notes"] {
        fs::create_dir_all(scene.path().join(directory)).expect("a scene directory");
    }
    scene.write("notes/a.txt", "one\ntwo\n");
    let notes = scene.path().join("notes");
    let notes = notes.to_str().expect("a Unicode path");
    let metrics = scene.path().join("metrics");
    let (code, run) =
        gate_envelope(scene.path(), &gate, &["run", "--", notes], Some(&metrics));
    assert_eq!(code, 0, "{run}");
    let (code, query) = gate_envelope(
        &gate,
        &gate,
        &["query", "@gate.main.main", "--include", "effects"],
        None,
    );
    assert_eq!(code, 0, "{query}");
    let target = &query["payload"]["metadata"]["effects"]["target"];
    assert_eq!(target["status"], "exact", "{target}");
    let recorded = run["payload"]["policies"]
        .as_object()
        .expect("run's policies");
    let named = target["value"]["policies"]
        .as_object()
        .expect("the target's policies");
    assert_eq!(recorded.len(), 4, "{recorded:?}");
    assert_eq!(named, recorded);
    for binding in target["value"]["bindings"].as_array().expect("bindings") {
        let hash = binding["policy"].as_str().expect("a policy hash");
        assert!(hash.is_empty() || recorded.contains_key(hash), "{binding}");
    }
}
