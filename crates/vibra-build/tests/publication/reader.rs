//! Readers: the rows of the reader table of the step's evidence, and what a
//! request for one generation is given (05 "Build publication").
//!
//! Each row is read by a reader of this process and by a fresh process,
//! with a complete pair that no selection names beside the selections, at
//! the oldest and then at the newest modification time. A damaged row is
//! then restored, by just the record or the file that was changed, and read
//! again.

use std::time::SystemTime;

use super::*;

/// One day.
const DAY: Duration = Duration::from_secs(86_400);

/// A modification time before every file of a test, and one after.
fn ages() -> [SystemTime; 2] {
    let oldest = SystemTime::UNIX_EPOCH + DAY * 7300;
    [oldest, SystemTime::now() + DAY]
}

/// Gives both files of the unselected pair of `project` the modification
/// time `time`.
fn aged(project: &Project, time: SystemTime) {
    let name = stage_name();
    for path in [project.executable(&name), project.manifest(&name)] {
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    }
}

/// Holds what readers are given to `expected`. A reader changes nothing.
fn gives(project: &Project, expected: Option<&Seen>, row: &str) {
    unselected(project);
    let before = names(&project.directory());
    for time in ages() {
        aged(project, time);
        assert_eq!(project.reads(row).as_ref(), expected, "{row}");
        assert_eq!(asked(project, None), Ok(expected.cloned()), "{row}");
    }
    assert_eq!(names(&project.directory()), before, "{row}");
}

/// Holds readers to a refusal: a failed file operation, and no pair.
fn refuses(project: &Project, row: &str) {
    unselected(project);
    let before = names(&project.directory());
    for time in ages() {
        aged(project, time);
        refused(project.selected(), FILE_FAILED, row);
        assert_eq!(asked(project, None), Err(FILE_FAILED.to_owned()), "{row}");
    }
    assert_eq!(names(&project.directory()), before, "{row}");
}

/// Changes the file `path` to `bytes`, or removes it, and holds readers to
/// `damaged`; then restores just that file and holds them to `whole`.
fn mutated(
    project: &Project,
    path: &Path,
    bytes: Option<&[u8]>,
    damaged: Option<&Seen>,
    whole: &Seen,
    row: &str,
) {
    let original = contents(path);
    match bytes {
        Some(bytes) => put(path, bytes),
        None => erase(path),
    }
    gives(project, damaged, row);
    put(path, &original);
    if path.ends_with("program.exe") {
        runnable(path);
    }
    gives(project, Some(whole), &format!("{row}, restored"));
}

/// What a reader sees of the two pairs of [`replaced`]: A, which is
/// previous, and B, which is current.
fn vectors() -> (Seen, Seen) {
    (Seen::of(&g(1), &first()), Seen::of(&g(2), &second()))
}

/// Makes the file `path` impossible to open, and answers how to undo that;
/// nothing where this process opens it all the same.
#[cfg(unix)]
fn sealed(path: &Path) -> Option<Box<dyn FnOnce()>> {
    use std::os::unix::fs::PermissionsExt;

    let closed = std::fs::Permissions::from_mode(0o000);
    std::fs::set_permissions(path, closed).unwrap();
    if std::fs::File::open(path).is_ok() {
        plain(path);
        return None;
    }
    let path = path.to_owned();
    Some(Box::new(move || plain(&path)))
}

/// Makes the file `path` impossible to open, and answers how to undo that:
/// this process holds it and shares it with nobody.
#[cfg(windows)]
fn sealed(path: &Path) -> Option<Box<dyn FnOnce()>> {
    use std::os::windows::fs::OpenOptionsExt;

    let mut options = std::fs::OpenOptions::new();
    let file = options.read(true).share_mode(0).open(path).unwrap();
    Some(Box::new(move || drop(file)))
}

/// Makes the file `path` impossible to open, and answers how to undo that;
/// nothing on a host with no way to.
#[cfg(not(any(unix, windows)))]
fn sealed(_path: &Path) -> Option<Box<dyn FnOnce()>> {
    None
}

#[test]
fn a_project_with_no_selection_gives_no_pair() {
    // Nothing at all: a reader creates nothing.
    let project = Project::new("nothing");
    assert_eq!(project.reads("nothing"), None);
    assert_eq!(asked(&project, None), Ok(None));
    assert_eq!(requested(&project, &g(1)), None);
    assert!(names(&project.root).is_empty(), "a reader creates nothing");

    // A complete pair that no selection names: staging supplies none.
    std::fs::create_dir_all(project.directory()).unwrap();
    gives(&project, None, "absent, absent");
    assert_eq!(requested(&project, &stage_name()), None);
    assert_eq!(names(&project.directory()), [stage_name()]);
}

