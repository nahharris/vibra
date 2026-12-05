//! The deriver of `imports`: a module's import block, sorted, with every
//! import no name of the module resolves through removed.
//!
//! `docs/spec/05-tooling.md`, "Transactional edit plans" ("Organizing
//! imports sorts a module's imports and removes every import no reference of
//! the module resolves through, keeping one whose removal the check would
//! report; it changes neither resolution nor operand order");
//! `docs/spec/01-source-language.md`, "`use`" and "Canonical format";
//! `docs/spec/04-programs-and-packages.md`, "Tests" (the required import);
//! `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q20.
//!
//! The import block is the run of a module's leading `use` declarations,
//! each with the own-line comments written right before it and the comment
//! that ends its line ([`import_block`]). What is used is what resolution
//! says: an import is used when resolution bound a name of the module to it
//! ([`vibra_resolve::Resolution::import_uses`]), the first name of a path in
//! a body, a signature, a guard, a row, a type, or an `impl` target, or a
//! bare name in a pattern; a name in a comment or a string is no name of the
//! module. An unused import is removed unless the check of the result
//! reports its removal: each removal is tried on the plan's staged tree,
//! through [`operations::plan_derived`], and an import whose removal adds a
//! diagnostic to the check of the capture is kept, so no path is exempt by
//! name. The imports kept are ordered by the UTF-8 bytes of their paths as
//! the canonical format writes them, a stable order. [`derive()`] gives the
//! one change, the block replaced by the items kept, to [`super::plan()`],
//! which composes it from the tree, stages, checks, and reports it as every
//! other operation; a block already sorted with every import used changes
//! nothing.
//!
//! No cycle: this module uses the planner and the resolver's records, and
//! neither uses it.

use std::collections::{BTreeMap, BTreeSet};

use vibra_diagnostics::{ByteSpan, Diagnostic, DiagnosticCode};
use vibra_syntax::source::Atom;
use vibra_syntax::{CstNode, SyntaxKind};

use super::Planned;
use super::operations::{self, Derived};
use super::plan::Operation;
use crate::approval::Expectations;
use crate::format_plan::WorkspaceCapture;
use crate::semantic::check_snapshot;
use crate::slot;

/// One import of the block: its `use` node, the bytes it occupies with its
/// comments, and its path as the canonical format writes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The bytes of the `use`, opener to closer.
    pub span: ByteSpan,
    /// The bytes of the `use` with the own-line comments before it and the
    /// comment that ends its line.
    pub extent: ByteSpan,
    /// The canonical text of its locator, `@` included.
    pub path: String,
}

/// The import block of a module's tree `root` of `text`: its entries in
/// written order, and the run of top-level nodes they occupy; `None` for a
/// module with no `use`.
#[must_use]
pub fn import_block(root: &CstNode, text: &str) -> Option<(Vec<Entry>, ByteSpan)> {
    let children = root.children();
    let mut entries = Vec::new();
    let mut from = 0;
    for (index, child) in children.iter().enumerate() {
        match child.kind() {
            SyntaxKind::Whitespace | SyntaxKind::Comment => continue,
            SyntaxKind::Use => {}
            _ => break,
        }
        let start = children
            .get(from..index)
            .unwrap_or_default()
            .iter()
            .find(|node| node.kind() == SyntaxKind::Comment)
            .map_or(child.span().start(), |comment| comment.span().start());
        let next = line_end(children, index, text);
        let end = children
            .get(next.saturating_sub(1))
            .map_or(child.span().end(), |last| last.span().end());
        let path = child
            .children()
            .iter()
            .find(|node| node.kind() == SyntaxKind::Atom)
            .and_then(|atom| Atom::of(atom, text))
            .and_then(|atom| atom.canonical())
            .unwrap_or_default();
        entries.push(Entry {
            span: child.span(),
            extent: ByteSpan::new(start, end),
            path,
        });
        from = next;
    }
    let first = entries.first()?.extent.start();
    let last = entries.last()?.extent.end();
    Some((entries, ByteSpan::new(first, last)))
}

/// The index after the child at `index` of `children` and the comment that
/// ends its line.
fn line_end(children: &[CstNode], index: usize, text: &str) -> usize {
    let after = index + 1;
    match (children.get(after), children.get(after + 1)) {
        (Some(space), Some(comment))
            if space.kind() == SyntaxKind::Whitespace
                && !space.text(text).contains('\n')
                && comment.kind() == SyntaxKind::Comment =>
        {
            after + 2
        }
        (Some(comment), _) if comment.kind() == SyntaxKind::Comment => after + 1,
        _ => after,
    }
}

/// The deriver of `imports`: the change [`plan_imports`] computes for the
/// operation's module, or none when its block is already organized.
///
/// # Errors
///
/// Invalid input for an operation that is no `imports`; the refusals of
/// [`plan_imports`].
pub fn derive(
    capture: &WorkspaceCapture,
    operation: &Operation,
) -> Result<Vec<Derived>, Box<Planned>> {
    let Operation::Imports { path } = operation else {
        return Err(invalid(format!(
            "`{}` is no `imports` operation",
            operation.kind_atom()
        )));
    };
    Ok(plan_imports(capture, path)?.into_iter().collect())
}

