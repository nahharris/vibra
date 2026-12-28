//! Refine one already-selected integration module to private test bodies.
//! The caller retains the crate suite on any ambiguity.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::ops::Range;
use std::process::Command;
use syn::{Item, Meta, Visibility};

fn blob(revision: &str, path: &str) -> Option<String> {
    let result = Command::new("git")
        .args(["show", &format!("{revision}:{path}")])
        .output()
        .ok()?;
    result.status.success().then_some(())?;
    String::from_utf8(result.stdout).ok()
}

// Spans, not formatted tokens: comments, attributes and literal spelling
// outside eligible bodies must also be identical.
fn bodies(source: &str) -> Option<Vec<(String, Range<usize>)>> {
    let mut result = Vec::new();
    let mut names = BTreeSet::new();
    for item in syn::parse_str::<syn::File>(source).ok()?.items {
        let Item::Fn(f) = item else { continue };
        let mut attrs = f.attrs.iter().filter(|a| !a.path().is_ident("doc"));
        let Some(attr) = attrs.next() else { continue };
        if !matches!(&attr.meta, Meta::Path(path) if path.is_ident("test"))
            || attrs.next().is_some()
            || !matches!(f.vis, Visibility::Inherited)
        {
            continue;
        }
        let name = f.sig.ident.to_string();
        if !names.insert(name.clone()) {
            return None;
        }
        let brace = f.block.brace_token.span;
        let range = brace.open().byte_range().start..brace.close().byte_range().end;
        let body = source.get(range.clone())?;
        if !body.starts_with('{') || !body.ends_with('}') {
            return None;
        }
        result.push((name, range));
    }
    Some(result)
}

fn may_affect_other_tests(body: &str) -> bool {
    // Some items declared inside a function still have crate-wide effects.
    body.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|word| {
            matches!(
                word,
                "impl"
                    | "macro_export"
                    | "global_allocator"
                    | "no_mangle"
                    | "export_name"
                    | "link_section"
                    | "extern"
                    | "include"
                    | "global_asm"
            )
        })
}

fn changed(old: &str, new: &str) -> Option<Vec<String>> {
    let before = bodies(old)?;
    let after = bodies(new)?;
    if before.len() != after.len() {
        return None;
    }
    let mut changed = Vec::new();
    let (mut left, mut right) = (0, 0);
    for ((a, x), (b, y)) in before.into_iter().zip(after) {
        if a != b || old.get(left..x.start)? != new.get(right..y.start)? {
            return None;
        }
        left = x.end;
        right = y.end;
        let (old_body, new_body) = (&old[x], &new[y]);
        if old_body != new_body {
            if !a.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                || may_affect_other_tests(old_body)
                || may_affect_other_tests(new_body)
            {
                return None;
            }
            changed.push(a);
        }
    }
    (old[left..] == new[right..] && !changed.is_empty()).then_some(changed)
}

fn select(package: &str, path: &str) -> Option<Vec<String>> {
    let module = path
        .strip_prefix(&format!("crates/{package}/tests/it/"))?
        .strip_suffix(".rs")?;
    if module.is_empty()
        || !module
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return None;
    }
    let root = blob("HEAD", &format!("crates/{package}/tests/it/main.rs"))?;
    let root = syn::parse_str::<syn::File>(&root).ok()?;
    if !root.items.iter().any(|item| {
        matches!(item, Item::Mod(m)
        if m.ident == module && m.attrs.is_empty() && m.content.is_none())
    }) {
        return None;
    }
    let tests = changed(&blob("HEAD^1", path)?, &blob("HEAD", path)?)?;
    for name in &tests {
        // A test may itself be called as a helper. Require a unique spelling
        // in all tracked Rust sources in this crate, including the declaration.
        let hits = Command::new("git")
            .args([
                "grep",
                "-h",
                "-o",
                "-F",
                name,
                "HEAD",
                "--",
                &format!("crates/{package}/*.rs"),
            ])
            .output()
            .ok()?;
        if !hits.status.success() || hits.stdout != format!("{name}\n").as_bytes() {
            return None;
        }
    }
    Some(
        tests
            .iter()
            .map(|name| format!("{module}::{name}"))
            .collect(),
    )
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let [_, package, path] = args.as_slice() else {
        panic!("expected package and path")
    };
    if let Some(names) = select(package, path) {
        println!("{}", names.join(" "));
    }
}

#[cfg(test)]
mod controls {
    use super::*;

    #[test]
    fn edits_multiple_tests_with_unicode_and_fake_delimiters() {
        let source = r##"/// λ
#[test] fn one() { assert_eq!(r#"}"#, "}"); }
fn helper() {}
#[test] fn two() { /* } */ one_more(); }"##;
        let edit = source
            .replace("assert_eq!", "assert_ne!")
            .replace("one_more", "check");
        assert_eq!(changed(source, &edit).unwrap(), ["one", "two"]);
        assert_eq!(
            changed(source, &source.replace("one_more", "check")).unwrap(),
            ["two"]
        );
    }

    #[test]
    fn uncertainty_keeps_the_whole_suite() {
        let old = "#[test] fn case() { check(); } fn helper() {}";
        let edit = old.replace("check", "other");
        for new in [
            old.to_owned(),
            edit.replace("helper", "other"),
            edit.replace("case", "other"),
            edit.replace("#[test]", "#[ignore] #[test]"),
            edit.replace("fn case", "pub fn case"),
            edit.replace("other();", "impl Trait for Shared {}"),
            format!("{edit} fn another() {{}}"),
            format!("{edit} {old}"),
            format!("{edit} {{"),
            edit.replace("fn helper() {}", ""),
        ] {
            assert!(changed(old, &new).is_none(), "{new}");
        }
        for prefix in ["#[cfg(unix)] ", "#[ignore] ", "#[allow(dead_code)] "] {
            assert!(
                changed(&format!("{prefix}{old}"), &format!("{prefix}{edit}"))
                    .is_none()
            );
        }
    }
}