#[test]
fn a_damaged_first_selection_gives_no_pair() {
    let project = Project::new("first-damaged");
    project.publishes(&first(), 1);
    let whole = Seen::of(&g(1), &first());
    let current = project.current();
    let row = "damaged, absent";
    mutated(&project, &current, Some(GARBAGE), None, &whole, row);
    mutated(&project, &current, None, None, &whole, "removed, absent");
}

#[test]
fn the_current_selection_wins_and_the_previous_one_is_the_fallback() {
    let project = replaced("selections");
    let (old, new) = vectors();
    let one = selection(&g(1), &first());
    let two = selection(&g(2), &second());
    let (current, previous) = (project.current(), project.previous());
    gives(&project, Some(&new), "B, A");

    // The records the other way round: no order of the names elects a pair.
    put(&current, one.as_bytes());
    put(&previous, two.as_bytes());
    gives(&project, Some(&old), "A, B");
    put(&current, two.as_bytes());
    put(&previous, one.as_bytes());

    erase(&current);
    gives(&project, Some(&old), "absent, A");
    put(&current, two.as_bytes());

    put(&previous, GARBAGE);
    gives(&project, Some(&new), "B, damaged");
    put(&current, GARBAGE);
    gives(&project, None, "damaged, damaged");
    put(&previous, one.as_bytes());
    gives(&project, Some(&old), "damaged, A");
    put(&current, two.as_bytes());
    gives(&project, Some(&new), "restored");
}

#[test]
fn an_incomplete_or_mixed_current_pair_gives_the_previous_one() {
    let project = replaced("mixed-current");
    let (a, b) = (first(), second());
    let (old, new) = vectors();
    let program = project.executable(&g(2));
    let manifest = project.manifest(&g(2));
    // A valid manifest of B's executable under another linker pin. The
    // selection keeps the digest of the manifest it was made with.
    let pinned = Pair {
        executable: b.executable.clone(),
        manifest: repin(&b.manifest),
    };
    assert!(verifies(&pinned), "the other pin is a valid manifest");
    let rows = [
        ("B missing executable", &program, None),
        ("B missing manifest", &manifest, None),
        ("B with A's executable", &program, Some(&a.executable)),
        ("B with A's manifest", &manifest, Some(&a.manifest)),
        (
            "B with another linker pin",
            &manifest,
            Some(&pinned.manifest),
        ),
    ];
    for (row, path, bytes) in rows {
        let bytes = bytes.map(Vec::as_slice);
        mutated(&project, path, bytes, Some(&old), &new, row);
    }
}

#[test]
fn a_record_of_another_slot_or_with_a_path_in_its_name_is_damaged() {
    let project = replaced("foreign-record");
    let (old, new) = vectors();
    let record = selection(&g(2), &second());
    let name = g(2);
    // A name that would lead to B's own directory if it were walked.
    let walked = format!("../{KEY}/{name}");
    let nested = format!("{name}/.");
    let rows = [
        ("another target", record.replace(TARGET, "@other")),
        (
            "another triple",
            record.replace(TRIPLE, "x86_64-unknown-linux-gnu"),
        ),
        ("a parent in the name", record.replace(&name, &walked)),
        ("a directory in the name", record.replace(&name, &nested)),
        (
            "an upper case name",
            record.replace(&name, &name.to_uppercase()),
        ),
        ("a trailing space", format!("{record} ")),
        ("no final newline", record.trim_end().to_owned()),
    ];
    let current = project.current();
    for (row, text) in rows.into_iter().chain(malformed_records(&record)) {
        assert_ne!(text, record, "{row}");
        let bytes = Some(text.as_bytes());
        mutated(&project, &current, bytes, Some(&old), &new, row);
    }
}

#[test]
fn a_modified_previous_pair_is_no_fallback() {
    let project = replaced("modified-previous");
    let (old, new) = vectors();
    let record = contents(&project.current());
    put(&project.current(), GARBAGE);
    let program = project.executable(&g(1));
    let manifest = project.manifest(&g(1));
    let mut longer = first().executable;
    longer.push(0);
    let garbage = GARBAGE.to_vec();
    let rows = [
        (
            "damaged, A with a longer executable",
            &program,
            Some(&longer),
        ),
        (
            "damaged, A with a damaged manifest",
            &manifest,
            Some(&garbage),
        ),
        ("damaged, A with no manifest", &manifest, None),
        ("damaged, A with no executable", &program, None),
    ];
    for (row, path, bytes) in rows {
        let bytes = bytes.map(Vec::as_slice);
        mutated(&project, path, bytes, None, &old, row);
    }
    put(&project.current(), &record);
    gives(&project, Some(&new), "restored");
}

#[test]
fn an_inaccessible_file_of_the_current_pair_is_a_refusal() {
    let project = replaced("inaccessible");
    let (_, new) = vectors();
    let Some(undo) = sealed(&project.manifest(&g(2))) else {
        // This process opens what its permissions deny: nothing to inject.
        assert!(
            std::env::var_os("GITHUB_ACTIONS").is_none(),
            "the hosted refusal case needs an unprivileged runner"
        );
        return;
    };
    // The previous pair verifies, and a refusal elects no other pair.
    refuses(&project, "B with an inaccessible file, A");
    undo();
    gives(&project, Some(&new), "restored");
}

