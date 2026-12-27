//! Writers: what a publication leaves, and what it refuses with every
//! arrival left as it came (05 "Build publication"; the step's "Fixture and
//! observation" and "Coordination and failed operations").

use super::*;

/// The triple of the other platform a test publishes for.
const LINUX: &str = "x86_64-unknown-linux-gnu";

/// Where an entry stands in the way of the output root of `project`, or of
/// its slot when `inner`.
fn obstacle(project: &Project, inner: bool) -> PathBuf {
    let output = project.root.join(".vibra-build");
    if !inner {
        return output;
    }
    make_dir(&output);
    output.join(KEY)
}

#[test]
fn the_fixed_pairs_are_the_vectors_of_the_contract() {
    let (a, b) = (first(), second());
    assert!(verifies(&a) && verifies(&b) && verifies(&repinned()));
    assert_ne!(a.executable, b.executable);
    assert_eq!(selection(&g(1), &a).as_bytes(), fixture("first.vibon"));
    assert_eq!(selection(&g(2), &b).as_bytes(), fixture("second.vibon"));
    assert_eq!(selection(&g(3), &a).as_bytes(), fixture("third.vibon"));
    let key = format!("vibraBuildSlotV1\0{TARGET}\0{TRIPLE}");
    assert_eq!(format!("{:x}", Sha256::digest(key.as_bytes())), KEY);
}

#[test]
fn a_first_publication_leaves_one_pair_and_its_selection() {
    let project = Project::new("first");
    let pair = first();
    let slot = project.slot();
    assert_eq!(slot.path(), project.directory());
    assert!(names(&project.root).is_empty(), "a slot creates nothing");
    assert_eq!(project.reads("empty"), None);
    assert!(names(&project.root).is_empty(), "a reader creates nothing");

    force_generation(&g(1));
    let (result, shown) = budgeted(&slot, &pair);
    let path = result.unwrap();
    assert_eq!(path, project.executable(&g(1)));
    assert_eq!(shown.as_ref(), Some(&path), "the budget sees the output");

    assert_eq!(names(&project.root), [".vibra-build"]);
    assert_eq!(names(&project.root.join(".vibra-build")), [KEY]);
    assert_eq!(names(&project.directory()), settled_names(&[1], false));
    let files = ["program.build.vibon", "program.exe"];
    assert_eq!(names(&project.generation(&g(1))), files);
    assert_eq!(contents(&path), pair.executable);
    assert_eq!(contents(&project.manifest(&g(1))), pair.manifest);
    assert_eq!(contents(&project.current()), fixture("first.vibon"));
    assert!(contents(&project.lock()).is_empty());
    assert!(owner_executes(&path), "the owner may execute the program");
    assert_eq!(project.reads("first"), Some(Seen::of(&g(1), &pair)));
    project.outside_is_intact();
}

#[test]
fn a_replacement_keeps_one_previous_pair_and_removes_the_one_before() {
    let project = Project::new("replace");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    project.publishes(&b, 2);
    assert_eq!(names(&project.directory()), settled_names(&[1, 2], true));
    assert_eq!(contents(&project.current()), fixture("second.vibon"));
    assert_eq!(contents(&project.previous()), fixture("first.vibon"));
    assert_eq!(project.reads("second"), Some(Seen::of(&g(2), &b)));
    assert_eq!(Seen::at(&project.executable(&g(1))), Seen::of(&g(1), &a));

    // The third selection of the contract: A's bytes in a generation of
    // their own. The pair before the previous one is retired and removed.
    project.publishes(&a, 3);
    assert_eq!(names(&project.directory()), settled_names(&[2, 3], true));
    assert_eq!(contents(&project.current()), fixture("third.vibon"));
    assert_eq!(contents(&project.previous()), fixture("second.vibon"));
    assert_eq!(project.reads("third"), Some(Seen::of(&g(3), &a)));
    assert_eq!(requested(&project, &g(2)), Some(Seen::of(&g(2), &b)));
    assert_eq!(requested(&project, &g(1)), None);
    project.outside_is_intact();
}