/// The change organizing the imports of the module `path` makes, computed
/// against `capture`: its import block replaced by the imports kept, sorted;
/// `None` when the block is sorted and every import in it is kept.
///
/// # Errors
///
/// Invalid input for a path that is no module of the capture's local units
/// (the project file, a vendored tree, a file outside every unit, the
/// standard library); the syntax diagnostics of a module the reader rejects;
/// the answer of a trial plan that does not plan.
pub fn plan_imports(
    capture: &WorkspaceCapture,
    path: &str,
) -> Result<Option<Derived>, Box<Planned>> {
    let Some(snapshot) = capture.snapshot() else {
        return Err(invalid(
            "the workspace has no snapshot: its project does not decode".to_owned(),
        ));
    };
    if !snapshot.modules().any(|module| module.source_id() == path) {
        return Err(invalid(format!(
            "`{path}` is no module of the workspace's local units"
        )));
    }
    let document = slot::position_document(capture, path)
        .map_err(|_| invalid(format!("`{path}` is no captured module")))?;
    let text = document.text().unwrap_or_default();
    if document.has_errors() {
        return Err(Box::new(Planned::Syntax(
            document.diagnostics().to_vec(),
            BTreeMap::from([(path.to_owned(), text.to_owned())]),
        )));
    }
    let Some((entries, block)) =
        document.root().and_then(|root| import_block(root, text))
    else {
        return Ok(None);
    };
    let used = used_imports(snapshot, path);
    let mut sorted = entries.clone();
    sorted.sort_by(|left, right| left.path.as_bytes().cmp(right.path.as_bytes()));
    let unused = sorted
        .iter()
        .filter(|entry| !used.contains(&entry.span))
        .map(|entry| entry.span)
        .collect::<Vec<_>>();
    let change = |removed: &BTreeSet<ByteSpan>| Derived::Replace {
        path: path.to_owned(),
        span: block,
        text: sorted
            .iter()
            .filter(|entry| !removed.contains(&entry.span))
            .filter_map(|entry| text.get(entry.extent.start()..entry.extent.end()))
            .collect::<Vec<_>>()
            .join("\n"),
    };
    if unused.is_empty() {
        return Ok((sorted != entries).then(|| change(&BTreeSet::new())));
    }
    let baseline = reported(
        check_snapshot(snapshot, None, &Expectations::default()).diagnostics(),
    );
    let trial = Trial {
        capture,
        path,
        baseline: &baseline,
    };
    let every = unused.iter().copied().collect::<BTreeSet<_>>();
    let removed = if trial.reports(&change(&every))? {
        // Some removal is reported: each is tried in turn, beside those
        // already admitted, and one that the check reports is kept.
        let mut removed = BTreeSet::new();
        for span in unused {
            let mut tried = removed.clone();
            tried.insert(span);
            if !trial.reports(&change(&tried))? {
                removed = tried;
            }
        }
        removed
    } else {
        every
    };
    Ok((sorted != entries || !removed.is_empty()).then(|| change(&removed)))
}

/// The spans of the imports of the module `path` that resolution bound a
/// name of the module to.
fn used_imports(
    snapshot: &crate::snapshot::SourceSnapshot,
    path: &str,
) -> BTreeSet<ByteSpan> {
    crate::resolve::resolve_input(snapshot)
        .map(|input| vibra_resolve::resolve(&input))
        .map(|resolution| {
            resolution
                .import_uses()
                .iter()
                .filter(|found| found.source_id() == path)
                .map(vibra_resolve::ImportUse::import)
                .collect()
        })
        .unwrap_or_default()
}

/// How many diagnostics of each code a check reports in each document.
type Reported = BTreeMap<(DiagnosticCode, Option<String>), usize>;

/// The diagnostics of a check, counted by code and document.
fn reported(diagnostics: &[Diagnostic]) -> Reported {
    let mut counts = Reported::new();
    for diagnostic in diagnostics {
        *counts
            .entry((diagnostic.code(), diagnostic.source_id().map(str::to_owned)))
            .or_default() += 1;
    }
    counts
}

/// A trial of a change on the plan's staged tree, against the check of the
/// capture.
struct Trial<'t> {
    capture: &'t WorkspaceCapture,
    path: &'t str,
    baseline: &'t Reported,
}

impl Trial<'_> {
    /// Whether the check of the tree `change` stages reports a diagnostic
    /// the check of the capture does not: more of one code in one document.
    fn reports(&self, change: &Derived) -> Result<bool, Box<Planned>> {
        let operation = Operation::Imports {
            path: self.path.to_owned(),
        };
        let derived = BTreeMap::from([(0, vec![change.clone()])]);
        match operations::plan_derived(self.capture, &[operation], &derived) {
            Planned::Plan(proposal) => {
                let staged = reported(&proposal.plan.resulting_diagnostics);
                Ok(staged.iter().any(|(key, count)| {
                    *count > self.baseline.get(key).copied().unwrap_or(0)
                }))
            }
            other => Err(Box::new(other)),
        }
    }
}

/// The invalid-input answer, and why.
fn invalid(reason: String) -> Box<Planned> {
    Box::new(Planned::InvalidInput(reason))
}
