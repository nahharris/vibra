//! The launcher maps outcomes to the exit codes of the tooling chapter
//! (`docs/spec/05-tooling.md`, "The process exit mapping"). Each test launches
//! in process with a host context that answers every request with a fault,
//! with standard error captured through an injected writer.

use vibra_diagnostics::DiagnosticCode;
use vibra_nexus::Trap;
use vibra_nexus_bridge::{
    EXIT_ADMISSION_REFUSED, EXIT_COMPLETED, EXIT_HOST_EVENT, EXIT_PROGRAM_FAILED,
    EXIT_TRAP, Finished, SYSTEM_MEMORY_LIMIT, launch,
};

use crate::fixture::{self, Fixture, Refusing};

/// The exit code of a launch, what it wrote to standard error, and how many
/// requests the program made of its host.
fn launched(fixture: &Fixture, limit: u64) -> (i32, String, u32) {
    let descriptor = fixture.descriptor();
    let mut host = Refusing::default();
    let mut stderr = Vec::new();
    // SAFETY: the fixture owns every table the descriptor addresses.
    let code = unsafe { launch(&descriptor, &mut host, limit, &mut stderr) };
    (code, String::from_utf8(stderr).unwrap(), host.requests)
}

#[test]
fn a_program_that_completes_exits_0() {
    let (code, stderr, _) = launched(&fixture::entry_code(0), SYSTEM_MEMORY_LIMIT);
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(EXIT_COMPLETED, 0);
}

#[test]
fn an_entry_that_returns_a_code_other_than_0_exits_6_and_writes_the_code_line() {
    for returned in [1, 6, 255] {
        let (code, stderr, requests) =
            launched(&fixture::entry_code(returned), SYSTEM_MEMORY_LIMIT);
        assert_eq!(code, 6, "the code {returned}");
        // Only the diagnostic code line: the entry's code is no diagnostic.
        assert_eq!(stderr, "@command.program-failed\n");
        assert_eq!(requests, 0);
    }
    assert_eq!(EXIT_PROGRAM_FAILED, 6);
}

#[test]
fn a_trap_exits_5_and_names_its_code_and_origin() {
    for (trap, code) in [
        (
            vibra_ir::Trap::InvalidCheckedProgram,
            DiagnosticCode::RuntimeInvalidCheckedProgram,
        ),
        (
            vibra_ir::Trap::InvalidHostValue,
            DiagnosticCode::RuntimeInvalidHostValue,
        ),
    ] {
        let (status, stderr, _) =
            launched(&fixture::entry_trap(trap), SYSTEM_MEMORY_LIMIT);
        assert_eq!(status, 5, "{trap:?}");
        assert_eq!(
            stderr,
            format!("{} at app/main.vib:3..9\n", code.as_atom()),
            "{trap:?}"
        );
    }
    assert_eq!(EXIT_TRAP, 5);
}

#[test]
fn memory_exhaustion_is_the_host_event_and_exits_3() {
    let (code, stderr, _) = launched(&fixture::deep(100_000), 64 * 1024);
    assert_eq!(code, 3);
    assert_eq!(EXIT_HOST_EVENT, 3);
    // The launcher writes no line for the host event: the exit code reports
    // it.
    assert_eq!(stderr, "");
}

#[test]
fn the_provisional_refusal_code_is_the_operational_failure_code() {
    assert_eq!(EXIT_ADMISSION_REFUSED, EXIT_HOST_EVENT);
}

#[test]
fn every_outcome_maps_to_its_code() {
    assert_eq!(Finished::Completed.exit_code(), 0);
    assert_eq!(Finished::MemoryExhausted.exit_code(), 3);
    for trap in vibra_ir::Trap::ALL {
        assert_eq!(
            Finished::Trapped(Trap { trap, origin: 0 }).exit_code(),
            5,
            "{trap:?}"
        );
    }
    assert_eq!(Finished::ProgramFailed.exit_code(), 6);
}

/// 06 Entry outcome: the entry's "result is `ExitCode`". A value of a variant,
/// as a `Bool` and the `err` of a `Result` are, is none: whatever its variant,
/// the launch ends in the defect of an invalid checked program with no origin,
/// and is neither a completion nor a program failure.
#[test]
fn no_variant_of_a_result_decides_how_an_entry_ended() {
    let defect = DiagnosticCode::RuntimeInvalidCheckedProgram;
    for variant in [0, 1, 2] {
        let (code, stderr, requests) =
            launched(&fixture::entry_enum(variant), SYSTEM_MEMORY_LIMIT);
        assert_eq!(code, 5, "variant {variant}");
        assert_eq!(stderr, format!("{}\n", defect.as_atom()));
        assert_eq!(requests, 0);
    }
}
