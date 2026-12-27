//! Coordination between processes: a writer against a reader in
//! verification, two writers of one slot, and readers that keep a retired
//! pair, release it, die, or stop in the middle of its removal (the step's
//! "Coordination and failed operations").
//!
//! The other processes are children of the test. Each stands at a named
//! point until the test lets it go, and none waits without a deadline.

use super::*;

/// The longest a contending writer may take to give up: the bound of the
/// lock and a wide margin for a slow host.
const BOUND: Duration = Duration::from_secs(30);

/// Holds a contended attempt, begun at `began`, to its bound: a failed
/// file operation after a wait, and no path.
fn gives_up(result: Outcome<PathBuf>, began: Instant) {
    let waited = began.elapsed();
    refused(result, FILE_FAILED, "a contended writer");
    let least = Duration::from_millis(1500);
    assert!(waited >= least, "gave up after {waited:?}");
    assert!(waited < BOUND, "waited {waited:?}");
}

/// Starts the reading child `label`, and waits until it holds its
/// generation and no longer the slot.
fn holder(project: &Project, label: &str) -> Running {
    let mut command = child_of("read", project, label);
    command.env(HOLD, "1");
    let mut running = started(&mut command);
    running.reaches(&mark(project, label, "held"));
    running
}

/// Tells the reading child `label` to release its generation, and holds it
/// to an orderly end: it read `seen` at first, and again through the same
/// path right before the release.
fn releases(project: &Project, label: &str, running: &mut Running, seen: &Seen) {
    signal(&mark(project, label, "release"));
    let ended = running.ended();
    assert_eq!(ended.status, Some(0), "{}", ended.shown);
    let given = stated(&ended.report, "pair ");
    assert_eq!(given.as_ref(), Some(seen), "{}", ended.shown);
    let again = stated(&ended.report, "again ");
    assert_eq!(again.as_ref(), Some(seen), "{}", ended.shown);
    let released = ended.report.iter().any(|line| line == "released");
    assert!(released, "{}", ended.shown);
}

/// Publishes the first pair as generation one of `project`, starts a
/// writing child that publishes the second pair as generation two, and
/// waits until it stands at its final reopen: its selection is installed
/// and it holds the slot.
fn held_writer(project: &Project) -> Running {
    project.publishes(&first(), 1);
    let mut command = child_of("publish", project, "first");
    let pause = "writer.reopened#1";
    command
        .env(PAIR, "second")
        .env(NAME, g(2))
        .env(PAUSE, pause);
    let mut running = started(&mut command);
    running.reaches(&mark(project, "first", "paused"));
    running
}

/// A project whose first pair two reading children hold in generation one
/// while it is retired: B is previous in generation two, and A's bytes are
/// current in generation three.
fn two_holders(label: &str) -> (Project, Running, Running) {
    let project = Project::new(label);
    project.publishes(&first(), 1);
    let one = holder(&project, "one");
    let two = holder(&project, "two");
    project.publishes(&second(), 2);
    project.publishes(&first(), 3);
    assert_eq!(contents(&project.retired(&g(1))), fixture("first.vibon"));

    // No fresh request is given the retired pair while both read it, and a
    // fresh reader is given the new one.
    assert_eq!(asked(&project, Some(&g(1))), Ok(None));
    let new = Seen::of(&g(3), &first());
    assert_eq!(asked(&project, None), Ok(Some(new)));
    (project, one, two)
}

#[test]
fn a_writer_gives_up_within_its_bound_while_a_reader_verifies() {
    let project = Project::new("reader-verifies");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    let held = Seen::of(&g(1), &a);
    let mut command = child_of("read", &project, "reader");
    command.env(HOLD, "1").env(PAUSE, "reader.verified#1");
    let mut reader = started(&mut command);
    reader.reaches(&mark(&project, "reader", "paused"));

    // The reader holds the slot: the writer stages its pair, waits, and
    // installs nothing.
    let began = Instant::now();
    gives_up(project.publish(&b, Some(&g(2))), began);
    assert_eq!(contents(&project.current()), fixture("first.vibon"));
    assert!(!project.previous().exists(), "nothing was rotated");
    assert_eq!(Seen::at(&project.executable(&g(2))), Seen::of(&g(2), &b));

    // The reader goes on to hold its generation and lets the slot go. A
    // writer then publishes, and the reader's pair stays where it is.
    signal(&mark(&project, "reader", "resume"));
    reader.reaches(&mark(&project, "reader", "held"));
    project.publishes(&b, 3);
    assert_eq!(project.reads("published"), Some(Seen::of(&g(3), &b)));
    assert_eq!(Seen::at(&project.executable(&g(1))), held);
    releases(&project, "reader", &mut reader, &held);

    // The previous pair, the stage of the refused attempt, and the current
    // pair.
    let kept = settled_names(&[1, 2, 3], true);
    assert_eq!(names(&project.directory()), kept);
}

