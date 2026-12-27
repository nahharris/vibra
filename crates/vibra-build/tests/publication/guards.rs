//! The reader can rely on the slot only while the objects it verified
//! still have the same names.

use super::*;

#[test]
fn acquiring_the_manifest_hold_rechecks_the_verified_executable() {
    let project = replaced("reader-program-swap");
    let slot = project.slot();
    let program = project.executable(&g(2));
    let old = project.base.join("saved-program");
    let moved = Rc::new(Cell::new(false));
    let swapped = Rc::clone(&moved);
    let source = program.clone();
    let saved = old.clone();
    let guard = hooked(move |event| {
        if event == "reader.verified" && renamed(&source, &saved) {
            // Keep the bytes and permissions. The file identity alone
            // distinguishes this arrival from what the reader verified.
            put(&source, &contents(&saved));
            runnable(&source);
            swapped.set(true);
        }
        Ok(())
    });
    let result = slot.read(None);
    drop(guard);
    if moved.get() {
        assert_eq!(code(&result.unwrap_err()), FILE_FAILED);
        assert_eq!(contents(&program), contents(&old));
        erase(&program);
        assert!(renamed(&old, &program));
    } else {
        // Some filesystems prevent the rename while a handle is open.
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
