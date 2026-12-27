//! The rows of a directory of files that is published and later removed, on
//! the real filesystem: the comparison of two held directories, the removal
//! of a verified file and of an empty directory, and the execute permission.
//! `src/app` of the sandbox stands for the directory that holds the others.

use std::fs;

use vibra_fs_scope::{LockMode, ScopeError, supported};

use crate::{
    APP, NEW, NoChildStarting, OLD, app_dir, assert_denied, case_insensitive,
    is_denied, is_denied_name, is_denied_reparse, is_not_a_directory, is_not_a_file,
    is_not_empty, is_not_found, main_vib, not_run, read_opened, symlink_dir,
    symlink_file, workspace,
};

const MAIN: [&str; 3] = ["src", "app", "main.vib"];
const ASIDE: [&str; 3] = ["src", "app", "aside"];
const GENERATION: [&str; 3] = ["src", "app", "g"];
const PROGRAM: [&str; 4] = ["src", "app", "g", "program"];
const MANIFEST: [&str; 4] = ["src", "app", "g", "manifest"];

/// Whether the row can run here; prints its NOT RUN line otherwise.
fn gate(row: &str) -> bool {
    if supported() {
        true
    } else {
        not_run(row, "no scoped directory adapter");
        false
    }
}

// Row `ATK-retire-same-directory`: a fresh walk tells whether a path still
// leads to the directory held since before.
#[test]
fn atk_retire_same_directory() {
    let row = "ATK-retire-same-directory";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("samedirectory");
    let root = sandbox.root();
    let held = root.open_parent(&APP).unwrap();
    let fresh = root.open_parent(&APP).unwrap();
    assert!(held.same_directory(&fresh).unwrap(), "{row}: untouched");
    let top = root.open_parent(&[]).unwrap();
    assert!(
        top.same_directory(&root.open_parent(&[]).unwrap()).unwrap(),
        "{row}: the root"
    );
    assert!(!held.same_directory(&top).unwrap(), "{row}: the root above");
    drop(fresh);

    // The parent is moved, and another directory put in its place.
    let moved = sandbox.inside().join("src").join("moved");
    fs::rename(app_dir(&sandbox), &moved).unwrap();
    fs::create_dir(app_dir(&sandbox)).unwrap();
    let fresh = root.open_parent(&APP).unwrap();
    assert!(!held.same_directory(&fresh).unwrap(), "{row}: substituted");
    assert!(
        !fresh.same_directory(&held).unwrap(),
        "{row}: the other way"
    );
    let moved = root.open_parent(&["src", "moved"]).unwrap();
    assert!(
        held.same_directory(&moved).unwrap(),
        "{row}: the held one moved"
    );
}

// Row `ATK-retire-remove-empty`: only the held directory, under its exact
// name, and only when it is empty.
#[test]
fn atk_retire_remove_empty() {
    let row = "ATK-retire-remove-empty";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("removeempty");
    let generation = app_dir(&sandbox).join("g");
    let aside = app_dir(&sandbox).join("aside");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let held = || root.open_parent(&GENERATION).unwrap();

    fs::create_dir(&generation).unwrap();
    fs::write(generation.join("kept"), OLD).unwrap();
    assert_denied(
        parent.remove_empty("g", held()),
        is_not_empty,
        &format!("{row}: a directory with an entry"),
    );
    assert_eq!(fs::read(generation.join("kept")).unwrap(), OLD, "{row}");
    fs::remove_file(generation.join("kept")).unwrap();

    assert_denied(
        parent.remove_empty("app/g", held()),
        is_denied_name,
        &format!("{row}: two components"),
    );
    match case_insensitive(&app_dir(&sandbox)) {
        Ok(()) => assert_denied(
            parent.remove_empty("G", held()),
            is_denied_name,
            &format!("{row}: a case alias"),
        ),
        Err(reason) => not_run(&format!("{row}, a case alias"), &reason),
    }
    assert!(generation.is_dir(), "{row}: nothing removed");

    let expected = held();
    fs::rename(&generation, &aside).unwrap();
    assert_denied(
        parent.remove_empty("g", expected),
        is_not_found,
        &format!("{row}: absent"),
    );
    let held = || root.open_parent(&ASIDE).unwrap();
    fs::create_dir(&generation).unwrap();
    assert_denied(
        parent.remove_empty("g", held()),
        is_denied,
        &format!("{row}: another empty directory"),
    );
    assert!(generation.is_dir() && aside.is_dir(), "{row}: both kept");
    fs::remove_dir(&generation).unwrap();
    fs::write(&generation, OLD).unwrap();
    assert_denied(
        parent.remove_empty("g", held()),
        is_not_a_directory,
        &format!("{row}: a file"),
    );
    assert_eq!(fs::read(&generation).unwrap(), OLD, "{row}: the file kept");
    fs::remove_file(&generation).unwrap();
    match symlink_dir(&generation, &aside) {
        Ok(()) => assert_denied(
            parent.remove_empty("g", held()),
            is_denied_reparse,
            &format!("{row}: a link to the held directory"),
        ),
        Err(reason) => not_run(&format!("{row}, a link"), &reason),
    }
    assert!(aside.is_dir(), "{row}: the held directory kept");

    parent.remove_empty("aside", held()).unwrap();
    assert!(!aside.exists(), "{row}: removed");
    assert_eq!(
        fs::read(main_vib(&sandbox)).unwrap(),
        OLD,
        "{row}: main.vib"
    );
}