#[test]
fn a_release_timeout_drops_the_hold_and_a_dead_reader_releases_the_slot() {
    let (project, retired_reader) = retired("release-timeout");
    let mut command = child_of("read", &project, "verifier");
    command.env(PAUSE, "reader.verified#1");
    let mut verifier = started(&mut command);
    verifier.reaches(&mark(&project, "verifier", "paused"));

    // Release drops the older manifest lock before it requests the slot.
    // The verifier still holds that slot shared, so cleanup must time out.
    let began = Instant::now();
    let result = retired_reader.release();
    refused(result, FILE_FAILED, "release under contention");
    let waited = began.elapsed();
    assert!(waited >= Duration::from_millis(1500) && waited < BOUND);
    assert!(project.retired(&g(1)).is_file());
    let held = Seen::of(&g(1), &first());
    assert_eq!(Seen::at(&project.executable(&g(1))), held);

    // Death releases the shared slot lock. The next writer can take it
    // and retire both the previously deferred pair and its own displacement.
    verifier.stop();
    project.publishes(&second(), 4);
    assert_eq!(names(&project.directory()), settled_names(&[3, 4], true));
    assert_eq!(observed(&project), Some(Seen::of(&g(4), &second())));
}

#[test]
fn a_second_writer_installs_nothing_until_the_first_releases_the_slot() {
    let project = Project::new("two-writers");
    let (b, c) = (second(), repinned());
    let mut writer = held_writer(&project);
    let installed = selection(&g(2), &b);
    assert_eq!(contents(&project.current()), installed.as_bytes());

    // The first writer stands at its final reopen with the slot. The
    // second stages its pair in another generation and gives up.
    let began = Instant::now();
    gives_up(project.publish(&c, Some(&g(3))), began);
    assert_eq!(contents(&project.current()), installed.as_bytes());
    assert_eq!(contents(&project.previous()), fixture("first.vibon"));

    signal(&mark(&project, "first", "resume"));
    let ended = writer.ended();
    assert_eq!(ended.status, Some(0), "{}", ended.shown);
    assert_eq!(published(&ended), Some(project.executable(&g(2))));

    // The second writer again, in a generation of its own. Both paths hold
    // their pairs, and both records name them.
    let path = project.publishes(&c, 4);
    assert_eq!(Seen::at(&path), Seen::of(&g(4), &c));
    assert_eq!(Seen::at(&project.executable(&g(2))), Seen::of(&g(2), &b));
    let current = selection(&g(4), &c);
    assert_eq!(contents(&project.current()), current.as_bytes());
    assert_eq!(contents(&project.previous()), installed.as_bytes());
    // With the stage of the refused attempt between them.
    let kept = settled_names(&[2, 3, 4], true);
    assert_eq!(names(&project.directory()), kept);
    assert_eq!(project.reads("both"), Some(Seen::of(&g(4), &c)));
}

