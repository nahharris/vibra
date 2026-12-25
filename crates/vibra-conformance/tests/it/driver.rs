//! Chapter 07 controlled driver cases. No path or command crosses the reader.

use serde::Deserialize;
use vibra_diagnostics::DiagnosticCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    UnsupportedTarget,
    MissingLinker,
    MissingSdk,
    VersionMismatch,
    FileIo,
    SpawnFailure,
    LinkFailure,
    IncompatibleArtifact,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    operation: String,
    profile: String,
    inputs: Inputs,
    expect: Expect,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inputs {
    fixture: String,
    fault: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expect {
    code: String,
    level: String,
    location: String,
    target: String,
    toolchain: String,
}

fn read_case(directory: &str, text: &str) -> Result<(Fault, DiagnosticCode), String> {
    let case: Case = toml::from_str(text).map_err(|e| e.to_string())?;
    if case.operation != "driverBuild" || case.profile != "nativeV1" {
        return Err("expected driverBuild under nativeV1".into());
    }
    if case.inputs.fixture != "minimalBinary" || case.inputs.fault != directory {
        return Err("invalid fixture or mismatched case directory".into());
    }
    let (fault, code) = match directory {
        "unsupported-target" => (
            Fault::UnsupportedTarget,
            DiagnosticCode::ToolUnsupportedTarget,
        ),
        "missing-linker" => (Fault::MissingLinker, DiagnosticCode::ToolMissingLinkTool),
        "missing-sdk" => (Fault::MissingSdk, DiagnosticCode::ToolMissingSdk),
        "version-mismatch" => (
            Fault::VersionMismatch,
            DiagnosticCode::ToolIncompatibleToolchain,
        ),
        "file-io" => (Fault::FileIo, DiagnosticCode::ToolBuildFileFailed),
        "spawn-failure" => (Fault::SpawnFailure, DiagnosticCode::ToolLinkFailed),
        "link-failure" => (Fault::LinkFailure, DiagnosticCode::ToolLinkFailed),
        "incompatible-artifact" => (
            Fault::IncompatibleArtifact,
            DiagnosticCode::ToolIncompatibleArtifact,
        ),
        _ => return Err("unknown driver fault".into()),
    };
    let expect = case.expect;
    if expect.code != code.as_atom()
        || expect.level != "@error"
        || expect.location != "none"
        || expect.target != "requested"
        || expect.toolchain != "selected"
    {
        return Err("invalid driver refusal envelope".into());
    }
    Ok((fault, code))
}

mod adapter;

const VALID: &str =
    include_str!("../../../../conformance/driver/missing-sdk/case.toml");

#[test]
fn canonical_driver_fixture() {
    assert_eq!(
        read_case("missing-sdk", VALID),
        Ok((Fault::MissingSdk, DiagnosticCode::ToolMissingSdk))
    );
}

#[test]
fn malformed_cases_do_not_affect_a_clean_retry() {
    for (from, to) in [
        ("operation =", "extra = true\noperation ="),
        ("driverBuild", "workspaceRun"),
        ("nativeV1", "fullV2"),
        ("[inputs]", "[inputs]\ncommand = 'cmd.exe /c echo bad'"),
        ("minimalBinary", "/bin/sh -c bad"),
        ("missing-sdk", "link-failure"),
        ("[expect]", "[expect]\nextra = true"),
        ("@tool.missingSdk", "@tool.linkFailed"),
        ("@error", "@warning"),
        ("none", "source"),
        ("requested", "host"),
        ("toolchain =", "other ="),
    ] {
        let invalid = VALID.replace(from, to);
        assert!(read_case("missing-sdk", &invalid).is_err(), "{invalid}");
        assert!(read_case("missing-sdk", VALID).is_ok());
    }
}

#[test]
fn unknown_selector_with_matching_directory_is_rejected() {
    let external = VALID.replace("missing-sdk", "run-tool");
    assert!(read_case("run-tool", &external).is_err());
}
