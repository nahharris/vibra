//! The structural record of a position: the node at an offset, its grammar
//! category, its recovery status, and the forms and labels its place
//! admits.
//!
//! `docs/spec/05-tooling.md`, "Structural position and semantic envelope",
//! and `docs/roadmap/v0.0.2/m3/spec-questions.md`, Q32. [`at`] selects the
//! smallest non-empty node of the `@tree.v2` observation that contains the
//! offset (`start <= offset < end`), so at a boundary between two tokens the
//! later one wins. A zero-width recovery node (`@missing`, or an empty
//! `@error`) at the offset wins over every other node; ties go to the
//! deepest node, then source order. At the end of the document the smallest
//! node whose `end` equals the offset wins, the deepest first, else the
//! document node. An offset past the end or inside a character is refused.
//!
//! The category is read from the grammar slot the node fills, never from how
//! its token looks: the same identifier is a pattern in a `takes` brace
//! before its `:`, a type after it, and an expression in a body. Every walk
//! here is iterative, so nesting depth is bounded by memory only.

use vibra_diagnostics::ByteSpan;

use crate::cst::{CstNode, SyntaxKind};
use crate::document::{Document, DocumentMode};
use crate::source::keyword::{
    IMPLEMENTATION_MEMBER_EXCLUDED, INTERFACE_MEMBER_EXCLUDED, SIGNATURE_SECTIONS,
    STANDARD_LIBRARY_SECTIONS, admissible_sections, closer_of, is_section, opener_of,
    section_rank, tag_set,
};

/// The grammar category of a position, the closed set of the tooling
/// chapter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    /// The document itself, outside every form.
    Module,
    /// A declaration's own tokens: its keyword, name, type parameters,
    /// signature words, section keywords, and closer.
    Declaration,
    /// A type expression.
    Type,
    /// A pattern.
    Pattern,
    /// An expression or a statement of a body.
    Expression,
    /// An attribute section of a declaration: `visibility`,
    /// `representation`, `role`, `doc`, `external`, `symbol`, or `native`.
    DeclarationAttribute,
    /// An effect row: the braces of `performs` or of a `Proc` or `Intent`
    /// type.
    EffectRow,
    /// A node of a data document.
    DataField,
    /// Whitespace or a comment.
    Trivia,
    /// A node inside an `@error` node, or a `@missing` leaf.
    Recovery,
}

impl Category {
    /// The category's name in the structural record.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Module => "module",
            Self::Declaration => "declaration",
            Self::Type => "type",
            Self::Pattern => "pattern",
            Self::Expression => "expression",
            Self::DeclarationAttribute => "declarationAttribute",
            Self::EffectRow => "effectRow",
            Self::DataField => "dataField",
            Self::Trivia => "trivia",
            Self::Recovery => "recovery",
        }
    }
}

/// Whether the structure at a position is the one written or one recovery
/// made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// No enclosing node is an `@error` node or has a `@missing` child.
    Exact,
    /// The node is inside an `@error` node, or it or a node enclosing it has
    /// a `@missing` child.
    Recovered,
}

impl Status {
    /// The status's name in the structural record.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Recovered => "recovered",
        }
    }
}

/// Why an offset selects no node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionError {
    /// The offset is past the end of the document.
    PastEnd,
    /// The offset is inside a character.
    InsideCharacter,
    /// The document has no tree: it was never read or is not valid UTF-8.
    NoTree,
}

impl std::fmt::Display for PositionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::PastEnd => "the offset is past the end of the document",
            Self::InsideCharacter => "the offset is inside a character",
            Self::NoTree => "the document has no syntax tree",
        })
    }
}

/// The owner of a declaration, which decides the sections its members do
/// not declare.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// A top-level declaration, or an anonymous callable.
    Module,
    /// A member of a `type`.
    Type,
    /// A member of an `interface`.
    Interface,
    /// A member of an `impl` block.
    Impl,
}

