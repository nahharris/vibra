//! Driver errors after real capture, selection and checking. The controlled
//! driver cases in vibra-conformance establish which error occurs first.

use std::path::Path;

use serde_json::{Value, json};
use vibra_build::{BuildError, LinkCommand, Target};
use vibra_workspace::{COMMAND_STACK, embedded_toolchain_record};

use crate::args::parse;
use crate::render::emit;

const REVISION: &str =
    "sha256:24877a5e6714ac8650da1e44345d6680463cf12126854abd8cd3fd245e7d8615";

fn refusal(root: &Path, triple: &str, error: BuildError, code: &str) {
    let line = ["--format", "json", "build", "@app", "--target", triple];
    let invocation = parse(&line.map(Into::into), root).unwrap();
    let mut requested = false;
    let response = super::run_with(&invocation, |snapshot, prepared, platform, _| {
        requested = true;
        assert_eq!(snapshot.project().root(), root);
        assert_eq!(prepared.plan().target, "@app");
        assert_eq!(platform, triple);
        Err(error)
    });
    assert!(requested);
    let mut out = Vec::new();
    let mut log = Vec::new();
    let exit = emit(&response, &mut out, &mut log, &|envelope| {
        envelope.to_validated_json()
    });
    let value: Value = serde_json::from_slice(&out).unwrap();
    vibra_schema::validate_command_result(&value).unwrap();
    let trap = code == "@runtime.invalidCheckedProgram";
    assert_eq!(exit, if trap { 5 } else { 3 }, "{value}");
    let expected = if trap {
        "@command.trap"
    } else {
        "@command.operationalFailure"
    };
    assert_eq!(value["result"], expected);
    assert_eq!(value["status"], "unknown");
    assert_eq!(value["workspaceRevision"], REVISION);
    assert_eq!(value["approvals"], json!([]));
    assert_eq!(
        value["payload"],
        json!({
            "target": "@app",
            "triple": triple,
            "manifest": null,
            "executable": null,
            "artifactIdentity": null,
            "semanticIdentity": null
        })
    );
    let diagnostics = value["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic["code"], code);
    assert_eq!(diagnostic["level"], "@error");
    let span = &diagnostic["primarySpan"];
    assert_eq!(span["sourceId"], Value::Null);
    assert_eq!(span["start"], 0);
    assert_eq!(span["end"], 0);
    let message = diagnostic["message"].as_str().unwrap();
    let record = embedded_toolchain_record().unwrap();
    for part in ["@app", triple, std::str::from_utf8(record.bytes()).unwrap()] {
        assert!(message.contains(part), "{part} missing from {message}");
    }
    assert!(!root.join(".vibra-build").exists());
}

fn exercise(root: &Path) {
    let triple = Target::WINDOWS_X64.triple();
    let other = "unlisted-vibra-platform";
    refusal(
        root,
        other,
        BuildError::Unsupported {
            host: "test",
            target: other.to_owned(),
        },
        "@tool.unsupportedTarget",
    );
    let link = |status| BuildError::LinkFailed {
        command: LinkCommand {
            program: root.join("selected-linker"),
            args: Vec::new(),
        },
        status,
        output: "misleading linker output: missing SDK".to_owned(),
    };
    for (error, code) in [
        (
            BuildError::MissingLinkTool {
                tool: "link.exe",
                searched: Vec::new(),
            },
            "@tool.missingLinkTool",
        ),
        (
            BuildError::MissingLinkFiles {
                driver: root.join("selected-linker"),
                searched: Vec::new(),
            },
            "@tool.missingSdk",
        ),
        (
            BuildError::Version {
                component: "SDK",
                expected: "pinned".to_owned(),
                found: "different".to_owned(),
            },
            "@tool.incompatibleToolchain",
        ),
        (
            BuildError::DiscoveryIo {
                path: root.join("library"),
                error: std::io::ErrorKind::PermissionDenied.into(),
            },
            "@tool.buildFileFailed",
        ),
        (
            BuildError::Mismatch("wrong archive profile".to_owned()),
            "@tool.incompatibleArtifact",
        ),
        (link(None), "@tool.linkFailed"),
        (link(Some(7)), "@tool.linkFailed"),
        (
            BuildError::OutputRemains {
                failure: Box::new(link(Some(7))),
                path: root.join("partial-output"),
                message: "cleanup denied".to_owned(),
            },
            "@tool.linkFailed",
        ),
        (
            BuildError::LaunchRecord("invalid checked entry"),
            "@runtime.invalidCheckedProgram",
        ),
    ] {
        refusal(root, triple, error, code);
    }
}

#[test]
fn the_command_keeps_the_first_driver_error_and_distinguishes_defects() {
    let tree = super::dispatch::project("driver-errors");
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(COMMAND_STACK)
            .spawn_scoped(scope, || exercise(tree.path()))
            .unwrap()
            .join()
            .unwrap();
    });
}