#[test]
fn a_second_link_to_a_file_of_the_current_pair_is_a_refusal() {
    let project = replaced("linked");
    let (_, new) = vectors();
    let link = project.base.join("link.vibon");
    std::fs::hard_link(project.manifest(&g(2)), &link).unwrap();
    refuses(&project, "B with a second link, A");
    erase(&link);
    gives(&project, Some(&new), "restored");
}

#[cfg(unix)]
#[test]
fn a_link_in_place_of_a_file_or_a_generation_is_a_refusal() {
    let project = replaced("links");
    let (_, new) = vectors();
    let aside = project.base.join("aside");
    let two = g(2);
    let paths = [
        project.manifest(&two),
        project.executable(&two),
        project.generation(&two),
        project.current(),
    ];
    for path in paths {
        let row = path.display().to_string();
        assert!(renamed(&path, &aside), "{row}");
        std::os::unix::fs::symlink(&aside, &path).unwrap();
        refuses(&project, &row);
        erase(&path);
        assert!(renamed(&aside, &path), "{row}");
        gives(&project, Some(&new), "restored");
    }
}

#[test]
fn a_third_entry_in_the_current_generation_is_a_refusal() {
    let project = replaced("third-entry");
    let (_, new) = vectors();
    let extra = project.generation(&g(2)).join("extra.txt");
    put(&extra, OUTSIDE);
    refuses(&project, "B with a third entry, A");
    assert_eq!(contents(&extra), OUTSIDE);
    erase(&extra);
    gives(&project, Some(&new), "restored");
}

#[cfg(unix)]
#[test]
fn a_current_program_its_owner_may_not_execute_gives_the_previous_pair() {
    let project = replaced("data-file");
    let (old, new) = vectors();
    let program = project.executable(&g(2));
    plain(&program);
    gives(&project, Some(&old), "B without the execute permission, A");
    runnable(&program);
    gives(&project, Some(&new), "restored");
}

#[test]
fn a_selection_without_its_coordination_file_is_a_refusal() {
    let project = Project::new("no-lock");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    erase(&project.lock());
    refuses(&project, "a selection and no lock");
    assert!(!project.lock().exists(), "a reader creates no lock");

    // A writer creates the file again, and readers are served.
    project.publishes(&b, 2);
    assert!(contents(&project.lock()).is_empty());
    gives(&project, Some(&Seen::of(&g(2), &b)), "locked again");
}

#[test]
fn a_requested_generation_is_given_only_while_a_selection_names_it() {
    let project = replaced("requested");
    let a = first();
    let (old, new) = vectors();
    unselected(&project);
    assert_eq!(requested(&project, &g(2)), Some(new.clone()));
    assert_eq!(requested(&project, &g(1)), Some(old.clone()));
    assert_eq!(asked(&project, Some(&g(1))), Ok(Some(old.clone())));
    for name in [g(3), stage_name(), format!("../{KEY}/{}", g(1))] {
        assert_eq!(requested(&project, &name), None, "{name}");
        assert_eq!(asked(&project, Some(&name)), Ok(None), "{name}");
    }

    // Under a damaged current record: the previous pair by its name, and
    // no other.
    let record = contents(&project.current());
    put(&project.current(), GARBAGE);
    assert_eq!(requested(&project, &g(1)), Some(old));
    assert_eq!(requested(&project, &g(2)), None);
    put(&project.current(), &record);

    // After a third publication no selection names the first generation.
    project.publishes(&a, 3);
    assert_eq!(requested(&project, &g(1)), None);
    assert_eq!(requested(&project, &g(2)), Some(new));
    assert_eq!(requested(&project, &g(3)), Some(Seen::of(&g(3), &a)));
}

#[test]
fn two_manifests_of_one_executable_are_two_pairs() {
    let project = Project::new("two-manifests");
    let (one, two) = (first(), repinned());
    assert_eq!(one.executable, two.executable);
    assert_ne!(one.manifest, two.manifest);
    project.publishes(&one, 1);
    project.publishes(&two, 2);
    let newer = Seen::of(&g(2), &two);
    gives(&project, Some(&newer), "the second manifest");

    // Each generation under the manifest of the other: its two files are a
    // valid pair, and not the one its selection recorded.
    put(&project.manifest(&g(1)), &two.manifest);
    put(&project.manifest(&g(2)), &one.manifest);
    gives(&project, None, "exchanged manifests");
    put(&project.manifest(&g(2)), &two.manifest);
    gives(&project, Some(&newer), "current restored");
    assert_eq!(requested(&project, &g(1)), None);
    put(&project.manifest(&g(1)), &one.manifest);
    assert_eq!(requested(&project, &g(1)), Some(Seen::of(&g(1), &one)));
}