/// The sections that are a declaration's structure rather than a row of
/// [`crate::source::keyword::ADMISSIBLE_SECTIONS`], by declaration kind (the
/// source chapter's grammar): the body of a `type`, both of its alternatives
/// (`of` and the `case` list, whichever is written, since the switch from
/// one to the other is one plan), the body of a callable, the `takes` and
/// body of a `test`, the value of a module `let`, and the alias of a `use`.
/// The signature of a callable is [`SIGNATURE_SECTIONS`].
pub const STRUCTURE: &[(&str, &[&str])] = &[
    ("type", &["="]),
    ("fn", &["do"]),
    ("proc", &["do"]),
    ("anonFn", &["do"]),
    ("anonProc", &["do"]),
    ("test", &["do"]),
    ("let", &["="]),
    ("use", &["as"]),
];

/// The section words a declaration of `kind` (a row name of
/// [`crate::source::keyword::ADMISSIBLE_SECTIONS`], or `use`) admits, in
/// canonical order with `do` last: its row, its signature when it is a
/// callable, and its [`STRUCTURE`], without the sections only the standard
/// library writes (no position or slot subject reaches its modules) and
/// those its `owner` excludes. A kind admits the same words whatever a
/// declaration of it writes: a `type` admits `of` beside its cases and the
/// `case` list beside its `of`. The one table the slot resolver and the
/// structural record read.
#[must_use]
pub fn admitted_sections(kind: &str, owner: Owner) -> Vec<&'static str> {
    let signature: &[&'static str] =
        if matches!(kind, "fn" | "proc" | "anonFn" | "anonProc") {
            SIGNATURE_SECTIONS
        } else {
            &[]
        };
    let structure = STRUCTURE
        .iter()
        .find(|(row, _)| *row == kind)
        .map_or(&[][..], |(_, sections)| *sections);
    let excluded: &[&str] = match owner {
        Owner::Impl => IMPLEMENTATION_MEMBER_EXCLUDED,
        Owner::Interface => INTERFACE_MEMBER_EXCLUDED,
        Owner::Module | Owner::Type => &[],
    };
    let mut sections = admissible_sections(kind)
        .unwrap_or_default()
        .iter()
        .chain(signature)
        .chain(structure)
        .copied()
        .filter(|section| !STANDARD_LIBRARY_SECTIONS.contains(section))
        .filter(|section| !excluded.contains(section))
        .collect::<Vec<_>>();
    sections.sort_by_key(|section| rank(section));
    sections
}

/// The canonical rank of a section word (01 Canonical format); the `case`
/// list, the other alternative of a type's body, at the rank of `of`; `do`,
/// which closes every body, last.
#[must_use]
pub fn rank(word: &str) -> usize {
    if matches!(word, "=" | "case" | "signature") {
        return 0;
    }
    section_rank(word).map_or(usize::MAX, |n| n + 1)
}

/// The structural facts of one position.
#[derive(Clone, Debug)]
pub struct Structural<'a> {
    node: &'a CstNode,
    mode: DocumentMode,
    category: Category,
    status: Status,
    permitted_forms: Option<Vec<&'static str>>,
    permitted_labels: Option<&'static [&'static str]>,
}

impl<'a> Structural<'a> {
    /// The selected node: a leaf, a zero-width recovery node, or the
    /// document node.
    #[must_use]
    pub const fn node(&self) -> &'a CstNode {
        self.node
    }

    /// The selected node's span.
    #[must_use]
    pub const fn span(&self) -> ByteSpan {
        self.node.span()
    }

    /// The `@tree.v2` kind atom of the selected node. The selected node is
    /// always a node of that observation, never a generic group, so this is
    /// `None` for no position [`at`] returns.
    #[must_use]
    pub const fn syntax_kind(&self) -> Option<&'static str> {
        self.node.kind().tree_kind()
    }

    /// The grammar the document was read with.
    #[must_use]
    pub const fn mode(&self) -> DocumentMode {
        self.mode
    }

    /// The grammar category of the slot the node fills.
    #[must_use]
    pub const fn category(&self) -> Category {
        self.category
    }

    /// Whether the structure there is the one written.
    #[must_use]
    pub const fn status(&self) -> Status {
        self.status
    }

    /// The section words the enclosing declaration still admits at the
    /// offset ([`admitted_sections`] less the written ones; a `case` list,
    /// never written whole, stays admitted), in canonical order, when the
    /// node is one of the
    /// declaration's own tokens or the trivia between them; none on its head,
    /// where no section stands. `None` where the record computes no forms:
    /// past the declaration's `do`, which is its body, and below its own
    /// tokens.
    #[must_use]
    pub fn permitted_forms(&self) -> Option<&[&'static str]> {
        self.permitted_forms.as_deref()
    }

    /// The closed tag set of the tag section the node lies in; empty in an
    /// attribute section whose operand is a string; `None` elsewhere, where
    /// the grammar gives no labels.
    #[must_use]
    pub const fn permitted_labels(&self) -> Option<&'static [&'static str]> {
        self.permitted_labels
    }
}