#[test]
fn two_writers_at_once_leave_selections_that_verify() {
    let project = Project::new("racing-writers");
    let (b, c) = (second(), repinned());
    let mut one = held_writer(&project);
    let mut command = child_of("publish", &project, "second");
    command.env(PAIR, "repinned").env(NAME, g(3));
    let mut two = started(&mut command);

    // The second writer stages its pair and then waits for the slot. It
    // acquires after the release or gives up at its bound: either is its
    // right, and neither leaves a selection that does not verify.
    thread::sleep(Duration::from_millis(300));
    signal(&mark(&project, "first", "resume"));
    let one = one.ended();
    let two = two.ended();
    assert_eq!(one.status, Some(0), "{}", one.shown);
    assert_eq!(two.status, Some(0), "{}", two.shown);
    assert_eq!(published(&one), Some(project.executable(&g(2))));
    let earlier = selection(&g(2), &b);
    match published(&two) {
        Some(path) => {
            assert_eq!(path, project.executable(&g(3)));
            let later = selection(&g(3), &c);
            assert_eq!(contents(&project.current()), later.as_bytes());
            assert_eq!(contents(&project.previous()), earlier.as_bytes());
            assert_eq!(project.reads("both"), Some(Seen::of(&g(3), &c)));
        }
        None => {
            let refusal = format!("refused {FILE_FAILED}");
            assert!(two.report.contains(&refusal), "{}", two.shown);
            assert_eq!(contents(&project.current()), earlier.as_bytes());
            assert_eq!(project.reads("one"), Some(Seen::of(&g(2), &b)));
        }
    }
    assert_eq!(Seen::at(&project.executable(&g(2))), Seen::of(&g(2), &b));
    assert_eq!(Seen::at(&project.executable(&g(3))), Seen::of(&g(3), &c));
}

#[test]
fn a_retired_pair_outlives_every_reader_but_the_last_in_other_processes() {
    let (project, mut one, mut two) = two_holders("two-processes");
    let held = Seen::of(&g(1), &first());
    releases(&project, "one", &mut one, &held);

    // The other reader still has the pair, which it reads again through
    // its path before it lets go.
    assert_eq!(Seen::at(&project.executable(&g(1))), held);
    assert!(project.retired(&g(1)).is_file(), "one reader is left");
    releases(&project, "two", &mut two, &held);

    // Only C and B.
    assert_eq!(names(&project.directory()), settled_names(&[2, 3], true));
    let new = Seen::of(&g(3), &first());
    assert_eq!(asked(&project, None), Ok(Some(new)));
}

#[test]
fn the_next_writer_removes_the_pair_of_a_reader_that_died() {
    let (project, mut one, mut two) = two_holders("dead-reader");
    let held = Seen::of(&g(1), &first());
    releases(&project, "one", &mut one, &held);
    two.stop();

    // Nobody ran the removal: the pair and its record are still there,
    // and still no request is given the pair.
    assert_eq!(Seen::at(&project.executable(&g(1))), held);
    assert!(project.retired(&g(1)).is_file(), "nothing was removed");
    assert_eq!(asked(&project, Some(&g(1))), Ok(None));

    project.publishes(&second(), 4);
    assert_eq!(names(&project.directory()), settled_names(&[3, 4], true));
}

#[test]
fn a_release_stopped_after_each_removal_is_finished_by_the_next_writer() {
    let (a, b) = (first(), second());
    let (previous, current) = (Seen::of(&g(2), &b), Seen::of(&g(3), &a));
    for event in REMOVAL {
        let stop = format!("{event}#1");
        let project = Project::new("release-stops");
        project.publishes(&a, 1);
        let mut command = child_of("read", &project, "reader");
        command.env(HOLD, "1").env(CRASH, &stop);
        let mut reader = started(&mut command);
        reader.reaches(&mark(&project, "reader", "held"));
        project.publishes(&b, 2);
        project.publishes(&a, 3);

        // The reader ends in the middle of the removal of its pair, with
        // no unwinding.
        signal(&mark(&project, "reader", "release"));
        let ended = reader.ended();
        assert_eq!(ended.status, Some(CRASHED), "{stop}: {}", ended.shown);
        let told = ended.report.contains(&format!("at {stop}"));
        assert!(told, "{stop}: {}", ended.shown);

        // What is left of the retired pair is never given again: not by
        // its name, and not as the fallback of a damaged selection.
        assert_eq!(asked(&project, None), Ok(Some(current.clone())), "{stop}");
        assert_eq!(asked(&project, Some(&g(1))), Ok(None), "{stop}");
        let record = contents(&project.current());
        put(&project.current(), GARBAGE);
        assert_eq!(project.reads(&stop), Some(previous.clone()), "{stop}");
        put(&project.previous(), GARBAGE);
        assert_eq!(project.reads(&stop), None, "{stop}");
        put(&project.previous(), &fixture("second.vibon"));
        put(&project.current(), &record);

        // The next writer finishes the removal.
        project.publishes(&b, 4);
        assert_eq!(names(&project.directory()), settled_names(&[3, 4], true));
    }
}
