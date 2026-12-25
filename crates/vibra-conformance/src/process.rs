//! Bounded runs of a child process, for the tests and the differential runner
//! that start a linked executable.
//!
//! A child of [`run`] has a deadline. Its standard input is written, and its
//! standard output and standard error are read, each on a thread of its own,
//! so that no full pipe makes the child and this process wait for each other.
//! A child that outlives its deadline is killed and reaped, and the run is a
//! [`RunError::Deadline`], whatever the child wrote before: what a process
//! that did not end wrote is never an observation. A stream keeps at most
//! [`Limits::capture`] bytes; the rest is read and counted, so a flood of
//! output neither blocks the child nor exhausts this process.
//!
//! The deadline diagnoses the test infrastructure: a wedged child, a lost
//! pipe. It is never a judgment about the termination of a program, which the
//! specification leaves to the program (07, "Differential execution": a tool
//! limit is never a proof of termination).
//!
//! The module uses `std` alone, so that a test crate below this one includes
//! the same file.

use std::fmt;
use std::io::{self, Read, Write};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// The deadline of a linked child when its caller gives none. A harness run of
/// a case of the corpus takes well under a second; the margin is for a loaded
/// machine and an unoptimized build.
pub const DEFAULT_DEADLINE: Duration = Duration::from_secs(120);

/// The bytes of one stream a run keeps when its caller gives no other limit.
pub const DEFAULT_CAPTURE: usize = 64 << 20;

/// How long the readers of the streams may take to end once the child has
/// ended or was killed. A stream that stays open longer is held by another
/// process than the child.
const DRAIN_GRACE: Duration = Duration::from_secs(5);

/// The longest pause between two checks of whether the child ended.
const LONGEST_PAUSE: Duration = Duration::from_millis(20);

/// How long a child may run and how much of each stream is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// From the start of the child to its kill.
    pub deadline: Duration,
    /// The bytes of each stream that are kept.
    pub capture: usize,
}

impl Limits {
    /// [`DEFAULT_CAPTURE`] and `deadline`.
    #[must_use]
    pub const fn within(deadline: Duration) -> Self {
        Self {
            deadline,
            capture: DEFAULT_CAPTURE,
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::within(DEFAULT_DEADLINE)
    }
}

/// What a child wrote to one stream.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Captured {
    /// The first bytes, at most [`Limits::capture`] of them.
    pub bytes: Vec<u8>,
    /// The bytes read past the capture and not kept.
    pub dropped: u64,
}

impl Captured {
    /// Whether every byte the stream carried was kept.
    #[must_use]
    pub const fn is_whole(&self) -> bool {
        self.dropped == 0
    }

    /// The bytes as text, with at most `tail` of the last ones and a note of
    /// how many came before: for a message, which a flood must not swamp.
    #[must_use]
    pub fn shown(&self, tail: usize) -> String {
        let skipped = self.bytes.len().saturating_sub(tail);
        let text =
            String::from_utf8_lossy(self.bytes.get(skipped..).unwrap_or_default());
        let before = u64::try_from(skipped)
            .unwrap_or(u64::MAX)
            .saturating_add(self.dropped);
        if before == 0 {
            text.trim_end().to_owned()
        } else {
            format!("[{before} bytes before] {}", text.trim_end())
        }
    }
}

/// A child that ended by itself within its deadline.
#[derive(Debug)]
pub struct Ended {
    /// How it ended.
    pub status: ExitStatus,
    /// Its standard output.
    pub stdout: Captured,
    /// Its standard error.
    pub stderr: Captured,
}

impl Ended {
    /// The exit status of a child that exited. On Linux and macOS a child that
    /// a signal terminated did not exit and has none, whatever number a shell
    /// would show for it.
    ///
    /// # Errors
    ///
    /// Returns an error message, with the signal where the platform names one,
    /// when the child did not exit.
    pub fn exit_status(&self) -> Result<i32, String> {
        self.status
            .code()
            .ok_or_else(|| format!("the process did not exit: {}", self.status))
    }
}

/// Why a bounded run gave no [`Ended`].
#[derive(Debug)]
pub enum RunError {
    /// The child did not start.
    Start(io::Error),
    /// The child ran past its deadline. It was killed and reaped, and what it
    /// wrote until then is here for a message, never for an observation.
    Deadline {
        /// The deadline it was given.
        deadline: Duration,
        /// What it wrote to its standard output.
        stdout: Captured,
        /// What it wrote to its standard error.
        stderr: Captured,
    },
    /// Asking whether the child ended, killing it, or reading one of its
    /// streams failed. A child still running was killed and reaped.
    Io(&'static str, io::Error),
    /// The child ended, but one of its streams stayed open: another process
    /// holds it.
    Open(&'static str),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Start(error) => write!(f, "the process did not start: {error}"),
            Self::Deadline {
                deadline, stderr, ..
            } => write!(
                f,
                "the process did not end within its deadline of {} ms and was \
                 killed; what it wrote is not observed, and its standard error is: {}",
                deadline.as_millis(),
                stderr.shown(SHOWN_TAIL)
            ),
            Self::Io(what, error) => write!(f, "cannot {what}: {error}"),
            Self::Open(stream) => write!(
                f,
                "the process ended, but its {stream} stayed open past {} ms",
                DRAIN_GRACE.as_millis()
            ),
        }
    }
}

