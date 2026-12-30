//! Bounded runs of real child processes: `vibra_conformance::process`.
//!
//! Each child is this test binary again, running [`child`] in the role the
//! variable [`ROLE`] names: one that hangs, one that floods its standard error
//! before it writes its standard output, one that cuts its output and ends,
//! and a healthy one that echoes its input. A hang ends at the deadline with
//! the child killed and reaped, and the next child runs as if none had hung.

use std::io::{Read, Write};
use std::process::Command;
use std::time::{Duration, Instant};

use vibra_conformance::process::{self, Captured, Limits, RunError};
use vibra_host::exit::RuntimeEnding;

/// The variable that makes this binary a child, and names its role.
const ROLE: &str = "VIBRA_PROCESS_TEST_CHILD";

/// The bytes the flooding child writes to its standard error: far more than a
/// pipe buffers, so a parent that read one stream after the other would wait
/// for a child that waits for it.
const FLOOD: usize = 16 << 20;

/// What a child writes before it is cut, and what a hanging child writes
/// before it hangs: a frame with no end.
const PLAUSIBLE: &[u8] = b"{format = @targetRun.v2 result = {ok = 0}}\n";

/// How long a child that hangs is given.
const SHORT: Duration = Duration::from_secs(10);

/// The role of this process when [`ROLE`] is set; nothing otherwise.
#[test]
fn child() {
    let Some(role) = std::env::var_os(ROLE) else {
        return;
    };
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    match role.to_str() {
        Some("hang") => {
            stdout.write_all(PLAUSIBLE).unwrap();
            stdout.flush().unwrap();
            std::thread::sleep(Duration::from_secs(600));
        }
        Some("flood") => {
            let line = [b'e'; 1023];
            for _ in 0..FLOOD / 1024 {
                stderr.write_all(&line).unwrap();
                stderr.write_all(b"\n").unwrap();
            }
            stdout.write_all(b"after the flood\n").unwrap();
        }
        Some("cut") => {
            let cut = PLAUSIBLE.get(..PLAUSIBLE.len() / 2).unwrap();
            stdout.write_all(cut).unwrap();
            stdout.flush().unwrap();
            std::process::exit(0);
        }
        Some("echo") => {
            let mut input = Vec::new();
            std::io::stdin().lock().read_to_end(&mut input).unwrap();
            stdout.write_all(&input).unwrap();
            stderr.write_all(b"echoed\n").unwrap();
        }
        Some("abort") => std::process::abort(),
        Some(role) => {
            let status = role
                .strip_prefix("exit ")
                .and_then(|code| code.parse().ok());
            std::process::exit(status.unwrap_or_else(|| panic!("no role {role}")))
        }
        None => panic!("no role {role:?}"),
    }
    stdout.flush().unwrap();
    stderr.flush().unwrap();
}