/// The structural record of `offset` in `document`, for a module that is
/// not of the standard library (no position subject reaches one, Q32).
///
/// # Errors
///
/// [`PositionError::PastEnd`] for an offset past the end,
/// [`PositionError::InsideCharacter`] for one inside a character, and
/// [`PositionError::NoTree`] for a document with no tree.
pub fn at(document: &Document, offset: usize) -> Result<Structural<'_>, PositionError> {
    let (Some(text), Some(root)) = (document.text(), document.root()) else {
        return Err(PositionError::NoTree);
    };
    if offset > text.len() {
        return Err(PositionError::PastEnd);
    }
    if !text.is_char_boundary(offset) {
        return Err(PositionError::InsideCharacter);
    }
    let path = path_to(root, offset, text.len());
    let node = path.last().copied().unwrap_or(root);
    let mode = document.mode();
    let category = category(&path, text, mode);
    let status = status(&path);
    let (permitted_forms, permitted_labels) = if mode == DocumentMode::Data {
        (None, None)
    } else {
        (forms(&path, text, offset), labels(&path, text))
    };
    Ok(Structural {
        node,
        mode,
        category,
        status,
        permitted_forms,
        permitted_labels,
    })
}

// ---------------------------------------------------------------------------
// The node at an offset.

/// Whether `node` is a node of the `@tree.v2` observation, not a generic
/// group.
const fn is_node(node: &CstNode) -> bool {
    node.kind().tree_kind().is_some()
}

/// Whether `node` is a zero-width recovery node at `offset`.
fn is_recovery_at(node: &CstNode, offset: usize) -> bool {
    matches!(node.kind(), SyntaxKind::Missing | SyntaxKind::Error)
        && node.span().is_empty()
        && node.span().start() == offset
}

/// The path from `root` to the node at `offset` in a document of `len`
/// bytes, the root first.
fn path_to(root: &CstNode, offset: usize, len: usize) -> Vec<&CstNode> {
    if let Some(path) = recovery_path(root, offset) {
        return path;
    }
    let mut path = vec![root];
    let mut node = root;
    loop {
        let next = if offset < len {
            node.children().iter().find(|child| {
                !child.span().is_empty()
                    && child.span().start() <= offset
                    && offset < child.span().end()
            })
        } else {
            node.children()
                .iter()
                .rev()
                .find(|child| !child.span().is_empty() && child.span().end() == offset)
        };
        let Some(child) = next else {
            break;
        };
        path.push(child);
        node = child;
    }
    // A generic group is no node: the deepest node of the path is the
    // answer.
    while path.len() > 1 && path.last().is_some_and(|node| !is_node(node)) {
        path.pop();
    }
    path
}

/// The path to the deepest zero-width recovery node at `offset`, the first
/// in source order among the deepest; `None` when there is none. Only the
/// nodes whose span touches the offset are visited.
fn recovery_path(root: &CstNode, offset: usize) -> Option<Vec<&CstNode>> {
    let mut best: Option<Vec<&CstNode>> = None;
    let mut path: Vec<&CstNode> = Vec::new();
    let mut stack = vec![(root, 0usize)];
    while let Some((node, depth)) = stack.pop() {
        path.truncate(depth);
        path.push(node);
        if is_recovery_at(node, offset)
            && best.as_ref().is_none_or(|best| path.len() > best.len())
        {
            best = Some(path.clone());
        }
        stack.extend(
            node.children()
                .iter()
                .rev()
                .filter(|child| {
                    child.span().start() <= offset && offset <= child.span().end()
                })
                .map(|child| (child, depth + 1)),
        );
    }
    best
}

// ---------------------------------------------------------------------------
// The status.

