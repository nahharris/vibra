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
    let (code, stderr, _) = launched(&fixture::entry_ok(), SYSTEM_MEMORY_LIMIT);
    assert_eq!((code, stderr.as_str()), (0, ""));
    assert_eq!(EXIT_COMPLETED, 0);
}

#[test]
fn an_entry_that_returns_err_exits_6_and_writes_the_code_line() {
    let (code, stderr, requests) = launched(&fixture::entry_err(), SYSTEM_MEMORY_LIMIT);
    assert_eq!(code, 6);
    assert_eq!(EXIT_PROGRAM_FAILED, 6);
    // Only the diagnostic code line: the canonical encoding of the `err`
    // value needs the observation walker of package X3-18.
    assert_eq!(stderr, "@command.program-failed\n");
    assert_eq!(requests, 0);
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

#[test]
fn a_bool_shaped_entry_is_never_a_program_failure_unless_the_program_says_so() {
    // `true` is a variant value of variant 1, as `err` of a `result` is.
    let (code, stderr, _) = launched(&fixture::entry_enum(1, 0), SYSTEM_MEMORY_LIMIT);
    assert_eq!((code, stderr.as_str()), (0, ""));
    // The same value, when the entry is declared to return a `result` whose
    // `err` is variant 1, is a program failure.
    let (code, stderr, _) = launched(&fixture::entry_enum(1, 2), SYSTEM_MEMORY_LIMIT);
    assert_eq!((code, stderr.as_str()), (6, "@command.program-failed\n"));
    // Variant 0 of that `result` is `ok`.
    let (code, stderr, _) = launched(&fixture::entry_enum(0, 2), SYSTEM_MEMORY_LIMIT);
    assert_eq!((code, stderr.as_str()), (0, ""));
    // The `err` variant index is the declared one, not a fixed one.
    let (code, _, _) = launched(&fixture::entry_enum(1, 1), SYSTEM_MEMORY_LIMIT);
    assert_eq!(code, 0, "entry_outcome 1 names variant 0 as `err`");
    let (code, _, _) = launched(&fixture::entry_enum(0, 1), SYSTEM_MEMORY_LIMIT);
    assert_eq!(code, 6);
}
