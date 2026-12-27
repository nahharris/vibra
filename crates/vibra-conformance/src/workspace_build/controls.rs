//! Negative controls for the installed build adapter.

use super::*;
use crate::{Corpus, corpus_root};

fn case_named(corpus: &Corpus, name: &str) -> Checked<Case> {
    corpus
        .cases()
        .iter()
        .find(|case| case.manifest().id == name)
        .cloned()
        .ok_or_else(|| error(format!("missing {name}")))
}

#[test]
fn refusing_a_selector_still_requires_the_installed_profile() -> Checked<()> {
    let corpus = Corpus::discover(corpus_root())?;
    let case = case_named(&corpus, "V2-TOOL-build-malformed")?;
    let installed = Installation::locate()?;
    let tree = CopyTree::new(&case)?;
    let name = installed.cli.file_name().ok_or_else(|| error("CLI name"))?;
    fs::copy(&installed.cli, tree.0.join(name)).map_err(error)?;
    let result = run_installed(&case, Installation::from_dir(&tree.0));
    assert!(result.is_err_and(|failure| failure.is_unavailable()));
    let mut inputs = case.manifest().inputs.clone();
    inputs.target = Some("host".into());
    inputs.triple = Some("host".into());
    let command = build_command(&inputs, &installed, &tree.0);
    let args = command
        .get_args()
        .map(std::ffi::OsStr::to_str)
        .collect::<Vec<_>>();
    assert_eq!(
        args,
        [
            "--format",
            "json",
            "build",
            "host",
            "--target",
            installed.profile.target.triple()
        ]
        .map(Some)
    );
    let reply = invoke(&inputs, &installed, &tree.0)?;
    assert_eq!(reply.get("result"), Some(&json!("@command.invalidInput")));
    assert_eq!(reply.get("workspaceRevision"), Some(&Value::Null));
    no_selection(&tree.0)?;
    run_installed(&case, Ok(installed))?;
    Ok(())
}

#[test]
fn a_zero_width_source_location_is_not_an_unlocated_driver_error() -> Checked<()> {
    let corpus = Corpus::discover(corpus_root())?;
    let case = case_named(&corpus, "V2-TOOL-build-unsupported-triple")?;
    let installed = Installation::locate()?;
    let tree = CopyTree::new(&case)?;
    let capture = WorkspaceCapture::capture(&tree.0, Discovery::Exact);
    let mut reply = invoke(&case.manifest().inputs, &installed, &tree.0)?;
    let check = |doc| observe(&case, &installed, &tree.0, &capture, doc);
    check(&reply)?;
    let span = reply
        .pointer_mut("/diagnostics/0/primarySpan")
        .ok_or_else(|| error("missing primary span"))?;
    assert_eq!(span.get("start"), Some(&json!(0)));
    assert_eq!(span.get("end"), Some(&json!(0)));
    let location = span
        .get_mut("sourceId")
        .ok_or_else(|| error("missing sourceId"))?;
    assert_eq!(*location, Value::Null);
    *location = json!("src/app/main.vib");
    assert!(check(&reply).is_err_and(|e| e.message().contains("must be unlocated")));
    *reply
        .pointer_mut("/diagnostics/0/primarySpan/sourceId")
        .ok_or_else(|| error("missing sourceId"))? = Value::Null;
    check(&reply)?;
    Ok(())
}

#[test]
fn response_must_name_this_selection_and_preserve_the_manifest_bytes() -> Checked<()> {
    let corpus = Corpus::discover(corpus_root())?;
    let case = case_named(&corpus, "V2-TOOL-build-default")?;
    let installed = Installation::locate()?;
    let first = CopyTree::new(&case)?;
    let second = CopyTree::new(&case)?;
    let capture = WorkspaceCapture::capture(&first.0, Discovery::Exact);
    let other_capture = WorkspaceCapture::capture(&second.0, Discovery::Exact);
    let doc = invoke(&case.manifest().inputs, &installed, &first.0)?;
    let other = invoke(&case.manifest().inputs, &installed, &second.0)?;
    observe(&case, &installed, &second.0, &other_capture, &other)?;
    let check = |candidate| observe(&case, &installed, &first.0, &capture, candidate);
    check(&doc)?;
    let mut swapped = doc.clone();
    let key = "/payload/executable";
    *swapped.pointer_mut(key).ok_or_else(|| error(key))? =
        other.pointer(key).ok_or_else(|| error(key))?.clone();
    assert!(check(&swapped).is_err_and(|e| e.message() == "wrong executable path"));
    let manifest = doc
        .pointer("/payload/manifest")
        .and_then(Value::as_str)
        .ok_or_else(|| error("manifest"))?;
    let mut reformatted = doc.clone();
    *reformatted
        .pointer_mut("/payload/manifest")
        .ok_or_else(|| error("manifest"))? = json!(format!("{manifest}\n"));
    assert!(check(&reformatted).is_err_and(|e| e.message().starts_with("manifest,")));
    // Also change the file layout and update the selection's digest to
    // agree. A correct hash alone cannot make a noncanonical file valid.
    let slot = BuildSlot::for_snapshot(
        capture
            .snapshot()
            .ok_or_else(|| error("missing snapshot"))?,
        "@app",
        installed.profile.target.triple(),
    )
    .map_err(error)?;
    let held = slot
        .read(None)
        .map_err(error)?
        .ok_or_else(|| error("missing pair"))?;
    let path = held.executable().with_file_name("program.build.vibon");
    let original = fs::read(&path).map_err(error)?;
    let current = slot.path().join("current.vibon");
    let record = fs::read_to_string(&current).map_err(error)?;
    held.release().map_err(error)?;
    let mut changed = original.clone();
    changed.push(b'\n');
    let updated = record.replace(&digest(&original), &digest(&changed));
    assert_ne!(record, updated);
    fs::write(&path, changed).map_err(error)?;
    fs::write(&current, updated).map_err(error)?;
    assert!(check(&doc).is_err_and(|e| e.message() == "no selected pair"));
    fs::write(path, original).map_err(error)?;
    fs::write(current, record).map_err(error)?;
    check(&doc)?;
    Ok(())
}