// Row `ATK-retire-locked-manifest`: the whole removal of a directory, its
// locked file verified and removed through one handle. The row asserts a
// lock free after a holder of this process is dropped, so it holds
// `NoChildStarting` throughout.
#[test]
fn atk_retire_locked_manifest() {
    let row = "ATK-retire-locked-manifest";
    if !gate(row) {
        return;
    }
    let quiet = NoChildStarting::hold();
    let sandbox = workspace("lockedmanifest");
    let directory = app_dir(&sandbox).join("g");
    fs::create_dir(&directory).unwrap();
    fs::write(directory.join("program"), NEW).unwrap();
    fs::write(directory.join("manifest"), OLD).unwrap();
    let root = sandbox.root();
    let slot = root.open_parent(&APP).unwrap();
    let generation = root.open_parent(&GENERATION).unwrap();

    let reader = root.open_read(&MANIFEST).unwrap();
    reader.lock(LockMode::Shared).unwrap();
    let writer = root.open_read(&MANIFEST).unwrap();
    let refused = writer.lock(LockMode::Exclusive);
    assert!(
        matches!(refused, Err(ScopeError::Busy)),
        "{row}: {refused:?}"
    );
    drop((reader, writer));

    // A handle without a lock, which keeps the bytes of what is removed.
    let mut late = root.open_read(&PROGRAM).unwrap();
    let mut manifest = root.open_read(&MANIFEST).unwrap();
    manifest.lock(LockMode::Exclusive).unwrap();
    assert_eq!(
        read_opened(&mut manifest),
        OLD,
        "{row}: read through the locked handle"
    );
    let mut program = root.open_read(&PROGRAM).unwrap();
    assert_eq!(read_opened(&mut program), NEW, "{row}");
    program.remove_held(&generation, "program").unwrap();
    generation.flush().unwrap();
    assert!(!directory.join("program").exists(), "{row}: the program");
    assert!(
        manifest.is_still(&generation, "manifest").unwrap(),
        "{row}: the manifest is there"
    );
    let second = root.open_read(&MANIFEST).unwrap();
    let refused = second.lock(LockMode::Shared);
    assert!(
        matches!(refused, Err(ScopeError::Busy)),
        "{row}: {refused:?}"
    );
    drop(second);

    manifest.remove_held(&generation, "manifest").unwrap();
    generation.flush().unwrap();
    assert!(!directory.join("manifest").exists(), "{row}: the manifest");
    slot.remove_empty("g", generation).unwrap();
    slot.flush().unwrap();
    assert!(!directory.exists(), "{row}: the directory");
    assert_eq!(read_opened(&mut late), NEW, "{row}: the late reader");
    drop(quiet);
}