/// This binary, running [`child`] alone as `role`.
fn as_child(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().expect("the test binary"));
    command
        .args([
            "--exact",
            "process::child",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(ROLE, role);
    command
}

/// What the child that writes `role` gives, within `limits`.
fn ran(role: &str, input: &[u8], limits: Limits) -> Result<process::Ended, RunError> {
    process::run(&mut as_child(role), input, limits)
}

/// Whether `captured` holds `needle`.
fn holds(captured: &Captured, needle: &[u8]) -> bool {
    captured
        .bytes
        .windows(needle.len())
        .any(|window| window == needle)
}

/// A healthy child: its input reaches it whole, and both of its streams come
/// back whole.
#[test]
fn a_healthy_child_ends_with_both_streams() {
    let input = b"the world of the run\n".repeat(10_000);
    let ended = ran("echo", &input, Limits::default()).expect("the child ends");
    assert!(ended.status.success(), "{ended:?}");
    assert!(ended.stdout.is_whole() && ended.stderr.is_whole());
    assert!(holds(&ended.stdout, &input), "the input came back");
    assert!(holds(&ended.stderr, b"echoed\n"));
}

/// A child that wrote a plausible frame and then hangs is killed at its
/// deadline. The run is a deadline error, never an ending, so nothing it wrote
/// can be compared; and the next child runs.
#[test]
fn a_hanging_child_is_killed_at_its_deadline_and_the_next_runs() {
    let started = Instant::now();
    let error = ran("hang", b"", Limits::within(SHORT)).expect_err("the child hangs");
    let took = started.elapsed();
    let RunError::Deadline {
        deadline, stdout, ..
    } = &error
    else {
        panic!("no deadline: {error:?}")
    };
    assert_eq!(*deadline, SHORT);
    assert!(holds(stdout, PLAUSIBLE), "{stdout:?}");
    assert!(took >= SHORT, "killed early: {took:?}");
    // The kill and the reap close the streams at once: the readers end within
    // their grace, which a child still alive would have outlasted.
    assert!(took < SHORT + Duration::from_secs(30), "{took:?}");
    let message = error.to_string();
    assert!(
        message.contains("did not end within its deadline of 10000 ms"),
        "{message}"
    );

    let ended = ran("echo", b"next\n", Limits::default()).expect("the next child ends");
    assert!(ended.status.success());
    assert!(holds(&ended.stdout, b"next\n"));
}

/// A child that floods its standard error before it writes its standard output
/// is read on both streams at once, and ends.
#[test]
fn a_flood_of_standard_error_does_not_block_the_child() {
    let ended = ran("flood", b"", Limits::within(Duration::from_secs(120)))
        .expect("the flooding child ends");
    assert!(ended.status.success(), "{ended:?}");
    assert!(ended.stderr.is_whole());
    assert!(
        ended.stderr.bytes.len() >= FLOOD,
        "{}",
        ended.stderr.bytes.len()
    );
    assert!(holds(&ended.stdout, b"after the flood\n"));
}

/// A stream past the capture is read to its end and counted, not kept: the
/// child still ends, and the caller sees that the stream is not whole.
#[test]
fn a_stream_past_the_capture_is_counted_and_not_kept() {
    let limits = Limits {
        deadline: Duration::from_secs(120),
        capture: 1 << 20,
    };
    let ended = ran("flood", b"", limits).expect("the flooding child ends");
    assert!(ended.status.success(), "{ended:?}");
    assert_eq!(ended.stderr.bytes.len(), 1 << 20);
    assert!(!ended.stderr.is_whole());
    let total = u64::try_from(ended.stderr.bytes.len()).unwrap() + ended.stderr.dropped;
    assert!(total >= u64::try_from(FLOOD).unwrap(), "{total}");
    assert!(
        ended.stderr.shown(16).starts_with('['),
        "{}",
        ended.stderr.shown(16)
    );
}

/// A child that cut its frame and ended is an ending, with exactly the bytes it
/// wrote: the reader of the frame is the one to reject it.
#[test]
fn a_cut_frame_is_returned_as_written() {
    let ended = ran("cut", b"", Limits::default()).expect("the child ends");
    assert!(holds(
        &ended.stdout,
        PLAUSIBLE.get(..PLAUSIBLE.len() / 2).unwrap()
    ));
    assert!(!holds(&ended.stdout, PLAUSIBLE));
}

/// A program that is not there does not start, and says so.
#[test]
fn an_absent_program_does_not_start() {
    let absent = std::env::temp_dir().join("vibra-no-such-program-for-a-bounded-run");
    let error = process::run(&mut Command::new(absent), b"", Limits::default())
        .expect_err("no such program");
    assert!(matches!(error, RunError::Start(_)), "{error:?}");
    assert!(error.to_string().contains("did not start"), "{error}");
}

/// A parent reads the status a child exits with unchanged: the ends of the
/// application codes, the statuses the runtime's endings have here, and the
/// numbers a shell shows for a termination by a signal, 128 and more.
#[test]
fn a_parent_reads_the_status_a_child_exits_with() {
    let codes = [0, 1, 101, 102, 103, 104, 127, 128, 134, 137, 255];
    for status in codes
        .into_iter()
        .chain(RuntimeEnding::ALL.map(RuntimeEnding::status))
    {
        let ended = ran(&format!("exit {status}"), b"", Limits::default())
            .expect("the child ends");
        assert_eq!(ended.exit_status(), Ok(status));
    }
}

/// 06 Entry outcome: on Linux and macOS "a process that a signal terminated has
/// no exit status". Its parent reads the signal, never the status of an ending
/// or the application code a shell would show for it.
#[cfg(unix)]
#[test]
fn a_signal_termination_is_no_exit_status() {
    use std::os::unix::process::ExitStatusExt;

    let ended = ran("abort", b"", Limits::default()).expect("the child ends");
    assert_eq!(ended.status.code(), None, "{ended:?}");
    assert_eq!(ended.status.signal(), Some(6), "SIGABRT: {ended:?}");
    let reason = ended.exit_status().expect_err("it did not exit");
    assert!(reason.contains("did not exit: signal: 6"), "{reason}");

    let exited = ran("exit 134", b"", Limits::default()).expect("the child ends");
    assert_eq!(exited.status.signal(), None, "{exited:?}");
    assert_eq!(exited.exit_status(), Ok(134));
}
