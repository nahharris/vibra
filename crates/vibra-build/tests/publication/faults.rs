//! Failed operations with the process still alive: each operation of a
//! writer, of a reader and of a retirement fails in turn, and the observable
//! state is checked apart from what the command reported (the step's
//! "Coordination and failed operations").

use super::*;

/// Fails each operation of an attempt from `start` in turn.
///
/// The attempt reports the fault as a failed file operation and no path.
/// Whether the rename of the current record completed decides what a reader
/// is given, whatever the writer reported: before it the old pair, after it
/// the new one. A retry succeeds.
fn failed(start: Start) {
    let events = undisturbed(start);
    let point = position(&events, "current.renamed");
    let mut injected = 0;
    for (index, event) in events.iter().enumerate() {
        if !event.starts_with("before.") {
            continue;
        }
        let nth = occurrence(&events, index);
        let context = format!("{start:?} failing {event}#{nth}");
        let project = Project::new(start.label());
        let attempt = start.prepare(&project);
        let run = || attempted(&project, &attempt);
        let (result, fired) = failing(event, nth, run);
        assert!(fired, "{context}: not announced");
        injected += 1;
        let error = match result {
            Ok(path) => panic!("{context}: published {}", path.display()),
            Err(error) => error,
        };
        assert_eq!(code(&error), FILE_FAILED, "{context}: {error}");
        assert!(format!("{error:?}").contains(MARKER), "{context}: {error}");

        let new = Some(Seen::of(&attempt.name, &named(attempt.pair)));
        let published = index > point;
        let now = if published { &new } else { &attempt.old };
        assert_eq!(&project.reads(&context), now, "{context}");
        retried(&project, &attempt, &context);
        start.settled(&project, published, &context);
        project.outside_is_intact();
    }
    let expected = match start {
        Start::Empty => 24,
        Start::Current => 25,
        Start::Damaged => 20,
        Start::Displacing => 38,
    };
    assert_eq!(injected, expected, "{start:?}: injected failures");
}

#[test]
fn each_failed_operation_of_a_first_build_selects_nothing_or_the_new_pair() {
    failed(Start::Empty);
}

#[test]
fn each_failed_operation_of_a_replacement_keeps_the_old_pair_or_the_new() {
    failed(Start::Current);
}

#[test]
fn each_failed_operation_of_a_recovery_keeps_the_previous_pair_or_the_new() {
    failed(Start::Damaged);
}

#[test]
fn each_failed_operation_of_a_retiring_replacement_is_retried() {
    failed(Start::Displacing);
}

#[test]
fn a_failed_read_is_a_refusal_and_the_next_read_is_served() {
    let project = replaced("reader-faults");
    let (events, served) = {
        let (seen, events) = recorded(|| project.selected());
        (events, seen.unwrap())
    };
    assert_eq!(served, Some(Seen::of(&g(2), &second())));
    for wanted in ["lock.acquired", "reader.verified", "reader.held"] {
        position(&events, wanted);
    }
    for event in events.iter().filter(|event| event.starts_with("before.")) {
        let (result, fired) = failing(event, 1, || project.selected());
        assert!(fired, "{event} is announced again");
        let error = result.unwrap_err();
        assert_eq!(code(&error), FILE_FAILED, "{event}: {error}");
        assert_eq!(project.reads(event), served, "after {event}");
    }
    assert_eq!(names(&project.directory()), settled_names(&[1, 2], true));
}

#[test]
fn a_failed_release_leaves_the_cleanup_to_the_next_writer() {
    let project = Project::new("release-fails");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    let slot = project.slot();
    let reader = slot.read(None).unwrap().unwrap();
    project.publishes(&b, 2);
    project.publishes(&a, 3);
    let release = || reader.release();
    let (result, fired) = failing("before.executable.removed", 1, release);
    assert!(fired, "the release reached the removal");
    let error = result.unwrap_err();
    assert_eq!(code(&error), FILE_FAILED, "{error}");
    // Nothing was removed, and the record still authorizes the removal.
    let held = Seen::at(&project.executable(&g(1)));
    assert_eq!(held, Seen::of(&g(1), &a));
    assert!(project.retired(&g(1)).is_file());
    assert_eq!(project.reads("failed release"), Some(Seen::of(&g(3), &a)));
    project.publishes(&b, 4);
    assert_eq!(names(&project.directory()), settled_names(&[3, 4], true));
}
