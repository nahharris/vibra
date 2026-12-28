//! Retirement: a displaced pair stays for its readers and is removed after
//! the last of them, and its record authorizes a removal and never a
//! selection (05 "Build publication"; the first point of the step's
//! "Coordination and failed operations").
//!
//! The readers here are of this process. `contention.rs` repeats the first
//! case with readers in other processes, and stops one of them.

use super::*;

#[test]
fn a_retired_pair_stays_until_its_last_reader_releases_it() {
    let project = Project::new("two-readers");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    let slot = project.slot();
    let one = slot.read(None).unwrap().unwrap();
    let two = slot.read(None).unwrap().unwrap();
    let held = Seen::of(&g(1), &a);
    let new = Some(Seen::of(&g(3), &a));
    project.publishes(&b, 2);
    let none = retirements(&project.directory());
    assert!(none.is_empty(), "a previous pair is not retired");
    project.publishes(&a, 3);

    // The third selection of the contract over the second, and the first
    // as the record of its retirement.
    assert_eq!(contents(&project.current()), fixture("third.vibon"));
    assert_eq!(contents(&project.previous()), fixture("second.vibon"));
    assert_eq!(contents(&project.retired(&g(1))), fixture("first.vibon"));
    let mut kept = settled_names(&[1, 2, 3], true);
    kept.push(format!("retired-{}.vibon", g(1)));
    kept.sort();
    assert_eq!(names(&project.directory()), kept);

    // Both readers read their pair through the paths they were given, and
    // no fresh request is given it.
    assert_eq!(one.executable(), project.executable(&g(1)));
    assert_eq!(Seen::at(one.executable()), held);
    assert_eq!(Seen::at(two.executable()), held);
    assert_eq!(requested(&project, &g(1)), None);
    assert_eq!(asked(&project, Some(&g(1))), Ok(None));
    assert_eq!(project.reads("retired"), new);
    assert_eq!(names(&project.directory()), kept, "after a reader");

    one.release().unwrap();
    assert_eq!(Seen::at(two.executable()), held, "the other reader");
    assert_eq!(names(&project.directory()), kept, "one reader is left");
    two.release().unwrap();

    // Only C and B: the same bytes in another generation are not removed.
    assert_eq!(names(&project.directory()), settled_names(&[2, 3], true));
    assert_eq!(project.reads("released"), new);
    project.outside_is_intact();
}

#[test]
fn a_dropped_reader_releases_its_pair() {
    let (project, reader) = retired("dropped");
    assert!(project.generation(&g(1)).is_dir(), "kept for its reader");
    drop(reader);
    assert_eq!(names(&project.directory()), settled_names(&[2, 3], true));
}

#[test]
fn a_damaged_selection_defers_the_removal_and_a_retired_pair_is_no_fallback() {
    let (project, reader) = retired("deferred");
    let (a, b) = (first(), second());
    let current = contents(&project.current());
    let previous = contents(&project.previous());
    let listing = names(&project.directory());
    let displaced = Seen::of(&g(1), &a);
    let fallback = Some(Seen::of(&g(2), &b));

    // The retired pair is whole and has its record. A damaged current
    // record gives the previous pair, and two damaged records give none.
    put(&project.current(), GARBAGE);
    assert_eq!(project.reads("damaged current"), fallback);
    assert_eq!(requested(&project, &g(1)), None);
    put(&project.previous(), GARBAGE);
    assert_eq!(project.reads("both damaged"), None);
    assert_eq!(asked(&project, None), Ok(None));

    // The release removes nothing while a selection is damaged.
    reader.release().unwrap();
    assert_eq!(names(&project.directory()), listing);
    assert_eq!(Seen::at(&project.executable(&g(1))), displaced);

    // Only the selections that verify come back, and the next writer
    // finishes the retirement.
    put(&project.previous(), &previous);
    put(&project.current(), &current);
    assert_eq!(project.reads("restored"), Some(Seen::of(&g(3), &a)));
    project.publishes(&b, 4);
    assert_eq!(names(&project.directory()), settled_names(&[3, 4], true));
}

