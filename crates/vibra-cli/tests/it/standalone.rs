//! The interpreter commands need neither a packaged archive nor a build.
//! PATH alone cannot demonstrate this. The companion architecture test
//! checks that only the build adapter can name the native driver.

use std::fs;
use std::path::Path;
use std::process::Command;

use serde_json::Value;

use crate::support::{BINARY, ENTRY, TempDir, VIBRA, single_document};

const MATH: &str =
    "fn answer returns n: I32 visibility @public do return 42i32 endfn\n";
const TEST: &str = "use @std.assert enduse\n\nuse @app.math enduse\n\n\
    test \"answer\" do assert.equal(42i32 math.answer()) endtest\n";

fn observe(cli: &Path, project: &TempDir, arguments: &[&str]) -> Value {
    let output = Command::new(cli)
        .current_dir(project.path())
        .env("PATH", "")
        .args(["--format", "json"])
        .args(arguments)
        .output()
        .unwrap();
    let document = single_document(std::str::from_utf8(&output.stdout).unwrap());
    vibra_schema::validate_command_result(&document).unwrap();
    assert!(output.status.success(), "{arguments:?}: {document}");
    assert_eq!(document["command"], arguments[0]);
    assert_eq!(document["result"], "@command.ok");
    assert_eq!(document["status"], "passed");
    assert_eq!(document["limits"]["complete"], true);
    assert!(!project.join(".vibra-build").exists());
    document
}

#[test]
fn standalone_interpreter_commands_need_no_installed_toolchain() {
    let project = TempDir::project(
        "no-toolchain",
        BINARY,
        &[
            ("src/app/main.vib", ENTRY),
            ("src/app/math.vib", MATH),
            ("tests/math.vib", TEST),
        ],
    );
    let bin = TempDir::new("cli-only");
    let cli = bin.join(Path::new(VIBRA).file_name().unwrap().to_str().unwrap());
    fs::copy(VIBRA, &cli).unwrap();
    assert!(!bin.join("vibra-toolchain").exists());
    let run = observe(&cli, &project, &["run"]);
    let test = observe(&cli, &project, &["test"]);
    let eval = observe(&cli, &project, &["eval", "@app.math.answer"]);
    let revision = &run["workspaceRevision"];
    assert!(revision.is_string());
    assert_eq!(&test["workspaceRevision"], revision);
    assert_eq!(&eval["workspaceRevision"], revision);
    assert_eq!(run["payload"]["target"], "@app");
    assert_eq!(run["payload"]["applicationCode"], 0);
    assert_eq!(test["payload"]["selected"], 1);
    assert_eq!(test["payload"]["passed"], 1);
    assert_eq!(test["payload"]["tests"][0]["result"], "@test.passed");
    assert_eq!(
        eval["payload"]["value"],
        "{format = @value.v2 typeInfo = @i32 value = 42i32}"
    );
    assert_eq!(fs::read_dir(bin.path()).unwrap().count(), 1);
}