/// Whether a node of the path is an `@error` node or has a `@missing` child
/// in the `@tree.v2` observation, where a generic group's children stand in
/// its place.
fn status(path: &[&CstNode]) -> Status {
    let recovered = path.iter().any(|node| {
        if node.kind() == SyntaxKind::Error || node.kind() == SyntaxKind::Missing {
            return true;
        }
        if !is_node(node) {
            return false;
        }
        let mut stack = node.children().iter().collect::<Vec<_>>();
        while let Some(child) = stack.pop() {
            if child.kind() == SyntaxKind::Missing {
                return true;
            }
            if !is_node(child) {
                stack.extend(child.children());
            }
        }
        false
    });
    if recovered {
        Status::Recovered
    } else {
        Status::Exact
    }
}

// ---------------------------------------------------------------------------
// The category.

const fn is_trivia(node: &CstNode) -> bool {
    matches!(node.kind(), SyntaxKind::Whitespace | SyntaxKind::Comment)
}

/// Whether `kind` is a declaration's node, named or anonymous.
const fn is_declaration(kind: SyntaxKind) -> bool {
    matches!(
        kind,
        SyntaxKind::Use
            | SyntaxKind::TypeDecl
            | SyntaxKind::InterfaceDecl
            | SyntaxKind::Impl
            | SyntaxKind::FnDecl
            | SyntaxKind::ProcDecl
            | SyntaxKind::ModuleLet
            | SyntaxKind::Test
            | SyntaxKind::Case
            | SyntaxKind::AssocType
            | SyntaxKind::AssocChoice
            | SyntaxKind::AnonFn
            | SyntaxKind::AnonProc
    )
}

/// The category every node of `kind` has wherever it stands in a
/// declaration or an expression; `base` is the enclosing declaration's or
/// expression's.
const fn fixed(kind: SyntaxKind, base: Category) -> Option<Category> {
    Some(match kind {
        SyntaxKind::Row => Category::EffectRow,
        SyntaxKind::RecordType | SyntaxKind::Inputs => Category::Type,
        SyntaxKind::Visibility
        | SyntaxKind::Representation
        | SyntaxKind::Role
        | SyntaxKind::Doc
        | SyntaxKind::External
        | SyntaxKind::Symbol
        | SyntaxKind::Native => Category::DeclarationAttribute,
        SyntaxKind::Use
        | SyntaxKind::TypeDecl
        | SyntaxKind::InterfaceDecl
        | SyntaxKind::Impl
        | SyntaxKind::FnDecl
        | SyntaxKind::ProcDecl
        | SyntaxKind::ModuleLet
        | SyntaxKind::Test
        | SyntaxKind::Case
        | SyntaxKind::AssocType
        | SyntaxKind::AssocChoice => Category::Declaration,
        SyntaxKind::Body
        | SyntaxKind::Postfix
        | SyntaxKind::If
        | SyntaxKind::Match
        | SyntaxKind::DoBlock
        | SyntaxKind::Let
        | SyntaxKind::Arm
        | SyntaxKind::AnonFn
        | SyntaxKind::AnonProc => Category::Expression,
        SyntaxKind::Given
        | SyntaxKind::Where
        | SyntaxKind::Requires
        | SyntaxKind::Ensures
        | SyntaxKind::Performs
        | SyntaxKind::Signature
        | SyntaxKind::Params
        | SyntaxKind::Labelled
        | SyntaxKind::TypeParams => base,
        _ => return None,
    })
}

/// The category of the slot the last node of `path` fills, read from the
/// root down.
fn category(path: &[&CstNode], text: &str, mode: DocumentMode) -> Category {
    let Some(node) = path.last() else {
        return Category::Module;
    };
    if is_trivia(node) {
        return Category::Trivia;
    }
    if node.kind() == SyntaxKind::Missing
        || path.iter().any(|node| node.kind() == SyntaxKind::Error)
    {
        return Category::Recovery;
    }
    if mode == DocumentMode::Data {
        return Category::DataField;
    }
    let mut category = Category::Module;
    for pair in path.windows(2) {
        if let [parent, child] = pair {
            category = child_category(parent, category, child, text);
        }
    }
    category
}

