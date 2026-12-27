//! The reader can rely on the slot only while the objects it verified
//! still have the same names.

use super::*;

/// The crash and refusal sweeps discover their events from one good run.
/// Independently require each boundary in the publication table, so that
/// removing a hook cannot silently shrink the sweeps.
#[test]
fn each_publication_path_exposes_its_interruption_points_in_order() {
    use Start::{Current, Damaged, Displacing, Empty};

    for start in [Empty, Current, Damaged, Displacing] {
        let mut expected = Vec::new();
        if start == Empty {
            expected.extend(["root.created", "root.synced"]);
            expected.extend(["slot.created", "slot.synced"]);
        }
        expected.extend([
            "generation.created",
            "generation.synced",
            "executable.written",
            "executable.flushed",
            "manifest.written",
            "manifest.flushed",
            "pair.synced",
            "pair.verified",
            "budget.checked",
        ]);
        if start == Empty {
            expected.extend(["lock.created", "lock.synced"]);
        }
        expected.extend(["lock.opened", "lock.acquired", "writer.locked"]);
        if start == Displacing {
            expected.extend([
                "retired.staged",
                "retired.flushed",
                "retired.renamed",
                "retired.synced",
                "retired.reopened",
            ]);
        }
        if matches!(start, Current | Displacing) {
            expected.extend([
                "previous.staged",
                "previous.flushed",
                "previous.renamed",
                "previous.synced",
                "previous.reopened",
            ]);
        }
        expected.extend([
            "current.staged",
            "current.flushed",
            "current.renamed",
            "current.synced",
            "current.reopened",
            "writer.reopened",
        ]);
        if start == Displacing {
            expected.extend(REMOVAL);
        }
        expected.extend(["writer.cleaned", "writer.released"]);
        let events = undisturbed(start);
        let mut completed = Vec::new();
        for event in &events {
            if event.starts_with("before.") {
                continue;
            }
            if !matches!(event.as_str(), "writer.cleaned" | "writer.released") {
                let before = format!("before.{event}");
                assert!(position(&events, &before) < position(&events, event));
            }
            completed.push(event.as_str());
        }
        assert_eq!(completed, expected, "{start:?}");
    }
}

#[test]
fn a_pair_changed_during_selection_staging_cannot_replace_current() {
    let project = Project::new("staging-corruption");
    let attempt = Start::Current.prepare(&project);
    let manifest = project.manifest(&attempt.name);
    let damage = move || put(&manifest, GARBAGE);
    let (result, fired) = interfered(&project, &attempt, "current.flushed", damage);
    assert!(fired);
    assert_eq!(code(&result.unwrap_err()), INCOMPATIBLE);
    assert_eq!(project.reads("damaged stage"), attempt.old);
    assert_eq!(contents(&project.current()), contents(&project.previous()));
    retried(&project, &attempt, "restored");
}

#[test]
fn acquiring_the_manifest_hold_rechecks_the_verified_executable() {
    let project = replaced("reader-program-swap");
    let slot = project.slot();
    let program = project.executable(&g(2));
    let old = project.base.join("saved-program");
    let moved = Rc::new(Cell::new(None));
    let swapped = Rc::clone(&moved);
    let source = program.clone();
    let saved = old.clone();
    let guard = hooked(move |event| {
        if event == "reader.verified" {
            let replaced = renamed(&source, &saved);
            swapped.set(Some(replaced));
            if !replaced {
                return Ok(());
            }
            // Keep the bytes and permissions. The file identity alone
            // distinguishes this arrival from what the reader verified.
            put(&source, &contents(&saved));
            runnable(&source);
        }
        Ok(())
    });
    let result = slot.read(None);
    drop(guard);
    if moved
        .get()
        .expect("reader must reach the substitution point")
    {
        println!("Substituted the verified executable");
        assert_eq!(code(&result.unwrap_err()), FILE_FAILED);
        assert_eq!(contents(&program), contents(&old));
        erase(&program);
        assert!(renamed(&old, &program));
    } else {
        // Some filesystems prevent the rename while a handle is open.
        println!("NOT RUN: filesystem prevented executable substitution");
        let reader = result.unwrap().unwrap();
        assert_eq!(reader.executable(), program);
        reader.release().unwrap();
    }
    assert_eq!(project.reads("restored"), Some(Seen::of(&g(2), &second())));
}

#[test]
fn a_reader_releasing_a_hold_never_recreates_a_missing_lock() {
    let project = replaced("release-without-lock");
    let reader = project.slot().read(None).unwrap().unwrap();
    let saved = project.base.join("saved-lock");
    assert!(renamed(&project.lock(), &saved));
    assert_eq!(code(&reader.release().unwrap_err()), FILE_FAILED);
    assert!(!project.lock().exists());
    assert!(renamed(&saved, &project.lock()));
    assert_eq!(project.reads("restored"), Some(Seen::of(&g(2), &second())));
}