#[test]
fn a_retirement_record_of_a_pair_that_is_still_previous_removes_only_the_record() {
    let project = Project::new("still-previous");
    let attempt = Start::Displacing.prepare(&project);
    // The writer stops between the record of the retirement and the
    // rotation that would displace the pair.
    let run = || attempted(&project, &attempt);
    let (result, fired) = failing("before.previous.staged", 1, run);
    assert!(fired, "the rotation is announced");
    refused(result, FILE_FAILED, "the stopped writer");
    assert_eq!(contents(&project.retired(&g(1))), fixture("first.vibon"));
    assert_eq!(contents(&project.previous()), fixture("first.vibon"));

    // The pair is still selected: it is given by its name, and its release
    // removes the record, which is not true yet, and nothing else.
    let a = Seen::of(&g(1), &first());
    assert_eq!(project.reads("still previous"), attempt.old);
    assert_eq!(requested(&project, &g(1)), Some(a.clone()));
    assert!(retirements(&project.directory()).is_empty());
    let kept = settled_names(&[1, 2, 3], true);
    assert_eq!(names(&project.directory()), kept, "with the stage");
    assert_eq!(Seen::at(&project.executable(&g(1))), a);
    retried(&project, &attempt, "still previous");
    Start::Displacing.settled(&project, false, "still previous");
}

#[test]
fn a_crash_before_displacement_cannot_authorize_removing_a_damaged_pair() {
    for fault in ["manifest", "program", "missing-program"] {
        let project = Project::new(fault);
        let attempt = Start::Displacing.prepare(&project);
        let point = "retired.reopened#1";
        let ended = ran(&mut attempting(&project, &attempt, Some(point)));
        assert_eq!(ended.status, Some(CRASHED), "{}", ended.shown);
        assert!(ended.report.contains(&format!("at {point}")));
        let name = g(1);
        let record = project.retired(&name);
        assert_eq!(contents(&record), fixture("first.vibon"));
        assert_eq!(contents(&record), contents(&project.previous()));

        let program = project.executable(&name);
        match fault {
            "manifest" => put(&project.manifest(&name), GARBAGE),
            "program" => put(&program, GARBAGE),
            _ => erase(&program),
        }
        let directory = project.generation(&name);
        let remaining = snapshot(&directory);
        let b = Seen::of(&g(2), &second());
        assert_eq!(observed(&project), Some(b.clone()));
        project.publishes(&first(), 4);
        assert!(!record.exists(), "{fault}");
        assert_eq!(snapshot(&directory), remaining, "{fault}");
        assert_eq!(requested(&project, &g(2)), Some(b));
        project.publishes(&second(), 5);
        assert_eq!(snapshot(&directory), remaining, "{fault}");
        assert_eq!(requested(&project, &name), None);
        assert_eq!(observed(&project), Some(Seen::of(&g(5), &second())));
    }
}

#[test]
fn cancelling_an_interrupted_retirement_still_checks_files_and_records() {
    let project = replaced("cancel-retirement");
    let name = g(1);
    let record = project.retired(&name);
    let previous = contents(&project.previous());
    let current = contents(&project.current());
    let extra = project.generation(&name).join("extra.txt");
    put(&record, &previous);
    put(&extra, OUTSIDE);
    let result = project.publish(&first(), None);
    refused(result, FILE_FAILED, "extra entry");
    assert_eq!(contents(&record), previous);
    assert_eq!(contents(&extra), OUTSIDE);
    erase(&extra);

    let canonical = selection(&name, &first());
    assert_eq!(previous, canonical.as_bytes());
    for (row, text) in malformed_records(&canonical) {
        assert_ne!(text, canonical, "{row}");
        put(&record, text.as_bytes());
        refused(project.publish(&first(), None), FILE_FAILED, row);
        assert_eq!(contents(&record), text.as_bytes(), "{row}");
        assert_eq!(contents(&project.previous()), previous);
        assert_eq!(contents(&project.current()), current);
        assert_eq!(
            Seen::at(&project.executable(&name)),
            Seen::of(&name, &first())
        );
    }

    let conflict = selection(&name, &repinned());
    put(&record, conflict.as_bytes());
    let result = project.publish(&first(), None);
    refused(result, FILE_FAILED, "different record");
    assert_eq!(contents(&record), conflict.as_bytes());
    assert_eq!(contents(&project.previous()), previous);
    assert_eq!(contents(&project.current()), current);
    put(&record, &previous);
    project.publishes(&first(), 3);
    assert!(!record.exists());
}