#[test]
fn every_publication_takes_a_fresh_generation_name() {
    let project = Project::new("fresh");
    let pair = first();
    let lower = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
    let mut seen = Vec::new();
    for _ in 0..4 {
        let path = project.publish(&pair, None).unwrap();
        project.holds(&path);
        let name = generation_of(&path);
        let digits = name.strip_prefix('g').unwrap();
        assert!(digits.len() == 32 && digits.bytes().all(lower), "{name}");
        assert!(!seen.contains(&name), "{name} repeats");
        assert_eq!(project.reads("fresh"), Some(Seen::of(&name, &pair)));
        seen.push(name);
    }
    // The same bytes each time, and still only the last two generations.
    let mut kept = settled_names(&[], true);
    kept.extend(seen.iter().skip(2).cloned());
    kept.sort();
    assert_eq!(names(&project.directory()), kept);
}

#[test]
fn a_refused_budget_selects_nothing() {
    for start in [Start::Empty, Start::Current] {
        let project = Project::new("budget");
        let attempt = start.prepare(&project);
        let pair = named(attempt.pair);
        let staged = Seen::of(&attempt.name, &pair);
        let slot = project.slot();
        force_generation(&attempt.name);
        let result = slot.publish_bytes(&pair.executable, &pair.manifest, |path| {
            // The whole pair is at the path the budget is shown, and no
            // writer holds the slot: a reader takes it and lets it go.
            assert_eq!(Seen::at(path), staged);
            assert_eq!(project.reads("in the budget"), attempt.old);
            Err(injected("budget"))
        });
        refused(result, FILE_FAILED, "a refused budget");
        assert_eq!(project.reads("budget"), attempt.old);
        assert_eq!(Seen::at(&project.executable(&attempt.name)), staged);
        let retry = retried(&project, &attempt, "budget");
        assert_ne!(retry, attempt.name, "a fresh generation");
        start.settled(&project, false, "budget");
    }
}

#[test]
fn a_pair_that_does_not_verify_is_refused_before_anything_is_created() {
    let (a, b) = (first(), second());
    let mixed = Pair {
        executable: a.executable.clone(),
        manifest: b.manifest.clone(),
    };
    let crossed = Pair {
        executable: b.executable.clone(),
        manifest: a.manifest.clone(),
    };
    let garbled = Pair {
        executable: a.executable.clone(),
        manifest: GARBAGE.to_vec(),
    };
    for pair in [mixed, crossed, garbled, for_linux()] {
        assert!(!verifies(&pair));
        let project = Project::new("unverified");
        refused(project.publish(&pair, None), INCOMPATIBLE, "a first build");
        assert!(names(&project.root).is_empty(), "nothing is created");

        project.publishes(&a, 1);
        let before = names(&project.directory());
        refused(project.publish(&pair, None), INCOMPATIBLE, "a replacement");
        assert_eq!(names(&project.directory()), before);
        assert_eq!(project.reads("unverified"), Some(Seen::of(&g(1), &a)));
    }
}

#[test]
fn a_slot_takes_only_pairs_of_its_own_target_and_platform() {
    let project = Project::new("other-slot");
    let pair = first();
    for (target, triple) in [("@other", TRIPLE), (TARGET, LINUX)] {
        let slot = Slot::new(&project.root, target, triple, &[]).unwrap();
        let result = slot.publish_bytes(&pair.executable, &pair.manifest, |_| Ok(()));
        refused(result, INCOMPATIBLE, target);
        assert!(names(&project.root).is_empty(), "nothing is created");
    }
    let result = Slot::new(&project.root, TARGET, "x86_64-pc-windows-gnu", &[]);
    refused(result, INCOMPATIBLE, "a triple outside the table");
    assert!(names(&project.root).is_empty(), "nothing is created");
}

#[test]
fn a_linux_pair_is_published_as_program_in_the_slot_of_its_triple() {
    let project = Project::new("linux");
    let pair = for_linux();
    let key = format!("vibraBuildSlotV1\0{TARGET}\0{LINUX}");
    let key = format!("{:x}", Sha256::digest(key.as_bytes()));
    assert_ne!(key, KEY);
    let output = project.root.join(".vibra-build");
    let directory = output.join(&key);
    let slot = Slot::new(&project.root, TARGET, LINUX, &[]).unwrap();
    assert_eq!(slot.path(), directory);

    force_generation(&g(1));
    let (result, shown) = budgeted(&slot, &pair);
    let path = result.unwrap();
    assert_eq!(path, directory.join(g(1)).join("program"));
    assert_eq!(shown.as_ref(), Some(&path));
    assert_eq!(contents(&path), pair.executable);
    assert!(owner_executes(&path), "the owner may execute the program");
    let reader = slot.read(None).unwrap().unwrap();
    assert_eq!(reader.executable(), path);
    reader.release().unwrap();

    // The other platform of the same binary has a slot of its own.
    assert_eq!(project.reads("the other platform"), None);
    assert_eq!(names(&output), [key]);
}