/// The category of `child`, a child of `parent`, whose category is
/// `outer`.
fn child_category(
    parent: &CstNode,
    outer: Category,
    child: &CstNode,
    text: &str,
) -> Category {
    match outer {
        // Inside a type every node is a type, but an effect row.
        Category::Type => {
            return if child.kind() == SyntaxKind::Row {
                Category::EffectRow
            } else {
                Category::Type
            };
        }
        Category::Pattern
        | Category::DeclarationAttribute
        | Category::EffectRow
        | Category::DataField
        | Category::Trivia
        | Category::Recovery => return outer,
        Category::Module | Category::Declaration | Category::Expression => {}
    }
    let base = if outer == Category::Expression {
        Category::Expression
    } else {
        Category::Declaration
    };
    if let Some(category) = fixed(child.kind(), base) {
        return category;
    }
    match parent.kind() {
        SyntaxKind::Source => Category::Module,
        // A guard's operands are expressions; its words are the
        // declaration's.
        SyntaxKind::Where | SyntaxKind::Requires | SyntaxKind::Ensures => {
            if child.kind().is_leaf() {
                outer
            } else {
                Category::Expression
            }
        }
        kind if is_declaration(kind)
            || matches!(
                kind,
                SyntaxKind::Signature
                    | SyntaxKind::Params
                    | SyntaxKind::Labelled
                    | SyntaxKind::TypeParams
                    | SyntaxKind::Given
                    | SyntaxKind::Let
                    | SyntaxKind::Arm
            )
            || (outer == Category::Declaration
                && matches!(
                    kind,
                    SyntaxKind::Brace | SyntaxKind::Bracket | SyntaxKind::Paren
                )) =>
        {
            region(parent, outer, child, text)
        }
        _ => outer,
    }
}

/// The category of `child` among the children of `parent`, a node whose
/// children are words, separators, and the patterns, types, and
/// expressions they introduce: read left to right, `:` opens a type, `of`
/// and `impl` open a type, `be` and `else` open an expression, a `let` or a
/// `case` opens a pattern, and the braces of a `takes` hold patterns before
/// each `:`. A type is one item and the `(…)` groups that apply it, so the
/// item after it opens the next pattern or label.
fn region(parent: &CstNode, outer: Category, child: &CstNode, text: &str) -> Category {
    let base = outer;
    let initial = if parent.kind() == SyntaxKind::Params {
        Category::Pattern
    } else {
        base
    };
    let after_type = initial;
    let mut current = initial;
    let mut typed = false;
    for sibling in parent.children() {
        let is_child = std::ptr::eq(sibling, child);
        if is_trivia(sibling) {
            if is_child {
                return Category::Trivia;
            }
            continue;
        }
        let word = sibling.text(text);
        let category = match sibling.kind() {
            SyntaxKind::Punctuation if word == "=" => {
                current = if parent.kind() == SyntaxKind::TypeDecl {
                    Category::Type
                } else {
                    Category::Expression
                };
                typed = false;
                base
            }
            SyntaxKind::Punctuation if word == ":" => {
                current = Category::Type;
                typed = false;
                base
            }
            SyntaxKind::Punctuation
                if matches!(word, "{" | "}" | "(" | ")" | "[" | "]") =>
            {
                base
            }
            SyntaxKind::ReservedWord => {
                current = match word {
                    "otherwise" | "else" => Category::Expression,
                    "impl" if parent.kind() == SyntaxKind::Impl => Category::Type,
                    "let" if parent.kind() == SyntaxKind::Let => Category::Pattern,
                    "case" if parent.kind() == SyntaxKind::Arm => Category::Pattern,
                    _ => base,
                };
                typed = false;
                base
            }
            SyntaxKind::Error => current,
            kind => match fixed(kind, base) {
                Some(category) => {
                    current = after_type;
                    typed = false;
                    category
                }
                None if current == Category::Type => {
                    if typed {
                        current = after_type;
                        typed = false;
                        current
                    } else {
                        typed = true;
                        Category::Type
                    }
                }
                None => current,
            },
        };
        if is_child {
            return category;
        }
    }
    base
}

// ---------------------------------------------------------------------------
// Permitted forms and labels.

/// The kind name of a declaration node in
/// [`crate::source::keyword::ADMISSIBLE_SECTIONS`] and [`STRUCTURE`].
const fn row_name(kind: SyntaxKind) -> Option<&'static str> {
    Some(match kind {
        SyntaxKind::FnDecl => "fn",
        SyntaxKind::ProcDecl => "proc",
        SyntaxKind::AnonFn => "anonFn",
        SyntaxKind::AnonProc => "anonProc",
        SyntaxKind::TypeDecl => "type",
        SyntaxKind::InterfaceDecl => "interface",
        SyntaxKind::Impl => "impl",
        SyntaxKind::ModuleLet => "let",
        SyntaxKind::Test => "test",
        SyntaxKind::Use => "use",
        _ => return None,
    })
}

