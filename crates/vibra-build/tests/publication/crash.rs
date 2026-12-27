//! Interruption: a writer stopped right after each of its operations, and
//! what a fresh process then reads (05 "Commit and recovery" and its
//! interruption table; the writer interruption cases of the step's evidence).
//!
//! The writer is another process that ends inside the publisher, with no
//! unwinding and no cleanup. It reports the operation before it ends, and a
//! writer that ended anywhere else fails the test. The tests assert nothing
//! about power loss.

use super::*;

/// Stops a writer from `start` after each operation of its attempt in turn.
///
/// Until the rename of the current record a reader is given what it was
/// given before the attempt, and from that rename on the new pair. A new
/// pair that is damaged afterwards gives the old one again, or none. A retry
/// publishes a fresh generation, and leaves what the stopped writer staged
/// as it was.
fn interrupted(start: Start) {
    let events = undisturbed(start);
    let point = position(&events, "current.renamed");
    let mut stops = (0, 0);
    for (index, event) in events.iter().enumerate() {
        if event.starts_with("before.") {
            continue;
        }
        let stop = format!("{event}#{}", occurrence(&events, index));
        let context = format!("{start:?} stopped after {stop}");
        let project = Project::new(start.label());
        let attempt = start.prepare(&project);
        let ended = ran(&mut attempting(&project, &attempt, Some(&stop)));
        assert_eq!(ended.status, Some(CRASHED), "{context}: {}", ended.shown);
        let told = ended.report.contains(&format!("at {stop}"));
        assert!(told, "{context}: {}", ended.shown);

        let pair = named(attempt.pair);
        let new = Some(Seen::of(&attempt.name, &pair));
        let published = index >= point;
        if published {
            stops.1 += 1;
        } else {
            stops.0 += 1;
        }
        let now = if published { &new } else { &attempt.old };
        assert_eq!(observed(&project).as_ref(), now.as_ref(), "{context}");
        if published {
            let manifest = project.manifest(&attempt.name);
            put(&manifest, GARBAGE);
            let read = project.reads(&context);
            assert_eq!(read, attempt.old, "{context}: damaged");
            put(&manifest, &pair.manifest);
            let read = project.reads(&context);
            assert_eq!(read, new, "{context}: repaired");
        }

        // What the writer staged: an abandoned stage, or the pair it
        // selected. A retry neither adopts nor removes it.
        let stage = project.generation(&attempt.name);
        let staged = snapshot(&stage);
        let retry = retried(&project, &attempt, &context);
        assert_ne!(retry, attempt.name, "{context}: a fresh generation");
        assert_eq!(snapshot(&stage), staged, "{context}: the stage");
        start.settled(&project, published, &context);
        project.outside_is_intact();
    }
    let expected = match start {
        Start::Empty => (20, 6),
        Start::Current => (19, 6),
        Start::Damaged => (14, 6),
        Start::Displacing => (24, 14),
    };
    assert_eq!(stops, expected, "{start:?}: stops before and from rename");
}

#[test]
fn a_first_build_stopped_after_each_operation_recovers() {
    interrupted(Start::Empty);
}

#[test]
fn a_replacement_stopped_after_each_operation_recovers() {
    interrupted(Start::Current);
}

#[test]
fn a_recovery_stopped_after_each_operation_recovers() {
    interrupted(Start::Damaged);
}

#[test]
fn a_retiring_replacement_stopped_after_each_operation_recovers() {
    interrupted(Start::Displacing);
}