#[test]
fn a_retirement_record_of_a_selected_generation_removes_no_pair() {
    let project = replaced("selected-record");
    let (a, b) = (first(), second());
    let current = Seen::of(&g(2), &b);
    // A record that names the current generation, with its true digests.
    put(&project.retired(&g(2)), selection(&g(2), &b).as_bytes());
    assert_eq!(project.reads("current"), Some(current.clone()));
    assert!(project.retired(&g(2)).is_file(), "left for a writer");

    // The next writer makes the pair previous, and removes the record
    // with the one of the pair it displaced.
    project.publishes(&a, 3);
    assert_eq!(names(&project.directory()), settled_names(&[2, 3], true));
    assert_eq!(requested(&project, &g(2)), Some(current));
}

#[test]
fn a_retirement_record_that_is_not_true_of_its_pair_removes_nothing() {
    let project = replaced("false-record");
    let (a, b) = (first(), second());
    let (old, new) = (Seen::of(&g(1), &a), Seen::of(&g(2), &b));
    // A complete pair that no selection names: A's executable under
    // another manifest.
    unselected(&project);
    let name = stage_name();
    let stage = project.generation(&name);
    let staged = snapshot(&stage);
    let record = project.retired(&name);
    let rows = [
        ("another pair", selection(&name, &b).into_bytes()),
        ("another manifest", selection(&name, &a).into_bytes()),
        ("another generation", selection(&g(1), &a).into_bytes()),
        ("no record", GARBAGE.to_vec()),
    ];
    for (row, bytes) in rows {
        put(&record, &bytes);
        refused(project.publish(&a, None), FILE_FAILED, row);
        assert_eq!(contents(&record), bytes, "{row}");
        assert_eq!(snapshot(&stage), staged, "{row}");
        assert_eq!(project.reads(row), Some(new.clone()), "{row}");
        assert_eq!(Seen::at(&project.executable(&g(1))), old, "{row}");
    }

    // Without the record the writer publishes, and the pair stays.
    erase(&record);
    project.publishes(&a, 3);
    assert_eq!(project.reads("removed"), Some(Seen::of(&g(3), &a)));
    assert_eq!(snapshot(&stage), staged);
}

#[test]
fn a_third_entry_in_a_retired_generation_stops_its_removal() {
    let (project, reader) = retired("retired-entry");
    let (a, b) = (first(), second());
    let pair = project.generation(&g(1));
    let extra = pair.join("extra.txt");
    put(&extra, OUTSIDE);
    let whole = snapshot(&pair);
    let new = Some(Seen::of(&g(3), &a));

    // Neither the release nor the next writer removes any of it, and both
    // say so.
    refused(reader.release(), FILE_FAILED, "the release");
    assert_eq!(snapshot(&pair), whole);
    refused(project.publish(&b, None), FILE_FAILED, "the next writer");
    assert_eq!(snapshot(&pair), whole);
    assert_eq!(project.reads("stopped"), new);

    // Without the entry the writer publishes and finishes the retirement.
    erase(&extra);
    project.publishes(&b, 4);
    assert!(!pair.exists(), "the retired pair is removed");
    assert!(retirements(&project.directory()).is_empty());
    assert_eq!(project.reads("removed"), Some(Seen::of(&g(4), &b)));
}

#[test]
fn a_retired_name_stays_reserved_until_its_record_is_removed() {
    let project = Project::new("reserved");
    let attempt = Start::Displacing.prepare(&project);
    // The writer stops after it removed the directory of the retired
    // pair, with the record of the retirement still there.
    let run = || attempted(&project, &attempt);
    let (result, fired) = failing("before.generation.parent-synced", 1, run);
    assert!(fired, "the removal is announced");
    refused(result, FILE_FAILED, "the stopped writer");
    let pair = project.generation(&g(1));
    assert!(!pair.exists() && project.retired(&g(1)).is_file());
    let new = Some(Seen::of(&attempt.name, &named(attempt.pair)));
    assert_eq!(project.reads("stopped"), new);

    // The name is free in the directory, and no writer is given it.
    let result = project.publish(&second(), Some(&g(1)));
    refused(result, FILE_FAILED, "the reserved name");
    assert!(!pair.exists(), "nothing is staged under the name");
    assert_eq!(project.reads("reserved"), new);

    // Any later writer removes the record, and the name with it is free.
    retried(&project, &attempt, "reserved");
    assert!(!project.retired(&g(1)).exists());
    project.publishes(&second(), 1);
    assert_eq!(project.reads("free"), Some(Seen::of(&g(1), &second())));
}