impl std::error::Error for RunError {}

/// The bytes of a stream a message shows.
pub const SHOWN_TAIL: usize = 4096;

/// The two streams a child writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stream {
    Stdout,
    Stderr,
}

impl Stream {
    const fn name(self) -> &'static str {
        match self {
            Self::Stdout => "standard output",
            Self::Stderr => "standard error",
        }
    }
}

/// Starts `command` with `input` on its standard input, and waits at most
/// `limits.deadline` for its end, reading both of its output streams all the
/// while. The command's own settings of the three streams are replaced.
///
/// # Errors
///
/// Returns [`RunError`] when the child does not start, does not end within the
/// deadline, cannot be asked about or killed, or leaves a stream open.
pub fn run(
    command: &mut Command,
    input: &[u8],
    limits: Limits,
) -> Result<Ended, RunError> {
    let started = Instant::now();
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Start)?;
    if let Some(mut stdin) = child.stdin.take() {
        let input = input.to_vec();
        // Never joined: a child that reads no input may end before it is
        // written, and one that never reads is killed at the deadline, which
        // ends the write.
        thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
    }
    let (sender, drained) = mpsc::channel();
    if let Some(stdout) = child.stdout.take() {
        let sender = sender.clone();
        let capture = limits.capture;
        thread::spawn(move || {
            let _ = sender.send((Stream::Stdout, drain(stdout, capture)));
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let capture = limits.capture;
        thread::spawn(move || {
            let _ = sender.send((Stream::Stderr, drain(stderr, capture)));
        });
    }
    let end = started.checked_add(limits.deadline);
    let mut pause = Duration::from_millis(1);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {}
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Io("ask whether the process ended", error));
            }
        }
        let now = Instant::now();
        let left = end.map(|end| end.saturating_duration_since(now));
        if left == Some(Duration::ZERO) {
            child
                .kill()
                .map_err(|error| RunError::Io("kill the process", error))?;
            child
                .wait()
                .map_err(|error| RunError::Io("reap the process", error))?;
            break None;
        }
        thread::sleep(left.map_or(pause, |left| pause.min(left)));
        pause = (pause * 2).min(LONGEST_PAUSE);
    };
    let streams = collect(&drained);
    let Some(status) = status else {
        let [stdout, stderr] = streams.map(|stream| match stream {
            Collected::Read(captured) => captured,
            Collected::Failed(_) | Collected::Open => Captured::default(),
        });
        return Err(RunError::Deadline {
            deadline: limits.deadline,
            stdout,
            stderr,
        });
    };
    let mut read = [Stream::Stdout, Stream::Stderr]
        .into_iter()
        .zip(streams)
        .map(|(stream, collected)| match collected {
            Collected::Read(captured) => Ok(captured),
            Collected::Failed(error) => Err(RunError::Io(
                match stream {
                    Stream::Stdout => "read the standard output",
                    Stream::Stderr => "read the standard error",
                },
                error,
            )),
            Collected::Open => Err(RunError::Open(stream.name())),
        });
    let stdout = read
        .next()
        .unwrap_or(Err(RunError::Open("standard output")))?;
    let stderr = read
        .next()
        .unwrap_or(Err(RunError::Open("standard error")))?;
    Ok(Ended {
        status,
        stdout,
        stderr,
    })
}

/// What became of the reader of one stream.
#[derive(Debug)]
enum Collected {
    Read(Captured),
    Failed(io::Error),
    /// The reader did not end within [`DRAIN_GRACE`].
    Open,
}

/// The two readers' results, standard output first, each waited for at most
/// until [`DRAIN_GRACE`] after the child ended.
fn collect(drained: &mpsc::Receiver<(Stream, io::Result<Captured>)>) -> [Collected; 2] {
    let mut streams = [Collected::Open, Collected::Open];
    let until = Instant::now() + DRAIN_GRACE;
    for _ in 0..2 {
        let left = until.saturating_duration_since(Instant::now());
        let Ok((stream, result)) = drained.recv_timeout(left) else {
            break;
        };
        let collected = match result {
            Ok(captured) => Collected::Read(captured),
            Err(error) => Collected::Failed(error),
        };
        let [stdout, stderr] = &mut streams;
        *match stream {
            Stream::Stdout => stdout,
            Stream::Stderr => stderr,
        } = collected;
    }
    streams
}

/// Reads `pipe` to its end, keeping its first `capture` bytes.
fn drain(mut pipe: impl Read, capture: usize) -> io::Result<Captured> {
    let mut captured = Captured::default();
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = match pipe.read(&mut buffer) {
            Ok(0) => return Ok(captured),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        let chunk = buffer.get(..read).unwrap_or_default();
        let room = capture.saturating_sub(captured.bytes.len());
        let kept = chunk.get(..room.min(chunk.len())).unwrap_or_default();
        captured.bytes.extend_from_slice(kept);
        let dropped = u64::try_from(chunk.len() - kept.len()).unwrap_or(u64::MAX);
        captured.dropped = captured.dropped.saturating_add(dropped);
    }
}