#[test]
fn an_output_root_that_overlaps_a_build_input_is_refused() {
    let project = Project::new("overlap");
    let root = &project.root;
    let output = root.join(".vibra-build");
    // The output root itself, a directory in it, a directory around it,
    // and another spelling of it on a host that folds case.
    let overlapping = [
        output.clone(),
        output.join(KEY),
        root.clone(),
        root.join(".VIBRA-BUILD").join("src"),
    ];
    for input in overlapping {
        let protected = [root.join("src"), input.clone()];
        let result = Slot::new(root, TARGET, TRIPLE, &protected);
        refused(result, FILE_FAILED, &input.display().to_string());
    }
    assert!(names(root).is_empty(), "nothing is created");

    let disjoint = [root.join("src"), root.join("deps").join("std")];
    let slot = Slot::new(root, TARGET, TRIPLE, &disjoint).unwrap();
    force_generation(&g(1));
    let (result, _) = budgeted(&slot, &first());
    assert_eq!(result.unwrap(), project.executable(&g(1)));
}

#[test]
fn a_relative_or_missing_project_root_is_refused() {
    let project = Project::new("roots");
    let relative = Slot::new(Path::new("project"), TARGET, TRIPLE, &[]);
    refused(relative, FILE_FAILED, "a relative root");
    let absent = project.root.join("absent");
    let none = Slot::new(&absent, TARGET, TRIPLE, &[]);
    refused(none, FILE_FAILED, "a missing root");
    let file = project.root.join("file");
    put(&file, OUTSIDE);
    let plain = Slot::new(&file, TARGET, TRIPLE, &[]);
    refused(plain, FILE_FAILED, "a file as the root");
    assert_eq!(names(&project.root), ["file"]);
    assert_eq!(contents(&file), OUTSIDE);
}

#[cfg(unix)]
#[test]
fn an_alias_of_the_project_root_is_refused() {
    let project = Project::new("alias");
    let alias = project.base.join("alias");
    std::os::unix::fs::symlink(&project.root, &alias).unwrap();
    let aliased = Slot::new(&alias, TARGET, TRIPLE, &[]);
    refused(aliased, FILE_FAILED, "an alias of the root");
    assert!(names(&project.root).is_empty(), "nothing is created");
}

#[cfg(unix)]
#[test]
fn a_link_where_an_output_directory_goes_is_never_followed() {
    for inner in [false, true] {
        let project = Project::new("linked-output");
        let elsewhere = project.base.join("elsewhere");
        make_dir(&elsewhere);
        let link = obstacle(&project, inner);
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
        refused(project.publish(&first(), None), FILE_FAILED, "a link");
        assert!(names(&elsewhere).is_empty(), "nothing goes through it");
        let read = project.selected();
        assert!(!matches!(read, Ok(Some(_))), "a pair: {read:?}");

        // Without the link the same publication is made.
        erase(&link);
        project.publish(&first(), None).unwrap();
        assert!(names(&elsewhere).is_empty(), "nothing went through it");
    }
}

#[test]
fn a_file_where_an_output_directory_goes_is_refused_and_kept() {
    for inner in [false, true] {
        let project = Project::new("file-output");
        let file = obstacle(&project, inner);
        put(&file, OUTSIDE);
        refused(project.publish(&first(), None), FILE_FAILED, "a file");
        assert_eq!(contents(&file), OUTSIDE);
        let read = project.selected();
        assert!(!matches!(read, Ok(Some(_))), "a pair: {read:?}");

        // Without the file the same publication is made.
        erase(&file);
        let path = project.publish(&first(), None).unwrap();
        let name = generation_of(&path);
        assert_eq!(project.reads("removed"), Some(Seen::of(&name, &first())));
    }
}

#[test]
fn a_directory_where_a_selection_goes_is_refused_and_kept() {
    let project = Project::new("selection-directory");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);
    let record = contents(&project.current());
    erase(&project.current());
    make_dir(&project.current());
    refused(project.publish(&b, None), FILE_FAILED, "a writer");
    refused(project.selected(), FILE_FAILED, "a reader");
    assert!(project.current().is_dir(), "the arrival is kept");
    assert!(!project.previous().exists(), "nothing was rotated");

    drop_dir(&project.current());
    put(&project.current(), &record);
    assert_eq!(project.reads("restored"), Some(Seen::of(&g(1), &a)));
    let path = project.publish(&b, None).unwrap();
    let name = generation_of(&path);
    assert_eq!(project.reads("retried"), Some(Seen::of(&name, &b)));
    assert_eq!(contents(&project.previous()), record);
}

