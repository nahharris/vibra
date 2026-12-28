//! The random adapter: `random.generateBytes`, from the operating system's
//! generator.
//!
//! `docs/spec/06-runtime.md`, "Clocks and randomness": the call returns
//! exactly `count` bytes, or `unavailable` when there is no generator. The
//! broker reserved `count` against `inputBytes`, and compared it with the
//! caller's room, before this adapter is called, so the buffer it allocates
//! is one the caller can account.

use vibra_ir::authority::HostOk;

use super::{Answer, moved};
use crate::driver::{Measured, Operand, Progress};

/// During the first successful draw, getrandom 0.3.4 selects the system
/// call or retains an open /dev/urandom for subsequent draws. A descriptor
/// retained there must not make a later stream leaf appear available.
///
/// When all three streams are present, no reservation is needed.
/// Linux assigns the lowest unused number. Hold only vacancies among
/// 0, 1 and 2 for the duration of the probe. A file above them proves all
/// three occupied and is dropped immediately. Startup acquires one leaf
/// at a time. No stream is acquired while these reservations are live.
#[cfg(target_os = "linux")]
fn reserve_streams() -> Result<[Option<std::fs::File>; 3], String> {
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsFd, AsRawFd};

    // As in streams::duplicate, copies are above the standard streams.
    // Drop each copy before opening a file. A failed duplicate says nothing
    // about availability, so let the reservation determine the vacancies.
    if io::stdin().as_fd().try_clone_to_owned().is_ok()
        && io::stdout().as_fd().try_clone_to_owned().is_ok()
        && io::stderr().as_fd().try_clone_to_owned().is_ok()
    {
        return Ok([None, None, None]);
    }
    reserve_vacancies(|| File::open("/dev/null").map(|file| (file.as_raw_fd(), file)))
        .map_err(|error| {
            format!("cannot reserve closed streams while acquiring randomness: {error}")
        })
}

#[cfg(target_os = "linux")]
fn reserve_vacancies<T>(
    mut open: impl FnMut() -> std::io::Result<(i32, T)>,
) -> std::io::Result<[Option<T>; 3]> {
    const EMFILE: i32 = 24;
    let mut reserved = [None, None, None];
    for slot in &mut reserved {
        let (number, file) = match open() {
            Ok(pair) => pair,
            // No number is available under the process limit. Keep prior
            // reservations and let the descriptor-free system call proceed.
            Err(error) if error.raw_os_error() == Some(EMFILE) => break,
            Err(error) => return Err(error),
        };
        if number > 2 {
            break;
        }
        *slot = Some(file);
        if number == 2 {
            break;
        }
    }
    Ok(reserved)
}

/// Whether the operating system has a generator: one byte is drawn and
/// discarded. The failure's text when it has none.
pub(super) fn probe() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let _reserved = reserve_streams()?;
    let mut byte = [0_u8; 1];
    getrandom::fill(&mut byte)
        .map_err(|error| format!("the operating system has no random source: {error}"))
}

/// `random.generateBytes` with the operand `operand`.
pub(super) fn generate(operand: Operand<'_>) -> Answer {
    let Operand::Count(count) = operand else {
        return Answer::NotSubmitted("unsupported");
    };
    let Some(mut bytes) = usize::try_from(count).ok().and_then(|count| {
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(count).ok()?;
        bytes.resize(count, 0);
        Some(bytes)
    }) else {
        // Nothing was drawn: the operating system refused the bytes the
        // broker admitted, which is memory exhaustion (06 "Memory").
        return Answer::MemoryExhausted(Progress::NONE);
    };
    match getrandom::fill(&mut bytes) {
        Ok(()) => Answer::Ok(HostOk::Bytes(bytes), moved(count, 0)),
        // The generator may have produced part of the count before it failed.
        Err(_) => Answer::Err(
            "unavailable",
            Progress {
                input: Measured::Uncertain,
                output: Measured::Known(0),
            },
        ),
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::io;

    use super::reserve_vacancies;

    #[test]
    fn no_spare_descriptor_preserves_prior_reservations() {
        for first in [None, Some((0, 0)), Some((1, 1))] {
            let mut next = first;
            let held = reserve_vacancies(|| {
                next.take().ok_or_else(|| io::Error::from_raw_os_error(24))
            });
            assert_eq!(held.ok(), Some([first.map(|(_, fd)| fd), None, None]));
        }
    }

    #[test]
    fn only_missing_streams_are_reserved_until_the_probe_finishes() {
        for mask in 0_u8..8 {
            let holes = (0..3).filter(|number| mask & (1 << number) != 0);
            let mut numbers = holes.clone().chain([3]);
            let held = reserve_vacancies(|| {
                let number = numbers.next().ok_or(io::ErrorKind::UnexpectedEof)?;
                Ok((number, number))
            });
            assert!(held.is_ok());
            let found = held.into_iter().flatten().flatten();
            assert!(found.eq(holes));
        }
    }

    #[test]
    fn a_failed_reservation_releases_the_other_handles() {
        let owner = std::rc::Rc::new(());
        let mut next = Some((0, owner.clone()));
        let result = reserve_vacancies(|| {
            next.take()
                .ok_or_else(|| io::ErrorKind::PermissionDenied.into())
        });
        assert!(
            matches!(result, Err(error) if error.kind() == io::ErrorKind::PermissionDenied)
        );
        assert_eq!(std::rc::Rc::strong_count(&owner), 1);
    }
}