fn publication(root: &Path) {
    use vibra_build::{BuildSlot, publish_target};
    use vibra_workspace::{Discovery, WorkspaceCapture};

    let triple = vibra_build::native_target().unwrap().triple();
    let args = ["--format", "json", "build"].map(Into::into);
    let invocation = parse(&args, root).unwrap();
    let captured = WorkspaceCapture::capture(root, Discovery::Exact);
    let slot =
        BuildSlot::for_snapshot(captured.snapshot().unwrap(), "@app", triple).unwrap();
    rejected_budget(&invocation);
    assert!(slot.read(None).unwrap().is_none());
    let mut first = None;
    for fault in ["before", "file", "mismatch", "retry"] {
        let mut moved = None;
        let response =
            super::run_with(&invocation, |snapshot, entry, triple, budget| {
                let path = publish_target(snapshot, entry, triple, |pair, path| {
                    budget(pair, path)?;
                    if fault == "before" {
                        return Err(BuildError::DiscoveryIo {
                            path: path.to_owned(),
                            error: std::io::ErrorKind::PermissionDenied.into(),
                        });
                    }
                    Ok(())
                })?;
                moved = Some(path.clone());
                // Return a fault to the command after the real selection
                // changed. Step 13 kills writers at the actual reopen.
                match fault {
                    "file" => Err(BuildError::DiscoveryIo {
                        path,
                        error: std::io::ErrorKind::PermissionDenied.into(),
                    }),
                    "mismatch" => {
                        std::fs::write(path, b"damaged").unwrap();
                        Err(BuildError::Mismatch("changed after selection".into()))
                    }
                    _ => Ok(path),
                }
            });
        let mut out = Vec::new();
        let exit = emit(&response, &mut out, &mut Vec::new(), &|value| {
            value.to_validated_json()
        });
        let value: Value = serde_json::from_slice(&out).unwrap();
        vibra_schema::validate_command_result(&value).unwrap();
        let held = slot.read(None).unwrap();
        if fault == "retry" {
            assert_eq!(exit, 0, "{value}");
            assert_eq!(value["limits"]["complete"], true);
            let held = held.unwrap();
            assert_eq!(Some(held.executable()), moved.as_deref());
            assert_ne!(moved, first);
            held.release().unwrap();
            continue;
        }
        assert_eq!(exit, 3, "{value}");
        assert_eq!(value["status"], "unknown");
        assert_eq!(value["limits"]["complete"], false);
        assert_eq!(value["workspaceRevision"], REVISION);
        let code = if fault == "mismatch" {
            "@tool.incompatibleArtifact"
        } else {
            "@tool.buildFileFailed"
        };
        assert_eq!(value["diagnostics"][0]["code"], code);
        assert_eq!(value["payload"]["target"], "@app");
        assert_eq!(value["payload"]["triple"], triple);
        for key in [
            "executable",
            "manifest",
            "semanticIdentity",
            "artifactIdentity",
        ] {
            assert_eq!(value["payload"].get(key), Some(&Value::Null));
        }
        match fault {
            "before" => assert!(held.is_none() && moved.is_none()),
            "file" => {
                let held = held.unwrap();
                assert_eq!(Some(held.executable()), moved.as_deref());
                first = moved;
                held.release().unwrap();
            }
            _ => {
                let held = held.unwrap();
                assert_ne!(first, moved);
                assert_eq!(Some(held.executable()), first.as_deref());
                held.release().unwrap();
            }
        }
    }
}

// The response considered for publication is successful, but the
// response returned to an in-process caller must already be a refusal.
fn rejected_budget(invocation: &crate::args::Invocation) {
    use vibra_schema::{BuildPayload, CommandOutcome, Payload, Status};

    const BOUND: u64 = 1_536;
    crate::render::with_output_limit(BOUND, || {
        let response = super::run(invocation);
        assert!(response.exhausted, "{:?}", response.diagnostics);
        assert_eq!(response.result, CommandOutcome::Diagnostics);
        assert_eq!(response.status, Status::Unknown);
        assert!(!response.limits.complete);
        assert_eq!(response.limits.reached, ["outputBytes"]);
        let Payload::Build(pair) = &response.payload else {
            panic!("expected exhausted build payload");
        };
        assert_eq!(pair.as_ref(), &BuildPayload::default());
        let mut out = Vec::new();
        let exit = emit(&response, &mut out, &mut Vec::new(), &|value| {
            value.to_validated_json()
        });
        assert_eq!(exit, 1);
        assert!(u64::try_from(out.len()).unwrap() <= BOUND);
        let value: Value = serde_json::from_slice(&out).unwrap();
        vibra_schema::validate_command_result(&value).unwrap();
        assert_eq!(value["limits"]["reached"], json!(["outputBytes"]));
        assert_eq!(value["diagnostics"].as_array().unwrap().len(), 1);
        assert_eq!(value["diagnostics"][0]["code"], "@tool.limitExceeded");
    });
}

#[test]
fn failed_publication_reports_no_pair_even_after_a_real_move() {
    let tree = super::dispatch::project("command-reopen");
    std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(COMMAND_STACK)
            .spawn_scoped(scope, || publication(tree.path()))
            .unwrap()
            .join()
            .unwrap();
    });
}