#[test]
fn an_occupied_generation_name_is_never_reused() {
    let project = Project::new("occupied");
    let (a, b) = (first(), second());
    project.publishes(&a, 1);

    // Arrivals at the names the writer is told to use: a directory with a
    // file of its own, and a file.
    let arrival = project.generation(&g(2));
    make_dir(&arrival);
    put(&arrival.join("arrival.txt"), OUTSIDE);
    let own = [("arrival.txt".to_owned(), OUTSIDE.to_vec())];
    let result = project.publish(&b, Some(&g(2)));
    refused(result, FILE_FAILED, "a directory at the name");
    assert_eq!(snapshot(&arrival), own);
    let file = project.generation(&g(3));
    put(&file, OUTSIDE);
    let result = project.publish(&b, Some(&g(3)));
    refused(result, FILE_FAILED, "a file at the name");
    assert_eq!(contents(&file), OUTSIDE);
    assert_eq!(project.reads("occupied"), Some(Seen::of(&g(1), &a)));
    assert_eq!(contents(&project.current()), fixture("first.vibon"));
    assert!(!project.previous().exists(), "nothing was rotated");

    // The same pair with no name forced: a fresh generation, and both
    // arrivals as they came.
    let path = project.publish(&b, None).unwrap();
    let name = generation_of(&path);
    assert!(name != g(2) && name != g(3), "{name}");
    assert_eq!(project.reads("retried"), Some(Seen::of(&name, &b)));
    assert_eq!(snapshot(&arrival), own);
    assert_eq!(contents(&file), OUTSIDE);
    project.outside_is_intact();
}

#[test]
fn a_stage_changed_before_its_installation_is_refused() {
    for event in ["pair.synced", "writer.locked", "previous.reopened"] {
        let project = Project::new("changed-stage");
        let attempt = Start::Current.prepare(&project);
        // A valid manifest of the same executable, with other bytes.
        let manifest = project.manifest(&attempt.name);
        let other = repin(&named(attempt.pair).manifest);
        let change = move || put(&manifest, &other);
        let (result, done) = interfered(&project, &attempt, event, change);
        assert!(done, "{event} is announced");
        refused(result, INCOMPATIBLE, event);
        assert_eq!(project.reads(event), attempt.old, "{event}");
        retried(&project, &attempt, event);
        Start::Current.settled(&project, false, event);
    }
}