// Row `ATK-retire-remove-held`: only the verified object, under its exact
// and only name.
#[test]
fn atk_retire_remove_held() {
    let row = "ATK-retire-remove-held";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("removeheld");
    let main = main_vib(&sandbox);
    let aside = app_dir(&sandbox).join("aside");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let held = || root.open_read(&MAIN).unwrap();

    let created = parent.create_new("made").unwrap();
    assert_denied(
        created.remove_held(&parent, "made"),
        is_denied,
        &format!("{row}: a created file"),
    );
    let staged = parent.create_for_publish("staged").unwrap();
    assert_denied(
        staged.remove_held(&parent, "staged"),
        is_denied,
        &format!("{row}: a staged file"),
    );
    let replace = root.open_for_replace(&MAIN).unwrap();
    assert_denied(
        replace.remove_held(&parent, "main.vib"),
        is_denied,
        &format!("{row}: a file to replace"),
    );
    assert_denied(
        held().remove_held(&parent, "app/main.vib"),
        is_denied_name,
        &format!("{row}: two components"),
    );
    match case_insensitive(&app_dir(&sandbox)) {
        Ok(()) => assert_denied(
            held().remove_held(&parent, "Main.vib"),
            is_denied_name,
            &format!("{row}: a case alias"),
        ),
        Err(reason) => not_run(&format!("{row}, a case alias"), &reason),
    }
    let other = sandbox.inside().join("other.vib");
    match fs::hard_link(&main, &other) {
        Ok(()) => {
            assert_denied(
                held().remove_held(&parent, "main.vib"),
                is_denied,
                &format!("{row}: a second link"),
            );
            fs::remove_file(&other).unwrap();
        }
        Err(error) => {
            not_run(&format!("{row}, a second link"), &error.to_string());
        }
    }
    assert_eq!(fs::read(&main).unwrap(), OLD, "{row}: nothing removed");

    let verified = held();
    fs::rename(&main, &aside).unwrap();
    assert_denied(
        verified.remove_held(&parent, "main.vib"),
        is_not_found,
        &format!("{row}: absent"),
    );
    // The same bytes in another file do not make it the verified one.
    let held = || root.open_read(&ASIDE).unwrap();
    fs::write(&main, OLD).unwrap();
    assert_denied(
        held().remove_held(&parent, "main.vib"),
        is_denied,
        &format!("{row}: another file"),
    );
    assert_eq!(fs::read(&main).unwrap(), OLD, "{row}: the arrival kept");
    fs::remove_file(&main).unwrap();
    fs::create_dir(&main).unwrap();
    assert_denied(
        held().remove_held(&parent, "main.vib"),
        is_not_a_file,
        &format!("{row}: a directory"),
    );
    assert!(main.is_dir(), "{row}: the directory kept");
    fs::remove_dir(&main).unwrap();
    match symlink_file(&main, &aside) {
        Ok(()) => assert_denied(
            held().remove_held(&parent, "main.vib"),
            is_denied_reparse,
            &format!("{row}: a link to the verified file"),
        ),
        Err(reason) => not_run(&format!("{row}, a link"), &reason),
    }
    assert_eq!(fs::read(&aside).unwrap(), OLD, "{row}: the verified file");

    held().remove_held(&parent, "aside").unwrap();
    assert!(!aside.exists(), "{row}: removed");
}

// Row "the execute permission of a created file": what every platform
// answers. `posix` holds the modes.
#[test]
fn a_created_file_is_made_executable() {
    let row = "the execute permission of a created file";
    if !gate(row) {
        return;
    }
    let sandbox = workspace("makeexecutable");
    let root = sandbox.root();
    let parent = root.open_parent(&APP).unwrap();
    let mut program = parent.create_new("program").unwrap();
    program.write_all(NEW).unwrap();
    program.make_executable().unwrap();
    program.flush().unwrap();
    assert!(program.owner_executable().unwrap(), "{row}: held");
    drop(program);
    let mut read = root.open_read(&["src", "app", "program"]).unwrap();
    assert!(read.owner_executable().unwrap(), "{row}: reopened");
    assert_eq!(read_opened(&mut read), NEW, "{row}: the bytes");
    let staged = parent.create_for_publish("staged").unwrap();
    staged.make_executable().unwrap();
    assert!(staged.owner_executable().unwrap(), "{row}: staged");

    let before = root.open_read(&MAIN).unwrap();
    assert_denied(
        before.make_executable(),
        is_denied,
        &format!("{row}: a file opened to read"),
    );
    drop(before);
    let replace = root.open_for_replace(&MAIN).unwrap();
    assert_denied(
        replace.make_executable(),
        is_denied,
        &format!("{row}: a file opened to replace"),
    );
}