/// The section word `node`, a child of a declaration or of its signature,
/// opens: a section keyword or `do` written as a leaf, or the keyword that
/// begins a section node.
fn opens_section<'t>(node: &CstNode, text: &'t str) -> Option<&'t str> {
    let first = if node.children().is_empty() {
        node
    } else if is_declaration(node.kind()) || node.kind() == SyntaxKind::Body {
        return None;
    } else {
        node.children().iter().find(|child| !is_trivia(child))?
    };
    let word = first.text(text);
    (word == "=" || word == "do" || (!node.kind().is_leaf() && is_section(word)))
        .then_some(word)
}

/// The forms the declaration enclosing the last node of `path` still admits
/// at `offset`, when that node is one of the declaration's own tokens.
fn forms(path: &[&CstNode], text: &str, offset: usize) -> Option<Vec<&'static str>> {
    let index = path.iter().rposition(|node| is_declaration(node.kind()))?;
    let declaration = path.get(index)?;
    let below = path.get(index + 1..)?;
    let own = match below {
        [_] => true,
        [signature, leaf] => {
            signature.kind() == SyntaxKind::Signature && leaf.kind().is_leaf()
        }
        _ => false,
    };
    if !own {
        return None;
    }
    let Some(kind) = row_name(declaration.kind()) else {
        // A case, an associated type, and a choice admit no section.
        return Some(Vec::new());
    };
    let owner = path
        .get(..index)?
        .iter()
        .rev()
        .find(|node| is_declaration(node.kind()))
        .map_or(Owner::Module, |owner| match owner.kind() {
            SyntaxKind::TypeDecl => Owner::Type,
            SyntaxKind::InterfaceDecl => Owner::Interface,
            SyntaxKind::Impl => Owner::Impl,
            _ => Owner::Module,
        });
    let children = declaration.children();
    let mut written = Vec::new();
    let mut head_end = None;
    let mut in_head = true;
    let mut body_start = None;
    for child in children.iter().filter(|child| !is_trivia(child)) {
        let section = if child.kind() == SyntaxKind::Signature {
            written.extend(
                child
                    .children()
                    .iter()
                    .filter_map(|part| opens_section(part, text)),
            );
            true
        } else if let Some(word) = opens_section(child, text) {
            if word == "do" {
                body_start.get_or_insert(child.span().start());
            }
            written.push(word);
            true
        } else {
            false
        };
        let word = child.text(text);
        let closer = child.kind() == SyntaxKind::ReservedWord
            && opener_of(word).is_some()
            && closer_of(word).is_none();
        if section
            || closer
            || is_declaration(child.kind())
            || matches!(
                child.kind(),
                SyntaxKind::Body | SyntaxKind::Missing | SyntaxKind::Error
            )
        {
            in_head = false;
        }
        if in_head {
            head_end = Some(child.span().end());
        }
    }
    // Past `do` the place is the body, whose statement forms the record does
    // not compute; in the head no section stands.
    if body_start.is_some_and(|start| offset > start) {
        return None;
    }
    let head_end = head_end.unwrap_or_else(|| declaration.span().start());
    if offset < head_end {
        return Some(Vec::new());
    }
    Some(
        admitted_sections(kind, owner)
            .into_iter()
            .filter(|section| {
                matches!(*section, "requires" | "where") || !written.contains(section)
            })
            .collect(),
    )
}

/// The labels the attribute section enclosing the last node of `path`
/// admits: its closed tag set, or none for a section whose operand is a
/// string.
fn labels(path: &[&CstNode], text: &str) -> Option<&'static [&'static str]> {
    let section = path.iter().rev().find(|node| {
        fixed(node.kind(), Category::Declaration)
            == Some(Category::DeclarationAttribute)
    })?;
    let keyword = section
        .children()
        .iter()
        .find(|child| !is_trivia(child))?
        .text(text);
    Some(tag_set(keyword).unwrap_or(&[]))
}