#[test]
fn a_pair_damaged_after_its_selection_is_not_the_output_of_the_attempt() {
    for start in [Start::Empty, Start::Current, Start::Damaged] {
        let project = Project::new("damaged-selection");
        let attempt = start.prepare(&project);
        let pair = named(attempt.pair);
        let manifest = project.manifest(&attempt.name);
        let target = manifest.clone();
        let damage = move || put(&target, GARBAGE);
        let point = "current.renamed";
        let (result, done) = interfered(&project, &attempt, point, damage);
        assert!(done, "{point} is announced");

        // The rename was made, and the attempt names no output: a reader
        // is given what it was given before.
        refused(result, INCOMPATIBLE, start.label());
        let record = selection(&attempt.name, &pair);
        assert_eq!(contents(&project.current()), record.as_bytes());
        assert_eq!(project.reads("damaged"), attempt.old, "{start:?}");

        // A later reader is given the new pair once it verifies.
        put(&manifest, &pair.manifest);
        let new = Some(Seen::of(&attempt.name, &pair));
        assert_eq!(project.reads("repaired"), new, "{start:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_stage_its_owner_may_not_execute_is_refused() {
    let project = Project::new("data-stage");
    let attempt = Start::Current.prepare(&project);
    let program = project.executable(&attempt.name);
    let clear = move || plain(&program);
    let (result, done) = interfered(&project, &attempt, "budget.checked", clear);
    assert!(done, "the budget is announced");
    refused(result, INCOMPATIBLE, "a data file");
    assert_eq!(project.reads("a data file"), attempt.old);
    retried(&project, &attempt, "a data file");
    Start::Current.settled(&project, false, "a data file");
}

#[test]
fn a_substituted_coordination_file_is_left_as_it_arrived() {
    let project = Project::new("substituted-lock");
    let attempt = Start::Current.prepare(&project);
    let lock = project.lock();
    let moved = project.directory().join("publish.lock.moved");
    let (from, to) = (lock.clone(), moved.clone());
    let swap = move || {
        // A host may refuse to move a file that is open.
        if renamed(&from, &to) {
            put(&from, b"");
        }
    };
    let (result, done) = interfered(&project, &attempt, "lock.opened", swap);
    assert!(done, "the lock is announced");
    if !moved.exists() {
        println!("NOT RUN: filesystem prevented lock substitution");
        // Nothing was substituted on this host: an ordinary publication.
        assert_eq!(result.unwrap(), project.executable(&attempt.name));
        return;
    }

    // The writer may take the arrival for the coordination file, which it
    // is, or refuse. It neither removes the arrival nor writes to it, and
    // the file it opened first is no stage of its own.
    println!("Substituted the coordination file");
    let new = Some(Seen::of(&attempt.name, &named(attempt.pair)));
    match result {
        Ok(path) => {
            assert_eq!(path, project.executable(&attempt.name));
            assert_eq!(project.reads("substituted"), new);
        }
        Err(error) => {
            assert_eq!(code(&error), FILE_FAILED, "{error}");
            assert_eq!(project.reads("substituted"), attempt.old);
        }
    }
    assert!(contents(&lock).is_empty(), "the arrival is as it came");
    assert!(contents(&moved).is_empty(), "the file it displaced too");
    retried(&project, &attempt, "after the substitution");
    assert!(lock.is_file() && moved.is_file());
    project.outside_is_intact();
}

#[test]
fn a_coordination_file_with_contents_is_refused_and_kept() {
    let project = Project::new("written-lock");
    let attempt = Start::Current.prepare(&project);
    put(&project.lock(), OUTSIDE);
    refused(attempted(&project, &attempt), FILE_FAILED, "a writer");
    refused(project.selected(), FILE_FAILED, "a reader");
    assert_eq!(asked(&project, None), Err(FILE_FAILED.to_owned()));
    assert_eq!(contents(&project.lock()), OUTSIDE);
    assert_eq!(contents(&project.current()), fixture("first.vibon"));

    // Without the fault the old pair is read and the attempt is made.
    put(&project.lock(), b"");
    assert_eq!(project.reads("emptied"), attempt.old);
    retried(&project, &attempt, "emptied");
    Start::Current.settled(&project, false, "emptied");
}

#[test]
fn a_substituted_output_root_is_neither_written_nor_removed() {
    let project = Project::new("substituted-root");
    let attempt = Start::Current.prepare(&project);
    let output = project.root.join(".vibra-build");
    let moved = project.root.join("moved-output");
    let arrival = output.join("arrival.txt");
    let (from, to, file) = (output.clone(), moved.clone(), arrival.clone());
    let swap = move || {
        // A host may refuse to move a directory that is held.
        if renamed(&from, &to) {
            make_dir(&from);
            put(&file, OUTSIDE);
        }
    };
    let (result, done) = interfered(&project, &attempt, "pair.verified", swap);
    assert!(done, "the verification is announced");
    if !moved.exists() {
        println!("NOT RUN: filesystem prevented output root substitution");
        // Nothing was substituted on this host: an ordinary publication.
        assert_eq!(result.unwrap(), project.executable(&attempt.name));
        return;
    }

    // The writer refuses. The arrival is as it came, and the directory the
    // writer staged in is whole where it was moved to.
    println!("Substituted the output root");
    refused(result, FILE_FAILED, "a substituted output root");
    assert_eq!(names(&output), ["arrival.txt"]);
    assert_eq!(contents(&arrival), OUTSIDE);
    let slot = moved.join(KEY);
    let staged = slot.join(&attempt.name).join("program.exe");
    let new = Seen::of(&attempt.name, &named(attempt.pair));
    assert_eq!(Seen::at(&staged), new);
    let record = slot.join("current.vibon");
    assert_eq!(contents(&record), fixture("first.vibon"));
    project.outside_is_intact();

    // Without the fault the old pair is read and the attempt is made.
    erase(&arrival);
    drop_dir(&output);
    assert!(renamed(&moved, &output), "the output root goes back");
    assert_eq!(project.reads("restored"), attempt.old);
    retried(&project, &attempt, "restored");
    Start::Current.settled(&project, false, "restored");
    project.outside_is_intact();
}
